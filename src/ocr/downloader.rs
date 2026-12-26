use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui;

use crate::config::write_json_atomic_locale;
use crate::i18n::{self, UiLocale};
use crate::ocr::OcrWorkerEvent;
use crate::ocr::manifest::{
    ModelFileRole, ModelFileSpec, OcrEngineType, OcrModelCatalogEntry, is_allowed_http_source_url,
    is_compatible_with_app, is_loopback_http_url,
};
use crate::ocr::sha256::Sha256;
use crate::ocr::storage::{
    InstalledFileRecord, InstalledModelConfig, MODEL_CONFIG_FILENAME,
};

const DOWNLOAD_CHUNK_BYTES: usize = 65_536;
const PROGRESS_THROTTLE_INTERVAL: Duration = Duration::from_millis(50);

#[derive(Debug, Clone)]
pub struct DownloadProgressUpdate {
    pub model_id: String,
    pub file_index: usize,
    pub file_count: usize,
    pub filename: String,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DownloadOutcome {
    Installed,
    Canceled,
    Failed(String),
}

fn onnx_validation_temp_path(part_path: &Path) -> PathBuf {
    let fname = part_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("model.onnx.part");
    let stem = fname
        .strip_suffix(".onnx.part")
        .or_else(|| fname.strip_suffix(".part"))
        .unwrap_or(fname);
    part_path.with_file_name(format!("{stem}.part.onnx"))
}

fn cleanup_part_files(paths: &[PathBuf]) {
    for p in paths {
        let _ = fs::remove_file(p);
        let _ = fs::remove_file(onnx_validation_temp_path(p));
    }
}

fn validate_staged_part_file(
    engine_type: OcrEngineType,
    spec: &ModelFileSpec,
    part_path: &Path,
    locale: UiLocale,
) -> Result<(), String> {
    if spec.role.is_onnx() {
        // `rten::Model::load_file` dispatches ONNX vs FlatBuffers by `.onnx` extension, so
        // temporarily expose `<stem>.part.onnx` on the same directory for zero-copy validation.
        let check_onnx_path = onnx_validation_temp_path(part_path);
        let _ = fs::remove_file(&check_onnx_path);
        fs::rename(part_path, &check_onnx_path).map_err(|e| {
            i18n::format_ocr_dl_prepare_onnx_verify_err(&part_path.display(), &e, locale)
        })?;

        // Load and immediately drop `rten::Model` so ONNX graph integrity is verified without retaining RAM.
        let load_res = rten::Model::load_file(&check_onnx_path);
        if let Err(e) = load_res {
            let _ = fs::remove_file(&check_onnx_path);
            return Err(i18n::format_ocr_dl_onnx_verify_err(
                &spec.filename,
                &e,
                locale,
            ));
        }
        drop(load_res);

        fs::rename(&check_onnx_path, part_path).map_err(|e| {
            let _ = fs::remove_file(&check_onnx_path);
            i18n::format_ocr_dl_restore_temp_err(&part_path.display(), &e, locale)
        })?;
        Ok(())
    } else if spec.role.is_text_asset() {
        let bytes = fs::read(part_path)
            .map_err(|e| i18n::format_ocr_dl_read_verify_err(&spec.filename, &e, locale))?;
        if bytes.is_empty() {
            return Err(i18n::format_ocr_dl_empty_file_err(&spec.filename, locale));
        }
        let text = std::str::from_utf8(&bytes)
            .map_err(|e| i18n::format_ocr_dl_invalid_utf8_err(&spec.filename, &e, locale))?;
        if text.trim().is_empty() {
            return Err(i18n::format_ocr_dl_empty_dict_or_vocab_err(
                &spec.filename,
                locale,
            ));
        }
        if engine_type == OcrEngineType::PaddleCtc && spec.role == ModelFileRole::DictionaryTxt {
            let entries = crate::ocr::dict_loader::parse_paddle_dictionary_locale(
                &spec.filename,
                text,
                locale,
            )?;
            if entries.len() < 10 {
                return Err(i18n::format_ocr_dl_dict_too_few_entries(
                    &spec.filename,
                    entries.len(),
                    locale,
                ));
            }
        } else if engine_type == OcrEngineType::MangaOcr && spec.role == ModelFileRole::VocabTxt {
            let vocab = crate::ocr::engine_manga::parse_manga_ocr_vocab_locale(text, locale)?;
            if vocab.len() < 100 {
                return Err(i18n::format_ocr_dl_vocab_too_few_entries(
                    &spec.filename,
                    vocab.len(),
                    locale,
                ));
            }
        }
        Ok(())
    } else {
        Ok(())
    }
}

/// Synchronous, deterministic 64 KB streaming downloader & atomic installer.
/// Writes solely to `<filename>.part` until ALL files pass size, SHA-256, and `rten`/UTF-8 validation,
/// preserving any previously installed version on error or cancellation.
#[cfg_attr(not(test), allow(dead_code))]
pub fn download_and_install_model_sync(
    entry: OcrModelCatalogEntry,
    models_dir: &Path,
    cancel_flag: &AtomicBool,
    on_progress: impl FnMut(DownloadProgressUpdate),
) -> DownloadOutcome {
    download_and_install_model_sync_locale(
        entry,
        models_dir,
        cancel_flag,
        UiLocale::Ja,
        on_progress,
    )
}

pub fn download_and_install_model_sync_locale(
    mut entry: OcrModelCatalogEntry,
    models_dir: &Path,
    cancel_flag: &AtomicBool,
    locale: UiLocale,
    mut on_progress: impl FnMut(DownloadProgressUpdate),
) -> DownloadOutcome {
    if let Err(err) = entry.validate_and_normalize_locale(locale) {
        return DownloadOutcome::Failed(err);
    }
    if !entry.engine_type.is_supported_in_current_build() {
        return DownloadOutcome::Failed(i18n::format_ocr_dl_unsupported_engine(
            entry.localized_display_name(locale),
            locale,
        ));
    }
    if !is_compatible_with_app(&entry.min_app_version) {
        return DownloadOutcome::Failed(i18n::format_ocr_dl_requires_newer_app(
            entry.localized_display_name(locale),
            &entry.min_app_version,
            locale,
        ));
    }
    for spec in &entry.files {
        if !is_allowed_http_source_url(&spec.url) {
            return DownloadOutcome::Failed(i18n::format_ocr_dl_invalid_url(
                &spec.filename,
                locale,
            ));
        }
    }

    if cancel_flag.load(Ordering::SeqCst) {
        return DownloadOutcome::Canceled;
    }

    let model_dir = models_dir.join(&entry.id);
    if let Err(e) = fs::create_dir_all(&model_dir) {
        return DownloadOutcome::Failed(i18n::format_ocr_dl_create_model_dir_err(
            &model_dir.display(),
            &e,
            locale,
        ));
    }

    let mut client_builder = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(300));
    if entry.files.iter().all(|f| is_loopback_http_url(&f.url)) {
        client_builder = client_builder.no_proxy();
    }
    let client = match client_builder.build() {
        Ok(c) => c,
        Err(e) => {
            return DownloadOutcome::Failed(i18n::format_http_client_init_err(&e, locale));
        }
    };

