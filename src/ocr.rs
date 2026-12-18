use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, SystemTime};

use eframe::egui;
use ocrs::{ImageSource, OcrEngine, OcrEngineParams, TextItem};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

pub const DETECTION_MODEL_FILENAME: &str = "text-detection.onnx";
pub const RECOGNITION_MODEL_FILENAME: &str = "text-recognition.onnx";

pub const DETECTION_MODEL_URL: &str =
    "https://ocrs-models.s3-accelerate.amazonaws.com/text-detection.onnx";
pub const RECOGNITION_MODEL_URL: &str =
    "https://ocrs-models.s3-accelerate.amazonaws.com/text-recognition.onnx";

pub const MIN_DETECTION_MODEL_BYTES: u64 = 1_000_000;
pub const MIN_RECOGNITION_MODEL_BYTES: u64 = 5_000_000;

const TIGHT_CROP_BORDER_PAD_PX: u32 = 16;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OcrModelAvailability {
    Ready { dir: PathBuf, total_bytes: u64 },
    Missing { target_dir: PathBuf },
}

impl OcrModelAvailability {
    pub fn is_ready(&self) -> bool {
        matches!(self, Self::Ready { .. })
    }

    pub fn active_or_target_dir(&self) -> &Path {
        match self {
            Self::Ready { dir, .. } => dir.as_path(),
            Self::Missing { target_dir } => target_dir.as_path(),
        }
    }

