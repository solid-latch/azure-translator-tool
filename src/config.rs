use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::routing::LanguageDirection;

pub const DEFAULT_AZURE_ENDPOINT: &str = "https://api.cognitive.microsofttranslator.com";
pub const DEFAULT_FONT_FAMILY: &str = "メイリオ";
pub const SPLIT_RATIO_MIN: f32 = 0.20;
pub const SPLIT_RATIO_MAX: f32 = 0.80;
pub const FONT_SIZE_MIN: f32 = 12.0;
pub const FONT_SIZE_MAX: f32 = 22.0;

pub const FONT_CANDIDATES: &[(&str, &str)] = &[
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub azure_endpoint: String,
    pub azure_region: String,
    pub language_direction: LanguageDirection,
    pub split_orientation: SplitOrientation,
    pub lr_split_ratio: f32,
    pub tb_split_ratio: f32,
    pub auto_resize_window: bool,
    pub saved_lr_size: [f32; 2],
    pub saved_tb_size: [f32; 2],
    pub font_family: String,
    pub unify_latin_font: bool,
    pub font_size: f32,
    pub dark_mode: bool,
    pub always_on_top: bool,
    pub enter_to_submit: bool,
    pub local_quota_hard_guard: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            azure_endpoint: DEFAULT_AZURE_ENDPOINT.to_string(),
            azure_region: String::new(),
            language_direction: LanguageDirection::AutoJaEn,
            split_orientation: SplitOrientation::LeftRight,
            lr_split_ratio: 0.50,
            tb_split_ratio: 0.42,
            auto_resize_window: true,
            saved_lr_size: [1060.0, 660.0],
            saved_tb_size: [540.0, 660.0],
            font_family: DEFAULT_FONT_FAMILY.to_string(),
            unify_latin_font: true,
            font_size: 15.0,
            dark_mode: true,
            always_on_top: false,
            enter_to_submit: true,
            local_quota_hard_guard: true,
        }
    }
}

impl AppConfig {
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

        self.lr_split_ratio =
            clamp_or_default(self.lr_split_ratio, SPLIT_RATIO_MIN, SPLIT_RATIO_MAX, 0.50);
        self.tb_split_ratio =
            clamp_or_default(self.tb_split_ratio, SPLIT_RATIO_MIN, SPLIT_RATIO_MAX, 0.42);
        self.font_size = clamp_or_default(self.font_size, FONT_SIZE_MIN, FONT_SIZE_MAX, 15.0);

        self.saved_lr_size[0] = clamp_or_default(self.saved_lr_size[0], 420.0, 7680.0, 1060.0);
        self.saved_lr_size[1] = clamp_or_default(self.saved_lr_size[1], 360.0, 4320.0, 660.0);
        self.saved_tb_size[0] = clamp_or_default(self.saved_tb_size[0], 420.0, 7680.0, 540.0);
        self.saved_tb_size[1] = clamp_or_default(self.saved_tb_size[1], 360.0, 4320.0, 660.0);

        let trimmed_font = self.font_family.trim();
        if trimmed_font.is_empty() {
            self.font_family = DEFAULT_FONT_FAMILY.to_string();
        } else {
            self.font_family = trimmed_font.to_string();
        }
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

pub fn resolve_default_app_data_dir() -> Result<PathBuf, String> {
    let base = std::env::var_os("APPDATA")
        .ok_or_else(|| "環境変数 APPDATA が見つかりません".to_string())?;
    let dir = PathBuf::from(base).join("azure-translator-tool");
    fs::create_dir_all(&dir).map_err(|e| {
        format!(
            "設定ディレクトリ {} の作成に失敗しました: {e}",
            dir.display()
        )
    })?;
    Ok(dir)
}

pub fn write_json_atomic(target_path: &Path, json_bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = target_path.parent() {
        fs::create_dir_all(parent).map_err(|e| {
            format!(
                "ディレクトリ {} の作成に失敗しました: {e}",
                parent.display()
            )
        })?;
    }

    let file_name = target_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("data.json");
    let tmp_path = target_path.with_file_name(format!("{file_name}.tmp"));

    {
        let mut file = File::create(&tmp_path).map_err(|e| {
            format!(
                "一時ファイル {} の作成に失敗しました: {e}",
                tmp_path.display()
            )
        })?;
        file.write_all(json_bytes).map_err(|e| {
            format!(
                "一時ファイル {} への書き込みに失敗しました: {e}",
                tmp_path.display()
            )
        })?;
        file.flush().map_err(|e| {
            format!(
                "一時ファイル {} のフラッシュに失敗しました: {e}",
                tmp_path.display()
            )
        })?;
        let _ = file.sync_all();
    }

    fs::rename(&tmp_path, target_path).map_err(|e| {
        format!(
            "ファイル {} へのアトミック置換に失敗しました: {e}",
            target_path.display()
        )
    })
}

#[derive(Debug, Clone)]
pub struct ConfigStore {
    dir: PathBuf,
}

impl ConfigStore {
    pub fn new_default() -> Result<Self, String> {
        let dir = resolve_default_app_data_dir()?;
        Self::with_dir(dir)
    }

    pub fn with_dir(dir: PathBuf) -> Result<Self, String> {
        fs::create_dir_all(&dir).map_err(|e| {
            format!(
                "設定ディレクトリ {} の作成に失敗しました: {e}",
                dir.display()
            )
        })?;
        Ok(Self { dir })
    }

    pub fn config_path(&self) -> PathBuf {
        self.dir.join("config.json")
    }

    pub fn load(&self) -> Result<AppConfig, String> {
        let path = self.config_path();
        if !path.exists() {
            return Ok(AppConfig::default());
        }
        let raw = fs::read_to_string(&path).map_err(|e| {
            format!(
                "設定ファイル {} の読み込みに失敗しました: {e}",
                path.display()
            )
        })?;
        let cfg: AppConfig = serde_json::from_str(&raw).map_err(|e| {
            format!(
                "設定ファイル {} のJSON解析に失敗しました: {e}",
                path.display()
            )
        })?;
        Ok(cfg.sanitized())
    }

    pub fn save(&self, config: &AppConfig) -> Result<(), String> {
        let clean = config.clone().sanitized();
        let serialized = serde_json::to_string_pretty(&clean)
            .map_err(|e| format!("設定JSONのシリアライズに失敗しました: {e}"))?;
        write_json_atomic(&self.config_path(), serialized.as_bytes())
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
        assert_eq!(loaded.language_direction, LanguageDirection::AutoJaEn);
        assert_eq!(loaded.azure_endpoint, DEFAULT_AZURE_ENDPOINT);
        assert_eq!(loaded.lr_split_ratio, 0.50);
        assert_eq!(loaded.tb_split_ratio, 0.42);
        assert_eq!(loaded.font_family, "メイリオ");
        assert_eq!(loaded.font_size, 15.0);
        assert!(loaded.unify_latin_font);
        assert!(loaded.enter_to_submit);
        assert!(loaded.local_quota_hard_guard);

        // Legacy "Auto" value in config.json deserializes cleanly to LanguageDirection::AutoJaEn
        fs::write(
            store.config_path(),
            r#"{"language_direction": "Auto", "dark_mode": true}"#,
        )
        .unwrap();
        let legacy_loaded = store.load().unwrap();
        assert_eq!(
            legacy_loaded.language_direction,
            LanguageDirection::AutoJaEn
        );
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
}