    let total_files = entry.files.len();
    let mut all_part_paths: Vec<PathBuf> = Vec::with_capacity(total_files);
    let mut validated_files: Vec<(ModelFileSpec, PathBuf, PathBuf, u64, String)> =
        Vec::with_capacity(total_files);
    let mut chunk_buf = vec![0u8; DOWNLOAD_CHUNK_BYTES];

    for (idx, file_spec) in entry.files.iter().enumerate() {
        if cancel_flag.load(Ordering::SeqCst) {
            cleanup_part_files(&all_part_paths);
            return DownloadOutcome::Canceled;
        }

        let part_path = model_dir.join(format!("{}.part", file_spec.filename));
        let final_path = model_dir.join(&file_spec.filename);
        let _ = fs::remove_file(&part_path);
        all_part_paths.push(part_path.clone());

        let mut resp = match client.get(&file_spec.url).send() {
            Ok(r) => r,
            Err(e) => {
                cleanup_part_files(&all_part_paths);
                return DownloadOutcome::Failed(i18n::format_ocr_dl_request_err(
                    &file_spec.filename,
                    &e,
                    locale,
                ));
            }
        };

        let status = resp.status();
        if !status.is_success() {
            cleanup_part_files(&all_part_paths);
            return DownloadOutcome::Failed(i18n::format_ocr_dl_http_status_err(
                &file_spec.filename,
                &status,
                locale,
            ));
        }

        let expected_total = resp
            .content_length()
            .filter(|&len| len > 0)
            .or_else(|| (file_spec.approx_bytes > 0).then_some(file_spec.approx_bytes));

        on_progress(DownloadProgressUpdate {
            model_id: entry.id.clone(),
            file_index: idx + 1,
            file_count: total_files,
            filename: file_spec.filename.clone(),
            downloaded_bytes: 0,
            total_bytes: expected_total,
        });

        let mut part_file = match File::create(&part_path) {
            Ok(f) => f,
            Err(e) => {
                cleanup_part_files(&all_part_paths);
                return DownloadOutcome::Failed(i18n::format_storage_create_temp_file_err(
                    &part_path.display(),
                    &e,
                    locale,
                ));
            }
        };

        let mut hasher = Sha256::new();
        let mut downloaded_bytes = 0u64;
        let mut last_emit = Instant::now();

        loop {
            if cancel_flag.load(Ordering::SeqCst) {
                drop(part_file);
                cleanup_part_files(&all_part_paths);
                return DownloadOutcome::Canceled;
            }

            let n = match resp.read(&mut chunk_buf) {
                Ok(n) => n,
                Err(e) => {
                    drop(part_file);
                    cleanup_part_files(&all_part_paths);
                    return DownloadOutcome::Failed(i18n::format_ocr_dl_stream_read_err(
                        &file_spec.filename,
                        &e,
                        locale,
                    ));
                }
            };

            if cancel_flag.load(Ordering::SeqCst) {
                drop(part_file);
                cleanup_part_files(&all_part_paths);
                return DownloadOutcome::Canceled;
            }

            if n == 0 {
                break;
            }

            if let Err(e) = part_file.write_all(&chunk_buf[..n]) {
                drop(part_file);
                cleanup_part_files(&all_part_paths);
                return DownloadOutcome::Failed(i18n::format_storage_write_temp_file_err(
                    &part_path.display(),
                    &e,
                    locale,
                ));
            }

            hasher.update(&chunk_buf[..n]);
            downloaded_bytes += n as u64;

            if last_emit.elapsed() >= PROGRESS_THROTTLE_INTERVAL {
                on_progress(DownloadProgressUpdate {
                    model_id: entry.id.clone(),
                    file_index: idx + 1,
                    file_count: total_files,
                    filename: file_spec.filename.clone(),
                    downloaded_bytes,
                    total_bytes: expected_total,
                });
                last_emit = Instant::now();
            }
        }

        if let Err(e) = part_file.flush() {
            drop(part_file);
            cleanup_part_files(&all_part_paths);
            return DownloadOutcome::Failed(i18n::format_storage_flush_temp_file_err(
                &part_path.display(),
                &e,
                locale,
            ));
        }
        let _ = part_file.sync_all();
        drop(part_file);

        on_progress(DownloadProgressUpdate {
            model_id: entry.id.clone(),
            file_index: idx + 1,
            file_count: total_files,
            filename: file_spec.filename.clone(),
            downloaded_bytes,
            total_bytes: Some(downloaded_bytes.max(expected_total.unwrap_or(0))),
        });

        if downloaded_bytes < file_spec.min_bytes {
            cleanup_part_files(&all_part_paths);
            return DownloadOutcome::Failed(i18n::format_ocr_dl_file_too_small(
                &file_spec.filename,
                downloaded_bytes,
                file_spec.min_bytes,
                locale,
            ));
        }

        let actual_sha = hasher.finalize_hex();
        if let Some(expected_sha) = &file_spec.sha256
            && !actual_sha.eq_ignore_ascii_case(expected_sha)
        {
            cleanup_part_files(&all_part_paths);
            return DownloadOutcome::Failed(i18n::format_ocr_dl_sha256_mismatch(
                &file_spec.filename,
                expected_sha,
                &actual_sha,
                locale,
            ));
        }

        if let Err(err) =
            validate_staged_part_file(entry.engine_type, file_spec, &part_path, locale)
        {
            cleanup_part_files(&all_part_paths);
            return DownloadOutcome::Failed(err);
        }

        validated_files.push((
            file_spec.clone(),
            part_path,
            final_path,
            downloaded_bytes,
            actual_sha,
        ));
    }

