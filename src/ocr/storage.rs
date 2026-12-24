use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::config::write_json_atomic;
use crate::i18n::{self, UiLocale};
use crate::ocr::manifest::{
    DEFAULT_OCR_MODEL_ID, DecodeConfig, EN_OCRS_DETECTION_FILENAME, EN_OCRS_RECOGNITION_FILENAME,
    MIN_DETECTION_MODEL_BYTES, MIN_RECOGNITION_MODEL_BYTES, ModelFileRole, ModelFileSpec,
    ModelsManifest, OcrEngineType, OcrModelCatalogEntry, PreprocessConfig, SemVer, TensorIoConfig,
    builtin_en_ocrs_entry, is_compatible_with_app, is_safe_local_filename, is_safe_model_id,
    localized_builtin_ocr_meta, normalize_optional_sha256,
};
use crate::ocr::sha256::hash_file_hex;

pub const MODEL_CONFIG_FILENAME: &str = "model_config.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct InstalledFileRecord {
    pub role: ModelFileRole,
    pub filename: String,
    pub bytes: u64,
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct InstalledModelConfig {
    pub id: String,
    pub display_name: String,
    pub short_label: String,
    pub description: String,
    pub version: String,
    pub min_app_version: String,
    pub engine_type: OcrEngineType,
    pub preprocess: PreprocessConfig,
    pub tensors: TensorIoConfig,
    pub decode: DecodeConfig,
    pub installed_files: Vec<InstalledFileRecord>,
}

impl Default for InstalledModelConfig {
    fn default() -> Self {
        Self {
            id: String::new(),
            display_name: String::new(),
            short_label: String::new(),
            description: String::new(),
            version: "1.0.0".to_string(),
            min_app_version: "0.1.0".to_string(),
            engine_type: OcrEngineType::Ocrs,
            preprocess: PreprocessConfig::default(),
            tensors: TensorIoConfig::default(),
            decode: DecodeConfig::default(),
            installed_files: Vec::new(),
        }
    }
}

impl InstalledModelConfig {
    pub fn localized_display_name(&self, locale: UiLocale) -> &str {
        localized_builtin_ocr_meta(&self.id, locale)
            .map(|m| m.display_name)
            .unwrap_or(&self.display_name)
    }

