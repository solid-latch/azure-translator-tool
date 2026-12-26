use std::fs;
use std::io::Read;
use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::config::write_json_atomic_locale;
use crate::i18n::{self, UiLocale};

pub const DEFAULT_OCR_MODEL_ID: &str = "en-ocrs";
pub const MANIFEST_CACHE_FILENAME: &str = "models_manifest_cache.json";
pub const APP_VERSION_STR: &str = env!("CARGO_PKG_VERSION");

pub const EN_OCRS_DETECTION_FILENAME: &str = "text-detection.onnx";
pub const EN_OCRS_RECOGNITION_FILENAME: &str = "text-recognition.onnx";
pub const EN_OCRS_DETECTION_URL: &str =
    "https://ocrs-models.s3-accelerate.amazonaws.com/text-detection.onnx";
pub const EN_OCRS_RECOGNITION_URL: &str =
    "https://ocrs-models.s3-accelerate.amazonaws.com/text-recognition.onnx";
pub const MIN_DETECTION_MODEL_BYTES: u64 = 1_000_000;
pub const MIN_RECOGNITION_MODEL_BYTES: u64 = 5_000_000;

const MAX_MANIFEST_RESPONSE_BYTES: u64 = 1_048_576;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SemVer(pub u32, pub u32, pub u32);

impl SemVer {
    pub fn parse(raw: &str) -> Result<Self, String> {
        Self::parse_locale(raw, UiLocale::Ja)
    }

    pub fn parse_locale(raw: &str, locale: UiLocale) -> Result<Self, String> {
        let trimmed = raw.trim();
        let body = trimmed
            .strip_prefix('v')
            .or_else(|| trimmed.strip_prefix('V'))
            .unwrap_or(trimmed);
        let mut parts = body.split('.');
        let major_s = parts
            .next()
            .ok_or_else(|| i18n::format_ocr_semver_invalid_format(raw, locale))?;
        let minor_s = parts
            .next()
            .ok_or_else(|| i18n::format_ocr_semver_invalid_format(raw, locale))?;
        let patch_s = parts
            .next()
            .ok_or_else(|| i18n::format_ocr_semver_invalid_format(raw, locale))?;
        if parts.next().is_some()
            || major_s.is_empty()
            || minor_s.is_empty()
            || patch_s.is_empty()
            || !major_s.bytes().all(|b| b.is_ascii_digit())
            || !minor_s.bytes().all(|b| b.is_ascii_digit())
            || !patch_s.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(i18n::format_ocr_semver_invalid_version(raw, locale));
        }
        let major = major_s
            .parse::<u32>()
            .map_err(|_| i18n::format_ocr_semver_major_out_of_range(raw, locale))?;
        let minor = minor_s
            .parse::<u32>()
            .map_err(|_| i18n::format_ocr_semver_minor_out_of_range(raw, locale))?;
        let patch = patch_s
            .parse::<u32>()
            .map_err(|_| i18n::format_ocr_semver_patch_out_of_range(raw, locale))?;
        Ok(Self(major, minor, patch))
    }
}

const fn parse_const_app_semver(s: &str) -> SemVer {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    let mut nums = [0u32; 3];
    let mut part = 0usize;
    while i < bytes.len() && part < 3 {
        let b = bytes[i];
        if b == b'.' {
            part += 1;
        } else if b >= b'0' && b <= b'9' {
            nums[part] = nums[part] * 10 + (b - b'0') as u32;
        }
        i += 1;
    }
    SemVer(nums[0], nums[1], nums[2])
}

pub const APP_SEMVER: SemVer = parse_const_app_semver(APP_VERSION_STR);

pub fn is_compatible_with_app(min_app_version: &str) -> bool {
    SemVer::parse(min_app_version).is_ok_and(|min_v| min_v <= APP_SEMVER)
}

pub fn is_newer_version(candidate: &str, installed: &str) -> bool {
    matches!(
        (SemVer::parse(candidate), SemVer::parse(installed)),
        (Ok(cand), Ok(inst)) if cand > inst
    )
}

/// Validates that `model_id` strictly matches `^[A-Za-z0-9_-]+$` (zero path separators or `..`).
pub fn is_safe_model_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Validates that local manifest `filename` is a safe single basename in `[A-Za-z0-9._-]+` without `..`.
pub fn is_safe_local_filename(filename: &str) -> bool {
    !filename.is_empty()
        && filename.len() <= 128
        && filename != "."
        && filename != ".."
        && !filename.starts_with('.')
        && !filename.contains("..")
        && filename
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_' || b == b'-')
}

/// Normalizes an optional 64-character hex SHA-256 string (empty string -> `None`, valid -> lowercase).
pub fn normalize_optional_sha256(raw: Option<&str>) -> Result<Option<String>, String> {
    normalize_optional_sha256_locale(raw, UiLocale::Ja)
}

pub fn normalize_optional_sha256_locale(
    raw: Option<&str>,
    locale: UiLocale,
) -> Result<Option<String>, String> {
    let Some(s) = raw else {
        return Ok(None);
    };
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.len() == 64 && trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(Some(trimmed.to_ascii_lowercase()))
    } else {
        Err(i18n::format_ocr_invalid_sha256_string(trimmed, locale))
    }
}

pub fn is_loopback_http_url(url: &str) -> bool {
    let trimmed = url.trim();
    if let Some(rest) = trimmed.strip_prefix("http://127.0.0.1") {
        rest.starts_with(':') || rest.starts_with('/')
    } else if let Some(rest) = trimmed.strip_prefix("http://localhost") {
        rest.starts_with(':') || rest.starts_with('/')
    } else {
        false
    }
}