    if cancel_flag.load(Ordering::SeqCst) {
        cleanup_part_files(&all_part_paths);
        return DownloadOutcome::Canceled;
    }

    // All `.part` files passed verification: promote every `.part` -> final filename and write `model_config.json`.
    let mut installed_records = Vec::with_capacity(validated_files.len());
    for (spec, part_path, final_path, bytes, sha) in validated_files {
        if let Err(e) = fs::rename(&part_path, &final_path) {
            cleanup_part_files(&all_part_paths);
            return DownloadOutcome::Failed(i18n::format_ocr_dl_atomic_promote_err(
                &final_path.display(),
                &e,
                locale,
            ));
        }
        installed_records.push(InstalledFileRecord {
            role: spec.role,
            filename: spec.filename,
            bytes,
            sha256: Some(sha),
        });
    }

    let installed_cfg = InstalledModelConfig::from_catalog_entry(&entry, installed_records);
    let cfg_json = match serde_json::to_string_pretty(&installed_cfg) {
        Ok(s) => s,
        Err(e) => {
            return DownloadOutcome::Failed(i18n::format_ocr_dl_serialize_config_err(&e, locale));
        }
    };
    if let Err(err) = write_json_atomic_locale(
        &model_dir.join(MODEL_CONFIG_FILENAME),
        cfg_json.as_bytes(),
        locale,
    ) {
        return DownloadOutcome::Failed(err);
    }

    DownloadOutcome::Installed
}

