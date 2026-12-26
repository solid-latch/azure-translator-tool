use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub use crate::i18n::font_family_display_name;
use crate::i18n::{self, UiLocale, unassigned_hotkey_label};
use crate::languages::{
    AUTO_LANG_CODE, DEFAULT_FALLBACK_TARGET_LANG, DEFAULT_PRIORITY_LANGS, DEFAULT_UI_LANGUAGE,
    canonical_lang_code, canonical_source_code,
};
use crate::ocr::{DEFAULT_OCR_MODEL_ID, is_safe_model_id};

pub const DEFAULT_AZURE_ENDPOINT: &str = "https://api.cognitive.microsofttranslator.com";
pub const AUTO_FONT_FAMILY: &str = "auto";
pub const DEFAULT_FONT_FAMILY: &str = AUTO_FONT_FAMILY;
pub const MIN_WINDOW_WIDTH: f32 = 520.0;
pub const MIN_WINDOW_HEIGHT: f32 = 360.0;
pub const SETTINGS_MIN_WINDOW_WIDTH: f32 = 520.0;
pub const SETTINGS_MIN_WINDOW_HEIGHT: f32 = 380.0;
pub const DEFAULT_SETTINGS_WINDOW_SIZE: [f32; 2] = [580.0, 580.0];
pub const SPLIT_RATIO_MIN: f32 = 0.20;
pub const SPLIT_RATIO_MAX: f32 = 0.80;
pub const FONT_SIZE_MIN: f32 = 12.0;
pub const FONT_SIZE_MAX: f32 = 22.0;
pub const OCR_DELAY_SECS_MIN: u32 = 1;
pub const OCR_DELAY_SECS_MAX: u32 = 30;
pub const DEFAULT_OCR_DELAY_SECS: u32 = 5;

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct HotkeyBinding {
    pub enabled: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    pub vk: Option<u32>,
}

pub fn hotkey_vk_display_name(vk: u32) -> Option<String> {
    match vk {
        0x30..=0x39 | 0x41..=0x5A => Some((vk as u8 as char).to_string()),
        0x70..=0x7B => Some(format!("F{}", vk - 0x70 + 1)),
        0x20 => Some("Space".to_string()),
        0x2D => Some("Insert".to_string()),
        0x24 => Some("Home".to_string()),
        0x23 => Some("End".to_string()),
        0x21 => Some("PageUp".to_string()),
        0x22 => Some("PageDown".to_string()),
        0x2C => Some("PrintScreen".to_string()),
        0xBD => Some("-".to_string()),
        0xBB => Some("+".to_string()),
        0xDB => Some("[".to_string()),
        0xDD => Some("]".to_string()),
        0xBF => Some("/".to_string()),
        0xBE => Some(".".to_string()),
        0xBC => Some(",".to_string()),
        _ => None,
    }
}

pub fn is_supported_hotkey_vk(vk: u32) -> bool {
    hotkey_vk_display_name(vk).is_some()
}

impl HotkeyBinding {
    pub fn has_any_modifier(&self) -> bool {
        self.ctrl || self.alt || self.shift || self.win
    }

    pub fn is_valid_combo(&self) -> bool {
        self.has_any_modifier() && self.vk.is_some_and(is_supported_hotkey_vk)
    }

