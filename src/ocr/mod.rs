pub mod dict_loader;
pub mod downloader;
pub mod engine_manga;
pub mod engine_ocrs;
pub mod engine_paddle;
pub mod manifest;
pub mod sha256;
pub mod storage;

use std::fs;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::SystemTime;

use eframe::egui;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::i18n::{self, OcrSourceKind, UiLocale};
pub use crate::ocr::downloader::spawn_ocr_model_download;
use crate::ocr::engine_manga::MangaOcrBackend;
use crate::ocr::engine_ocrs::OcrsBackend;
use crate::ocr::engine_paddle::PaddleCtcBackend;
pub use crate::ocr::manifest::{
    DEFAULT_OCR_MODEL_ID, LineJoinMode, ModelsManifest, OcrEngineType, OcrModelCatalogEntry,
    fetch_and_cache_remote_manifest_locale, is_newer_version, is_safe_model_id,
    load_effective_manifest,
};
pub use crate::ocr::storage::{
    InstalledModelConfig, InstalledOcrModel, delete_installed_model_dir_locale,
    is_ocr_model_ready, list_ready_installed_models,
    load_ready_model_config_from_model_dir_locale, resolve_models_dir_locale,
};

#[cfg(test)]
use crate::ocr::storage::resolve_models_dir;

#[cfg(test)]
const TIGHT_CROP_BORDER_PAD_PX: u32 = 16;

pub trait OcrEngineBackend: Send {
    fn model_id(&self) -> &str;
    fn recognize_rgba_locale(
        &self,
        width: u32,
        height: u32,
        rgba: &[u8],
        locale: UiLocale,
    ) -> Result<String, String>;

    #[cfg_attr(not(test), allow(dead_code))]
    fn recognize_rgba(&self, width: u32, height: u32, rgba: &[u8]) -> Result<String, String> {
        self.recognize_rgba_locale(width, height, rgba, UiLocale::Ja)
    }
}

#[cfg(test)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OcrModelAvailability {
    Ready { dir: PathBuf, total_bytes: u64 },
    Missing { target_dir: PathBuf },
}

#[derive(Debug, Clone, PartialEq)]
pub struct OcrLineBox {
    pub text: String,
    pub min_x: f32,
    pub max_x: f32,
    pub min_y: f32,
    pub max_y: f32,
}

/// Pure, unit-testable model resolution checking `<app_dir>\models\` (running legacy auto-migration first).
#[cfg(test)]
pub fn inspect_ocr_models(app_dir_override: Option<&Path>) -> OcrModelAvailability {
    let models_dir =
        resolve_models_dir(app_dir_override).unwrap_or_else(|_| PathBuf::from("models"));
    crate::ocr::storage::migrate_legacy_flat_ocrs_models(&models_dir);

    if let Some(ready) = crate::ocr::storage::inspect_ready_installed_model_in_dir(
        &models_dir,
        DEFAULT_OCR_MODEL_ID,
        None,
    ) {
        OcrModelAvailability::Ready {
            dir: models_dir,
            total_bytes: ready.total_bytes,
        }
    } else {
        OcrModelAvailability::Missing {
            target_dir: models_dir,
        }
    }
}

#[allow(dead_code)]
pub fn open_models_root_directory(models_dir: &Path) -> Result<PathBuf, String> {
    open_models_root_directory_locale(models_dir, UiLocale::Ja)
}

pub fn open_models_root_directory_locale(
    models_dir: &Path,
    locale: UiLocale,
) -> Result<PathBuf, String> {
    let dir = models_dir.to_path_buf();
    fs::create_dir_all(&dir)
        .map_err(|e| i18n::format_ocr_create_models_dir_err(&dir.display(), &e, locale))?;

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
        return Err(i18n::format_ocr_open_explorer_err(
            &dir.display(),
            res as isize,
            locale,
        ));
    }
    Ok(dir)
}

/// Pads tight crops by `border_pad_px` using median perimeter RGB color (compositing non-opaque alpha onto white)
/// and upscales tiny crops (`padded_h < 64 || padded_w < 160`) by 2x via bilinear/triangle filtering.
#[cfg_attr(not(test), allow(dead_code))]
pub fn preprocess_crop_for_ocr_with_pad(
    width: u32,
    height: u32,
    rgba: &[u8],
    border_pad_px: u32,
) -> Result<(u32, u32, Vec<u8>), String> {
    preprocess_crop_for_ocr_with_pad_locale(width, height, rgba, border_pad_px, UiLocale::Ja)
}