pub fn spawn_ocr_model_download(
    entry: OcrModelCatalogEntry,
    models_dir: PathBuf,
    cancel_flag: Arc<AtomicBool>,
    window_hidden: Arc<AtomicBool>,
    locale: UiLocale,
    ctx: egui::Context,
    evt_tx: Sender<OcrWorkerEvent>,
) {
    let _ = thread::Builder::new()
        .name("onnx-model-downloader".to_string())
        .spawn(move || {
            let notify_repaint = || {
                if !window_hidden.load(Ordering::SeqCst) {
                    ctx.request_repaint();
                }
            };

            let model_id = entry.id.clone();
            let outcome = download_and_install_model_sync_locale(
                entry,
                &models_dir,
                &cancel_flag,
                locale,
                |progress| {
                    let _ = evt_tx.send(OcrWorkerEvent::ModelDownloadProgress {
                        model_id: progress.model_id,
                        file_index: progress.file_index,
                        file_count: progress.file_count,
                        filename: progress.filename,
                        downloaded_bytes: progress.downloaded_bytes,
                        total_bytes: progress.total_bytes,
                    });
                    notify_repaint();
                },
            );

            match outcome {
                DownloadOutcome::Installed => {
                    let _ = evt_tx.send(OcrWorkerEvent::ModelDownloadFinished {
                        model_id,
                        result: Ok(()),
                    });
                }
                DownloadOutcome::Canceled => {
                    let _ = evt_tx.send(OcrWorkerEvent::ModelDownloadCanceled { model_id });
                }
                DownloadOutcome::Failed(err) => {
                    let _ = evt_tx.send(OcrWorkerEvent::ModelDownloadFinished {
                        model_id,
                        result: Err(err),
                    });
                }
            }
            notify_repaint();
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ocr::manifest::{
        DecodeConfig, ModelFileRole, OcrEngineType, PreprocessConfig, TensorIoConfig,
    };
    use crate::ocr::sha256::hash_bytes_hex;
    use crate::ocr::storage::inspect_ready_installed_model_in_dir;
    use std::net::TcpListener;
    use std::sync::atomic::AtomicU64;

    static DL_TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TempDlDir(PathBuf);

    impl TempDlDir {
        fn new(label: &str) -> Self {
            let id = DL_TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "azure_translator_tool_dl_test_{}_{}_{}",
                std::process::id(),
                label,
                id
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for TempDlDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn push_protobuf_varint(out: &mut Vec<u8>, mut val: usize) {
        while val >= 0x80 {
            out.push(((val as u8) & 0x7F) | 0x80);
            val >>= 7;
        }
        out.push(val as u8);
    }

    /// Builds a valid >135 KB multi-chunk ONNX `ModelProto` binary that passes `rten::Model::load_file`.
    fn build_synthetic_valid_onnx_bytes(marker_byte: u8, doc_len: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(doc_len + 32);
        // field 1: ir_version = 7
        out.extend_from_slice(&[0x08, 0x07]);
        // field 6: doc_string (length-delimited padding so payload spans >2 x 64 KB chunks)
        out.push(0x32);
        push_protobuf_varint(&mut out, doc_len);
        out.extend(std::iter::repeat_n(marker_byte, doc_len));
        // field 7: graph = GraphProto { name = "test" }
        out.extend_from_slice(&[0x3A, 0x06, 0x12, 0x04, b't', b'e', b's', b't']);
        // field 8: opset_import = OperatorSetIdProto { version = 13 }
        out.extend_from_slice(&[0x42, 0x02, 0x10, 0x0D]);
        out
    }

    struct LoopbackServerGuard {
        base_url: String,
        stop_flag: Arc<AtomicBool>,
        join_handle: Option<thread::JoinHandle<()>>,
    }

    impl LoopbackServerGuard {
        fn spawn(
            routes: Vec<(String, Vec<u8>, bool)>,
            trigger_cancel_on_mid_stream: Option<Arc<AtomicBool>>,
        ) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            listener.set_nonblocking(true).unwrap();
            let addr = listener.local_addr().unwrap();
            let base_url = format!("http://127.0.0.1:{}", addr.port());
            let stop_flag = Arc::new(AtomicBool::new(false));
            let stop_bg = Arc::clone(&stop_flag);

            let join_handle = thread::spawn(move || {
                while !stop_bg.load(Ordering::SeqCst) {
                    match listener.accept() {
                        Ok((mut stream, _)) => {
                            let _ = stream.set_nonblocking(false);
                            let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                            let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));

                            let mut req_buf = [0u8; 2048];
                            let n = stream.read(&mut req_buf).unwrap_or(0);
                            let req_str = String::from_utf8_lossy(&req_buf[..n]);
                            let req_path = req_str
                                .lines()
                                .next()
                                .and_then(|line| line.split_whitespace().nth(1))
                                .unwrap_or("/");

                            if let Some((_, body, slow_mid_cancel)) =
                                routes.iter().find(|(p, _, _)| p == req_path)
                            {
                                let header = format!(
                                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                    body.len()
                                );
                                if stream.write_all(header.as_bytes()).is_err() {
                                    continue;
                                }
                                if *slow_mid_cancel {
                                    let first_chunk = 65_536.min(body.len());
                                    let _ = stream.write_all(&body[..first_chunk]);
                                    let _ = stream.flush();
                                    if let Some(flag) = &trigger_cancel_on_mid_stream {
                                        flag.store(true, Ordering::SeqCst);
                                    }
                                    thread::sleep(Duration::from_millis(25));
                                    let _ = stream.write_all(&body[first_chunk..]);
                                    let _ = stream.flush();
                                } else {
                                    for chunk in body.chunks(32_768) {
                                        if stream.write_all(chunk).is_err() {
                                            break;
                                        }
                                    }
                                    let _ = stream.flush();
                                }
                            } else {
                                let _ = stream.write_all(
                                    b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                                );
                            }
                        }
                        Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(5));
                        }
                        Err(_) => break,
                    }
                }
            });

            Self {
                base_url,
                stop_flag,
                join_handle: Some(join_handle),
            }
        }

        fn shutdown(&mut self) {
            self.stop_flag.store(true, Ordering::SeqCst);
            if let Some(h) = self.join_handle.take() {
                let _ = h.join();
            }
        }
    }

    impl Drop for LoopbackServerGuard {
        fn drop(&mut self) {
            self.shutdown();
        }
    }

    #[test]
    fn streaming_downloader_verifies_sha256_supports_cancel_and_preserves_existing_install_on_failure()
    {
        let tmp = TempDlDir::new("loopback");
        let models_dir = tmp.0.join("models");

        let det_v1 = build_synthetic_valid_onnx_bytes(b'A', 140_000);
        let rec_v1 = build_synthetic_valid_onnx_bytes(b'B', 150_000);
        let dict_v1 = "alpha\nbeta\ngamma\n日本語テスト\n".as_bytes().to_vec();

        // Sanity-check that `rten::Model::load` accepts our synthetic ONNX bytes.
        rten::Model::load(det_v1.clone()).expect("synthetic ONNX ModelProto must load in rten");

        let det_v1_sha = hash_bytes_hex(&det_v1);
        let rec_v1_sha = hash_bytes_hex(&rec_v1);
        let dict_v1_sha = hash_bytes_hex(&dict_v1);

        // 1. Successful multi-file chunked download with SHA-256 verification and atomic `model_config.json`.
        let mut srv_1 = LoopbackServerGuard::spawn(
            vec![
                ("/text-detection.onnx".to_string(), det_v1.clone(), false),
                ("/text-recognition.onnx".to_string(), rec_v1.clone(), false),
                ("/vocab.txt".to_string(), dict_v1.clone(), false),
            ],
            None,
        );
        let base_url_1 = srv_1.base_url.clone();

        let entry_v1 = OcrModelCatalogEntry {
            id: "test-ocrs".to_string(),
            display_name: "Test Multi-File OCR".to_string(),
            short_label: "テストOCR".to_string(),
            description: "Loopback test profile".to_string(),
            version: "1.0.0".to_string(),
            min_app_version: "0.1.0".to_string(),
            engine_type: OcrEngineType::Ocrs,
            preprocess: PreprocessConfig::default(),
            tensors: TensorIoConfig::default(),
            decode: DecodeConfig::default(),
            files: vec![
                ModelFileSpec {
                    role: ModelFileRole::DetectionOnnx,
                    filename: "text-detection.onnx".to_string(),
                    url: format!("{base_url_1}/text-detection.onnx"),
                    min_bytes: 100_000,
                    approx_bytes: det_v1.len() as u64,
                    sha256: Some(det_v1_sha.clone()),
                },
                ModelFileSpec {
                    role: ModelFileRole::RecognitionOnnx,
                    filename: "text-recognition.onnx".to_string(),
                    url: format!("{base_url_1}/text-recognition.onnx"),
                    min_bytes: 100_000,
                    approx_bytes: rec_v1.len() as u64,
                    sha256: Some(rec_v1_sha.clone()),
                },
                ModelFileSpec {
                    role: ModelFileRole::DictionaryTxt,
                    filename: "vocab.txt".to_string(),
                    url: format!("{base_url_1}/vocab.txt"),
                    min_bytes: 10,
                    approx_bytes: dict_v1.len() as u64,
                    sha256: Some(dict_v1_sha.clone()),
                },
            ],
        };

        let cancel_ok = AtomicBool::new(false);
        let mut progress_count = 0usize;
        let outcome_1 = download_and_install_model_sync(
            entry_v1.clone(),
            &models_dir,
            &cancel_ok,
            |p| {
                progress_count += 1;
                assert_eq!(p.model_id, "test-ocrs");
                assert_eq!(p.file_count, 3);
            },
        );
        srv_1.shutdown();
        assert_eq!(outcome_1, DownloadOutcome::Installed);
        assert!(progress_count >= 3);

        let model_dir = models_dir.join("test-ocrs");
        assert!(!model_dir.join("text-detection.onnx.part").exists());
        assert!(!model_dir.join("text-recognition.onnx.part").exists());
        assert!(!model_dir.join("vocab.txt.part").exists());

        let installed_v1 =
            inspect_ready_installed_model_in_dir(&models_dir, "test-ocrs", Some(&entry_v1))
                .expect("v1.0.0 must be installed and ready");
        assert_eq!(installed_v1.config.version, "1.0.0");
        assert_eq!(
            installed_v1.total_bytes,
            (det_v1.len() + rec_v1.len() + dict_v1.len()) as u64
        );

        // 2. SHA-256 mismatch on v1.1.0 update must delete `.part` files and preserve existing v1.0.0 intact!
        let det_v2 = build_synthetic_valid_onnx_bytes(b'C', 145_000);
        let rec_v2_corrupted = build_synthetic_valid_onnx_bytes(b'X', 155_000);
        let mut srv_2 = LoopbackServerGuard::spawn(
            vec![
                ("/text-detection.onnx".to_string(), det_v2.clone(), false),
                (
                    "/text-recognition.onnx".to_string(),
                    rec_v2_corrupted,
                    false,
                ),
            ],
            None,
        );
        let base_url_2 = srv_2.base_url.clone();

        let mut entry_v2_bad_sha = entry_v1.clone();
        entry_v2_bad_sha.version = "1.1.0".to_string();
        entry_v2_bad_sha.files[0].url = format!("{base_url_2}/text-detection.onnx");
        entry_v2_bad_sha.files[0].sha256 = Some(hash_bytes_hex(&det_v2));
        entry_v2_bad_sha.files[1].url = format!("{base_url_2}/text-recognition.onnx");
        // Intentionally expect all-zero SHA-256 on file #2 so file #1 is already staged as `.part` when file #2 fails!
        entry_v2_bad_sha.files[1].sha256 = Some("0".repeat(64));
        entry_v2_bad_sha.files.truncate(2);

        let outcome_2 = download_and_install_model_sync(
            entry_v2_bad_sha,
            &models_dir,
            &AtomicBool::new(false),
            |_| {},
        );
        srv_2.shutdown();
        match outcome_2 {
            DownloadOutcome::Failed(msg) => assert!(
                msg.contains("SHA-256"),
                "Expected SHA-256 mismatch error, got: {msg}"
            ),
            other => panic!("Expected Failed on SHA-256 mismatch, got {other:?}"),
        }

        // Verify zero `.part` files left behind and `v1.0.0` remains completely intact and valid!
        assert!(!model_dir.join("text-detection.onnx.part").exists());
        assert!(!model_dir.join("text-recognition.onnx.part").exists());
        let still_v1 =
            inspect_ready_installed_model_in_dir(&models_dir, "test-ocrs", Some(&entry_v1))
                .expect("Existing v1.0.0 install must remain valid after failed v1.1.0 update");
        assert_eq!(still_v1.config.version, "1.0.0");
        assert_eq!(
            fs::read(model_dir.join("text-detection.onnx")).unwrap(),
            det_v1
        );

        // 3. Mid-stream `cancel_flag` abort cleans up `.part` files cleanly and preserves v1.0.0!
        let cancel_mid = Arc::new(AtomicBool::new(false));
        let large_stream_payload = build_synthetic_valid_onnx_bytes(b'Z', 220_000);
        let mut srv_3 = LoopbackServerGuard::spawn(
            vec![(
                "/text-detection.onnx".to_string(),
                large_stream_payload.clone(),
                true,
            )],
            Some(Arc::clone(&cancel_mid)),
        );
        let base_url_3 = srv_3.base_url.clone();

        let mut entry_cancel = entry_v1.clone();
        entry_cancel.version = "1.2.0".to_string();
        entry_cancel.files.truncate(1);
        entry_cancel.files[0].url = format!("{base_url_3}/text-detection.onnx");
        entry_cancel.files[0].sha256 = Some(hash_bytes_hex(&large_stream_payload));

        let outcome_3 = download_and_install_model_sync(
            entry_cancel,
            &models_dir,
            &cancel_mid,
            |_| {},
        );
        srv_3.shutdown();
        assert_eq!(outcome_3, DownloadOutcome::Canceled);
        assert!(!model_dir.join("text-detection.onnx.part").exists());

        let preserved_after_cancel =
            inspect_ready_installed_model_in_dir(&models_dir, "test-ocrs", Some(&entry_v1))
                .expect("Existing v1.0.0 install must remain valid after mid-stream cancel");
        assert_eq!(preserved_after_cancel.config.version, "1.0.0");
    }

    #[test]
    fn downloader_validates_paddle_ctc_dictionary_before_part_promotion() {
        let tmp = TempDlDir::new("paddle_dict_check");
        let models_dir = tmp.0.join("models");

        let det_onnx = build_synthetic_valid_onnx_bytes(b'D', 8_192);
        let rec_onnx = build_synthetic_valid_onnx_bytes(b'R', 8_192);
        let det_len = det_onnx.len() as u64;
        let rec_len = rec_onnx.len() as u64;
        let truncated_yml =
            b"PostProcess:\n  name: CTCLabelDecode\n  character_dict:\n  - 'a'\n  - 'b'\n".to_vec();
        let valid_yml = b"PostProcess:\n  name: CTCLabelDecode\n  character_dict:\n  - '0'\n  - '1'\n  - '2'\n  - '3'\n  - '4'\n  - '5'\n  - '6'\n  - '7'\n  - '8'\n  - '9'\n  - 'A'\n  - '\xe8\xaa\x9e'\n  use_space_char: true\n".to_vec();

        let mut srv_bad = LoopbackServerGuard::spawn(
            vec![
                ("/det.onnx".to_string(), det_onnx.clone(), false),
                ("/rec.onnx".to_string(), rec_onnx.clone(), false),
                ("/inference.yml".to_string(), truncated_yml, false),
            ],
            None,
        );
        let bad_base = srv_bad.base_url.clone();

        let make_entry = |base: &str| OcrModelCatalogEntry {
            id: "test-paddle-dict".to_string(),
            display_name: "Test Paddle Dict Validation".to_string(),
            short_label: "Paddle検証".to_string(),
            description: "Loopback PaddleCtc dictionary check".to_string(),
            version: "6.0.0".to_string(),
            min_app_version: "0.1.0".to_string(),
            engine_type: OcrEngineType::PaddleCtc,
            preprocess: PreprocessConfig::default(),
            tensors: TensorIoConfig::default(),
            decode: DecodeConfig::default(),
            files: vec![
                ModelFileSpec {
                    role: ModelFileRole::DetectionOnnx,
                    filename: "det.onnx".to_string(),
                    url: format!("{base}/det.onnx"),
                    min_bytes: 1_024,
                    approx_bytes: det_len,
                    sha256: None,
                },
                ModelFileSpec {
                    role: ModelFileRole::RecognitionOnnx,
                    filename: "rec.onnx".to_string(),
                    url: format!("{base}/rec.onnx"),
                    min_bytes: 1_024,
                    approx_bytes: rec_len,
                    sha256: None,
                },
                ModelFileSpec {
                    role: ModelFileRole::DictionaryTxt,
                    filename: "inference.yml".to_string(),
                    url: format!("{base}/inference.yml"),
                    min_bytes: 16,
                    approx_bytes: 256,
                    sha256: None,
                },
            ],
        };

        let bad_outcome = download_and_install_model_sync(
            make_entry(&bad_base),
            &models_dir,
            &AtomicBool::new(false),
            |_| {},
        );
        srv_bad.shutdown();
        match bad_outcome {
            DownloadOutcome::Failed(msg) => assert!(
                msg.contains("10"),
                "Expected dictionary minimum-entries rejection error, got: {msg}"
            ),
            other => panic!("Expected Failed on < 10 dictionary entries, got {other:?}"),
        }
        let target_dir = models_dir.join("test-paddle-dict");
        assert!(!target_dir.join("det.onnx").exists());
        assert!(!target_dir.join("det.onnx.part").exists());
        assert!(!target_dir.join("inference.yml").exists());
        assert!(!target_dir.join("inference.yml.part").exists());

        let mut srv_ok = LoopbackServerGuard::spawn(
            vec![
                ("/det.onnx".to_string(), det_onnx, false),
                ("/rec.onnx".to_string(), rec_onnx, false),
                ("/inference.yml".to_string(), valid_yml, false),
            ],
            None,
        );
        let ok_base = srv_ok.base_url.clone();
        let ok_entry = make_entry(&ok_base);
        let ok_outcome = download_and_install_model_sync(
            ok_entry.clone(),
            &models_dir,
            &AtomicBool::new(false),
            |_| {},
        );
        srv_ok.shutdown();
        assert_eq!(ok_outcome, DownloadOutcome::Installed);
        assert!(
            inspect_ready_installed_model_in_dir(&models_dir, "test-paddle-dict", Some(&ok_entry))
                .is_some()
        );
    }

    #[test]
    fn downloader_validates_manga_ocr_vocab_before_part_promotion() {
        let tmp = TempDlDir::new("manga_vocab_check");
        let models_dir = tmp.0.join("models");

        let enc_onnx = build_synthetic_valid_onnx_bytes(b'E', 8_192);
        let dec_onnx = build_synthetic_valid_onnx_bytes(b'M', 8_192);
        let enc_len = enc_onnx.len() as u64;
        let dec_len = dec_onnx.len() as u64;

        // 25 lines: passes `>= 10` basic parser check but must be rejected by downloader's `< 100` vocab gate
        let mut short_vocab_lines = vec![
            "[PAD]".to_string(),
            "[UNK]".to_string(),
            "[CLS]".to_string(),
            "[SEP]".to_string(),
            "[MASK]".to_string(),
        ];
        for i in 0..20 {
            short_vocab_lines.push(format!("語{i}"));
        }
        let truncated_vocab = format!("{}\n", short_vocab_lines.join("\n")).into_bytes();

        let mut full_vocab_lines = short_vocab_lines;
        for i in 20..120 {
            full_vocab_lines.push(format!("字{i}"));
        }
        let valid_vocab = format!("{}\n", full_vocab_lines.join("\n")).into_bytes();

        let mut srv_bad = LoopbackServerGuard::spawn(
            vec![
                ("/encoder_model.onnx".to_string(), enc_onnx.clone(), false),
                ("/decoder_model.onnx".to_string(), dec_onnx.clone(), false),
                ("/vocab.txt".to_string(), truncated_vocab, false),
            ],
            None,
        );
        let bad_base = srv_bad.base_url.clone();

        let make_entry = |base: &str| OcrModelCatalogEntry {
            id: "test-manga-vocab".to_string(),
            display_name: "Test Manga Vocab Validation".to_string(),
            short_label: "日本語(漫画)".to_string(),
            description: "Loopback MangaOcr vocab check".to_string(),
            version: "2025.1.0".to_string(),
            min_app_version: "0.1.0".to_string(),
            engine_type: OcrEngineType::MangaOcr,
            preprocess: PreprocessConfig::default(),
            tensors: TensorIoConfig::default(),
            decode: DecodeConfig::default(),
            files: vec![
                ModelFileSpec {
                    role: ModelFileRole::EncoderOnnx,
                    filename: "encoder_model.onnx".to_string(),
                    url: format!("{base}/encoder_model.onnx"),
                    min_bytes: 1_024,
                    approx_bytes: enc_len,
                    sha256: None,
                },
                ModelFileSpec {
                    role: ModelFileRole::DecoderOnnx,
                    filename: "decoder_model.onnx".to_string(),
                    url: format!("{base}/decoder_model.onnx"),
                    min_bytes: 1_024,
                    approx_bytes: dec_len,
                    sha256: None,
                },
                ModelFileSpec {
                    role: ModelFileRole::VocabTxt,
                    filename: "vocab.txt".to_string(),
                    url: format!("{base}/vocab.txt"),
                    min_bytes: 16,
                    approx_bytes: 1_024,
                    sha256: None,
                },
            ],
        };

        let bad_outcome = download_and_install_model_sync(
            make_entry(&bad_base),
            &models_dir,
            &AtomicBool::new(false),
            |_| {},
        );
        srv_bad.shutdown();
        match bad_outcome {
            DownloadOutcome::Failed(msg) => assert!(
                msg.contains("100"),
                "Expected vocab minimum-100-entries rejection error, got: {msg}"
            ),
            other => panic!("Expected Failed on < 100 vocab entries, got {other:?}"),
        }
        let target_dir = models_dir.join("test-manga-vocab");
        assert!(!target_dir.join("encoder_model.onnx").exists());
        assert!(!target_dir.join("encoder_model.onnx.part").exists());
        assert!(!target_dir.join("decoder_model.onnx").exists());
        assert!(!target_dir.join("decoder_model.onnx.part").exists());
        assert!(!target_dir.join("vocab.txt").exists());
        assert!(!target_dir.join("vocab.txt.part").exists());

        let mut srv_ok = LoopbackServerGuard::spawn(
            vec![
                ("/encoder_model.onnx".to_string(), enc_onnx, false),
                ("/decoder_model.onnx".to_string(), dec_onnx, false),
                ("/vocab.txt".to_string(), valid_vocab, false),
            ],
            None,
        );
        let ok_base = srv_ok.base_url.clone();
        let ok_entry = make_entry(&ok_base);
        let ok_outcome = download_and_install_model_sync(
            ok_entry.clone(),
            &models_dir,
            &AtomicBool::new(false),
            |_| {},
        );
        srv_ok.shutdown();
        assert_eq!(ok_outcome, DownloadOutcome::Installed);
        assert!(
            inspect_ready_installed_model_in_dir(&models_dir, "test-manga-vocab", Some(&ok_entry))
                .is_some()
        );
    }

    #[test]
    fn english_downloader_validation_errors_preserve_sha256_10_and_100_tokens() {
        let tmp = TempDlDir::new("english_validation");
        let models_dir = tmp.0.join("models");

        // 1. Incompatible `min_app_version` interpolates localized English display name for built-in IDs.
        let mut future_builtin = crate::ocr::manifest::builtin_en_ocrs_entry();
        future_builtin.min_app_version = "9.9.0".to_string();
        match download_and_install_model_sync_locale(
            future_builtin,
            &models_dir,
            &AtomicBool::new(false),
            UiLocale::En,
            |_| {},
        ) {
            DownloadOutcome::Failed(msg) => {
                assert!(
                    msg.contains("English OCR (High-Noise / UI)"),
                    "Expected localized English model display name, got: {msg}"
                );
                assert!(msg.contains("v9.9.0"));
            }
            other => panic!("Expected Failed for future min_app_version, got {other:?}"),
        }

        // 2. SHA-256 mismatch, < 10 Paddle dictionary entries, and < 100 Manga vocab entries in English.
        let onnx_bytes = build_synthetic_valid_onnx_bytes(b'Q', 8_192);
        let short_dict = b"a\nb\nc\n".to_vec();
        let mut short_vocab = Vec::new();
        for i in 0..25 {
            short_vocab.push(format!("tok{i}"));
        }
        let short_vocab_bytes = format!("{}\n", short_vocab.join("\n")).into_bytes();

        let mut srv = LoopbackServerGuard::spawn(
            vec![
                ("/det.onnx".to_string(), onnx_bytes.clone(), false),
                ("/rec.onnx".to_string(), onnx_bytes.clone(), false),
                ("/dict.txt".to_string(), short_dict, false),
                ("/vocab.txt".to_string(), short_vocab_bytes, false),
            ],
            None,
        );
        let base = srv.base_url.clone();

        let bad_sha_entry = OcrModelCatalogEntry {
            id: "en-sha-test".to_string(),
            display_name: "EN SHA Test".to_string(),
            short_label: "SHA".to_string(),
            description: String::new(),
            version: "1.0.0".to_string(),
            min_app_version: "0.1.0".to_string(),
            engine_type: OcrEngineType::Ocrs,
            preprocess: PreprocessConfig::default(),
            tensors: TensorIoConfig::default(),
            decode: DecodeConfig::default(),
            files: vec![ModelFileSpec {
                role: ModelFileRole::DetectionOnnx,
                filename: "det.onnx".to_string(),
                url: format!("{base}/det.onnx"),
                min_bytes: 128,
                approx_bytes: onnx_bytes.len() as u64,
                sha256: Some("f".repeat(64)),
            }],
        };
        match download_and_install_model_sync_locale(
            bad_sha_entry,
            &models_dir,
            &AtomicBool::new(false),
            UiLocale::En,
            |_| {},
        ) {
            DownloadOutcome::Failed(msg) => {
                assert!(msg.contains("SHA-256"), "Expected SHA-256 token in: {msg}");
                assert!(msg.contains("checksum mismatch"), "Expected English SHA error: {msg}");
            }
            other => panic!("Expected Failed on SHA-256 mismatch, got {other:?}"),
        }

        let bad_dict_entry = OcrModelCatalogEntry {
            id: "en-dict-test".to_string(),
            display_name: "EN Dict Test".to_string(),
            short_label: "Dict".to_string(),
            description: String::new(),
            version: "1.0.0".to_string(),
            min_app_version: "0.1.0".to_string(),
            engine_type: OcrEngineType::PaddleCtc,
            preprocess: PreprocessConfig::default(),
            tensors: TensorIoConfig::default(),
            decode: DecodeConfig::default(),
            files: vec![ModelFileSpec {
                role: ModelFileRole::DictionaryTxt,
                filename: "dict.txt".to_string(),
                url: format!("{base}/dict.txt"),
                min_bytes: 1,
                approx_bytes: 16,
                sha256: None,
            }],
        };
        match download_and_install_model_sync_locale(
            bad_dict_entry,
            &models_dir,
            &AtomicBool::new(false),
            UiLocale::En,
            |_| {},
        ) {
            DownloadOutcome::Failed(msg) => {
                assert!(msg.contains("10"), "Expected minimum 10 token in: {msg}");
                assert!(
                    msg.starts_with("Character dictionary dict.txt has too few entries"),
                    "Expected English dictionary error, got: {msg}"
                );
            }
            other => panic!("Expected Failed on <10 dict entries, got {other:?}"),
        }

        let bad_vocab_entry = OcrModelCatalogEntry {
            id: "en-vocab-test".to_string(),
            display_name: "EN Vocab Test".to_string(),
            short_label: "Vocab".to_string(),
            description: String::new(),
            version: "1.0.0".to_string(),
            min_app_version: "0.1.0".to_string(),
            engine_type: OcrEngineType::MangaOcr,
            preprocess: PreprocessConfig::default(),
            tensors: TensorIoConfig::default(),
            decode: DecodeConfig::default(),
            files: vec![ModelFileSpec {
                role: ModelFileRole::VocabTxt,
                filename: "vocab.txt".to_string(),
                url: format!("{base}/vocab.txt"),
                min_bytes: 1,
                approx_bytes: 64,
                sha256: None,
            }],
        };
        match download_and_install_model_sync_locale(
            bad_vocab_entry,
            &models_dir,
            &AtomicBool::new(false),
            UiLocale::En,
            |_| {},
        ) {
            DownloadOutcome::Failed(msg) => {
                assert!(msg.contains("100"), "Expected minimum 100 token in: {msg}");
                assert!(
                    msg.starts_with("Vocabulary file vocab.txt has too few entries"),
                    "Expected English vocab error, got: {msg}"
                );
            }
            other => panic!("Expected Failed on <100 vocab entries, got {other:?}"),
        }

        srv.shutdown();

        // 3. ZhHans, Ko, Ru, De, Es, PtBr, and Fr incompatible `min_app_version` interpolate localized built-in display names and v9.9.0.
        for (locale, expected_name) in [
            (UiLocale::ZhHans, "英语 OCR (高抗噪·复杂背景)"),
            (UiLocale::Ko, "영어 OCR (고내성·복잡한 배경)"),
            (UiLocale::Ru, "Английский OCR (шумы / UI)"),
            (UiLocale::De, "Englisch-OCR (Störfest / UI)"),
            (UiLocale::Es, "OCR Inglés (Robusto / UI)"),
            (UiLocale::PtBr, "OCR Inglês (Robusto / UI)"),
            (UiLocale::Fr, "OCR Anglais (Robuste / UI)"),
        ] {
            let mut future_loc = crate::ocr::manifest::builtin_en_ocrs_entry();
            future_loc.min_app_version = "9.9.0".to_string();
            match download_and_install_model_sync_locale(
                future_loc,
                &models_dir,
                &AtomicBool::new(false),
                locale,
                |_| {},
            ) {
                DownloadOutcome::Failed(msg) => {
                    assert!(
                        msg.contains(expected_name) && msg.contains("v9.9.0"),
                        "Expected {expected_name} and v9.9.0 in {locale:?}, got: {msg}"
                    );
                }
                other => panic!("Expected Failed in {locale:?}, got {other:?}"),
            }
        }
    }
}