    pub fn sanitize(&mut self) {
        if !self.is_valid_combo() {
            self.vk = if self.vk.is_some_and(is_supported_hotkey_vk) && self.has_any_modifier() {
                self.vk
            } else {
                None
            };
            self.ctrl = false;
            self.alt = false;
            self.shift = false;
            self.win = false;
            self.enabled = false;
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn format_display(&self) -> String {
        self.format_display_locale(UiLocale::Ja)
    }

    pub fn format_display_locale(&self, locale: UiLocale) -> String {
        if !self.is_valid_combo() {
            return unassigned_hotkey_label(locale).to_string();
        }
        let Some(key_name) = self.vk.and_then(hotkey_vk_display_name) else {
            return unassigned_hotkey_label(locale).to_string();
        };
        let mut parts: Vec<&str> = Vec::with_capacity(5);
        if self.ctrl {
            parts.push("Ctrl");
        }
        if self.alt {
            parts.push("Alt");
        }
        if self.shift {
            parts.push("Shift");
        }
        if self.win {
            parts.push("Win");
        }
        let mut out = parts.join(" + ");
        out.push_str(" + ");
        out.push_str(&key_name);
        out
    }

    pub fn same_combo(&self, other: &Self) -> bool {
        self.is_valid_combo()
            && other.is_valid_combo()
            && self.ctrl == other.ctrl
            && self.alt == other.alt
            && self.shift == other.shift
            && self.win == other.win
            && self.vk == other.vk
    }
}

pub const FONT_CANDIDATES: &[(&str, &str)] = &[
    ("Segoe UI", "segoeui.ttf"),
    ("Microsoft YaHei", "msyh.ttc"),
    ("Malgun Gothic", "malgun.ttf"),
    ("メイリオ", "meiryo.ttc"),
    ("BIZ UDゴシック", "BIZ-UDGothicR.ttc"),
    ("游ゴシック Medium", "YuGothM.ttc"),
    ("MS ゴシック", "msgothic.ttc"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SplitOrientation {
    #[default]
    LeftRight,
    TopBottom,
}

pub fn default_swap_partner_for_ui(ui_lang: &str) -> &'static str {
    if ui_lang.trim().eq_ignore_ascii_case("en") {
        "ja"
    } else {
        "en"
    }
}

fn default_ui_language() -> String {
    DEFAULT_UI_LANGUAGE.to_string()
}

fn default_fallback_target_lang() -> String {
    DEFAULT_FALLBACK_TARGET_LANG.to_string()
}

fn default_priority_languages() -> Vec<String> {
    DEFAULT_PRIORITY_LANGS
        .iter()
        .map(|s| (*s).to_string())
        .collect()
}

fn default_source_lang() -> String {
    AUTO_LANG_CODE.to_string()
}

fn default_target_lang() -> String {
    DEFAULT_UI_LANGUAGE.to_string()
}

fn default_saved_settings_size() -> [f32; 2] {
    DEFAULT_SETTINGS_WINDOW_SIZE
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub azure_endpoint: String,
    pub azure_region: String,
    #[serde(default)]
    pub app_language: UiLocale,
    #[serde(default = "default_ui_language")]
    pub ui_language: String,
    #[serde(default = "default_fallback_target_lang")]
    pub fallback_target_lang: String,
    #[serde(default = "default_priority_languages")]
    pub priority_languages: Vec<String>,
    #[serde(default)]
    pub pair_locked: bool,
    #[serde(default = "default_source_lang")]
    pub source_lang: String,
    #[serde(default = "default_target_lang")]
    pub target_lang: String,
    pub split_orientation: SplitOrientation,
    pub lr_split_ratio: f32,
    pub tb_split_ratio: f32,
    pub auto_resize_window: bool,
    pub saved_lr_size: [f32; 2],
    pub saved_tb_size: [f32; 2],
    #[serde(default = "default_saved_settings_size")]
    pub saved_settings_size: [f32; 2],
    pub font_family: String,
    pub unify_latin_font: bool,
    pub font_size: f32,
    pub dark_mode: bool,
    pub always_on_top: bool,
    pub enter_to_submit: bool,
    pub local_quota_hard_guard: bool,
    pub close_to_tray: bool,
    pub ocr_delay_secs: u32,
    pub ocr_auto_translate: bool,
    pub ocr_auto_copy: bool,
    pub ocr_only_mode: bool,
    pub history_retain_mode: bool,
    pub toggle_window_hotkey: HotkeyBinding,
    pub ocr_capture_hotkey: HotkeyBinding,
    pub active_ocr_model_id: String,
    pub ocr_manifest_url: String,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            azure_endpoint: DEFAULT_AZURE_ENDPOINT.to_string(),
            azure_region: String::new(),
            app_language: UiLocale::Ja,
            ui_language: default_ui_language(),
            fallback_target_lang: default_fallback_target_lang(),
            priority_languages: default_priority_languages(),
            pair_locked: false,
            source_lang: default_source_lang(),
            target_lang: default_target_lang(),
            split_orientation: SplitOrientation::LeftRight,
            lr_split_ratio: 0.50,
            tb_split_ratio: 0.42,
            auto_resize_window: true,
            saved_lr_size: [1060.0, 660.0],
            saved_tb_size: [540.0, 660.0],
            saved_settings_size: DEFAULT_SETTINGS_WINDOW_SIZE,
            font_family: DEFAULT_FONT_FAMILY.to_string(),
            unify_latin_font: true,
            font_size: 15.0,
            dark_mode: true,
            always_on_top: false,
            enter_to_submit: true,
            local_quota_hard_guard: true,
            close_to_tray: true,
            ocr_delay_secs: DEFAULT_OCR_DELAY_SECS,
            ocr_auto_translate: false,
            ocr_auto_copy: false,
            ocr_only_mode: false,
            history_retain_mode: false,
            toggle_window_hotkey: HotkeyBinding::default(),
            ocr_capture_hotkey: HotkeyBinding::default(),
            active_ocr_model_id: DEFAULT_OCR_MODEL_ID.to_string(),
            ocr_manifest_url: String::new(),
        }
    }
}

impl AppConfig {
    pub fn default_for_locale(locale: UiLocale) -> Self {
        let mut cfg = Self {
            app_language: locale,
            ui_language: locale.code().to_string(),
            ..Self::default()
        };
        cfg.sanitize();
        cfg
    }

    pub fn sanitized(mut self) -> Self {
        self.sanitize();
        self
    }

    pub fn sanitize(&mut self) {
        let trimmed_ep = self.azure_endpoint.trim().trim_end_matches('/').trim();
        if trimmed_ep.is_empty() {
            self.azure_endpoint = DEFAULT_AZURE_ENDPOINT.to_string();
        } else {
            self.azure_endpoint = trimmed_ep.to_string();
        }

        self.azure_region = self.azure_region.trim().to_string();

        self.ui_language = canonical_lang_code(&self.ui_language)
            .unwrap_or(DEFAULT_UI_LANGUAGE)
            .to_string();

        if let Some(code) = canonical_lang_code(&self.fallback_target_lang)
            && !code.eq_ignore_ascii_case(&self.ui_language)
        {
            self.fallback_target_lang = code.to_string();
        } else {
            self.fallback_target_lang = default_swap_partner_for_ui(&self.ui_language).to_string();
        }

        let mut clean_priority: Vec<String> = Vec::with_capacity(self.priority_languages.len());
        for entry in &self.priority_languages {
            if let Some(code) = canonical_lang_code(entry)
                && !clean_priority.iter().any(|existing| existing == code)
            {
                clean_priority.push(code.to_string());
            }
        }
        self.priority_languages = clean_priority;

        if !self.pair_locked {
            self.source_lang = AUTO_LANG_CODE.to_string();
            self.target_lang = self.ui_language.clone();
        } else {
            self.source_lang = canonical_source_code(&self.source_lang)
                .unwrap_or(AUTO_LANG_CODE)
                .to_string();
            self.target_lang = canonical_lang_code(&self.target_lang)
                .map(str::to_string)
                .unwrap_or_else(|| self.ui_language.clone());
        }

        self.lr_split_ratio =
            clamp_or_default(self.lr_split_ratio, SPLIT_RATIO_MIN, SPLIT_RATIO_MAX, 0.50);
        self.tb_split_ratio =
            clamp_or_default(self.tb_split_ratio, SPLIT_RATIO_MIN, SPLIT_RATIO_MAX, 0.42);
        self.font_size = clamp_or_default(self.font_size, FONT_SIZE_MIN, FONT_SIZE_MAX, 15.0);

        self.saved_lr_size[0] =
            clamp_or_default(self.saved_lr_size[0], MIN_WINDOW_WIDTH, 7680.0, 1060.0);
        self.saved_lr_size[1] =
            clamp_or_default(self.saved_lr_size[1], MIN_WINDOW_HEIGHT, 4320.0, 660.0);
        self.saved_tb_size[0] =
            clamp_or_default(self.saved_tb_size[0], MIN_WINDOW_WIDTH, 7680.0, 540.0);
        self.saved_tb_size[1] =
            clamp_or_default(self.saved_tb_size[1], MIN_WINDOW_HEIGHT, 4320.0, 660.0);
        self.saved_settings_size[0] = clamp_or_default(
            self.saved_settings_size[0],
            SETTINGS_MIN_WINDOW_WIDTH,
            7680.0,
            DEFAULT_SETTINGS_WINDOW_SIZE[0],
        );
        self.saved_settings_size[1] = clamp_or_default(
            self.saved_settings_size[1],
            SETTINGS_MIN_WINDOW_HEIGHT,
            4320.0,
            DEFAULT_SETTINGS_WINDOW_SIZE[1],
        );

        let trimmed_font = self.font_family.trim();
        if trimmed_font.is_empty() || trimmed_font.eq_ignore_ascii_case(AUTO_FONT_FAMILY) {
            self.font_family = AUTO_FONT_FAMILY.to_string();
        } else {
            self.font_family = trimmed_font.to_string();
        }

        self.ocr_delay_secs = self
            .ocr_delay_secs
            .clamp(OCR_DELAY_SECS_MIN, OCR_DELAY_SECS_MAX);
        self.toggle_window_hotkey.sanitize();
        self.ocr_capture_hotkey.sanitize();
        if self.toggle_window_hotkey.enabled
            && self.ocr_capture_hotkey.enabled
            && self
                .toggle_window_hotkey
                .same_combo(&self.ocr_capture_hotkey)
        {
            self.ocr_capture_hotkey.enabled = false;
        }

        let trimmed_model_id = self.active_ocr_model_id.trim();
        if trimmed_model_id.is_empty() || !is_safe_model_id(trimmed_model_id) {
            self.active_ocr_model_id = DEFAULT_OCR_MODEL_ID.to_string();
        } else {
            self.active_ocr_model_id = trimmed_model_id.to_string();
        }

        self.ocr_manifest_url = self.ocr_manifest_url.trim().to_string();
    }