pub fn preprocess_crop_for_ocr_with_pad_locale(
    width: u32,
    height: u32,
    rgba: &[u8],
    border_pad_px: u32,
    locale: UiLocale,
) -> Result<(u32, u32, Vec<u8>), String> {
    let expected_len = (width as usize)
        .checked_mul(height as usize)
        .and_then(|px| px.checked_mul(4))
        .ok_or_else(|| i18n::ocr_err_invalid_image_dimensions(locale).to_string())?;
    if width == 0 || height == 0 || rgba.len() != expected_len {
        return Err(i18n::ocr_err_empty_or_invalid_image_buffer(locale).to_string());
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

    let pad = border_pad_px.min(128);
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
            .ok_or_else(|| i18n::ocr_err_build_preprocessed_image(locale).to_string())?;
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

#[cfg(test)]
pub fn preprocess_crop_for_ocr(
    width: u32,
    height: u32,
    rgba: &[u8],
) -> Result<(u32, u32, Vec<u8>), String> {
    preprocess_crop_for_ocr_with_pad(width, height, rgba, TIGHT_CROP_BORDER_PAD_PX)
}

fn has_list_marker_prefix(s: &str) -> bool {
    if s.starts_with("- ")
        || s.starts_with("* ")
        || s.starts_with("• ")
        || s.starts_with("・")
    {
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

fn is_cjk_kana_or_fullwidth(c: char) -> bool {
    matches!(
        c,
        '\u{3000}'..='\u{303F}'
            | '\u{3040}'..='\u{309F}'
            | '\u{30A0}'..='\u{30FF}'
            | '\u{31F0}'..='\u{31FF}'
            | '\u{3400}'..='\u{4DBF}'
            | '\u{4E00}'..='\u{9FFF}'
            | '\u{F900}'..='\u{FAFF}'
            | '\u{FF01}'..='\u{FF60}'
            | '\u{20000}'..='\u{2FA1F}'
    )
}

fn ends_with_terminal_punctuation(s: &str, mode: LineJoinMode) -> bool {
    match mode {
        LineJoinMode::Space => s.ends_with(['.', '!', '?', ':']),
        LineJoinMode::CjkNoSpace | LineJoinMode::AutoCjk => {
            s.ends_with(['.', '!', '?', ':', '。', '！', '？', '：'])
        }
    }
}

/// Reconstructs detected OCR text lines into natural sentences and paragraphs according to `LineJoinMode`.
pub fn format_ocr_lines_with_mode(lines: &[OcrLineBox], mode: LineJoinMode) -> String {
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
            && ends_with_terminal_punctuation(&prev.text, mode);

        if paragraph_gap || short_prev_terminal_break {
            out.push_str("\n\n");
            out.push_str(&curr.text);
        } else if starts_with_list_marker {
            out.push('\n');
            out.push_str(&curr.text);
        } else {
            match mode {
                LineJoinMode::Space => {
                    if ends_with_word_hyphen(&out)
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
                LineJoinMode::CjkNoSpace => {
                    out.push_str(&curr.text);
                }
                LineJoinMode::AutoCjk => {
                    let prev_cjk = out.chars().last().is_some_and(is_cjk_kana_or_fullwidth);
                    let curr_cjk = curr
                        .text
                        .chars()
                        .next()
                        .is_some_and(is_cjk_kana_or_fullwidth);
                    let hyphen_join = ends_with_word_hyphen(&out)
                        && curr
                            .text
                            .as_bytes()
                            .first()
                            .is_some_and(u8::is_ascii_alphanumeric);

                    if (prev_cjk && curr_cjk) || hyphen_join {
                        out.push_str(&curr.text);
                    } else {
                        out.push(' ');
                        out.push_str(&curr.text);
                    }
                }
            }
        }
    }

    out
}

/// Option `5-A`: Reconstructs detected OCR text lines into natural English sentences and paragraphs.
#[cfg(test)]
pub fn format_ocr_lines_into_paragraphs(lines: &[OcrLineBox]) -> String {
    format_ocr_lines_with_mode(lines, LineJoinMode::Space)
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SessionCacheKey {
    model_id: String,
    config_version: String,
    files: Vec<(PathBuf, u64, Option<SystemTime>)>,
}

struct CachedBackendSession {
    key: SessionCacheKey,
    backend: Box<dyn OcrEngineBackend>,
}

fn build_session_cache_key(
    model_dir: &Path,
    cfg: &InstalledModelConfig,
    locale: UiLocale,
) -> Result<SessionCacheKey, String> {
    let mut files = Vec::with_capacity(cfg.installed_files.len());
    for rec in &cfg.installed_files {
        let fpath = model_dir.join(&rec.filename);
        let meta = fs::metadata(&fpath).map_err(|e| {
            i18n::format_ocr_cannot_read_model_file(&fpath.display(), &e, locale)
        })?;
        files.push((fpath, meta.len(), meta.modified().ok()));
    }
    Ok(SessionCacheKey {
        model_id: cfg.id.clone(),
        config_version: cfg.version.clone(),
        files,
    })
}

fn create_backend_for_config(
    model_dir: &Path,
    cfg: &InstalledModelConfig,
    locale: UiLocale,
) -> Result<Box<dyn OcrEngineBackend>, String> {
    match cfg.engine_type {
        OcrEngineType::Ocrs => Ok(Box::new(OcrsBackend::load_locale(model_dir, cfg, locale)?)),
        OcrEngineType::PaddleCtc => Ok(Box::new(PaddleCtcBackend::from_installed_locale(
            model_dir, cfg, locale,
        )?)),
        OcrEngineType::MangaOcr => Ok(Box::new(MangaOcrBackend::from_installed_locale(
            model_dir, cfg, locale,
        )?)),
        OcrEngineType::Unsupported => {
            Err(i18n::format_ocr_unsupported_engine_for_model(&cfg.id, locale))
        }
    }
}

fn run_single_resident_ocr(
    cached_session: &mut Option<CachedBackendSession>,
    model_id: &str,
    model_dir: &Path,
    width: u32,
    height: u32,
    rgba: &[u8],
    locale: UiLocale,
) -> Result<String, String> {
    let cfg = load_ready_model_config_from_model_dir_locale(model_dir, model_id, locale)?;
    let desired_key = build_session_cache_key(model_dir, &cfg, locale)?;

    let reuse_cached = cached_session
        .as_ref()
        .is_some_and(|s| s.key == desired_key);

    if !reuse_cached {
        // CRITICAL: Drop any previously cached backend BEFORE loading the next ONNX model into RAM
        // so `"onnx-ocr-worker"` never holds two model sessions simultaneously.
        *cached_session = None;
        let backend = create_backend_for_config(model_dir, &cfg, locale)?;
        *cached_session = Some(CachedBackendSession {
            key: desired_key,
            backend,
        });
    }

    let session = cached_session
        .as_ref()
        .ok_or_else(|| i18n::ocr_err_session_uninitialized(locale).to_string())?;
    session
        .backend
        .recognize_rgba_locale(width, height, rgba, locale)
}

pub enum OcrWorkerCommand {
    RunInference {
        model_id: String,
        model_dir: PathBuf,
        width: u32,
        height: u32,
        rgba: Vec<u8>,
        source: OcrSourceKind,
        locale: UiLocale,
        ctx: egui::Context,
    },
    InvalidateModel {
        model_id: Option<String>,
    },
}

#[derive(Debug)]
pub enum OcrWorkerEvent {
    ModelDownloadProgress {
        model_id: String,
        file_index: usize,
        file_count: usize,
        filename: String,
        downloaded_bytes: u64,
        total_bytes: Option<u64>,
    },
    ModelDownloadCanceled {
        model_id: String,
    },
    ModelDownloadFinished {
        model_id: String,
        result: Result<(), String>,
    },
    ManifestUpdateFinished(Result<ModelsManifest, String>),
    InferenceFinished {
        source: OcrSourceKind,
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
            let mut cached_session: Option<CachedBackendSession> = None;

            while let Ok(cmd) = cmd_rx.recv() {
                match cmd {
                    OcrWorkerCommand::RunInference {
                        model_id,
                        model_dir,
                        width,
                        height,
                        rgba,
                        source,
                        locale,
                        ctx,
                    } => {
                        let result = run_single_resident_ocr(
                            &mut cached_session,
                            &model_id,
                            &model_dir,
                            width,
                            height,
                            &rgba,
                            locale,
                        );
                        let _ = worker_evt_tx.send(OcrWorkerEvent::InferenceFinished {
                            source,
                            result,
                        });
                        if !window_hidden.load(Ordering::SeqCst) {
                            ctx.request_repaint();
                        }
                    }
                    OcrWorkerCommand::InvalidateModel { model_id } => match model_id {
                        None => {
                            cached_session = None;
                        }
                        Some(target_id) => {
                            if cached_session
                                .as_ref()
                                .is_some_and(|s| s.backend.model_id() == target_id)
                            {
                                cached_session = None;
                            }
                        }
                    },
                }
            }
        });

    (cmd_tx, evt_tx, evt_rx)
}

pub fn spawn_remote_manifest_check(
    manifest_url: String,
    models_dir: PathBuf,
    window_hidden: Arc<AtomicBool>,
    locale: UiLocale,
    ctx: egui::Context,
    evt_tx: Sender<OcrWorkerEvent>,
) {
    let _ = thread::Builder::new()
        .name("ocr-manifest-updater".to_string())
        .spawn(move || {
            let res = fetch_and_cache_remote_manifest_locale(&manifest_url, &models_dir, locale);
            let _ = evt_tx.send(OcrWorkerEvent::ManifestUpdateFinished(res));
            if !window_hidden.load(Ordering::SeqCst) {
                ctx.request_repaint();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ocr::manifest::{
        EN_OCRS_DETECTION_FILENAME as DETECTION_MODEL_FILENAME,
        EN_OCRS_RECOGNITION_FILENAME as RECOGNITION_MODEL_FILENAME, MIN_DETECTION_MODEL_BYTES,
        MIN_RECOGNITION_MODEL_BYTES,
    };
    use std::fs::File;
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
            OcrLineBox {
                text: "Supported options:".to_string(),
                min_x: 10.0,
                max_x: 200.0,
                min_y: 90.0,
                max_y: 108.0,
            },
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
    fn line_formatter_cjk_modes_join_japanese_lines_without_ascii_spaces() {
        let jp_lines = vec![
            OcrLineBox {
                text: "画面内のテキストを".to_string(),
                min_x: 10.0,
                max_x: 300.0,
                min_y: 10.0,
                max_y: 28.0,
            },
            OcrLineBox {
                text: "自動で認識します。".to_string(),
                min_x: 10.0,
                max_x: 190.0,
                min_y: 32.0,
                max_y: 50.0,
            },
            // Short terminal line above + v_gap = 8.0 (> 18.0 * 0.35) triggers `。` terminal paragraph split
            OcrLineBox {
                text: "次の段落も空白なしで".to_string(),
                min_x: 10.0,
                max_x: 305.0,
                min_y: 58.0,
                max_y: 76.0,
            },
            OcrLineBox {
                text: "自然に連結されます！".to_string(),
                min_x: 10.0,
                max_x: 295.0,
                min_y: 80.0,
                max_y: 98.0,
            },
        ];

        let cjk_joined = format_ocr_lines_with_mode(&jp_lines, LineJoinMode::CjkNoSpace);
        assert_eq!(
            cjk_joined,
            "画面内のテキストを自動で認識します。\n\n次の段落も空白なしで自然に連結されます！"
        );

        // AutoCjk: omits space between CJK/Kana/fullwidth boundaries while inserting `' '` between English words
        let mixed_lines = vec![
            OcrLineBox {
                text: "日本語の文章は".to_string(),
                min_x: 10.0,
                max_x: 300.0,
                min_y: 10.0,
                max_y: 28.0,
            },
            OcrLineBox {
                text: "空白なしで結合。".to_string(),
                min_x: 10.0,
                max_x: 300.0,
                min_y: 32.0,
                max_y: 50.0,
            },
            OcrLineBox {
                text: "English lines still".to_string(),
                min_x: 10.0,
                max_x: 300.0,
                min_y: 70.0,
                max_y: 88.0,
            },
            OcrLineBox {
                text: "keep spaces cleanly.".to_string(),
                min_x: 10.0,
                max_x: 290.0,
                min_y: 92.0,
                max_y: 110.0,
            },
        ];

        let auto_joined = format_ocr_lines_with_mode(&mixed_lines, LineJoinMode::AutoCjk);
        assert_eq!(
            auto_joined,
            "日本語の文章は空白なしで結合。\n\nEnglish lines still keep spaces cleanly."
        );

        // Modern Korean Hangul is space-delimited: wrapped Hangul lines must preserve an ASCII `' '` under `AutoCjk`.
        let ko_lines = vec![
            OcrLineBox {
                text: "한국어 텍스트".to_string(),
                min_x: 10.0,
                max_x: 260.0,
                min_y: 10.0,
                max_y: 28.0,
            },
            OcrLineBox {
                text: "인식 테스트".to_string(),
                min_x: 10.0,
                max_x: 240.0,
                min_y: 32.0,
                max_y: 50.0,
            },
        ];
        let ko_auto_joined = format_ocr_lines_with_mode(&ko_lines, LineJoinMode::AutoCjk);
        assert_eq!(ko_auto_joined, "한국어 텍스트 인식 테스트");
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

        // 3. Both `.onnx` files present and meeting minimum byte thresholds -> auto-migrated & Ready
        write_sized_dummy_file(
            &expected_models_dir.join(DETECTION_MODEL_FILENAME),
            MIN_DETECTION_MODEL_BYTES + 100,
        );
        assert_eq!(
            inspect_ocr_models(Some(&portable_root.0)),
            OcrModelAvailability::Ready {
                dir: expected_models_dir.clone(),
                total_bytes: MIN_DETECTION_MODEL_BYTES + MIN_RECOGNITION_MODEL_BYTES + 300,
            }
        );
        assert!(
            expected_models_dir
                .join(DEFAULT_OCR_MODEL_ID)
                .join("model_config.json")
                .is_file()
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