pub fn is_allowed_http_source_url(url: &str) -> bool {
    let trimmed = url.trim();
    if let Some(rest) = trimmed.strip_prefix("https://") {
        !rest.is_empty()
    } else {
        is_loopback_http_url(trimmed)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum OcrEngineType {
    #[default]
    Ocrs,
    PaddleCtc,
    MangaOcr,
    #[serde(other)]
    Unsupported,
}

impl OcrEngineType {
    pub fn is_supported_in_current_build(self) -> bool {
        matches!(self, Self::Ocrs | Self::PaddleCtc | Self::MangaOcr)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ChannelOrder {
    #[default]
    Grayscale,
    Rgb,
    Bgr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum LineJoinMode {
    #[default]
    Space,
    CjkNoSpace,
    AutoCjk,
}

fn default_mean() -> Vec<f32> {
    vec![0.5]
}

fn default_std() -> Vec<f32> {
    vec![1.0]
}

fn default_border_pad_px() -> u32 {
    16
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PreprocessConfig {
    pub channel_order: ChannelOrder,
    pub target_height: Option<u32>,
    pub target_width: Option<u32>,
    #[serde(default = "default_mean")]
    pub mean: Vec<f32>,
    #[serde(default = "default_std")]
    pub std: Vec<f32>,
    #[serde(default = "default_border_pad_px")]
    pub border_pad_px: u32,
}

impl Default for PreprocessConfig {
    fn default() -> Self {
        Self {
            channel_order: ChannelOrder::Grayscale,
            target_height: None,
            target_width: None,
            mean: default_mean(),
            std: default_std(),
            border_pad_px: default_border_pad_px(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct TensorIoConfig {
    pub det_input_name: Option<String>,
    pub det_output_name: Option<String>,
    pub rec_input_name: Option<String>,
    pub rec_output_name: Option<String>,
    pub encoder_input_name: Option<String>,
    pub decoder_input_names: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct DecodeConfig {
    pub ctc_blank_index: usize,
    pub bos_token_id: Option<i64>,
    pub eos_token_id: Option<i64>,
    pub max_tokens: Option<usize>,
    pub line_join_mode: LineJoinMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ModelFileRole {
    #[default]
    DetectionOnnx,
    RecognitionOnnx,
    EncoderOnnx,
    DecoderOnnx,
    AuxOnnx,
    DictionaryTxt,
    VocabTxt,
    TokenizerJson,
}

impl ModelFileRole {
    pub fn is_onnx(self) -> bool {
        matches!(
            self,
            Self::DetectionOnnx
                | Self::RecognitionOnnx
                | Self::EncoderOnnx
                | Self::DecoderOnnx
                | Self::AuxOnnx
        )
    }

    pub fn is_text_asset(self) -> bool {
        matches!(
            self,
            Self::DictionaryTxt | Self::VocabTxt | Self::TokenizerJson
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ModelFileSpec {
    pub role: ModelFileRole,
    pub filename: String,
    pub url: String,
    pub min_bytes: u64,
    pub approx_bytes: u64,
    pub sha256: Option<String>,
}

fn default_version_str() -> String {
    "1.0.0".to_string()
}

fn default_min_app_version_str() -> String {
    "0.1.0".to_string()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OcrModelCatalogEntry {
    pub id: String,
    pub display_name: String,
    pub short_label: String,
    pub description: String,
    #[serde(default = "default_version_str")]
    pub version: String,
    #[serde(default = "default_min_app_version_str")]
    pub min_app_version: String,
    pub engine_type: OcrEngineType,
    pub preprocess: PreprocessConfig,
    pub tensors: TensorIoConfig,
    pub decode: DecodeConfig,
    pub files: Vec<ModelFileSpec>,
}

impl Default for OcrModelCatalogEntry {
    fn default() -> Self {
        Self {
            id: String::new(),
            display_name: String::new(),
            short_label: String::new(),
            description: String::new(),
            version: default_version_str(),
            min_app_version: default_min_app_version_str(),
            engine_type: OcrEngineType::Ocrs,
            preprocess: PreprocessConfig::default(),
            tensors: TensorIoConfig::default(),
            decode: DecodeConfig::default(),
            files: Vec::new(),
        }
    }
}

impl OcrModelCatalogEntry {
    pub fn localized_display_name(&self, locale: UiLocale) -> &str {
        localized_builtin_ocr_meta(&self.id, locale)
            .map(|m| m.display_name)
            .unwrap_or(&self.display_name)
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn localized_short_label(&self, locale: UiLocale) -> &str {
        localized_builtin_ocr_meta(&self.id, locale)
            .map(|m| m.short_label)
            .unwrap_or(&self.short_label)
    }

    pub fn localized_description(&self, locale: UiLocale) -> &str {
        localized_builtin_ocr_meta(&self.id, locale)
            .map(|m| m.description)
            .unwrap_or(&self.description)
    }

    pub fn is_supported_and_compatible(&self) -> bool {
        self.engine_type.is_supported_in_current_build()
            && is_compatible_with_app(&self.min_app_version)
    }

    pub fn total_approx_bytes(&self) -> u64 {
        self.files
            .iter()
            .map(|f| f.approx_bytes.max(f.min_bytes))
            .sum()
    }

    pub fn validate_and_normalize(&mut self) -> Result<(), String> {
        self.validate_and_normalize_locale(UiLocale::Ja)
    }

    pub fn validate_and_normalize_locale(&mut self, locale: UiLocale) -> Result<(), String> {
        self.id = self.id.trim().to_string();
        if !is_safe_model_id(&self.id) {
            return Err(i18n::format_ocr_invalid_model_id(&self.id, locale));
        }

        self.version = self.version.trim().to_string();
        SemVer::parse_locale(&self.version, locale)?;

        self.min_app_version = self.min_app_version.trim().to_string();
        SemVer::parse_locale(&self.min_app_version, locale)?;

        self.display_name = self.display_name.trim().to_string();
        if self.display_name.is_empty() {
            self.display_name = self.id.clone();
        }
        self.short_label = self.short_label.trim().to_string();
        if self.short_label.is_empty() {
            self.short_label = self.display_name.chars().take(10).collect();
        }

        if self.files.is_empty() {
            return Err(i18n::format_ocr_empty_model_files(&self.id, locale));
        }

        for i in 0..self.files.len() {
            let fname = self.files[i].filename.trim().to_string();
            if !is_safe_local_filename(&fname) {
                return Err(i18n::format_ocr_invalid_model_filename(
                    &self.id, &fname, locale,
                ));
            }
            if self.files[..i].iter().any(|prev| prev.filename == fname) {
                return Err(i18n::format_ocr_duplicate_model_filename(
                    &self.id, &fname, locale,
                ));
            }
            self.files[i].filename = fname;
            self.files[i].url = self.files[i].url.trim().to_string();
            self.files[i].sha256 =
                normalize_optional_sha256_locale(self.files[i].sha256.as_deref(), locale)?;
        }

        Ok(())
    }
}

fn default_schema_version() -> u32 {
    1
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModelsManifest {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    pub models: Vec<OcrModelCatalogEntry>,
}

impl Default for ModelsManifest {
    fn default() -> Self {
        Self {
            schema_version: 1,
            models: Vec::new(),
        }
    }
}

pub fn builtin_en_ocrs_entry() -> OcrModelCatalogEntry {
    OcrModelCatalogEntry {
        id: DEFAULT_OCR_MODEL_ID.to_string(),
        display_name: "英語OCR (高耐性・複雑背景)".to_string(),
        short_label: "英語(高耐性)".to_string(),
        description: "背景ノイズやゲームUIに強い英語・ラテン文字向け標準モデル".to_string(),
        version: "1.0.0".to_string(),
        min_app_version: "0.1.0".to_string(),
        engine_type: OcrEngineType::Ocrs,
        preprocess: PreprocessConfig {
            channel_order: ChannelOrder::Grayscale,
            target_height: None,
            target_width: None,
            mean: vec![0.5],
            std: vec![1.0],
            border_pad_px: 16,
        },
        tensors: TensorIoConfig::default(),
        decode: DecodeConfig {
            line_join_mode: LineJoinMode::Space,
            ..DecodeConfig::default()
        },
        files: vec![
            ModelFileSpec {
                role: ModelFileRole::DetectionOnnx,
                filename: EN_OCRS_DETECTION_FILENAME.to_string(),
                url: EN_OCRS_DETECTION_URL.to_string(),
                min_bytes: MIN_DETECTION_MODEL_BYTES,
                approx_bytes: 2_520_000,
                sha256: None,
            },
            ModelFileSpec {
                role: ModelFileRole::RecognitionOnnx,
                filename: EN_OCRS_RECOGNITION_FILENAME.to_string(),
                url: EN_OCRS_RECOGNITION_URL.to_string(),
                min_bytes: MIN_RECOGNITION_MODEL_BYTES,
                approx_bytes: 9_720_000,
                sha256: None,
            },
        ],
    }
}

pub fn builtin_ppocr_v6_tiny_entry() -> OcrModelCatalogEntry {
    OcrModelCatalogEntry {
        id: "ppocr-v6-tiny".to_string(),
        display_name: "高速マルチ49言語 (PP-OCRv6 Tiny)".to_string(),
        short_label: "高速マルチ".to_string(),
        description: "超軽量・高速な英語・欧文・中国語等49言語モデル（約6.3MB・日本語は非対応）"
            .to_string(),
        version: "6.0.0".to_string(),
        min_app_version: "0.1.0".to_string(),
        engine_type: OcrEngineType::PaddleCtc,
        preprocess: PreprocessConfig {
            channel_order: ChannelOrder::Bgr,
            target_height: Some(48),
            target_width: None,
            mean: vec![0.5, 0.5, 0.5],
            std: vec![0.5, 0.5, 0.5],
            border_pad_px: 16,
        },
        tensors: TensorIoConfig::default(),
        decode: DecodeConfig {
            ctc_blank_index: 0,
            bos_token_id: None,
            eos_token_id: None,
            max_tokens: None,
            line_join_mode: LineJoinMode::AutoCjk,
        },
        files: vec![
            ModelFileSpec {
                role: ModelFileRole::DetectionOnnx,
                filename: "det.onnx".to_string(),
                url: "https://huggingface.co/PaddlePaddle/PP-OCRv6_tiny_det_onnx/resolve/main/inference.onnx"
                    .to_string(),
                min_bytes: 1_000_000,
                approx_bytes: 1_780_000,
                sha256: None,
            },
            ModelFileSpec {
                role: ModelFileRole::RecognitionOnnx,
                filename: "rec.onnx".to_string(),
                url: "https://huggingface.co/PaddlePaddle/PP-OCRv6_tiny_rec_onnx/resolve/main/inference.onnx"
                    .to_string(),
                min_bytes: 3_000_000,
                approx_bytes: 4_460_000,
                sha256: None,
            },
            ModelFileSpec {
                role: ModelFileRole::DictionaryTxt,
                filename: "inference.yml".to_string(),
                url: "https://huggingface.co/PaddlePaddle/PP-OCRv6_tiny_rec_onnx/resolve/main/inference.yml"
                    .to_string(),
                min_bytes: 10_000,
                approx_bytes: 56_000,
                sha256: None,
            },
        ],
    }
}

pub fn builtin_ppocr_v6_small_entry() -> OcrModelCatalogEntry {
    OcrModelCatalogEntry {
        id: "ppocr-v6-small".to_string(),
        display_name: "常用マルチ50言語 (PP-OCRv6 Small・日本語対応)".to_string(),
        short_label: "マルチ50言語".to_string(),
        description: "日本語・英語・欧文・中国語など50言語を一括認識する標準マルチモデル（約31.3MB）"
            .to_string(),
        version: "6.0.0".to_string(),
        min_app_version: "0.1.0".to_string(),
        engine_type: OcrEngineType::PaddleCtc,
        preprocess: PreprocessConfig {
            channel_order: ChannelOrder::Bgr,
            target_height: Some(48),
            target_width: None,
            mean: vec![0.5, 0.5, 0.5],
            std: vec![0.5, 0.5, 0.5],
            border_pad_px: 16,
        },
        tensors: TensorIoConfig::default(),
        decode: DecodeConfig {
            ctc_blank_index: 0,
            bos_token_id: None,
            eos_token_id: None,
            max_tokens: None,
            line_join_mode: LineJoinMode::AutoCjk,
        },
        files: vec![
            ModelFileSpec {
                role: ModelFileRole::DetectionOnnx,
                filename: "det.onnx".to_string(),
                url: "https://huggingface.co/PaddlePaddle/PP-OCRv6_small_det_onnx/resolve/main/inference.onnx"
                    .to_string(),
                min_bytes: 5_000_000,
                approx_bytes: 9_900_000,
                sha256: None,
            },
            ModelFileSpec {
                role: ModelFileRole::RecognitionOnnx,
                filename: "rec.onnx".to_string(),
                url: "https://huggingface.co/PaddlePaddle/PP-OCRv6_small_rec_onnx/resolve/main/inference.onnx"
                    .to_string(),
                min_bytes: 15_000_000,
                approx_bytes: 21_200_000,
                sha256: None,
            },
            ModelFileSpec {
                role: ModelFileRole::DictionaryTxt,
                filename: "inference.yml".to_string(),
                url: "https://huggingface.co/PaddlePaddle/PP-OCRv6_small_rec_onnx/resolve/main/inference.yml"
                    .to_string(),
                min_bytes: 50_000,
                approx_bytes: 151_000,
                sha256: None,
            },
        ],
    }
}

pub fn builtin_ppocr_v5_korean_entry() -> OcrModelCatalogEntry {
    OcrModelCatalogEntry {
        id: "ppocr-v5-korean".to_string(),
        display_name: "韓国語+英語 (PP-OCRv5 Korean)".to_string(),
        short_label: "韓国語+英語".to_string(),
        description: "韓国語（ハングル）と英数字を高精度に認識する専用モデル（約18.3MB）"
            .to_string(),
        version: "5.0.0".to_string(),
        min_app_version: "0.1.0".to_string(),
        engine_type: OcrEngineType::PaddleCtc,
        preprocess: PreprocessConfig {
            channel_order: ChannelOrder::Bgr,
            target_height: Some(48),
            target_width: None,
            mean: vec![0.5, 0.5, 0.5],
            std: vec![0.5, 0.5, 0.5],
            border_pad_px: 16,
        },
        tensors: TensorIoConfig::default(),
        decode: DecodeConfig {
            ctc_blank_index: 0,
            bos_token_id: None,
            eos_token_id: None,
            max_tokens: None,
            line_join_mode: LineJoinMode::Space,
        },
        files: vec![
            ModelFileSpec {
                role: ModelFileRole::DetectionOnnx,
                filename: "det.onnx".to_string(),
                url: "https://huggingface.co/PaddlePaddle/PP-OCRv5_mobile_det_onnx/resolve/main/inference.onnx"
                    .to_string(),
                min_bytes: 3_000_000,
                approx_bytes: 4_830_000,
                sha256: None,
            },
            ModelFileSpec {
                role: ModelFileRole::RecognitionOnnx,
                filename: "rec.onnx".to_string(),
                url: "https://huggingface.co/PaddlePaddle/korean_PP-OCRv5_mobile_rec_onnx/resolve/main/inference.onnx"
                    .to_string(),
                min_bytes: 9_000_000,
                approx_bytes: 13_420_000,
                sha256: None,
            },
            ModelFileSpec {
                role: ModelFileRole::DictionaryTxt,
                filename: "inference.yml".to_string(),
                url: "https://huggingface.co/PaddlePaddle/korean_PP-OCRv5_mobile_rec_onnx/resolve/main/inference.yml"
                    .to_string(),
                min_bytes: 40_000,
                approx_bytes: 96_000,
                sha256: None,
            },
        ],
    }
}

pub fn builtin_ppocr_v5_eslav_entry() -> OcrModelCatalogEntry {
    OcrModelCatalogEntry {
        id: "ppocr-v5-eslav".to_string(),
        display_name: "ロシア語+英語 (PP-OCRv5 East Slavic)".to_string(),
        short_label: "ロシア語+英".to_string(),
        description:
            "ロシア語・ウクライナ語・ベラルーシ語（キリル文字）と英数字を認識する専用モデル（約12.7MB）"
                .to_string(),
        version: "5.0.0".to_string(),
        min_app_version: "0.1.0".to_string(),
        engine_type: OcrEngineType::PaddleCtc,
        preprocess: PreprocessConfig {
            channel_order: ChannelOrder::Bgr,
            target_height: Some(48),
            target_width: None,
            mean: vec![0.5, 0.5, 0.5],
            std: vec![0.5, 0.5, 0.5],
            border_pad_px: 16,
        },
        tensors: TensorIoConfig::default(),
        decode: DecodeConfig {
            ctc_blank_index: 0,
            bos_token_id: None,
            eos_token_id: None,
            max_tokens: None,
            line_join_mode: LineJoinMode::Space,
        },
        files: vec![
            ModelFileSpec {
                role: ModelFileRole::DetectionOnnx,
                filename: "det.onnx".to_string(),
                url: "https://huggingface.co/PaddlePaddle/PP-OCRv5_mobile_det_onnx/resolve/main/inference.onnx"
                    .to_string(),
                min_bytes: 3_000_000,
                approx_bytes: 4_830_000,
                sha256: None,
            },
            ModelFileSpec {
                role: ModelFileRole::RecognitionOnnx,
                filename: "rec.onnx".to_string(),
                url: "https://huggingface.co/PaddlePaddle/eslav_PP-OCRv5_mobile_rec_onnx/resolve/main/inference.onnx"
                    .to_string(),
                min_bytes: 5_000_000,
                approx_bytes: 7_890_000,
                sha256: None,
            },
            ModelFileSpec {
                role: ModelFileRole::DictionaryTxt,
                filename: "inference.yml".to_string(),
                url: "https://huggingface.co/PaddlePaddle/eslav_PP-OCRv5_mobile_rec_onnx/resolve/main/inference.yml"
                    .to_string(),
                min_bytes: 2_000,
                approx_bytes: 4_540,
                sha256: None,
            },
        ],
    }
}

pub fn builtin_manga_ocr_2025_entry() -> OcrModelCatalogEntry {
    OcrModelCatalogEntry {
        id: "manga-ocr-2025".to_string(),
        display_name: "日本語・縦書き/漫画 (manga-ocr 2025)".to_string(),
        short_label: "日本語(漫画)".to_string(),
        description: "縦書き・ルビ飛ばし・漫画吹き出し・デザイン文字に強い日本語特化モデル（吹き出し・段落単位の切り取り向け・約140.4MB）"
            .to_string(),
        version: "2025.1.0".to_string(),
        min_app_version: "0.1.0".to_string(),
        engine_type: OcrEngineType::MangaOcr,
        preprocess: PreprocessConfig {
            channel_order: ChannelOrder::Rgb,
            target_height: Some(224),
            target_width: Some(224),
            mean: vec![0.5, 0.5, 0.5],
            std: vec![0.5, 0.5, 0.5],
            border_pad_px: 0,
        },
        tensors: TensorIoConfig {
            det_input_name: None,
            det_output_name: None,
            rec_input_name: None,
            rec_output_name: None,
            encoder_input_name: Some("pixel_values".to_string()),
            decoder_input_names: vec![
                "input_ids".to_string(),
                "encoder_hidden_states".to_string(),
            ],
        },
        decode: DecodeConfig {
            ctc_blank_index: 0,
            bos_token_id: Some(2),
            eos_token_id: Some(3),
            max_tokens: Some(300),
            line_join_mode: LineJoinMode::CjkNoSpace,
        },
        files: vec![
            ModelFileSpec {
                role: ModelFileRole::EncoderOnnx,
                filename: "encoder_model.onnx".to_string(),
                url: "https://huggingface.co/l0wgear/manga-ocr-2025-onnx/resolve/e8b27bbd3f424fe3877e0bda704d6a920e4f0a33/encoder_model.onnx"
                    .to_string(),
                min_bytes: 20_000_000,
                approx_bytes: 22_356_885,
                sha256: Some(
                    "f87668ae0f62d6f032dac6b213e8c0fea84cd15895ac8cab624cc9a2f49d4a27".to_string(),
                ),
            },
            ModelFileSpec {
                role: ModelFileRole::DecoderOnnx,
                filename: "decoder_model.onnx".to_string(),
                url: "https://huggingface.co/l0wgear/manga-ocr-2025-onnx/resolve/e8b27bbd3f424fe3877e0bda704d6a920e4f0a33/decoder_model.onnx"
                    .to_string(),
                min_bytes: 100_000_000,
                approx_bytes: 118_053_454,
                sha256: Some(
                    "6b1fb216d542c4b2a4fa5b9d7ae3522081eb85fb959d2cecd28055af956a8a5e".to_string(),
                ),
            },
            ModelFileSpec {
                role: ModelFileRole::VocabTxt,
                filename: "vocab.txt".to_string(),
                url: "https://huggingface.co/l0wgear/manga-ocr-2025-onnx/resolve/e8b27bbd3f424fe3877e0bda704d6a920e4f0a33/vocab.txt"
                    .to_string(),
                min_bytes: 15_000,
                approx_bytes: 24_072,
                sha256: Some(
                    "344fbb6b8bf18c57839e924e2c9365434697e0227fac00b88bb4899b78aa594d".to_string(),
                ),
            },
        ],
    }
}

pub fn builtin_models_manifest() -> ModelsManifest {
    ModelsManifest {
        schema_version: 1,
        models: vec![
            builtin_en_ocrs_entry(),
            builtin_ppocr_v6_tiny_entry(),
            builtin_ppocr_v6_small_entry(),
            builtin_ppocr_v5_korean_entry(),
            builtin_ppocr_v5_eslav_entry(),
            builtin_manga_ocr_2025_entry(),
        ],
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalizedBuiltinOcrMeta {
    pub display_name: &'static str,
    pub short_label: &'static str,
    pub description: &'static str,
}

/// Pure runtime metadata lookup for the 6 canonical built-in OCR model IDs without
/// mutating `builtin_models_manifest()` or `model_config.json` on disk.
/// Returns `None` for custom/external catalog model IDs so callers fall back to stored strings.
pub fn localized_builtin_ocr_meta(
    model_id: &str,
    locale: UiLocale,
) -> Option<LocalizedBuiltinOcrMeta> {
    match locale {
        UiLocale::Ja => match model_id {
            "en-ocrs" => Some(LocalizedBuiltinOcrMeta {
                display_name: "英語OCR (高耐性・複雑背景)",
                short_label: "英語(高耐性)",
                description: "背景ノイズやゲームUIに強い英語・ラテン文字向け標準モデル",
            }),
            "ppocr-v6-tiny" => Some(LocalizedBuiltinOcrMeta {
                display_name: "高速マルチ49言語 (PP-OCRv6 Tiny)",
                short_label: "高速マルチ",
                description: "超軽量・高速な英語・欧文・中国語等49言語モデル（約6.3MB・日本語は非対応）",
            }),
            "ppocr-v6-small" => Some(LocalizedBuiltinOcrMeta {
                display_name: "常用マルチ50言語 (PP-OCRv6 Small・日本語対応)",
                short_label: "マルチ50言語",
                description: "日本語・英語・欧文・中国語など50言語を一括認識する標準マルチモデル（約31.3MB）",
            }),
            "ppocr-v5-korean" => Some(LocalizedBuiltinOcrMeta {
                display_name: "韓国語+英語 (PP-OCRv5 Korean)",
                short_label: "韓国語+英語",
                description: "韓国語（ハングル）と英数字を高精度に認識する専用モデル（約18.3MB）",
            }),
            "ppocr-v5-eslav" => Some(LocalizedBuiltinOcrMeta {
                display_name: "ロシア語+英語 (PP-OCRv5 East Slavic)",
                short_label: "ロシア語+英",
                description: "ロシア語・ウクライナ語・ベラルーシ語（キリル文字）と英数字を認識する専用モデル（約12.7MB）",
            }),
            "manga-ocr-2025" => Some(LocalizedBuiltinOcrMeta {
                display_name: "日本語・縦書き/漫画 (manga-ocr 2025)",
                short_label: "日本語(漫画)",
                description: "縦書き・ルビ飛ばし・漫画吹き出し・デザイン文字に強い日本語特化モデル（吹き出し・段落単位の切り取り向け・約140.4MB）",
            }),
            _ => None,
        },
        UiLocale::En => match model_id {
            "en-ocrs" => Some(LocalizedBuiltinOcrMeta {
                display_name: "English OCR (High-Noise / UI)",
                short_label: "EN Robust",
                description: "Standard English & Latin model resilient to complex backgrounds and game UIs",
            }),
            "ppocr-v6-tiny" => Some(LocalizedBuiltinOcrMeta {
                display_name: "Fast Multi-49 (PP-OCRv6 Tiny)",
                short_label: "Fast 49",
                description: "Ultra-light, fast 49-language model for English, European & Chinese (~6.3 MB, no Japanese)",
            }),
            "ppocr-v6-small" => Some(LocalizedBuiltinOcrMeta {
                display_name: "Standard Multi-50 (PP-OCRv6 Small, JA)",
                short_label: "Multi 50",
                description: "Standard 50-language model supporting Japanese, English, European & Chinese (~31.3 MB)",
            }),
            "ppocr-v5-korean" => Some(LocalizedBuiltinOcrMeta {
                display_name: "Korean + English (PP-OCRv5 Korean)",
                short_label: "KO + EN",
                description: "Dedicated high-accuracy model for Korean (Hangul) and alphanumeric text (~18.3 MB)",
            }),
            "ppocr-v5-eslav" => Some(LocalizedBuiltinOcrMeta {
                display_name: "Russian + English (PP-OCRv5 East Slavic)",
                short_label: "RU + EN",
                description: "Dedicated model for Russian, Ukrainian & Belarusian (Cyrillic) plus alphanumeric text (~12.7 MB)",
            }),
            "manga-ocr-2025" => Some(LocalizedBuiltinOcrMeta {
                display_name: "Japanese Vertical / Manga (manga-ocr 2025)",
                short_label: "JA Manga",
                description: "Specialized Japanese model for vertical text, furigana skipping, speech bubbles & stylized fonts (~140.4 MB)",
            }),
            _ => None,
        },
        UiLocale::ZhHans => match model_id {
            "en-ocrs" => Some(LocalizedBuiltinOcrMeta {
                display_name: "英语 OCR (高抗噪·复杂背景)",
                short_label: "英语(抗噪)",
                description: "适用于复杂背景噪声与游戏界面的标准英语及拉丁字母识别模型",
            }),
            "ppocr-v6-tiny" => Some(LocalizedBuiltinOcrMeta {
                display_name: "极速多语种 49 语言 (PP-OCRv6 Tiny)",
                short_label: "极速49语",
                description: "超轻量高速模型，支持英语、欧洲语言及中文等 49 种语言（约 6.3 MB，不支持日语）",
            }),
            "ppocr-v6-small" => Some(LocalizedBuiltinOcrMeta {
                display_name: "标准多语种 50 语言 (PP-OCRv6 Small·含日语)",
                short_label: "多语50语",
                description: "支持日语、英语、欧洲语言及中文等 50 种语言的标准通用模型（约 31.3 MB）",
            }),
            "ppocr-v5-korean" => Some(LocalizedBuiltinOcrMeta {
                display_name: "韩语 + 英语 (PP-OCRv5 Korean)",
                short_label: "韩语+英语",
                description: "高精度识别韩语（谚文）与英文字母数字的专用模型（约 18.3 MB）",
            }),
            "ppocr-v5-eslav" => Some(LocalizedBuiltinOcrMeta {
                display_name: "俄语 + 英语 (PP-OCRv5 East Slavic)",
                short_label: "俄语+英语",
                description: "识别俄语、乌克兰语、白俄罗斯语（西里尔字母）及英文字母数字的专用模型（约 12.7 MB）",
            }),
            "manga-ocr-2025" => Some(LocalizedBuiltinOcrMeta {
                display_name: "日语竖排 / 漫画 (manga-ocr 2025)",
                short_label: "日语(漫画)",
                description: "擅长竖排文字、自动忽略振假名、漫画对话框与艺术字体的日语专用模型（适合按气泡或段落框选，约 140.4 MB）",
            }),
            _ => None,
        },
        UiLocale::Ko => match model_id {
            "en-ocrs" => Some(LocalizedBuiltinOcrMeta {
                display_name: "영어 OCR (고내성·복잡한 배경)",
                short_label: "영어(고내성)",
                description: "배경 노이즈와 게임 UI에 강한 영어·라틴 문자용 표준 모델",
            }),
            "ppocr-v6-tiny" => Some(LocalizedBuiltinOcrMeta {
                display_name: "고속 다국어 49개 언어 (PP-OCRv6 Tiny)",
                short_label: "고속 다국어",
                description: "영어·유럽어·중국어 등 49개 언어를 지원하는 초경량 고속 모델 (약 6.3MB, 일본어 미지원)",
            }),
            "ppocr-v6-small" => Some(LocalizedBuiltinOcrMeta {
                display_name: "표준 다국어 50개 언어 (PP-OCRv6 Small·일본어 지원)",
                short_label: "다국어 50",
                description: "일본어·영어·유럽어·중국어 등 50개 언어를 통합 인식하는 표준 다국어 모델 (약 31.3MB)",
            }),
            "ppocr-v5-korean" => Some(LocalizedBuiltinOcrMeta {
                display_name: "한국어 + 영어 (PP-OCRv5 Korean)",
                short_label: "한국어+영어",
                description: "한국어(한글)와 영숫자를 고정밀도로 인식하는 전용 모델 (약 18.3MB)",
            }),
            "ppocr-v5-eslav" => Some(LocalizedBuiltinOcrMeta {
                display_name: "러시아어 + 영어 (PP-OCRv5 East Slavic)",
                short_label: "러시아+영어",
                description: "러시아어·우크라이나어·벨라루스어(키릴 문자)와 영숫자를 인식하는 전용 모델 (약 12.7MB)",
            }),
            "manga-ocr-2025" => Some(LocalizedBuiltinOcrMeta {
                display_name: "일본어 세로쓰기 / 만화 (manga-ocr 2025)",
                short_label: "일본어(만화)",
                description: "세로쓰기·루비 제외·만화 말풍선·디자인 폰트에 강한 일본어 특화 모델 (말풍선·단락 단위 캡처 권장, 약 140.4MB)",
            }),
            _ => None,
        },
        UiLocale::Ru => match model_id {
            "en-ocrs" => Some(LocalizedBuiltinOcrMeta {
                display_name: "Английский OCR (шумы / UI)",
                short_label: "EN стойкий",
                description: "Стандартная модель для английского и латиницы, устойчивая к сложному фону и игровому интерфейсу",
            }),
            "ppocr-v6-tiny" => Some(LocalizedBuiltinOcrMeta {
                display_name: "Быстрый мульти-49 (PP-OCRv6 Tiny)",
                short_label: "Быстр. 49",
                description: "Сверхлёгкая быстрая модель на 49 языков: английский, европейские, китайский и др. (~6.3 МБ, без японского)",
            }),
            "ppocr-v6-small" => Some(LocalizedBuiltinOcrMeta {
                display_name: "Стандарт мульти-50 (PP-OCRv6 Small, JA)",
                short_label: "Мульти 50",
                description: "Стандартная модель на 50 языков, включая японский, английский, европейские и китайский (~31.3 МБ)",
            }),
            "ppocr-v5-korean" => Some(LocalizedBuiltinOcrMeta {
                display_name: "Корейский + Английский (PP-OCRv5 Korean)",
                short_label: "Кор.+Англ",
                description: "Высокоточная модель для корейского (хангыль), латиницы и цифр (~18.3 МБ)",
            }),
            "ppocr-v5-eslav" => Some(LocalizedBuiltinOcrMeta {
                display_name: "Русский + Английский (PP-OCRv5 East Slavic)",
                short_label: "Рус.+Англ",
                description: "Специализированная модель для русского, украинского и белорусского (кириллица), латиницы и цифр (~12.7 МБ)",
            }),
            "manga-ocr-2025" => Some(LocalizedBuiltinOcrMeta {
                display_name: "Японский вертик. / манга (manga-ocr 2025)",
                short_label: "Яп. манга",
                description: "Специализированная японская модель для вертикального текста, пропуска фуриганы, облачков манги и стилизованных шрифтов (~140.4 МБ)",
            }),
            _ => None,
        },
        UiLocale::De => match model_id {
            "en-ocrs" => Some(LocalizedBuiltinOcrMeta {
                display_name: "Englisch-OCR (Störfest / UI)",
                short_label: "EN-Robust",
                description: "Standardmodell für Englisch und Lateinisch, robust bei komplexen Hintergründen und Spiele-UIs",
            }),
            "ppocr-v6-tiny" => Some(LocalizedBuiltinOcrMeta {
                display_name: "Schnell Multi-49 (PP-OCRv6 Tiny)",
                short_label: "Schnell 49",
                description: "Ultrakompaktes, schnelles Modell für 49 Sprachen wie Englisch, Europäisch & Chinesisch (~6,3 MB, kein Japanisch)",
            }),
            "ppocr-v6-small" => Some(LocalizedBuiltinOcrMeta {
                display_name: "Standard Multi-50 (PP-OCRv6 Small, JA)",
                short_label: "Multi 50",
                description: "Standardmodell für 50 Sprachen inkl. Japanisch, Englisch, Europäisch & Chinesisch (~31,3 MB)",
            }),
            "ppocr-v5-korean" => Some(LocalizedBuiltinOcrMeta {
                display_name: "Koreanisch + Englisch (PP-OCRv5 Korean)",
                short_label: "Kor.+Engl",
                description: "Präzises Spezialmodell für Koreanisch (Hangul) sowie alphanumerischen Text (~18,3 MB)",
            }),
            "ppocr-v5-eslav" => Some(LocalizedBuiltinOcrMeta {
                display_name: "Russisch + Englisch (PP-OCRv5 East Slavic)",
                short_label: "Rus.+Engl",
                description: "Spezialmodell für Russisch, Ukrainisch & Belarussisch (Kyrillisch) sowie alphanumerischen Text (~12,7 MB)",
            }),
            "manga-ocr-2025" => Some(LocalizedBuiltinOcrMeta {
                display_name: "Japanisch Vertikal / Manga (manga-ocr 2025)",
                short_label: "JP-Manga",
                description: "Spezialisiertes Japanisch-Modell für vertikalen Text, Furigana-Filterung, Sprechblasen & Designschriften (~140,4 MB)",
            }),
            _ => None,
        },
        UiLocale::Es => match model_id {
            "en-ocrs" => Some(LocalizedBuiltinOcrMeta {
                display_name: "OCR Inglés (Robusto / UI)",
                short_label: "EN robusto",
                description: "Modelo estándar para inglés y alfabeto latino, resistente a fondos complejos e interfaces de juegos",
            }),
            "ppocr-v6-tiny" => Some(LocalizedBuiltinOcrMeta {
                display_name: "Rápido Multi-49 (PP-OCRv6 Tiny)",
                short_label: "Rápido 49",
                description: "Modelo ultraligero y rápido para 49 idiomas como inglés, europeos y chino (~6,3 MB, sin japonés)",
            }),
            "ppocr-v6-small" => Some(LocalizedBuiltinOcrMeta {
                display_name: "Estándar Multi-50 (PP-OCRv6 Small, JA)",
                short_label: "Multi 50",
                description: "Modelo estándar para 50 idiomas, incluidos japonés, inglés, europeos y chino (~31,3 MB)",
            }),
            "ppocr-v5-korean" => Some(LocalizedBuiltinOcrMeta {
                display_name: "Coreano + Inglés (PP-OCRv5 Korean)",
                short_label: "Cor.+Ingl",
                description: "Modelo especializado de alta precisión para coreano (Hangul) y texto alfanumérico (~18,3 MB)",
            }),
            "ppocr-v5-eslav" => Some(LocalizedBuiltinOcrMeta {
                display_name: "Ruso + Inglés (PP-OCRv5 East Slavic)",
                short_label: "Rus.+Ingl",
                description: "Modelo especializado para ruso, ucraniano y bielorruso (cirílico) y texto alfanumérico (~12,7 MB)",
            }),
            "manga-ocr-2025" => Some(LocalizedBuiltinOcrMeta {
                display_name: "Japonés Vertical / Manga (manga-ocr 2025)",
                short_label: "JP Manga",
                description: "Modelo japonés especializado en texto vertical, omisión de furigana, bocadillos de manga y fuentes estilizadas (~140,4 MB)",
            }),
            _ => None,
        },
        UiLocale::PtBr => match model_id {
            "en-ocrs" => Some(LocalizedBuiltinOcrMeta {
                display_name: "OCR Inglês (Robusto / UI)",
                short_label: "EN robusto",
                description: "Modelo padrão para inglês e alfabeto latino, resistente a fundos complexos e interfaces de jogos",
            }),
            "ppocr-v6-tiny" => Some(LocalizedBuiltinOcrMeta {
                display_name: "Rápido Multi-49 (PP-OCRv6 Tiny)",
                short_label: "Rápido 49",
                description: "Modelo ultraleve e rápido para 49 idiomas como inglês, europeus e chinês (~6,3 MB, sem japonês)",
            }),
            "ppocr-v6-small" => Some(LocalizedBuiltinOcrMeta {
                display_name: "Padrão Multi-50 (PP-OCRv6 Small, JA)",
                short_label: "Multi 50",
                description: "Modelo padrão para 50 idiomas, incluindo japonês, inglês, europeus e chinês (~31,3 MB)",
            }),
            "ppocr-v5-korean" => Some(LocalizedBuiltinOcrMeta {
                display_name: "Coreano + Inglês (PP-OCRv5 Korean)",
                short_label: "Cor.+Ingl",
                description: "Modelo especializado de alta precisão para coreano (Hangul) e texto alfanumérico (~18,3 MB)",
            }),
            "ppocr-v5-eslav" => Some(LocalizedBuiltinOcrMeta {
                display_name: "Russo + Inglês (PP-OCRv5 East Slavic)",
                short_label: "Rus.+Ingl",
                description: "Modelo especializado para russo, ucraniano e bielorrusso (cirílico) e texto alfanumérico (~12,7 MB)",
            }),
            "manga-ocr-2025" => Some(LocalizedBuiltinOcrMeta {
                display_name: "Japonês Vertical / Mangá (manga-ocr 2025)",
                short_label: "JP Mangá",
                description: "Modelo japonês especializado em texto vertical, omissão de furigana, balões de mangá e fontes estilizadas (~140,4 MB)",
            }),
            _ => None,
        },
        UiLocale::Fr => match model_id {
            "en-ocrs" => Some(LocalizedBuiltinOcrMeta {
                display_name: "OCR Anglais (Robuste / UI)",
                short_label: "EN robuste",
                description: "Modèle standard pour l'anglais et l'alphabet latin, résistant aux arrière-plans complexes et interfaces de jeux",
            }),
            "ppocr-v6-tiny" => Some(LocalizedBuiltinOcrMeta {
                display_name: "Rapide Multi-49 (PP-OCRv6 Tiny)",
                short_label: "Rapide 49",
                description: "Modèle ultraléger et rapide pour 49 langues dont l'anglais, les langues européennes et le chinois (~6,3 Mo, sans japonais)",
            }),
            "ppocr-v6-small" => Some(LocalizedBuiltinOcrMeta {
                display_name: "Standard Multi-50 (PP-OCRv6 Small, JA)",
                short_label: "Multi 50",
                description: "Modèle standard pour 50 langues incluant le japonais, l'anglais, les langues européennes et le chinois (~31,3 Mo)",
            }),
            "ppocr-v5-korean" => Some(LocalizedBuiltinOcrMeta {
                display_name: "Coréen + Anglais (PP-OCRv5 Korean)",
                short_label: "Cor.+Angl",
                description: "Modèle spécialisé haute précision pour le coréen (Hangul) et les caractères alphanumériques (~18,3 Mo)",
            }),
            "ppocr-v5-eslav" => Some(LocalizedBuiltinOcrMeta {
                display_name: "Russe + Anglais (PP-OCRv5 East Slavic)",
                short_label: "Rus.+Angl",
                description: "Modèle spécialisé pour le russe, l'ukrainien et le biélorusse (cyrillique) ainsi que l'alphanumérique (~12,7 Mo)",
            }),
            "manga-ocr-2025" => Some(LocalizedBuiltinOcrMeta {
                display_name: "Japonais Vertical / Manga (manga-ocr 2025)",
                short_label: "JP Manga",
                description: "Modèle japonais spécialisé pour le texte vertical, le filtrage des furigana, les bulles de manga et polices stylisées (~140,4 Mo)",
            }),
            _ => None,
        },
    }
}

/// Merges a cached/fetched remote `ModelsManifest` onto `base`, skipping any invalid/unsafe remote entry.
pub fn merge_manifests(mut base: ModelsManifest, remote: ModelsManifest) -> ModelsManifest {
    for mut remote_entry in remote.models {
        if remote_entry.validate_and_normalize().is_err() {
            continue;
        }
        if !remote_entry
            .files
            .iter()
            .all(|f| is_allowed_http_source_url(&f.url))
        {
            continue;
        }

        if let Some(existing) = base.models.iter_mut().find(|m| m.id == remote_entry.id) {
            let should_replace = match (
                SemVer::parse(&remote_entry.version),
                SemVer::parse(&existing.version),
            ) {
                (Ok(rem_v), Ok(cur_v)) => rem_v >= cur_v,
                _ => false,
            };
            if should_replace {
                *existing = remote_entry;
            }
        } else {
            base.models.push(remote_entry);
        }
    }
    base
}

/// Loads `builtin_models_manifest()`, merges `<models_dir>\models_manifest_cache.json` if valid,
/// and appends any locally installed custom/offline model folders not present in the catalog.
pub fn load_effective_manifest(models_dir: &Path) -> ModelsManifest {
    crate::ocr::storage::migrate_legacy_flat_ocrs_models(models_dir);

    let mut manifest = builtin_models_manifest();

    let cache_path = models_dir.join(MANIFEST_CACHE_FILENAME);
    if let Ok(raw) = fs::read_to_string(&cache_path)
        && let Ok(cached) = serde_json::from_str::<ModelsManifest>(&raw)
    {
        manifest = merge_manifests(manifest, cached);
    }

    for installed_cfg in crate::ocr::storage::scan_valid_installed_configs_on_disk(models_dir) {
        if !manifest.models.iter().any(|m| m.id == installed_cfg.id) {
            manifest.models.push(installed_cfg.to_offline_catalog_entry());
        }
    }

    manifest
}

#[allow(dead_code)]
pub fn fetch_and_cache_remote_manifest(
    manifest_url: &str,
    models_dir: &Path,
) -> Result<ModelsManifest, String> {
    fetch_and_cache_remote_manifest_locale(manifest_url, models_dir, UiLocale::Ja)
}

pub fn fetch_and_cache_remote_manifest_locale(
    manifest_url: &str,
    models_dir: &Path,
    locale: UiLocale,
) -> Result<ModelsManifest, String> {
    let trimmed_url = manifest_url.trim();
    if !is_allowed_http_source_url(trimmed_url) {
        return Err(i18n::ocr_err_catalog_url_scheme(locale).to_string());
    }

    let mut builder = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(20));
    if is_loopback_http_url(trimmed_url) {
        builder = builder.no_proxy();
    }
    let client = builder
        .build()
        .map_err(|e| i18n::format_http_client_init_err(&e, locale))?;

    let resp = client
        .get(trimmed_url)
        .send()
        .map_err(|e| i18n::format_ocr_catalog_fetch_err(&e, locale))?;
    let status = resp.status();
    if !status.is_success() {
        return Err(i18n::format_ocr_catalog_http_status_err(&status, locale));
    }

    let mut limited = resp.take(MAX_MANIFEST_RESPONSE_BYTES + 1);
    let mut bytes = Vec::new();
    limited
        .read_to_end(&mut bytes)
        .map_err(|e| i18n::format_ocr_catalog_read_err(&e, locale))?;
    if bytes.len() as u64 > MAX_MANIFEST_RESPONSE_BYTES {
        return Err(i18n::ocr_err_catalog_size_exceeded(locale).to_string());
    }

    let mut parsed: ModelsManifest = serde_json::from_slice(&bytes)
        .map_err(|e| i18n::format_ocr_catalog_parse_err(&e, locale))?;
    if parsed.models.is_empty() {
        return Err(i18n::ocr_err_catalog_no_models(locale).to_string());
    }

    for entry in &mut parsed.models {
        entry.validate_and_normalize_locale(locale)?;
        for file_spec in &entry.files {
            if !is_allowed_http_source_url(&file_spec.url) {
                return Err(i18n::format_ocr_catalog_disallowed_file_url(
                    &entry.id,
                    &file_spec.filename,
                    locale,
                ));
            }
        }
    }

    let pretty = serde_json::to_string_pretty(&parsed)
        .map_err(|e| i18n::format_ocr_catalog_cache_serialize_err(&e, locale))?;
    write_json_atomic_locale(
        &models_dir.join(MANIFEST_CACHE_FILENAME),
        pretty.as_bytes(),
        locale,
    )?;

    Ok(load_effective_manifest(models_dir))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static MANIFEST_TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TempManifestDir(std::path::PathBuf);

    impl TempManifestDir {
        fn new(label: &str) -> Self {
            let id = MANIFEST_TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "azure_translator_tool_manifest_test_{}_{}_{}",
                std::process::id(),
                label,
                id
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for TempManifestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn manifest_semver_comparison_and_remote_cache_merge_rules() {
        assert_eq!(SemVer::parse(APP_VERSION_STR).unwrap(), APP_SEMVER);
        assert_eq!(APP_SEMVER, SemVer(0, 1, 0));

        // 1. min_app_version compatibility & update detection
        assert!(is_compatible_with_app("0.1.0"));
        assert!(is_compatible_with_app("v0.0.9"));
        assert!(
            !is_compatible_with_app("0.2.0"),
            "min_app_version 0.2.0 must be blocked on 0.1.0 app build"
        );
        assert!(is_newer_version("1.1.0", "1.0.0"));
        assert!(is_newer_version("2.0.0", "1.9.9"));
        assert!(!is_newer_version("1.0.0", "1.0.0"));
        assert!(!is_newer_version("0.9.5", "1.0.0"));

        // 2. Path traversal rejection on model_id and local filename
        assert!(is_safe_model_id("en-ocrs"));
        assert!(is_safe_model_id("ja_paddle_v4"));
        assert!(!is_safe_model_id("../evil"));
        assert!(!is_safe_model_id("a/b"));
        assert!(!is_safe_model_id("a\\b"));
        assert!(!is_safe_model_id("C:evil"));

        assert!(is_safe_local_filename("text-detection.onnx"));
        assert!(is_safe_local_filename("ppocr_keys_v1.txt"));
        assert!(!is_safe_local_filename("../evil.onnx"));
        assert!(!is_safe_local_filename("sub/file.onnx"));
        assert!(!is_safe_local_filename("sub\\file.onnx"));
        assert!(!is_safe_local_filename(".hidden"));

        // 3. Unsupported engine_type ("paddle_ctc", "manga_ocr", unknown string) safe deserialization
        // and remote cache merge + traversal rejection
        let remote_json = r#"{
            "schema_version": 1,
            "models": [
                {
                    "id": "en-ocrs",
                    "display_name": "英語OCR (高耐性・複雑背景)",
                    "short_label": "英語(高耐性)",
                    "description": "Updated v1.1.0 with SHA-256",
                    "version": "1.1.0",
                    "min_app_version": "0.1.0",
                    "engine_type": "ocrs",
                    "files": [
                        {
                            "role": "detection_onnx",
                            "filename": "text-detection.onnx",
                            "url": "https://ocrs-models.s3-accelerate.amazonaws.com/text-detection.onnx",
                            "min_bytes": 1000000,
                            "approx_bytes": 2520000,
                            "sha256": "E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855"
                        },
                        {
                            "role": "recognition_onnx",
                            "filename": "text-recognition.onnx",
                            "url": "https://ocrs-models.s3-accelerate.amazonaws.com/text-recognition.onnx",
                            "min_bytes": 5000000,
                            "approx_bytes": 9720000,
                            "sha256": ""
                        }
                    ]
                },
                {
                    "id": "ja-paddle-v4",
                    "display_name": "日本語・英語 (標準印刷)",
                    "short_label": "日英(標準)",
                    "version": "1.0.0",
                    "min_app_version": "0.2.0",
                    "engine_type": "paddle_ctc",
                    "decode": { "line_join_mode": "cjk_no_space" },
                    "files": [
                        {
                            "role": "recognition_onnx",
                            "filename": "rec.onnx",
                            "url": "https://example.com/rec.onnx",
                            "min_bytes": 1024,
                            "approx_bytes": 2048
                        }
                    ]
                },
                {
                    "id": "ja-manga-ocr",
                    "display_name": "日本語マンガ・縦書き",
                    "short_label": "日本語(縦書)",
                    "version": "1.0.0",
                    "min_app_version": "0.2.0",
                    "engine_type": "manga_ocr",
                    "files": [
                        {
                            "role": "encoder_onnx",
                            "filename": "encoder.onnx",
                            "url": "https://example.com/encoder.onnx",
                            "min_bytes": 1024,
                            "approx_bytes": 2048
                        }
                    ]
                },
                {
                    "id": "future-quantum-ocr",
                    "display_name": "未知の将来エンジン",
                    "short_label": "将来OCR",
                    "version": "1.0.0",
                    "min_app_version": "0.3.0",
                    "engine_type": "future_vlm_ocr",
                    "files": [
                        {
                            "role": "aux_onnx",
                            "filename": "q.onnx",
                            "url": "https://example.com/q.onnx",
                            "min_bytes": 1024,
                            "approx_bytes": 2048
                        }
                    ]
                },
                {
                    "id": "../evil",
                    "display_name": "Traversal Attack",
                    "version": "1.0.0",
                    "min_app_version": "0.1.0",
                    "engine_type": "ocrs",
                    "files": [
                        {
                            "role": "detection_onnx",
                            "filename": "ok.onnx",
                            "url": "https://example.com/ok.onnx",
                            "min_bytes": 10,
                            "approx_bytes": 10
                        }
                    ]
                },
                {
                    "id": "evil-filename",
                    "display_name": "Filename Traversal Attack",
                    "version": "1.0.0",
                    "min_app_version": "0.1.0",
                    "engine_type": "ocrs",
                    "files": [
                        {
                            "role": "detection_onnx",
                            "filename": "../evil.onnx",
                            "url": "https://example.com/ok.onnx",
                            "min_bytes": 10,
                            "approx_bytes": 10
                        }
                    ]
                }
            ]
        }"#;

        let tmp = TempManifestDir::new("merge");
        fs::write(tmp.0.join(MANIFEST_CACHE_FILENAME), remote_json).unwrap();

        let effective = load_effective_manifest(&tmp.0);
        let ids: Vec<&str> = effective.models.iter().map(|m| m.id.as_str()).collect();
        // Traversal entries ("../evil", "evil-filename") are rejected; 6 built-ins + 3 valid remote entries remain.
        assert_eq!(
            ids,
            vec![
                "en-ocrs",
                "ppocr-v6-tiny",
                "ppocr-v6-small",
                "ppocr-v5-korean",
                "ppocr-v5-eslav",
                "manga-ocr-2025",
                "ja-paddle-v4",
                "ja-manga-ocr",
                "future-quantum-ocr"
            ]
        );

        let en = &effective.models[0];
        assert!(is_newer_version(&en.version, "1.0.0"));
        assert_eq!(en.version, "1.1.0");
        assert!(en.engine_type.is_supported_in_current_build());
        assert!(en.is_supported_and_compatible());
        assert_eq!(
            en.files[0].sha256.as_deref(),
            Some("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
        );
        assert_eq!(en.files[1].sha256, None);

        let paddle = &effective.models[6];
        assert_eq!(paddle.engine_type, OcrEngineType::PaddleCtc);
        assert!(paddle.engine_type.is_supported_in_current_build());
        assert!(
            !paddle.is_supported_and_compatible(),
            "min_app_version 0.2.0 entry must still be blocked on 0.1.0 app build"
        );
        assert_eq!(paddle.decode.line_join_mode, LineJoinMode::CjkNoSpace);

        let manga = &effective.models[7];
        assert_eq!(manga.engine_type, OcrEngineType::MangaOcr);
        assert!(manga.engine_type.is_supported_in_current_build());
        assert!(
            !manga.is_supported_and_compatible(),
            "min_app_version 0.2.0 remote manga_ocr entry must still be blocked on 0.1.0 app build"
        );

        let unknown = &effective.models[8];
        assert_eq!(unknown.engine_type, OcrEngineType::Unsupported);
        assert!(!unknown.engine_type.is_supported_in_current_build());
    }

    #[test]
    fn builtin_manifest_registers_en_ocrs_and_ppocr_v6_tiny_and_small_profiles() {
        assert!(OcrEngineType::Ocrs.is_supported_in_current_build());
        assert!(OcrEngineType::PaddleCtc.is_supported_in_current_build());
        assert!(OcrEngineType::MangaOcr.is_supported_in_current_build());
        assert!(!OcrEngineType::Unsupported.is_supported_in_current_build());

        let mut manifest = builtin_models_manifest();
        let ids: Vec<&str> = manifest.models.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(
            ids,
            vec![
                "en-ocrs",
                "ppocr-v6-tiny",
                "ppocr-v6-small",
                "ppocr-v5-korean",
                "ppocr-v5-eslav",
                "manga-ocr-2025"
            ]
        );
        assert_eq!(DEFAULT_OCR_MODEL_ID, "en-ocrs");

        for entry in &mut manifest.models {
            entry
                .validate_and_normalize()
                .expect("built-in catalog entry must validate cleanly");
            assert!(entry.is_supported_and_compatible());
            assert!(
                entry.short_label.chars().count() <= 10,
                "short_label `{}` exceeds 10 chars",
                entry.short_label
            );
            for file_spec in &entry.files {
                assert!(
                    is_allowed_http_source_url(&file_spec.url),
                    "Built-in URL `{}` must use HTTPS",
                    file_spec.url
                );
                assert!(is_safe_local_filename(&file_spec.filename));
                assert!(file_spec.min_bytes > 0);
                assert!(file_spec.approx_bytes >= file_spec.min_bytes);
            }
        }

        let tiny = &manifest.models[1];
        assert_eq!(tiny.engine_type, OcrEngineType::PaddleCtc);
        assert_eq!(tiny.short_label, "高速マルチ");
        assert_eq!(tiny.preprocess.channel_order, ChannelOrder::Bgr);
        assert_eq!(tiny.preprocess.target_height, Some(48));
        assert_eq!(tiny.decode.line_join_mode, LineJoinMode::AutoCjk);
        assert_eq!(tiny.files.len(), 3);

        let small = &manifest.models[2];
        assert_eq!(small.engine_type, OcrEngineType::PaddleCtc);
        assert_eq!(small.short_label, "マルチ50言語");
        assert_eq!(small.preprocess.channel_order, ChannelOrder::Bgr);
        assert_eq!(small.preprocess.target_height, Some(48));
        assert_eq!(small.decode.line_join_mode, LineJoinMode::AutoCjk);
        assert_eq!(small.files.len(), 3);

        let korean = &manifest.models[3];
        assert_eq!(korean.engine_type, OcrEngineType::PaddleCtc);
        assert_eq!(korean.short_label, "韓国語+英語");
        assert_eq!(korean.version, "5.0.0");
        assert_eq!(korean.preprocess.channel_order, ChannelOrder::Bgr);
        assert_eq!(korean.preprocess.target_height, Some(48));
        assert_eq!(korean.decode.line_join_mode, LineJoinMode::Space);
        assert_eq!(korean.files.len(), 3);

        let eslav = &manifest.models[4];
        assert_eq!(eslav.engine_type, OcrEngineType::PaddleCtc);
        assert_eq!(eslav.short_label, "ロシア語+英");
        assert_eq!(eslav.version, "5.0.0");
        assert_eq!(eslav.preprocess.channel_order, ChannelOrder::Bgr);
        assert_eq!(eslav.preprocess.target_height, Some(48));
        assert_eq!(eslav.decode.line_join_mode, LineJoinMode::Space);
        assert_eq!(eslav.files.len(), 3);
        assert_eq!(eslav.files[2].role, ModelFileRole::DictionaryTxt);
        assert_eq!(eslav.files[2].min_bytes, 2_000);
        assert!(
            eslav.files[2].min_bytes < 4_538,
            "eslav inference.yml min_bytes must stay below upstream 4,538-byte payload"
        );
        assert_eq!(eslav.files[2].approx_bytes, 4_540);

        let manga_2025 = &manifest.models[5];
        assert_eq!(manga_2025.engine_type, OcrEngineType::MangaOcr);
        assert_eq!(manga_2025.short_label, "日本語(漫画)");
        assert_eq!(manga_2025.version, "2025.1.0");
        assert_eq!(manga_2025.preprocess.channel_order, ChannelOrder::Rgb);
        assert_eq!(manga_2025.preprocess.target_height, Some(224));
        assert_eq!(manga_2025.preprocess.target_width, Some(224));
        assert_eq!(manga_2025.preprocess.border_pad_px, 0);
        assert_eq!(
            manga_2025.tensors.encoder_input_name.as_deref(),
            Some("pixel_values")
        );
        assert_eq!(
            manga_2025.tensors.decoder_input_names,
            vec!["input_ids".to_string(), "encoder_hidden_states".to_string()]
        );
        assert_eq!(manga_2025.decode.bos_token_id, Some(2));
        assert_eq!(manga_2025.decode.eos_token_id, Some(3));
        assert_eq!(manga_2025.decode.max_tokens, Some(300));
        assert_eq!(manga_2025.decode.line_join_mode, LineJoinMode::CjkNoSpace);
        assert_eq!(manga_2025.files.len(), 3);
        assert_eq!(manga_2025.files[0].role, ModelFileRole::EncoderOnnx);
        assert_eq!(manga_2025.files[1].role, ModelFileRole::DecoderOnnx);
        assert_eq!(manga_2025.files[2].role, ModelFileRole::VocabTxt);
        for spec in &manga_2025.files {
            assert!(
                spec.url
                    .contains("/resolve/e8b27bbd3f424fe3877e0bda704d6a920e4f0a33/"),
                "manga-ocr-2025 URL `{}` must be pinned to audited commit revision",
                spec.url
            );
            let sha = spec
                .sha256
                .as_deref()
                .expect("manga-ocr-2025 file must specify SHA-256");
            assert_eq!(sha.len(), 64);
            assert!(sha.bytes().all(|b| b.is_ascii_hexdigit()));
        }
    }

    #[test]
    fn localized_builtin_ocr_metadata_provides_concise_english_labels_and_preserves_custom_fallbacks()
    {
        use crate::ocr::storage::InstalledModelConfig;

        let manifest = builtin_models_manifest();
        assert_eq!(manifest.models.len(), 6);

        for entry in &manifest.models {
            // Built-in Japanese struct fields on disk remain untouched.
            assert_eq!(entry.localized_display_name(UiLocale::Ja), entry.display_name);
            assert_eq!(entry.localized_short_label(UiLocale::Ja), entry.short_label);
            assert_eq!(entry.localized_description(UiLocale::Ja), entry.description);

            let installed = InstalledModelConfig::from_catalog_entry(entry, Vec::new());

            for &locale in UiLocale::ALL {
                let meta = localized_builtin_ocr_meta(&entry.id, locale).unwrap_or_else(|| {
                    panic!("Missing localized OCR meta for {} in {locale:?}", entry.id)
                });
                assert!(!meta.display_name.trim().is_empty());
                assert!(!meta.short_label.trim().is_empty());
                assert!(!meta.description.trim().is_empty());
                assert!(
                    meta.short_label.chars().count() <= 10
                        && meta.short_label.chars().count() <= 14,
                    "short_label `{}` for {} in {locale:?} exceeds budget",
                    meta.short_label,
                    entry.id
                );
                if locale == UiLocale::En {
                    assert!(
                        meta.short_label.is_ascii(),
                        "English short_label `{}` for {} must be ASCII",
                        meta.short_label,
                        entry.id
                    );
                    assert!(
                        meta.short_label.chars().count() <= 9,
                        "English short_label `{}` for {} exceeds 9 ASCII chars",
                        meta.short_label,
                        entry.id
                    );
                }
                if locale != UiLocale::Ja {
                    assert_ne!(meta.display_name, entry.display_name);
                    assert_ne!(meta.description, entry.description);
                }

                // InstalledModelConfig loaded from Japanese `model_config.json` resolves all locales dynamically.
                assert_eq!(installed.localized_short_label(locale), meta.short_label);
                assert_eq!(installed.localized_display_name(locale), meta.display_name);
                assert_eq!(installed.localized_description(locale), meta.description);
            }
        }

        // Custom external model IDs return None and fall back to stored struct strings across all locales.
        let custom_installed = InstalledModelConfig {
            id: "custom-external-ocr".to_string(),
            display_name: "Custom External OCR Model".to_string(),
            short_label: "CustomOCR".to_string(),
            description: "User-supplied external catalog profile".to_string(),
            ..InstalledModelConfig::default()
        };
        for &locale in UiLocale::ALL {
            assert!(localized_builtin_ocr_meta("custom-external-ocr", locale).is_none());
            assert_eq!(
                custom_installed.localized_display_name(locale),
                "Custom External OCR Model"
            );
            assert_eq!(custom_installed.localized_short_label(locale), "CustomOCR");
            assert_eq!(
                custom_installed.localized_description(locale),
                "User-supplied external catalog profile"
            );
        }
    }
}