    pub fn active_split_ratio(&self) -> f32 {
        match self.split_orientation {
            SplitOrientation::LeftRight => self.lr_split_ratio,
            SplitOrientation::TopBottom => self.tb_split_ratio,
        }
    }

    pub fn set_active_split_ratio(&mut self, ratio: f32) {
        let clamped = clamp_or_default(ratio, SPLIT_RATIO_MIN, SPLIT_RATIO_MAX, 0.50);
        match self.split_orientation {
            SplitOrientation::LeftRight => self.lr_split_ratio = clamped,
            SplitOrientation::TopBottom => self.tb_split_ratio = clamped,
        }
    }
}

fn clamp_or_default(val: f32, min: f32, max: f32, default: f32) -> f32 {
    if val.is_finite() {
        val.clamp(min, max)
    } else {
        default
    }
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn resolve_portable_app_dir() -> Result<PathBuf, String> {
    resolve_portable_app_dir_locale(UiLocale::Ja)
}

pub fn resolve_portable_app_dir_locale(locale: UiLocale) -> Result<PathBuf, String> {
    let exe_path = std::env::current_exe()
        .map_err(|e| i18n::format_storage_exe_path_err(&e, locale))?;
    let dir = exe_path
        .parent()
        .ok_or_else(|| i18n::storage_exe_parent_dir_err(locale).to_string())?
        .to_path_buf();
    fs::create_dir_all(&dir)
        .map_err(|e| i18n::format_storage_create_config_dir_err(&dir.display(), &e, locale))?;
    Ok(dir)
}

pub fn write_json_atomic(target_path: &Path, json_bytes: &[u8]) -> Result<(), String> {
    write_json_atomic_locale(target_path, json_bytes, UiLocale::Ja)
}

pub fn write_json_atomic_locale(
    target_path: &Path,
    json_bytes: &[u8],
    locale: UiLocale,
) -> Result<(), String> {
    if let Some(parent) = target_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| i18n::format_storage_create_dir_err(&parent.display(), &e, locale))?;
    }

    let file_name = target_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("data.json");
    let tmp_path = target_path.with_file_name(format!("{file_name}.tmp"));

    {
        let mut file = File::create(&tmp_path).map_err(|e| {
            i18n::format_storage_create_temp_file_err(&tmp_path.display(), &e, locale)
        })?;
        file.write_all(json_bytes).map_err(|e| {
            i18n::format_storage_write_temp_file_err(&tmp_path.display(), &e, locale)
        })?;
        file.flush().map_err(|e| {
            i18n::format_storage_flush_temp_file_err(&tmp_path.display(), &e, locale)
        })?;
        let _ = file.sync_all();
    }

    fs::rename(&tmp_path, target_path).map_err(|e| {
        i18n::format_storage_atomic_replace_err(&target_path.display(), &e, locale)
    })
}

#[derive(Debug, Clone)]
pub struct ConfigStore {
    dir: PathBuf,
}

impl ConfigStore {
    #[allow(dead_code)]
    pub fn new_default() -> Result<Self, String> {
        Self::new_default_locale(UiLocale::Ja)
    }