    pub fn model_paths(&self) -> Option<(PathBuf, PathBuf)> {
        match self {
            Self::Ready { dir, .. } => Some((
                dir.join(DETECTION_MODEL_FILENAME),
                dir.join(RECOGNITION_MODEL_FILENAME),
            )),
            Self::Missing { .. } => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OcrLineBox {
    pub text: String,
    pub min_x: f32,
    pub max_x: f32,
    pub min_y: f32,
    pub max_y: f32,
}

fn check_valid_models_in_dir(models_dir: &Path) -> Option<u64> {
    let det_meta = fs::metadata(models_dir.join(DETECTION_MODEL_FILENAME)).ok()?;
    let rec_meta = fs::metadata(models_dir.join(RECOGNITION_MODEL_FILENAME)).ok()?;
    if !det_meta.is_file() || !rec_meta.is_file() {
        return None;
    }
    let det_len = det_meta.len();
    let rec_len = rec_meta.len();
    if det_len >= MIN_DETECTION_MODEL_BYTES && rec_len >= MIN_RECOGNITION_MODEL_BYTES {
        Some(det_len + rec_len)
    } else {
        None
    }
}

/// Resolves the portable `<exe_dir>\models\` directory (or `<app_dir_override>\models\` in isolated tests).
pub fn resolve_models_dir(app_dir_override: Option<&Path>) -> Result<PathBuf, String> {
    if let Some(base) = app_dir_override {
        Ok(base.join("models"))
    } else {
        Ok(crate::config::resolve_portable_app_dir()?.join("models"))
    }
}

/// Pure, unit-testable model resolution checking `<app_dir>\models\` (`<exe_dir>\models\` at runtime).
pub fn inspect_ocr_models(app_dir_override: Option<&Path>) -> OcrModelAvailability {
    let models_dir =
        resolve_models_dir(app_dir_override).unwrap_or_else(|_| PathBuf::from("models"));
    if let Some(total_bytes) = check_valid_models_in_dir(&models_dir) {
        OcrModelAvailability::Ready {
            dir: models_dir,
            total_bytes,
        }
    } else {
        OcrModelAvailability::Missing {
            target_dir: models_dir,
        }
    }
}

pub fn open_models_directory(status: &OcrModelAvailability) -> Result<PathBuf, String> {
    let dir = status.active_or_target_dir().to_path_buf();
    fs::create_dir_all(&dir).map_err(|e| {
        format!(
            "モデル配置フォルダ {} の作成に失敗しました: {e}",
            dir.display()
        )
    })?;

    let op_w: Vec<u16> = "open".encode_utf16().chain(std::iter::once(0)).collect();
    let dir_str = dir.to_string_lossy();
    let dir_w: Vec<u16> = dir_str.encode_utf16().chain(std::iter::once(0)).collect();

    // SAFETY: `op_w` and `dir_w` are null-terminated UTF-16 buffers valid for the call duration.
    let res = unsafe {
        ShellExecuteW(
            null_mut(),
            op_w.as_ptr(),
            dir_w.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    if (res as isize) <= 32 {
        return Err(format!(
            "エクスプローラーでフォルダ {} を開けませんでした (code={})",
            dir.display(),
            res as isize
        ));
    }
    Ok(dir)
}

/// Pads tight crops by 16 px using median perimeter RGB color (compositing any non-opaque alpha onto white)
/// and upscales tiny crops (`padded_h < 64 || padded_w < 160`) by 2x via bilinear/triangle filtering.
pub fn preprocess_crop_for_ocr(
    width: u32,
    height: u32,
    rgba: &[u8],
) -> Result<(u32, u32, Vec<u8>), String> {
    let expected_len = (width as usize)
        .checked_mul(height as usize)
        .and_then(|px| px.checked_mul(4))
        .ok_or_else(|| "画像サイズが不正です。".to_string())?;
    if width == 0 || height == 0 || rgba.len() != expected_len {
        return Err("OCR対象の画像バッファが空または不正なサイズです。".to_string());
    }

    let w = width as usize;
    let h = height as usize;

    let flatten_px = |idx: usize| -> [u8; 3] {
        let r = rgba[idx] as u32;
        let g = rgba[idx + 1] as u32;
        let b = rgba[idx + 2] as u32;
        let a = rgba[idx + 3] as u32;
        if a == 255 {
            [r as u8, g as u8, b as u8]
        } else {
            let inv = 255 - a;
            [
                ((r * a + 255 * inv) / 255) as u8,
                ((g * a + 255 * inv) / 255) as u8,
                ((b * a + 255 * inv) / 255) as u8,
            ]
        }
    };

    let perim_cap = (w * 2 + h * 2).max(4);
    let mut rs = Vec::with_capacity(perim_cap);
    let mut gs = Vec::with_capacity(perim_cap);
    let mut bs = Vec::with_capacity(perim_cap);

    let mut push_sample = |x: usize, y: usize| {
        let [r, g, b] = flatten_px((y * w + x) * 4);
        rs.push(r);
        gs.push(g);
        bs.push(b);
    };

    for x in 0..w {
        push_sample(x, 0);
        if h > 1 {
            push_sample(x, h - 1);
        }
    }
    if h > 2 {
        for y in 1..(h - 1) {
            push_sample(0, y);
            if w > 1 {
                push_sample(w - 1, y);
            }
        }
    }

    rs.sort_unstable();
    gs.sort_unstable();
    bs.sort_unstable();
    let mid = rs.len() / 2;
    let bg = [rs[mid], gs[mid], bs[mid], 255u8];

    let pad = TIGHT_CROP_BORDER_PAD_PX;
    let padded_w = width + pad * 2;
    let padded_h = height + pad * 2;
    let pw = padded_w as usize;
    let ph = padded_h as usize;

    let mut padded = vec![0u8; pw * ph * 4];
    for px in padded.as_chunks_mut::<4>().0.iter_mut() {
        *px = bg;
    }

    let pad_usize = pad as usize;
    for y in 0..h {
        let dst_y = y + pad_usize;
        for x in 0..w {
            let [r, g, b] = flatten_px((y * w + x) * 4);
            let dst_idx = (dst_y * pw + (x + pad_usize)) * 4;
            padded[dst_idx] = r;
            padded[dst_idx + 1] = g;
            padded[dst_idx + 2] = b;
            padded[dst_idx + 3] = 255;
        }
    }

    if (padded_h < 64 || padded_w < 160) && padded_w * 2 <= 4096 && padded_h * 2 <= 4096 {
        let img = image::RgbaImage::from_raw(padded_w, padded_h, padded)
            .ok_or_else(|| "OCR前処理画像の構築に失敗しました。".to_string())?;
        let upscaled = image::imageops::resize(
            &img,
            padded_w * 2,
            padded_h * 2,
            image::imageops::FilterType::Triangle,
        );
        Ok((padded_w * 2, padded_h * 2, upscaled.into_raw()))
    } else {
        Ok((padded_w, padded_h, padded))
    }
}

fn has_list_marker_prefix(s: &str) -> bool {
    if s.starts_with("- ") || s.starts_with("* ") || s.starts_with("• ") {
        return true;
    }
    let rest = s.strip_prefix('(').unwrap_or(s);
    let digit_count = rest.bytes().take_while(u8::is_ascii_digit).count();
    if (1..=2).contains(&digit_count) {
        let after_digits = &rest[digit_count..];
        if after_digits.starts_with(". ") || after_digits.starts_with(") ") {
            return true;
        }
    }
    false
}

fn ends_with_word_hyphen(s: &str) -> bool {
    let bytes = s.as_bytes();
    bytes.len() >= 2
        && bytes[bytes.len() - 1] == b'-'
        && bytes[bytes.len() - 2].is_ascii_alphanumeric()
}

/// Option `5-A`: Reconstructs detected OCR text lines into natural English sentences and paragraphs.
pub fn format_ocr_lines_into_paragraphs(lines: &[OcrLineBox]) -> String {
    let mut normalized: Vec<OcrLineBox> = lines
        .iter()
        .filter_map(|line| {
            let clean = line.text.split_whitespace().collect::<Vec<_>>().join(" ");
            if clean.is_empty() {
                None
            } else {
                Some(OcrLineBox {
                    text: clean,
                    min_x: line.min_x,
                    max_x: line.max_x,
                    min_y: line.min_y,
                    max_y: line.max_y,
                })
            }
        })
        .collect();

    if normalized.is_empty() {
        return String::new();
    }

    // Strict total pre-sort by top Y then left X, followed by row-band grouping (>45% vertical overlap -> left-to-right).
    normalized.sort_by(|a, b| {
        a.min_y
            .total_cmp(&b.min_y)
            .then_with(|| a.min_x.total_cmp(&b.min_x))
    });

    let mut ordered: Vec<OcrLineBox> = Vec::with_capacity(normalized.len());
    let mut idx = 0;
    while idx < normalized.len() {
        let mut row_end = idx + 1;
        let anchor_min_y = normalized[idx].min_y;
        let anchor_max_y = normalized[idx].max_y;
        let anchor_h = (anchor_max_y - anchor_min_y).max(1.0);

        while row_end < normalized.len() {
            let cand = &normalized[row_end];
            let cand_h = (cand.max_y - cand.min_y).max(1.0);
            let overlap = (anchor_max_y.min(cand.max_y) - anchor_min_y.max(cand.min_y)).max(0.0);
            let smaller_h = anchor_h.min(cand_h);
            if overlap > smaller_h * 0.45 {
                row_end += 1;
            } else {
                break;
            }
        }

        let mut band = normalized[idx..row_end].to_vec();
        band.sort_by(|a, b| a.min_x.total_cmp(&b.min_x));
        ordered.extend(band);
        idx = row_end;
    }

    let mut heights: Vec<f32> = ordered
        .iter()
        .map(|l| (l.max_y - l.min_y).max(1.0))
        .collect();
    heights.sort_by(f32::total_cmp);
    let mid = heights.len() / 2;
    let median_h = if heights.len() % 2 == 1 {
        heights[mid]
    } else {
        (heights[mid - 1] + heights[mid]) * 0.5
    };

    let block_max_x = ordered
        .iter()
        .map(|l| l.max_x)
        .fold(f32::NEG_INFINITY, f32::max);

    let mut out = ordered[0].text.clone();
    for pair in ordered.windows(2) {
        let prev = &pair[0];
        let curr = &pair[1];

        let v_gap = curr.min_y - prev.max_y;
        let starts_with_list_marker = has_list_marker_prefix(&curr.text);
        let paragraph_gap = v_gap > median_h * 0.65;
        let short_prev_terminal_break = v_gap > median_h * 0.35
            && prev.max_x < block_max_x - median_h * 3.0
            && prev.text.ends_with(['.', '!', '?', ':']);

        if paragraph_gap || short_prev_terminal_break {
            out.push_str("\n\n");
            out.push_str(&curr.text);
        } else if starts_with_list_marker {
            out.push('\n');
            out.push_str(&curr.text);
        } else if ends_with_word_hyphen(&out)
            && curr
                .text
                .as_bytes()
                .first()
                .is_some_and(u8::is_ascii_alphanumeric)
        {
            out.push_str(&curr.text);
        } else {
            out.push(' ');
            out.push_str(&curr.text);
        }
    }

    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct EngineCacheKey {
    det_path: PathBuf,
    det_len: u64,
    det_modified: Option<SystemTime>,
    rec_path: PathBuf,
    rec_len: u64,
    rec_modified: Option<SystemTime>,
}

struct CachedOcrEngine {
    key: EngineCacheKey,
    engine: OcrEngine,
}

impl CachedOcrEngine {
    fn load_or_reuse(
        slot: &mut Option<Self>,
        det_path: &Path,
        rec_path: &Path,
    ) -> Result<(), String> {
        let det_meta = fs::metadata(det_path)
            .map_err(|e| format!("検出モデル {} が読み込めません: {e}", det_path.display()))?;
        let rec_meta = fs::metadata(rec_path)
            .map_err(|e| format!("認識モデル {} が読み込めません: {e}", rec_path.display()))?;

        let desired_key = EngineCacheKey {
            det_path: det_path.to_path_buf(),
            det_len: det_meta.len(),
            det_modified: det_meta.modified().ok(),
            rec_path: rec_path.to_path_buf(),
            rec_len: rec_meta.len(),
            rec_modified: rec_meta.modified().ok(),
        };

        if slot
            .as_ref()
            .is_some_and(|cached| cached.key == desired_key)
        {
            return Ok(());
        }

        let det_model = rten::Model::load_file(det_path).map_err(|e| {
            format!(
                "検出モデル ({}) のONNX初期化に失敗しました: {e}",
                det_path.display()
            )
        })?;
        let rec_model = rten::Model::load_file(rec_path).map_err(|e| {
            format!(
                "認識モデル ({}) のONNX初期化に失敗しました: {e}",
                rec_path.display()
            )
        })?;

        let engine = OcrEngine::new(OcrEngineParams {
            detection_model: Some(det_model),
            recognition_model: Some(rec_model),
            ..Default::default()
        })
        .map_err(|e| format!("OCRエンジンの初期化に失敗しました: {e}"))?;

        *slot = Some(Self {
            key: desired_key,
            engine,
        });
        Ok(())
    }
}

fn run_ocr_on_rgba(
    cached: &mut Option<CachedOcrEngine>,
    det_path: &Path,
    rec_path: &Path,
    width: u32,
    height: u32,
    rgba: &[u8],
) -> Result<String, String> {
    CachedOcrEngine::load_or_reuse(cached, det_path, rec_path)?;
    let engine = &cached
        .as_ref()
        .ok_or_else(|| "OCRエンジンが未初期化です。".to_string())?
        .engine;

    let (prep_w, prep_h, prep_rgba) = preprocess_crop_for_ocr(width, height, rgba)?;
    let img_src = ImageSource::from_bytes(&prep_rgba, (prep_w, prep_h))
        .map_err(|e| format!("OCR入力画像の変換に失敗しました: {e}"))?;
    let ocr_input = engine
        .prepare_input(img_src)
        .map_err(|e| format!("OCR入力テンソルの生成に失敗しました: {e}"))?;

    let word_rects = engine
        .detect_words(&ocr_input)
        .map_err(|e| format!("テキスト領域検出に失敗しました: {e}"))?;
    if word_rects.is_empty() {
        return Ok(String::new());
    }

    let line_rects = engine.find_text_lines(&ocr_input, &word_rects);
    let recognized = engine
        .recognize_text(&ocr_input, &line_rects)
        .map_err(|e| format!("英語テキスト認識に失敗しました: {e}"))?;

    let mut boxes = Vec::with_capacity(recognized.len());
    for line in recognized.into_iter().flatten() {
        let text = line.to_string();
        if text.trim().is_empty() {
            continue;
        }
        let rect = line.bounding_rect();
        boxes.push(OcrLineBox {
            text,
            min_x: rect.left() as f32,
            max_x: rect.right() as f32,
            min_y: rect.top() as f32,
            max_y: rect.bottom() as f32,
        });
    }

    Ok(format_ocr_lines_into_paragraphs(&boxes))
}

pub enum OcrWorkerCommand {
    RunInference {
        det_path: PathBuf,
        rec_path: PathBuf,
        width: u32,
        height: u32,
        rgba: Vec<u8>,
        source_label: String,
        ctx: egui::Context,
    },
}

#[derive(Debug)]
pub enum OcrWorkerEvent {
    ModelDownloadProgress {
        step_label: String,
    },
    ModelDownloadFinished(Result<OcrModelAvailability, String>),
    InferenceFinished {
        source_label: String,
        result: Result<String, String>,
    },
}

pub fn spawn_ocr_worker(
    window_hidden: Arc<AtomicBool>,
) -> (
    Sender<OcrWorkerCommand>,
    Sender<OcrWorkerEvent>,
    Receiver<OcrWorkerEvent>,
) {
    let (cmd_tx, cmd_rx) = mpsc::channel::<OcrWorkerCommand>();
    let (evt_tx, evt_rx) = mpsc::channel::<OcrWorkerEvent>();
    let worker_evt_tx = evt_tx.clone();

    let _ = thread::Builder::new()
        .name("onnx-ocr-worker".to_string())
        .spawn(move || {
            let mut cached_engine: Option<CachedOcrEngine> = None;

            while let Ok(cmd) = cmd_rx.recv() {
                match cmd {
                    OcrWorkerCommand::RunInference {
                        det_path,
                        rec_path,
                        width,
                        height,
                        rgba,
                        source_label,
                        ctx,
                    } => {
                        let result = run_ocr_on_rgba(
                            &mut cached_engine,
                            &det_path,
                            &rec_path,
                            width,
                            height,
                            &rgba,
                        );
                        let _ = worker_evt_tx.send(OcrWorkerEvent::InferenceFinished {
                            source_label,
                            result,
                        });
                        if !window_hidden.load(Ordering::SeqCst) {
                            ctx.request_repaint();
                        }
                    }
                }
            }
        });

    (cmd_tx, evt_tx, evt_rx)
}

fn download_and_validate_single_onnx(
    client: &reqwest::blocking::Client,
    url: &str,
    target_dir: &Path,
    filename: &str,
    min_bytes: u64,
) -> Result<(), String> {
    let resp = client
        .get(url)
        .send()
        .map_err(|e| format!("{filename} のダウンロード通信に失敗しました: {e}"))?;
    let status = resp.status();
    if !status.is_success() {
        return Err(format!(
            "{filename} のダウンロードに失敗しました (HTTP {status})"
        ));
    }

    let bytes = resp
        .bytes()
        .map_err(|e| format!("{filename} のレスポンス受信中にエラーが発生しました: {e}"))?
        .to_vec();
    if (bytes.len() as u64) < min_bytes {
        return Err(format!(
            "{filename} のファイルサイズが小さすぎます ({} bytes)",
            bytes.len()
        ));
    }

    let part_path = target_dir.join(format!("{filename}.part"));
    let final_path = target_dir.join(filename);

    {
        let mut file = File::create(&part_path).map_err(|e| {
            format!(
                "一時ファイル {} の作成に失敗しました: {e}",
                part_path.display()
            )
        })?;
        file.write_all(&bytes).map_err(|e| {
            let _ = fs::remove_file(&part_path);
            format!(
                "一時ファイル {} への書き込みに失敗しました: {e}",
                part_path.display()
            )
        })?;
        file.flush().map_err(|e| {
            let _ = fs::remove_file(&part_path);
            format!(
                "一時ファイル {} のフラッシュに失敗しました: {e}",
                part_path.display()
            )
        })?;
        let _ = file.sync_all();
    }

    // Validate ONNX graph integrity via pure-Rust `rten::Model::load` before replacing target file.
    if let Err(err) = rten::Model::load(bytes) {
        let _ = fs::remove_file(&part_path);
        return Err(format!(
            "{filename} のONNXモデル検証に失敗しました (破損または不正なデータ): {err}"
        ));
    }

    fs::rename(&part_path, &final_path).map_err(|e| {
        let _ = fs::remove_file(&part_path);
        format!(
            "{} へのアトミック配置に失敗しました: {e}",
            final_path.display()
        )
    })
}

pub fn spawn_ocr_model_download(
    app_dir_override: Option<PathBuf>,
    evt_tx: Sender<OcrWorkerEvent>,
    ctx: egui::Context,
    window_hidden: Arc<AtomicBool>,
) {
    let _ = thread::Builder::new()
        .name("onnx-model-downloader".to_string())
        .spawn(move || {
            let notify_repaint = || {
                if !window_hidden.load(Ordering::SeqCst) {
                    ctx.request_repaint();
                }
            };

            let outcome = (|| -> Result<OcrModelAvailability, String> {
                let target_models_dir = resolve_models_dir(app_dir_override.as_deref())?;
                fs::create_dir_all(&target_models_dir).map_err(|e| {
                    format!(
                        "モデル保存先 {} の作成に失敗しました: {e}",
                        target_models_dir.display()
                    )
                })?;

                let client = reqwest::blocking::Client::builder()
                    .connect_timeout(Duration::from_secs(15))
                    .timeout(Duration::from_secs(180))
                    .build()
                    .map_err(|e| format!("HTTPクライアントの初期化に失敗しました: {e}"))?;

                let _ = evt_tx.send(OcrWorkerEvent::ModelDownloadProgress {
                    step_label: "1/2: text-detection.onnx (~2.5MB) を取得・検証中...".to_string(),
                });
                notify_repaint();

                download_and_validate_single_onnx(
                    &client,
                    DETECTION_MODEL_URL,
                    &target_models_dir,
                    DETECTION_MODEL_FILENAME,
                    MIN_DETECTION_MODEL_BYTES,
                )?;

                let _ = evt_tx.send(OcrWorkerEvent::ModelDownloadProgress {
                    step_label: "2/2: text-recognition.onnx (~9.7MB) を取得・検証中...".to_string(),
                });
                notify_repaint();

                download_and_validate_single_onnx(
                    &client,
                    RECOGNITION_MODEL_URL,
                    &target_models_dir,
                    RECOGNITION_MODEL_FILENAME,
                    MIN_RECOGNITION_MODEL_BYTES,
                )?;

                let status = inspect_ocr_models(app_dir_override.as_deref());
                if !status.is_ready() {
                    return Err("ダウンロード完了後のモデル確認に失敗しました。".to_string());
                }
                Ok(status)
            })();

            let _ = evt_tx.send(OcrWorkerEvent::ModelDownloadFinished(outcome));
            notify_repaint();
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static OCR_TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TempDirGuard(PathBuf);

    impl TempDirGuard {
        fn new(label: &str) -> Self {
            let id = OCR_TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "azure_translator_tool_ocr_test_{}_{}_{}",
                std::process::id(),
                label,
                id
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn write_sized_dummy_file(path: &Path, len: u64) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        let f = File::create(path).unwrap();
        f.set_len(len).unwrap();
    }

    #[test]
    fn paragraph_line_formatter_joins_wrapped_lines_preserves_hyphens_and_splits_paragraphs() {
        let lines = vec![
            // Paragraph 1: two wrapped lines with normal leading (v_gap = 4.0, line_h = 18.0) + hyphenated wrap
            OcrLineBox {
                text: "Configure the --split-".to_string(),
                min_x: 10.0,
                max_x: 310.0,
                min_y: 10.0,
                max_y: 28.0,
            },
            OcrLineBox {
                text: "mode flag before running".to_string(),
                min_x: 10.0,
                max_x: 312.0,
                min_y: 32.0,
                max_y: 50.0,
            },
            OcrLineBox {
                text: "the local worker.".to_string(),
                min_x: 10.0,
                max_x: 190.0,
                min_y: 54.0,
                max_y: 72.0,
            },
            // Paragraph 2 after large vertical gap (v_gap = 18.0 > 18.0 * 0.65)
            OcrLineBox {
                text: "Supported options:".to_string(),
                min_x: 10.0,
                max_x: 200.0,
                min_y: 90.0,
                max_y: 108.0,
            },
            // Bulleted list items (v_gap = 4.0, starts with "- ")
            OcrLineBox {
                text: "- Immediate screen capture".to_string(),
                min_x: 14.0,
                max_x: 280.0,
                min_y: 112.0,
                max_y: 130.0,
            },
            OcrLineBox {
                text: "- Delayed tray countdown".to_string(),
                min_x: 14.0,
                max_x: 270.0,
                min_y: 134.0,
                max_y: 152.0,
            },
        ];

        let formatted = format_ocr_lines_into_paragraphs(&lines);
        assert_eq!(
            formatted,
            "Configure the --split-mode flag before running the local worker.\n\nSupported options:\n- Immediate screen capture\n- Delayed tray countdown"
        );
    }

    #[test]
    fn model_directory_resolution_uses_single_portable_app_models_dir() {
        let portable_root = TempDirGuard::new("portable");
        let expected_models_dir = portable_root.0.join("models");

        assert_eq!(
            resolve_models_dir(Some(&portable_root.0)).unwrap(),
            expected_models_dir
        );

        // 1. Directory absent -> Missing targeting `<portable_root>\models`
        assert_eq!(
            inspect_ocr_models(Some(&portable_root.0)),
            OcrModelAvailability::Missing {
                target_dir: expected_models_dir.clone(),
            }
        );

        // 2. Truncated or single model file -> still Missing
        write_sized_dummy_file(&expected_models_dir.join(DETECTION_MODEL_FILENAME), 512);
        write_sized_dummy_file(
            &expected_models_dir.join(RECOGNITION_MODEL_FILENAME),
            MIN_RECOGNITION_MODEL_BYTES + 200,
        );
        assert_eq!(
            inspect_ocr_models(Some(&portable_root.0)),
            OcrModelAvailability::Missing {
                target_dir: expected_models_dir.clone(),
            }
        );

        // 3. Both `.onnx` files present and meeting minimum byte thresholds -> Ready
        write_sized_dummy_file(
            &expected_models_dir.join(DETECTION_MODEL_FILENAME),
            MIN_DETECTION_MODEL_BYTES + 100,
        );
        assert_eq!(
            inspect_ocr_models(Some(&portable_root.0)),
            OcrModelAvailability::Ready {
                dir: expected_models_dir,
                total_bytes: MIN_DETECTION_MODEL_BYTES + MIN_RECOGNITION_MODEL_BYTES + 300,
            }
        );
    }

    #[test]
    fn tight_crop_preprocessor_pads_borders_and_upscales_tiny_crops() {
        let orig_w = 40_u32;
        let orig_h = 16_u32;
        let mut raw = vec![0u8; (orig_w * orig_h * 4) as usize];
        for px in raw.as_chunks_mut::<4>().0.iter_mut() {
            *px = [245, 248, 250, 255];
        }

        let (out_w, out_h, out_rgba) = preprocess_crop_for_ocr(orig_w, orig_h, &raw).unwrap();
        // (40 + 32, 16 + 32) = (72, 48) -> 2x upscale -> (144, 96)
        assert_eq!((out_w, out_h), (144, 96));
        assert_eq!(out_rgba.len(), (144 * 96 * 4) as usize);
        assert!(
            out_rgba
                .as_chunks::<4>()
                .0
                .iter()
                .all(|px| px[3] == 255 && px[0] >= 240)
        );
    }
}