    pub fn localized_short_label(&self, locale: UiLocale) -> &str {
        localized_builtin_ocr_meta(&self.id, locale)
            .map(|m| m.short_label)
            .unwrap_or(&self.short_label)
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn localized_description(&self, locale: UiLocale) -> &str {
        localized_builtin_ocr_meta(&self.id, locale)
            .map(|m| m.description)
            .unwrap_or(&self.description)
    }

    pub fn from_catalog_entry(
        entry: &OcrModelCatalogEntry,
        installed_files: Vec<InstalledFileRecord>,
    ) -> Self {
        Self {
            id: entry.id.clone(),
            display_name: entry.display_name.clone(),
            short_label: entry.short_label.clone(),
            description: entry.description.clone(),
            version: entry.version.clone(),
            min_app_version: entry.min_app_version.clone(),
            engine_type: entry.engine_type,
            preprocess: entry.preprocess.clone(),
            tensors: entry.tensors.clone(),
            decode: entry.decode.clone(),
            installed_files,
        }
    }

    pub fn to_offline_catalog_entry(&self) -> OcrModelCatalogEntry {
        let short = if self.short_label.trim().is_empty() {
            self.display_name.chars().take(10).collect()
        } else {
            self.short_label.clone()
        };
        OcrModelCatalogEntry {
            id: self.id.clone(),
            display_name: if self.display_name.trim().is_empty() {
                self.id.clone()
            } else {
                self.display_name.clone()
            },
            short_label: short,
            description: self.description.clone(),
            version: self.version.clone(),
            min_app_version: self.min_app_version.clone(),
            engine_type: self.engine_type,
            preprocess: self.preprocess.clone(),
            tensors: self.tensors.clone(),
            decode: self.decode.clone(),
            files: self
                .installed_files
                .iter()
                .map(|f| ModelFileSpec {
                    role: f.role,
                    filename: f.filename.clone(),
                    url: String::new(),
                    min_bytes: f.bytes.max(1),
                    approx_bytes: f.bytes,
                    sha256: f.sha256.clone(),
                })
                .collect(),
        }
    }

    pub fn file_path(&self, model_dir: &Path, role: ModelFileRole) -> Option<PathBuf> {
        let rec = self.installed_files.iter().find(|f| f.role == role)?;
        if !is_safe_local_filename(&rec.filename) {
            return None;
        }
        Some(model_dir.join(&rec.filename))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct InstalledOcrModel {
    pub model_dir: PathBuf,
    pub config: InstalledModelConfig,
    pub total_bytes: u64,
}

/// Resolves the portable `<exe_dir>\models\` directory (or `<app_dir_override>\models\` in isolated tests).
pub fn resolve_models_dir(app_dir_override: Option<&Path>) -> Result<PathBuf, String> {
    resolve_models_dir_locale(app_dir_override, UiLocale::Ja)
}

pub fn resolve_models_dir_locale(
    app_dir_override: Option<&Path>,
    locale: UiLocale,
) -> Result<PathBuf, String> {
    if let Some(base) = app_dir_override {
        Ok(base.join("models"))
    } else {
        Ok(crate::config::resolve_portable_app_dir_locale(locale)?.join("models"))
    }
}

fn move_file_with_fallback(src: &Path, dst: &Path) -> Result<(), String> {
    move_file_with_fallback_locale(src, dst, UiLocale::Ja)
}

fn move_file_with_fallback_locale(
    src: &Path,
    dst: &Path,
    locale: UiLocale,
) -> Result<(), String> {
    if fs::rename(src, dst).is_ok() {
        return Ok(());
    }
    fs::copy(src, dst).map_err(|e| {
        i18n::format_ocr_migrate_copy_err(&src.display(), &dst.display(), &e, locale)
    })?;
    let _ = fs::remove_file(src);
    Ok(())
}

/// Automatically adopts legacy flat `<models_dir>\text-detection.onnx` + `text-recognition.onnx`
/// into `<models_dir>\en-ocrs\` with a computed `model_config.json` when `en-ocrs` is not yet valid.
pub fn migrate_legacy_flat_ocrs_models(models_dir: &Path) {
    let flat_det = models_dir.join(EN_OCRS_DETECTION_FILENAME);
    let flat_rec = models_dir.join(EN_OCRS_RECOGNITION_FILENAME);

    let (Ok(det_meta), Ok(rec_meta)) = (fs::metadata(&flat_det), fs::metadata(&flat_rec)) else {
        return;
    };
    if !det_meta.is_file()
        || !rec_meta.is_file()
        || det_meta.len() < MIN_DETECTION_MODEL_BYTES
        || rec_meta.len() < MIN_RECOGNITION_MODEL_BYTES
    {
        return;
    }

    let builtin_en = builtin_en_ocrs_entry();
    if inspect_ready_installed_model_in_dir(models_dir, DEFAULT_OCR_MODEL_ID, Some(&builtin_en))
        .is_some()
    {
        // `<models_dir>\en-ocrs\` is already valid; leave it untouched.
        return;
    }

    let target_dir = models_dir.join(DEFAULT_OCR_MODEL_ID);
    if fs::create_dir_all(&target_dir).is_err() {
        return;
    }

    let target_det = target_dir.join(EN_OCRS_DETECTION_FILENAME);
    let target_rec = target_dir.join(EN_OCRS_RECOGNITION_FILENAME);

    if move_file_with_fallback(&flat_det, &target_det).is_err() {
        return;
    }
    if move_file_with_fallback(&flat_rec, &target_rec).is_err() {
        let _ = move_file_with_fallback(&target_det, &flat_det);
        return;
    }

    let Ok((det_bytes, det_sha)) = hash_file_hex(&target_det) else {
        return;
    };
    let Ok((rec_bytes, rec_sha)) = hash_file_hex(&target_rec) else {
        return;
    };

    let cfg = InstalledModelConfig::from_catalog_entry(
        &builtin_en,
        vec![
            InstalledFileRecord {
                role: ModelFileRole::DetectionOnnx,
                filename: EN_OCRS_DETECTION_FILENAME.to_string(),
                bytes: det_bytes,
                sha256: Some(det_sha),
            },
            InstalledFileRecord {
                role: ModelFileRole::RecognitionOnnx,
                filename: EN_OCRS_RECOGNITION_FILENAME.to_string(),
                bytes: rec_bytes,
                sha256: Some(rec_sha),
            },
        ],
    );

    if let Ok(json) = serde_json::to_string_pretty(&cfg) {
        let _ = write_json_atomic(&target_dir.join(MODEL_CONFIG_FILENAME), json.as_bytes());
    }
}

fn has_required_roles_for_engine(
    engine_type: OcrEngineType,
    files: &[InstalledFileRecord],
) -> bool {
    let has_role = |role: ModelFileRole| files.iter().any(|f| f.role == role);
    match engine_type {
        OcrEngineType::Ocrs => {
            has_role(ModelFileRole::DetectionOnnx) && has_role(ModelFileRole::RecognitionOnnx)
        }
        OcrEngineType::PaddleCtc => {
            has_role(ModelFileRole::DetectionOnnx)
                && has_role(ModelFileRole::RecognitionOnnx)
                && has_role(ModelFileRole::DictionaryTxt)
        }
        OcrEngineType::MangaOcr => {
            has_role(ModelFileRole::EncoderOnnx)
                && has_role(ModelFileRole::DecoderOnnx)
                && has_role(ModelFileRole::VocabTxt)
        }
        OcrEngineType::Unsupported => true,
    }
}

fn parse_and_check_installed_files(
    model_dir: &Path,
    expected_id: &str,
    catalog_hint: Option<&OcrModelCatalogEntry>,
) -> Option<(InstalledModelConfig, u64)> {
    if !is_safe_model_id(expected_id) {
        return None;
    }
    let cfg_path = model_dir.join(MODEL_CONFIG_FILENAME);
    let raw = fs::read_to_string(&cfg_path).ok()?;
    let mut cfg: InstalledModelConfig = serde_json::from_str(&raw).ok()?;

    if cfg.id.trim().is_empty() {
        cfg.id = expected_id.to_string();
    } else {
        cfg.id = cfg.id.trim().to_string();
    }
    if cfg.id != expected_id || !is_safe_model_id(&cfg.id) {
        return None;
    }

    if cfg.version.trim().is_empty() {
        cfg.version = "1.0.0".to_string();
    }
    SemVer::parse(&cfg.version).ok()?;

    if cfg.min_app_version.trim().is_empty() {
        cfg.min_app_version = "0.1.0".to_string();
    }
    SemVer::parse(&cfg.min_app_version).ok()?;

    if cfg.display_name.trim().is_empty() {
        cfg.display_name = cfg.id.clone();
    }
    if cfg.short_label.trim().is_empty() {
        cfg.short_label = cfg.display_name.chars().take(10).collect();
    }

    if cfg.installed_files.is_empty() {
        return None;
    }

    if !has_required_roles_for_engine(cfg.engine_type, &cfg.installed_files) {
        return None;
    }

    let builtin_en = (expected_id == DEFAULT_OCR_MODEL_ID).then(builtin_en_ocrs_entry);
    let effective_hint = catalog_hint.or(builtin_en.as_ref());

    let mut total_bytes = 0u64;
    for rec in &mut cfg.installed_files {
        rec.filename = rec.filename.trim().to_string();
        if !is_safe_local_filename(&rec.filename) {
            return None;
        }
        rec.sha256 = normalize_optional_sha256(rec.sha256.as_deref()).ok()?;

        let fpath = model_dir.join(&rec.filename);
        let meta = fs::metadata(&fpath).ok()?;
        if !meta.is_file() {
            return None;
        }
        let actual_len = meta.len();
        if actual_len == 0 {
            return None;
        }
        if rec.bytes > 0 && actual_len != rec.bytes {
            return None;
        }
        if let Some(hint) = effective_hint
            && let Some(spec) = hint.files.iter().find(|s| s.filename == rec.filename)
            && actual_len < spec.min_bytes
        {
            return None;
        }
        total_bytes = total_bytes.saturating_add(actual_len);
    }

    Some((cfg, total_bytes))
}

/// Checks if `<models_dir>\<model_id>` is installed AND ready for inference in the current build.
pub fn inspect_ready_installed_model_in_dir(
    models_dir: &Path,
    model_id: &str,
    catalog_hint: Option<&OcrModelCatalogEntry>,
) -> Option<InstalledOcrModel> {
    let model_dir = models_dir.join(model_id);
    let (cfg, total_bytes) = parse_and_check_installed_files(&model_dir, model_id, catalog_hint)?;
    if !cfg.engine_type.is_supported_in_current_build()
        || !is_compatible_with_app(&cfg.min_app_version)
    {
        return None;
    }
    Some(InstalledOcrModel {
        model_dir,
        config: cfg,
        total_bytes,
    })
}

/// Loads and validates `<model_dir>\model_config.json` directly for `"onnx-ocr-worker"` inference.
#[cfg_attr(not(test), allow(dead_code))]
pub fn load_ready_model_config_from_model_dir(
    model_dir: &Path,
    expected_id: &str,
) -> Result<InstalledModelConfig, String> {
    load_ready_model_config_from_model_dir_locale(model_dir, expected_id, UiLocale::Ja)
}

pub fn load_ready_model_config_from_model_dir_locale(
    model_dir: &Path,
    expected_id: &str,
    locale: UiLocale,
) -> Result<InstalledModelConfig, String> {
    let (cfg, _) = parse_and_check_installed_files(model_dir, expected_id, None).ok_or_else(|| {
        i18n::format_ocr_installed_config_missing_or_corrupt(
            expected_id,
            &model_dir.display(),
            locale,
        )
    })?;
    if !cfg.engine_type.is_supported_in_current_build() {
        return Err(i18n::format_ocr_installed_engine_unsupported(
            expected_id,
            locale,
        ));
    }
    if !is_compatible_with_app(&cfg.min_app_version) {
        return Err(i18n::format_ocr_installed_requires_newer_app(
            expected_id,
            &cfg.min_app_version,
            locale,
        ));
    }
    Ok(cfg)
}

/// Scans `<models_dir>\*\model_config.json` for valid installed model folders on disk (including custom offline models).
pub fn scan_valid_installed_configs_on_disk(models_dir: &Path) -> Vec<InstalledModelConfig> {
    let Ok(read_dir) = fs::read_dir(models_dir) else {
        return Vec::new();
    };
    let mut dir_names: Vec<String> = read_dir
        .flatten()
        .filter_map(|entry| {
            let ft = entry.file_type().ok()?;
            if !ft.is_dir() {
                return None;
            }
            let name = entry.file_name().into_string().ok()?;
            is_safe_model_id(&name).then_some(name)
        })
        .collect();
    dir_names.sort();

    let mut out = Vec::new();
    for folder_id in dir_names {
        let model_dir = models_dir.join(&folder_id);
        if let Some((cfg, _)) = parse_and_check_installed_files(&model_dir, &folder_id, None) {
            out.push(cfg);
        }
    }
    out
}

/// Lists all ready & compatible installed models in catalog order.
pub fn list_ready_installed_models(
    models_dir: &Path,
    manifest: &ModelsManifest,
) -> Vec<InstalledOcrModel> {
    migrate_legacy_flat_ocrs_models(models_dir);

    let mut installed = Vec::new();
    for entry in &manifest.models {
        if let Some(ready) =
            inspect_ready_installed_model_in_dir(models_dir, &entry.id, Some(entry))
        {
            installed.push(ready);
        }
    }
    installed
}

/// Checks whether `model_id` is installed and ready under `<app_dir_override>\models\` (running legacy migration first).
pub fn is_ocr_model_ready(app_dir_override: Option<&Path>, model_id: &str) -> bool {
    let Ok(models_dir) = resolve_models_dir(app_dir_override) else {
        return false;
    };
    migrate_legacy_flat_ocrs_models(&models_dir);
    inspect_ready_installed_model_in_dir(&models_dir, model_id, None).is_some()
}

/// Safely removes `<models_dir>\<model_id>\` after strict traversal and symlink checks.
#[cfg_attr(not(test), allow(dead_code))]
pub fn delete_installed_model_dir(models_dir: &Path, model_id: &str) -> Result<(), String> {
    delete_installed_model_dir_locale(models_dir, model_id, UiLocale::Ja)
}

pub fn delete_installed_model_dir_locale(
    models_dir: &Path,
    model_id: &str,
    locale: UiLocale,
) -> Result<(), String> {
    if !is_safe_model_id(model_id) {
        return Err(i18n::format_ocr_delete_invalid_id(model_id, locale));
    }

    let target = models_dir.join(model_id);
    if target.parent() != Some(models_dir)
        || target.file_name().and_then(|n| n.to_str()) != Some(model_id)
    {
        return Err(i18n::format_ocr_delete_path_verify_err(
            &target.display(),
            locale,
        ));
    }

    let Ok(sym_meta) = fs::symlink_metadata(&target) else {
        return Ok(());
    };
    if sym_meta.file_type().is_symlink() {
        return Err(i18n::format_ocr_delete_symlink_refused(
            &target.display(),
            locale,
        ));
    }
    if sym_meta.is_dir() {
        fs::remove_dir_all(&target).map_err(|e| {
            i18n::format_ocr_delete_dir_err(&target.display(), &e, locale)
        })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};

    static STORAGE_TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TempStorageDir(PathBuf);

    impl TempStorageDir {
        fn new(label: &str) -> Self {
            let id = STORAGE_TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "azure_translator_tool_storage_test_{}_{}_{}",
                std::process::id(),
                label,
                id
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for TempStorageDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn write_filled_file(path: &Path, byte_val: u8, len: usize) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        let mut f = File::create(path).unwrap();
        let chunk = vec![byte_val; 65_536];
        let mut rem = len;
        while rem > 0 {
            let n = rem.min(chunk.len());
            f.write_all(&chunk[..n]).unwrap();
            rem -= n;
        }
        f.flush().unwrap();
    }

    #[test]
    fn legacy_flat_ocrs_models_auto_migrate_to_en_ocrs_subfolder_and_uninstall_cleans_up() {
        let root = TempStorageDir::new("legacy_migrate");
        let models_dir = root.0.join("models");

        let det_len = (MIN_DETECTION_MODEL_BYTES + 256) as usize;
        let rec_len = (MIN_RECOGNITION_MODEL_BYTES + 512) as usize;
        write_filled_file(&models_dir.join(EN_OCRS_DETECTION_FILENAME), 0x41, det_len);
        write_filled_file(&models_dir.join(EN_OCRS_RECOGNITION_FILENAME), 0x42, rec_len);

        // 1. Trigger migration & inspection
        assert!(is_ocr_model_ready(Some(&root.0), DEFAULT_OCR_MODEL_ID));

        // Legacy flat files were moved into `<models_dir>\en-ocrs\`
        assert!(!models_dir.join(EN_OCRS_DETECTION_FILENAME).exists());
        assert!(!models_dir.join(EN_OCRS_RECOGNITION_FILENAME).exists());

        let en_dir = models_dir.join("en-ocrs");
        assert!(en_dir.join(EN_OCRS_DETECTION_FILENAME).is_file());
        assert!(en_dir.join(EN_OCRS_RECOGNITION_FILENAME).is_file());
        assert!(en_dir.join(MODEL_CONFIG_FILENAME).is_file());

        let ready =
            inspect_ready_installed_model_in_dir(&models_dir, DEFAULT_OCR_MODEL_ID, None).unwrap();
        assert_eq!(ready.config.id, "en-ocrs");
        assert_eq!(ready.config.version, "1.0.0");
        assert_eq!(ready.total_bytes, (det_len + rec_len) as u64);
        assert_eq!(ready.config.installed_files.len(), 2);
        assert!(
            ready
                .config
                .installed_files
                .iter()
                .all(|f| f.sha256.as_ref().is_some_and(|h| h.len() == 64))
        );

        // 2. Reject path traversal IDs without touching valid folders
        for bad_id in ["", ".", "..", "../", "../en-ocrs", "en-ocrs/../../x", "en\\ocrs", "C:en"] {
            assert!(
                delete_installed_model_dir(&models_dir, bad_id).is_err(),
                "Expected traversal/invalid model_id `{bad_id}` to be rejected"
            );
        }
        assert!(en_dir.is_dir());

        // 3. Valid uninstall removes `<models_dir>\en-ocrs\` cleanly
        delete_installed_model_dir(&models_dir, "en-ocrs").unwrap();
        assert!(!en_dir.exists());
        assert!(!is_ocr_model_ready(Some(&root.0), DEFAULT_OCR_MODEL_ID));
    }

    #[test]
    fn manga_ocr_and_paddle_ctc_installed_readiness_require_complete_file_roles() {
        let root = TempStorageDir::new("role_completeness");
        let models_dir = root.0.join("models");

        // 1. MangaOcr requires `EncoderOnnx` + `DecoderOnnx` + `VocabTxt`
        let manga_dir = models_dir.join("test-manga");
        write_filled_file(&manga_dir.join("encoder_model.onnx"), 0x11, 256);
        write_filled_file(&manga_dir.join("decoder_model.onnx"), 0x22, 512);
        write_filled_file(&manga_dir.join("vocab.txt"), b'a', 128);

        let enc_rec = InstalledFileRecord {
            role: ModelFileRole::EncoderOnnx,
            filename: "encoder_model.onnx".to_string(),
            bytes: 256,
            sha256: None,
        };
        let dec_rec = InstalledFileRecord {
            role: ModelFileRole::DecoderOnnx,
            filename: "decoder_model.onnx".to_string(),
            bytes: 512,
            sha256: None,
        };
        let vocab_rec = InstalledFileRecord {
            role: ModelFileRole::VocabTxt,
            filename: "vocab.txt".to_string(),
            bytes: 128,
            sha256: None,
        };

        for incomplete_files in [
            vec![enc_rec.clone(), dec_rec.clone()],
            vec![enc_rec.clone(), vocab_rec.clone()],
            vec![dec_rec.clone(), vocab_rec.clone()],
        ] {
            let cfg = InstalledModelConfig {
                id: "test-manga".to_string(),
                display_name: "Test Manga OCR".to_string(),
                short_label: "日本語(漫画)".to_string(),
                version: "2025.1.0".to_string(),
                min_app_version: "0.1.0".to_string(),
                engine_type: OcrEngineType::MangaOcr,
                installed_files: incomplete_files,
                ..InstalledModelConfig::default()
            };
            write_json_atomic(
                &manga_dir.join(MODEL_CONFIG_FILENAME),
                serde_json::to_string_pretty(&cfg).unwrap().as_bytes(),
            )
            .unwrap();
            assert!(
                inspect_ready_installed_model_in_dir(&models_dir, "test-manga", None).is_none(),
                "Incomplete MangaOcr file roles must not be marked ready"
            );
            assert!(load_ready_model_config_from_model_dir(&manga_dir, "test-manga").is_err());
        }

        let complete_manga_cfg = InstalledModelConfig {
            id: "test-manga".to_string(),
            display_name: "Test Manga OCR".to_string(),
            short_label: "日本語(漫画)".to_string(),
            version: "2025.1.0".to_string(),
            min_app_version: "0.1.0".to_string(),
            engine_type: OcrEngineType::MangaOcr,
            installed_files: vec![enc_rec, dec_rec, vocab_rec],
            ..InstalledModelConfig::default()
        };
        write_json_atomic(
            &manga_dir.join(MODEL_CONFIG_FILENAME),
            serde_json::to_string_pretty(&complete_manga_cfg)
                .unwrap()
                .as_bytes(),
        )
        .unwrap();
        let ready_manga =
            inspect_ready_installed_model_in_dir(&models_dir, "test-manga", None).unwrap();
        assert_eq!(ready_manga.total_bytes, 256 + 512 + 128);
        assert!(load_ready_model_config_from_model_dir(&manga_dir, "test-manga").is_ok());

        // 2. PaddleCtc requires `DetectionOnnx` + `RecognitionOnnx` + `DictionaryTxt`
        let paddle_dir = models_dir.join("test-paddle");
        write_filled_file(&paddle_dir.join("det.onnx"), 0x33, 128);
        write_filled_file(&paddle_dir.join("rec.onnx"), 0x44, 256);
        write_filled_file(&paddle_dir.join("inference.yml"), b'x', 64);

        let incomplete_paddle_cfg = InstalledModelConfig {
            id: "test-paddle".to_string(),
            display_name: "Test Paddle".to_string(),
            short_label: "Paddle".to_string(),
            version: "6.0.0".to_string(),
            min_app_version: "0.1.0".to_string(),
            engine_type: OcrEngineType::PaddleCtc,
            installed_files: vec![
                InstalledFileRecord {
                    role: ModelFileRole::DetectionOnnx,
                    filename: "det.onnx".to_string(),
                    bytes: 128,
                    sha256: None,
                },
                InstalledFileRecord {
                    role: ModelFileRole::RecognitionOnnx,
                    filename: "rec.onnx".to_string(),
                    bytes: 256,
                    sha256: None,
                },
            ],
            ..InstalledModelConfig::default()
        };
        write_json_atomic(
            &paddle_dir.join(MODEL_CONFIG_FILENAME),
            serde_json::to_string_pretty(&incomplete_paddle_cfg)
                .unwrap()
                .as_bytes(),
        )
        .unwrap();
        assert!(inspect_ready_installed_model_in_dir(&models_dir, "test-paddle", None).is_none());
    }
}