    pub fn new_default_locale(locale: UiLocale) -> Result<Self, String> {
        let dir = resolve_portable_app_dir_locale(locale)?;
        Self::with_dir_locale(dir, locale)
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn with_dir(dir: PathBuf) -> Result<Self, String> {
        Self::with_dir_locale(dir, UiLocale::Ja)
    }

    pub fn with_dir_locale(dir: PathBuf, locale: UiLocale) -> Result<Self, String> {
        fs::create_dir_all(&dir)
            .map_err(|e| i18n::format_storage_create_config_dir_err(&dir.display(), &e, locale))?;
        Ok(Self { dir })
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn config_path(&self) -> PathBuf {
        self.dir.join("config.json")
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn load(&self) -> Result<AppConfig, String> {
        self.load_locale(UiLocale::Ja)
    }

    pub fn load_locale(&self, locale: UiLocale) -> Result<AppConfig, String> {
        let path = self.config_path();
        if !path.exists() {
            return Ok(AppConfig::default());
        }
        let raw = fs::read_to_string(&path)
            .map_err(|e| i18n::format_storage_read_config_err(&path.display(), &e, locale))?;
        let cfg: AppConfig = serde_json::from_str(&raw)
            .map_err(|e| i18n::format_storage_parse_config_err(&path.display(), &e, locale))?;
        Ok(cfg.sanitized())
    }

    pub fn load_or_init_for_locale(&self, initial_locale: UiLocale) -> Result<AppConfig, String> {
        let path = self.config_path();
        if !path.exists() {
            return Ok(AppConfig::default_for_locale(initial_locale));
        }
        self.load_locale(initial_locale)
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn save(&self, config: &AppConfig) -> Result<(), String> {
        self.save_locale(config, UiLocale::Ja)
    }

    pub fn save_locale(&self, config: &AppConfig, locale: UiLocale) -> Result<(), String> {
        let clean = config.clone().sanitized();
        let serialized = serde_json::to_string_pretty(&clean)
            .map_err(|e| i18n::format_storage_serialize_config_err(&e, locale))?;
        write_json_atomic_locale(&self.config_path(), serialized.as_bytes(), locale)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TempTestDir(PathBuf);

    impl TempTestDir {
        fn new(label: &str) -> Self {
            let id = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "azure_translator_tool_cfg_test_{}_{}_{}",
                std::process::id(),
                label,
                id
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for TempTestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn default_config_round_trip_and_zero_api_key_fields() {
        let tmp = TempTestDir::new("roundtrip");
        let store = ConfigStore::with_dir(tmp.0.clone()).unwrap();

        // Missing file returns exact defaults.
        let initial = store.load().unwrap();
        assert_eq!(initial, AppConfig::default());

        let mut modified = initial.clone();
        modified.azure_region = "  japaneast  ".to_string();
        modified.azure_endpoint = "https://api.cognitive.microsofttranslator.com/".to_string();
        modified.split_orientation = SplitOrientation::TopBottom;
        modified.dark_mode = false;
        store.save(&modified).unwrap();

        // Verify atomic overwrite works a second time as well.
        modified.always_on_top = true;
        store.save(&modified).unwrap();

        let raw_json = fs::read_to_string(store.config_path()).unwrap();
        assert!(!raw_json.to_ascii_lowercase().contains("api_key"));
        assert!(!raw_json.to_ascii_lowercase().contains("subscription"));

        let loaded = store.load().unwrap();
        assert_eq!(loaded.azure_region, "japaneast");
        assert_eq!(loaded.azure_endpoint, DEFAULT_AZURE_ENDPOINT);
        assert_eq!(loaded.split_orientation, SplitOrientation::TopBottom);
        assert!(!loaded.dark_mode);
        assert!(loaded.always_on_top);
    }

    #[test]
    fn backward_compatible_missing_fields_deserialization() {
        let tmp = TempTestDir::new("partial");
        let store = ConfigStore::with_dir(tmp.0.clone()).unwrap();
        fs::write(
            store.config_path(),
            r#"{"dark_mode": false, "azure_region": "eastus"}"#,
        )
        .unwrap();

        let loaded = store.load().unwrap();
        assert!(!loaded.dark_mode);
        assert_eq!(loaded.azure_region, "eastus");
        assert_eq!(loaded.ui_language, "ja");
        assert_eq!(loaded.fallback_target_lang, "en");
        assert!(!loaded.pair_locked);
        assert_eq!(loaded.source_lang, "auto");
        assert_eq!(loaded.target_lang, "ja");
        assert_eq!(loaded.priority_languages.len(), 10);
        assert_eq!(loaded.azure_endpoint, DEFAULT_AZURE_ENDPOINT);
        assert_eq!(loaded.lr_split_ratio, 0.50);
        assert_eq!(loaded.tb_split_ratio, 0.42);
        assert_eq!(loaded.font_family, AUTO_FONT_FAMILY);
        assert_eq!(loaded.font_size, 15.0);
        assert!(loaded.unify_latin_font);
        assert!(loaded.enter_to_submit);
        assert!(loaded.local_quota_hard_guard);

        // Existing config.json explicitly specifying `"font_family": "メイリオ"` retains `"メイリオ"`.
        fs::write(
            store.config_path(),
            r#"{"dark_mode": true, "font_family": "メイリオ"}"#,
        )
        .unwrap();
        let explicit_meiryo = store.load().unwrap();
        assert_eq!(explicit_meiryo.font_family, "メイリオ");

        // Legacy "language_direction" values ("Auto", "AutoMulti", etc.) in old config.json deserialize cleanly without failure
        for legacy_dir in ["Auto", "AutoMulti", "ForeignToJa", "JaToEn", "EnToJa"] {
            fs::write(
                store.config_path(),
                format!(r#"{{"language_direction": "{legacy_dir}", "dark_mode": true}}"#),
            )
            .unwrap();
            let legacy_loaded = store.load().unwrap();
            assert!(legacy_loaded.dark_mode);
            assert_eq!(legacy_loaded.ui_language, "ja");
            assert_eq!(legacy_loaded.fallback_target_lang, "en");
            assert!(!legacy_loaded.pair_locked);
            assert_eq!(legacy_loaded.source_lang, "auto");
            assert_eq!(legacy_loaded.target_lang, "ja");
        }
    }

    #[test]
    fn step1_language_lock_sanitization_min_width_and_empty_priority_invariants() {
        assert!((MIN_WINDOW_WIDTH - 520.0).abs() < f32::EPSILON);
        assert!((MIN_WINDOW_HEIGHT - 360.0).abs() < f32::EPSILON);

        let tmp = TempTestDir::new("step1_lang_lock");
        let store = ConfigStore::with_dir(tmp.0.clone()).unwrap();

        // 1. Unlocked (`pair_locked == false`) forces `[source_lang, target_lang]` back to `["auto", ui_language]`
        // and clamps narrow legacy 480px/420px saved window widths up to MIN_WINDOW_WIDTH (520.0).
        let unlocked_dirty = AppConfig {
            ui_language: "en".to_string(),
            fallback_target_lang: "NONE".to_string(),
            pair_locked: false,
            source_lang: "fr".to_string(),
            target_lang: "de".to_string(),
            saved_lr_size: [480.0, 300.0],
            saved_tb_size: [420.0, 360.0],
            ..AppConfig::default()
        };
        store.save(&unlocked_dirty).unwrap();
        let reloaded_unlocked = store.load().unwrap();
        assert_eq!(reloaded_unlocked.ui_language, "en");
        assert_eq!(reloaded_unlocked.fallback_target_lang, "ja");
        assert!(!reloaded_unlocked.pair_locked);
        assert_eq!(reloaded_unlocked.source_lang, "auto");
        assert_eq!(reloaded_unlocked.target_lang, "en");
        assert_eq!(reloaded_unlocked.saved_lr_size, [520.0, 360.0]);
        assert_eq!(reloaded_unlocked.saved_tb_size, [520.0, 360.0]);

        // 2. Locked (`pair_locked == true`) normalizes aliases and persists custom pair across round-trip.
        let locked_custom = AppConfig {
            ui_language: "ja".to_string(),
            fallback_target_lang: "zh-TW".to_string(),
            pair_locked: true,
            source_lang: "zh-CN".to_string(),
            target_lang: "FR".to_string(),
            priority_languages: vec![
                "zh-cn".to_string(),
                "zh-Hans".to_string(),
                "invalid-code".to_string(),
                "FR".to_string(),
            ],
            ..AppConfig::default()
        };
        store.save(&locked_custom).unwrap();
        let raw_json = fs::read_to_string(store.config_path()).unwrap();
        assert!(!raw_json.to_ascii_lowercase().contains("api_key"));
        assert!(!raw_json.to_ascii_lowercase().contains("subscription"));
        let reloaded_locked = store.load().unwrap();
        assert!(reloaded_locked.pair_locked);
        assert_eq!(reloaded_locked.source_lang, "zh-Hans");
        assert_eq!(reloaded_locked.target_lang, "fr");
        assert_eq!(reloaded_locked.fallback_target_lang, "zh-Hant");
        assert_eq!(
            reloaded_locked.priority_languages,
            vec!["zh-Hans".to_string(), "fr".to_string()]
        );

        // 3. Explicit empty `"priority_languages": []` in JSON stays empty after load/sanitize!
        fs::write(
            store.config_path(),
            r#"{"priority_languages": [], "ui_language": "en", "fallback_target_lang": "???"}"#,
        )
        .unwrap();
        let empty_prio_loaded = store.load().unwrap();
        assert!(
            empty_prio_loaded.priority_languages.is_empty(),
            "Explicit empty priority_languages array must not be reset to defaults"
        );
        assert_eq!(empty_prio_loaded.ui_language, "en");
        assert_eq!(empty_prio_loaded.fallback_target_lang, "ja");
    }

    #[test]
    fn concrete_swap_partner_sanitization_rejects_none_empty_invalid_and_same_as_ui_lang() {
        assert_eq!(default_swap_partner_for_ui("ja"), "en");
        assert_eq!(default_swap_partner_for_ui("fr"), "en");
        assert_eq!(default_swap_partner_for_ui("en"), "ja");
        assert_eq!(default_swap_partner_for_ui("EN"), "ja");

        for bad_fb in ["none", "NONE", "", "   ", "invalid-code", "ja", "JA"] {
            let cfg = AppConfig {
                ui_language: "ja".to_string(),
                fallback_target_lang: bad_fb.to_string(),
                ..AppConfig::default()
            }
            .sanitized();
            assert_eq!(
                cfg.fallback_target_lang, "en",
                "Expected fallback_target_lang='en' for ui_language='ja' and raw={bad_fb:?}"
            );
        }

        for bad_fb in ["none", "NONE", "", "   ", "invalid-code", "en", "EN"] {
            let cfg = AppConfig {
                ui_language: "en".to_string(),
                fallback_target_lang: bad_fb.to_string(),
                ..AppConfig::default()
            }
            .sanitized();
            assert_eq!(
                cfg.fallback_target_lang, "ja",
                "Expected fallback_target_lang='ja' for ui_language='en' and raw={bad_fb:?}"
            );
        }

        // Valid concrete swap partners distinct from ui_language are preserved (and alias-normalized).
        let cfg_es_ja = AppConfig {
            ui_language: "ja".to_string(),
            fallback_target_lang: "ES".to_string(),
            ..AppConfig::default()
        }
        .sanitized();
        assert_eq!(cfg_es_ja.fallback_target_lang, "es");

        let cfg_es_en = AppConfig {
            ui_language: "en".to_string(),
            fallback_target_lang: "es".to_string(),
            ..AppConfig::default()
        }
        .sanitized();
        assert_eq!(cfg_es_en.fallback_target_lang, "es");
    }

    #[test]
    fn ratio_and_font_size_clamping() {
        let cfg = AppConfig {
            azure_endpoint: "   /  ".to_string(),
            lr_split_ratio: 0.05,
            tb_split_ratio: 0.99,
            font_size: 40.0,
            ..AppConfig::default()
        }
        .sanitized();

        assert_eq!(cfg.azure_endpoint, DEFAULT_AZURE_ENDPOINT);
        assert_eq!(cfg.lr_split_ratio, 0.20);
        assert_eq!(cfg.tb_split_ratio, 0.80);
        assert_eq!(cfg.font_size, 22.0);

        let low_font = AppConfig {
            font_size: 6.0,
            lr_split_ratio: f32::NAN,
            ..AppConfig::default()
        }
        .sanitized();
        assert_eq!(low_font.font_size, 12.0);
        assert_eq!(low_font.lr_split_ratio, 0.50);
    }

    #[test]
    fn phase2_1_tray_hotkey_and_ocr_defaults_and_sanitization() {
        let def = AppConfig::default();
        assert!(def.close_to_tray);
        assert_eq!(def.ocr_delay_secs, 5);
        assert!(!def.ocr_auto_translate);
        assert!(!def.toggle_window_hotkey.enabled);
        assert_eq!(def.toggle_window_hotkey.vk, None);
        assert_eq!(def.toggle_window_hotkey.format_display(), "未設定");
        assert!(!def.ocr_capture_hotkey.enabled);
        assert_eq!(def.ocr_capture_hotkey.vk, None);
        assert_eq!(def.ocr_capture_hotkey.format_display(), "未設定");

        // Clamping ocr_delay_secs & rejecting modifier-less hotkeys
        let sanitized_low = AppConfig {
            ocr_delay_secs: 0,
            toggle_window_hotkey: HotkeyBinding {
                enabled: true,
                ctrl: false,
                alt: false,
                shift: false,
                win: false,
                vk: Some(0x41), // bare 'A'
            },
            ..AppConfig::default()
        }
        .sanitized();
        assert_eq!(sanitized_low.ocr_delay_secs, 1);
        assert!(!sanitized_low.toggle_window_hotkey.enabled);
        assert_eq!(sanitized_low.toggle_window_hotkey.vk, None);
        assert_eq!(
            sanitized_low.toggle_window_hotkey.format_display(),
            "未設定"
        );

        let combo = HotkeyBinding {
            enabled: true,
            ctrl: false,
            alt: true,
            shift: true,
            win: false,
            vk: Some(0x53), // 'S'
        };
        assert!(combo.is_valid_combo());
        assert_eq!(combo.format_display(), "Alt + Shift + S");

        let fn_combo = HotkeyBinding {
            enabled: true,
            ctrl: true,
            alt: false,
            shift: true,
            win: false,
            vk: Some(0x78), // F9
        };
        assert_eq!(fn_combo.format_display(), "Ctrl + Shift + F9");

        // Duplicate hotkey deduplication disables second slot
        let dedup = AppConfig {
            ocr_delay_secs: 99,
            toggle_window_hotkey: combo.clone(),
            ocr_capture_hotkey: combo.clone(),
            ..AppConfig::default()
        }
        .sanitized();
        assert_eq!(dedup.ocr_delay_secs, 30);
        assert!(dedup.toggle_window_hotkey.enabled);
        assert!(!dedup.ocr_capture_hotkey.enabled);
        assert_eq!(dedup.ocr_capture_hotkey.format_display(), "Alt + Shift + S");

        // Persistence round-trip & zero API key fields
        let tmp = TempTestDir::new("phase2_1");
        let store = ConfigStore::with_dir(tmp.0.clone()).unwrap();
        store.save(&dedup).unwrap();
        let raw_json = fs::read_to_string(store.config_path()).unwrap();
        assert!(!raw_json.to_ascii_lowercase().contains("api_key"));
        assert!(!raw_json.to_ascii_lowercase().contains("subscription"));
        let reloaded = store.load().unwrap();
        assert_eq!(reloaded, dedup);
    }

    #[test]
    fn portable_app_dir_resolves_to_current_exe_parent() {
        let expected = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf();
        let resolved = resolve_portable_app_dir().unwrap();
        assert_eq!(resolved, expected);
    }

    #[test]
    fn phase1_history_and_ocr_ux_flags_default_false_and_round_trip() {
        let def = AppConfig::default();
        assert!(!def.ocr_auto_copy);
        assert!(!def.ocr_only_mode);
        assert!(!def.history_retain_mode);

        let tmp = TempTestDir::new("phase1_flags");
        let store = ConfigStore::with_dir(tmp.0.clone()).unwrap();

        // Legacy JSON missing all Phase 1 fields must deserialize cleanly to false.
        fs::write(
            store.config_path(),
            r#"{"azure_region": "japaneast", "dark_mode": true}"#,
        )
        .unwrap();
        let legacy = store.load().unwrap();
        assert!(!legacy.ocr_auto_copy);
        assert!(!legacy.ocr_only_mode);
        assert!(!legacy.history_retain_mode);

        // Round-trip save/load with mixed and enabled boolean states.
        let mut updated = legacy.clone();
        updated.ocr_auto_copy = true;
        updated.ocr_only_mode = true;
        updated.history_retain_mode = false;
        store.save(&updated).unwrap();

        let reloaded1 = store.load().unwrap();
        assert!(reloaded1.ocr_auto_copy);
        assert!(reloaded1.ocr_only_mode);
        assert!(!reloaded1.history_retain_mode);

        updated.ocr_only_mode = false;
        updated.history_retain_mode = true;
        store.save(&updated).unwrap();

        let raw_json = fs::read_to_string(store.config_path()).unwrap();
        assert!(!raw_json.to_ascii_lowercase().contains("api_key"));
        assert!(!raw_json.to_ascii_lowercase().contains("subscription"));

        let reloaded2 = store.load().unwrap();
        assert!(reloaded2.ocr_auto_copy);
        assert!(!reloaded2.ocr_only_mode);
        assert!(reloaded2.history_retain_mode);
    }

    #[test]
    fn phase3_ocr_model_id_and_manifest_url_defaults_and_sanitization() {
        let def = AppConfig::default();
        assert_eq!(def.active_ocr_model_id, "en-ocrs");
        assert_eq!(def.ocr_manifest_url, "");

        let tmp = TempTestDir::new("phase3_ocr");
        let store = ConfigStore::with_dir(tmp.0.clone()).unwrap();

        // 1. Legacy JSON missing Phase 3 fields migrates cleanly to `"en-ocrs"` and `""`.
        fs::write(
            store.config_path(),
            r#"{"azure_region": "japaneast", "ocr_only_mode": true}"#,
        )
        .unwrap();
        let legacy = store.load().unwrap();
        assert_eq!(legacy.active_ocr_model_id, "en-ocrs");
        assert_eq!(legacy.ocr_manifest_url, "");
        assert!(legacy.ocr_only_mode);

        // 2. Empty/whitespace or path-traversal `active_ocr_model_id` resets to `"en-ocrs"`,
        // and `ocr_manifest_url` trims surrounding whitespace.
        let sanitized_empty = AppConfig {
            active_ocr_model_id: "   ".to_string(),
            ocr_manifest_url: "  https://example.com/models_manifest.json  ".to_string(),
            ..AppConfig::default()
        }
        .sanitized();
        assert_eq!(sanitized_empty.active_ocr_model_id, "en-ocrs");
        assert_eq!(
            sanitized_empty.ocr_manifest_url,
            "https://example.com/models_manifest.json"
        );

        let sanitized_traversal = AppConfig {
            active_ocr_model_id: "../evil".to_string(),
            ..AppConfig::default()
        }
        .sanitized();
        assert_eq!(sanitized_traversal.active_ocr_model_id, "en-ocrs");

        // 3. Valid custom model ID round-trips cleanly with zero API key fields on disk.
        let custom = AppConfig {
            active_ocr_model_id: "  ja-manga-ocr  ".to_string(),
            ocr_manifest_url: " https://example.com/ocr/models_manifest.json ".to_string(),
            ..AppConfig::default()
        };
        store.save(&custom).unwrap();
        let raw_json = fs::read_to_string(store.config_path()).unwrap();
        assert!(!raw_json.to_ascii_lowercase().contains("api_key"));
        assert!(!raw_json.to_ascii_lowercase().contains("subscription"));

        let reloaded = store.load().unwrap();
        assert_eq!(reloaded.active_ocr_model_id, "ja-manga-ocr");
        assert_eq!(
            reloaded.ocr_manifest_url,
            "https://example.com/ocr/models_manifest.json"
        );
    }

    #[test]
    fn app_language_persists_defaults_on_missing_and_falls_back_lossily_without_touching_ui_language()
    {
        let def = AppConfig::default();
        assert_eq!(def.app_language, UiLocale::Ja);
        assert_eq!(def.ui_language, "ja");
        assert_eq!(
            def.toggle_window_hotkey.format_display_locale(UiLocale::Ja),
            "未設定"
        );
        assert_eq!(
            def.toggle_window_hotkey.format_display_locale(UiLocale::En),
            "Unassigned"
        );
        assert_eq!(
            def.toggle_window_hotkey
                .format_display_locale(UiLocale::ZhHans),
            "未设置"
        );
        assert_eq!(
            def.toggle_window_hotkey.format_display_locale(UiLocale::Ko),
            "미설정"
        );
        assert_eq!(
            def.toggle_window_hotkey.format_display_locale(UiLocale::Ru),
            "Не задано"
        );
        assert_eq!(
            def.toggle_window_hotkey.format_display_locale(UiLocale::De),
            "Nicht belegt"
        );
        assert_eq!(
            def.toggle_window_hotkey.format_display_locale(UiLocale::Es),
            "Sin asignar"
        );
        assert_eq!(
            def.toggle_window_hotkey
                .format_display_locale(UiLocale::PtBr),
            "Não definido"
        );
        assert_eq!(
            def.toggle_window_hotkey.format_display_locale(UiLocale::Fr),
            "Non défini"
        );

        let assigned = HotkeyBinding {
            enabled: true,
            ctrl: false,
            alt: true,
            shift: true,
            win: false,
            vk: Some(0x53),
        };
        assert_eq!(assigned.format_display_locale(UiLocale::Ja), "Alt + Shift + S");
        assert_eq!(assigned.format_display_locale(UiLocale::En), "Alt + Shift + S");
        assert_eq!(assigned.format_display_locale(UiLocale::Ru), "Alt + Shift + S");
        assert_eq!(assigned.format_display_locale(UiLocale::De), "Alt + Shift + S");
        assert_eq!(assigned.format_display_locale(UiLocale::Es), "Alt + Shift + S");
        assert_eq!(
            assigned.format_display_locale(UiLocale::PtBr),
            "Alt + Shift + S"
        );
        assert_eq!(assigned.format_display_locale(UiLocale::Fr), "Alt + Shift + S");

        let tmp = TempTestDir::new("app_lang_i18n");
        let store = ConfigStore::with_dir(tmp.0.clone()).unwrap();

        // 1. Missing `app_language` defaults to `UiLocale::Ja`.
        fs::write(store.config_path(), r#"{"dark_mode": true}"#).unwrap();
        let missing_loaded = store.load().unwrap();
        assert_eq!(missing_loaded.app_language, UiLocale::Ja);
        assert_eq!(missing_loaded.ui_language, "ja");
        assert_eq!(missing_loaded.target_lang, "ja");

        // 2. Case-insensitive `"EN"` / `"en-US"` loads as `UiLocale::En` without mutating `ui_language` or unlocked `target_lang`.
        for raw_en in ["en", "EN", "en-US"] {
            fs::write(
                store.config_path(),
                format!(r#"{{"app_language": "{raw_en}", "ui_language": "ja"}}"#),
            )
            .unwrap();
            let en_loaded = store.load().unwrap();
            assert_eq!(en_loaded.app_language, UiLocale::En);
            assert_eq!(en_loaded.ui_language, "ja");
            assert_eq!(en_loaded.target_lang, "ja");
            assert_eq!(en_loaded.fallback_target_lang, "en");
        }

        // 3. Unknown `"app_language"` value falls back lossily to `UiLocale::Ja` without failing `ConfigStore::load()`.
        fs::write(
            store.config_path(),
            r#"{"app_language": "unknown", "azure_region": "japaneast"}"#,
        )
        .unwrap();
        let fallback_loaded = store.load().unwrap();
        assert_eq!(fallback_loaded.app_language, UiLocale::Ja);
        assert_eq!(fallback_loaded.azure_region, "japaneast");

        // 4. Saving `UiLocale::En` writes `"app_language": "en"` and zero API key fields.
        let mut en_cfg = fallback_loaded;
        en_cfg.app_language = UiLocale::En;
        store.save(&en_cfg).unwrap();
        let raw_json = fs::read_to_string(store.config_path()).unwrap();
        assert!(raw_json.contains(r#""app_language": "en""#));
        assert!(raw_json.contains(r#""ui_language": "ja""#));
        assert!(!raw_json.to_ascii_lowercase().contains("api_key"));
        assert!(!raw_json.to_ascii_lowercase().contains("subscription"));
        assert_eq!(store.load().unwrap().app_language, UiLocale::En);
    }

    #[test]
    fn saved_settings_size_defaults_round_trips_and_clamps_bounds() {
        assert_eq!(DEFAULT_SETTINGS_WINDOW_SIZE, [580.0, 580.0]);
        assert!((SETTINGS_MIN_WINDOW_WIDTH - 520.0).abs() < f32::EPSILON);
        assert!((SETTINGS_MIN_WINDOW_HEIGHT - 380.0).abs() < f32::EPSILON);
        assert_eq!(AppConfig::default().saved_settings_size, [580.0, 580.0]);

        let tmp = TempTestDir::new("saved_settings_size");
        let store = ConfigStore::with_dir(tmp.0.clone()).unwrap();

        // 1. Legacy JSON omitting `saved_settings_size` defaults to `[580.0, 580.0]`.
        fs::write(
            store.config_path(),
            r#"{"dark_mode": true, "azure_region": "japaneast"}"#,
        )
        .unwrap();
        let legacy = store.load().unwrap();
        assert_eq!(legacy.saved_settings_size, [580.0, 580.0]);

        // 2. Custom valid size round-trips cleanly with zero secret or transient UI leakage.
        let custom = AppConfig {
            saved_settings_size: [720.0, 740.0],
            ..AppConfig::default()
        };
        store.save(&custom).unwrap();
        let raw_json = fs::read_to_string(store.config_path()).unwrap();
        assert!(!raw_json.to_ascii_lowercase().contains("api_key"));
        assert!(!raw_json.contains("active_settings_tab"));
        assert!(!raw_json.contains("SettingsTab"));
        assert_eq!(store.load().unwrap().saved_settings_size, [720.0, 740.0]);

        // 3. Sub-minimum, huge, and non-finite dimensions clamp cleanly via `sanitize()`.
        let sub_min = AppConfig {
            saved_settings_size: [320.0, 240.0],
            ..AppConfig::default()
        }
        .sanitized();
        assert_eq!(
            sub_min.saved_settings_size,
            [SETTINGS_MIN_WINDOW_WIDTH, SETTINGS_MIN_WINDOW_HEIGHT]
        );

        let huge = AppConfig {
            saved_settings_size: [19999.0, 19999.0],
            ..AppConfig::default()
        }
        .sanitized();
        assert_eq!(huge.saved_settings_size, [7680.0, 4320.0]);

        let non_finite = AppConfig {
            saved_settings_size: [f32::NAN, f32::INFINITY],
            ..AppConfig::default()
        }
        .sanitized();
        assert_eq!(non_finite.saved_settings_size, DEFAULT_SETTINGS_WINDOW_SIZE);
    }

    #[test]
    fn first_launch_load_or_init_for_locale_applies_os_locale_without_touching_existing_files() {
        let tmp = TempTestDir::new("first_launch_os_locale");
        let store = ConfigStore::with_dir(tmp.0.clone()).unwrap();
        assert!(!store.config_path().exists());

        // 1. Missing config.json initializes English defaults lazily without creating config.json on disk.
        let init_en = store.load_or_init_for_locale(UiLocale::En).unwrap();
        assert!(!store.config_path().exists());
        assert_eq!(init_en.app_language, UiLocale::En);
        assert_eq!(init_en.ui_language, "en");
        assert_eq!(init_en.fallback_target_lang, "ja");
        assert_eq!(init_en.source_lang, "auto");
        assert_eq!(init_en.target_lang, "en");
        assert_eq!(init_en.font_family, AUTO_FONT_FAMILY);

        let init_ja = store.load_or_init_for_locale(UiLocale::Ja).unwrap();
        assert!(!store.config_path().exists());
        assert_eq!(init_ja.app_language, UiLocale::Ja);
        assert_eq!(init_ja.ui_language, "ja");
        assert_eq!(init_ja.fallback_target_lang, "en");
        assert_eq!(init_ja.target_lang, "ja");
        assert_eq!(init_ja.font_family, AUTO_FONT_FAMILY);

        let init_zh = store.load_or_init_for_locale(UiLocale::ZhHans).unwrap();
        assert!(!store.config_path().exists());
        assert_eq!(init_zh.app_language, UiLocale::ZhHans);
        assert_eq!(init_zh.ui_language, "zh-Hans");
        assert_eq!(init_zh.fallback_target_lang, "en");
        assert_eq!(init_zh.source_lang, "auto");
        assert_eq!(init_zh.target_lang, "zh-Hans");
        assert_eq!(init_zh.font_family, AUTO_FONT_FAMILY);

        let init_ko = store.load_or_init_for_locale(UiLocale::Ko).unwrap();
        assert!(!store.config_path().exists());
        assert_eq!(init_ko.app_language, UiLocale::Ko);
        assert_eq!(init_ko.ui_language, "ko");
        assert_eq!(init_ko.fallback_target_lang, "en");
        assert_eq!(init_ko.source_lang, "auto");
        assert_eq!(init_ko.target_lang, "ko");
        assert_eq!(init_ko.font_family, AUTO_FONT_FAMILY);

        let init_ru = store.load_or_init_for_locale(UiLocale::Ru).unwrap();
        assert!(!store.config_path().exists());
        assert_eq!(init_ru.app_language, UiLocale::Ru);
        assert_eq!(init_ru.ui_language, "ru");
        assert_eq!(init_ru.fallback_target_lang, "en");
        assert_eq!(init_ru.source_lang, "auto");
        assert_eq!(init_ru.target_lang, "ru");
        assert_eq!(init_ru.font_family, AUTO_FONT_FAMILY);

        let init_de = store.load_or_init_for_locale(UiLocale::De).unwrap();
        assert!(!store.config_path().exists());
        assert_eq!(init_de.app_language, UiLocale::De);
        assert_eq!(init_de.ui_language, "de");
        assert_eq!(init_de.fallback_target_lang, "en");
        assert_eq!(init_de.source_lang, "auto");
        assert_eq!(init_de.target_lang, "de");
        assert_eq!(init_de.font_family, AUTO_FONT_FAMILY);

        let init_es = store.load_or_init_for_locale(UiLocale::Es).unwrap();
        assert!(!store.config_path().exists());
        assert_eq!(init_es.app_language, UiLocale::Es);
        assert_eq!(init_es.ui_language, "es");
        assert_eq!(init_es.fallback_target_lang, "en");
        assert_eq!(init_es.source_lang, "auto");
        assert_eq!(init_es.target_lang, "es");
        assert_eq!(init_es.font_family, AUTO_FONT_FAMILY);

        let init_pt = store.load_or_init_for_locale(UiLocale::PtBr).unwrap();
        assert!(!store.config_path().exists());
        assert_eq!(init_pt.app_language, UiLocale::PtBr);
        assert_eq!(init_pt.ui_language, "pt");
        assert_eq!(init_pt.fallback_target_lang, "en");
        assert_eq!(init_pt.source_lang, "auto");
        assert_eq!(init_pt.target_lang, "pt");
        assert_eq!(init_pt.font_family, AUTO_FONT_FAMILY);

        let init_fr = store.load_or_init_for_locale(UiLocale::Fr).unwrap();
        assert!(!store.config_path().exists());
        assert_eq!(init_fr.app_language, UiLocale::Fr);
        assert_eq!(init_fr.ui_language, "fr");
        assert_eq!(init_fr.fallback_target_lang, "en");
        assert_eq!(init_fr.source_lang, "auto");
        assert_eq!(init_fr.target_lang, "fr");
        assert_eq!(init_fr.font_family, AUTO_FONT_FAMILY);

        // 2. Existing legacy config.json without `"app_language"` preserves `UiLocale::Ja`
        //    even when launched on an English OS (`load_or_init_for_locale(UiLocale::En)`).
        fs::write(store.config_path(), r#"{"dark_mode": true}"#).unwrap();
        let existing_legacy = store.load_or_init_for_locale(UiLocale::En).unwrap();
        assert_eq!(existing_legacy.app_language, UiLocale::Ja);
        assert_eq!(existing_legacy.ui_language, "ja");
        assert_eq!(existing_legacy.target_lang, "ja");
        assert_eq!(existing_legacy.font_family, AUTO_FONT_FAMILY);

        // 3. Case-insensitive `" AUTO "` normalizes to canonical `"auto"`, while empty resets to `"auto"`.
        fs::write(
            store.config_path(),
            r#"{"font_family": " AUTO ", "dark_mode": false}"#,
        )
        .unwrap();
        let auto_upper = store.load_or_init_for_locale(UiLocale::En).unwrap();
        assert_eq!(auto_upper.font_family, "auto");
    }
}
