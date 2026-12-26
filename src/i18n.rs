use std::fmt;

use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::quota::format_chars_with_commas;
use crate::tray::OcrTriggerSource;

/// Application UI display language (`AppConfig::app_language`), strictly decoupled
/// from `AppConfig::ui_language` (the base Azure translation target language).
///
/// Every localization branch across the codebase must use an exhaustive `match locale`
/// with zero `_ =>` wildcard arms so adding future `UiLocale` variants produces
/// compile-time errors at every untranslated call site.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum UiLocale {
    #[default]
    Ja,
    En,
    ZhHans,
    Ko,
}

/// Primary script priority mode governing CJK Han-unification and Hangul/Latin
/// fallback ordering in `egui::FontDefinitions`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LocaleFontScript {
    LatinCyrillic,
    Japanese,
    SimplifiedChinese,
    Korean,
}

impl UiLocale {
    pub const ALL: &'static [UiLocale] = &[
        UiLocale::Ja,
        UiLocale::En,
        UiLocale::ZhHans,
        UiLocale::Ko,
    ];

    pub const fn code(self) -> &'static str {
        match self {
            Self::Ja => "ja",
            Self::En => "en",
            Self::ZhHans => "zh-Hans",
            Self::Ko => "ko",
        }
    }

    pub const fn primary_font_script(self) -> LocaleFontScript {
        match self {
            Self::Ja => LocaleFontScript::Japanese,
            Self::En => LocaleFontScript::LatinCyrillic,
            Self::ZhHans => LocaleFontScript::SimplifiedChinese,
            Self::Ko => LocaleFontScript::Korean,
        }
    }

    /// Self-identifying autonym displayed in the language selector regardless of active UI locale.
    pub const fn endonym(self) -> &'static str {
        match self {
            Self::Ja => "日本語",
            Self::En => "English",
            Self::ZhHans => "简体中文",
            Self::Ko => "한국어",
        }
    }

    /// Parses persisted `config.json` `app_language` codes lossily:
    /// - `"en"`, `"en-*"`, `"en_*"` -> `UiLocale::En`
    /// - `"ko"`, `"ko-*"`, `"ko_*"` -> `UiLocale::Ko`
    /// - `"zh"` (bare) or `"zh-*"` with `"hans"`/`"cn"`/`"sg"`/`"chs"` (and without Traditional subtags) -> `UiLocale::ZhHans`
    /// - `"ja"`, Traditional Chinese (`"zh-TW"`, `"zh-Hant"`, etc.), or any unrecognized value -> `UiLocale::Ja`.
    pub fn from_code_lossy(raw: &str) -> Self {
        let trimmed = raw.trim_ascii();
        if trimmed.is_empty() {
            return Self::Ja;
        }
        let mut subtags = trimmed.split(['-', '_']);
        let Some(primary) = subtags.next() else {
            return Self::Ja;
        };
        if primary.eq_ignore_ascii_case("en") {
            return Self::En;
        }
        if primary.eq_ignore_ascii_case("ko") {
            return Self::Ko;
        }
        if primary.eq_ignore_ascii_case("zh") {
            let mut saw_rest = false;
            let mut has_simplified = false;
            let mut has_traditional = false;
            for sub in subtags {
                saw_rest = true;
                if sub.eq_ignore_ascii_case("hans")
                    || sub.eq_ignore_ascii_case("cn")
                    || sub.eq_ignore_ascii_case("sg")
                    || sub.eq_ignore_ascii_case("chs")
                {
                    has_simplified = true;
                }
                if sub.eq_ignore_ascii_case("hant")
                    || sub.eq_ignore_ascii_case("tw")
                    || sub.eq_ignore_ascii_case("hk")
                    || sub.eq_ignore_ascii_case("mo")
                    || sub.eq_ignore_ascii_case("cht")
                {
                    has_traditional = true;
                }
            }
            if !has_traditional && (!saw_rest || has_simplified) {
                return Self::ZhHans;
            }
            return Self::Ja;
        }
        Self::Ja
    }
}

impl Serialize for UiLocale {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(self.code())
    }
}

struct UiLocaleVisitor;

impl<'de> Visitor<'de> for UiLocaleVisitor {
    type Value = UiLocale;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a UI locale code string (e.g. \"ja\", \"en\", \"zh-Hans\", or \"ko\")")
    }

    fn visit_str<E>(self, v: &str) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(UiLocale::from_code_lossy(v))
    }

    fn visit_string<E>(self, v: String) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(UiLocale::from_code_lossy(&v))
    }
}

impl<'de> Deserialize<'de> for UiLocale {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_str(UiLocaleVisitor)
    }
}

/// Type-safe OCR capture/edit origin replacing raw Japanese `source_label` strings
/// across worker channels, session history cards, and one-shot OCR views.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OcrSourceKind {
    TrayMenu,
    GlobalHotkey,
    InputPaneButton,
    ClipboardImage,
    ManualEdit,
}

impl From<OcrTriggerSource> for OcrSourceKind {
    fn from(src: OcrTriggerSource) -> Self {
        match src {
            OcrTriggerSource::TrayMenu => Self::TrayMenu,
            OcrTriggerSource::GlobalHotkey => Self::GlobalHotkey,
            OcrTriggerSource::InputPaneButton => Self::InputPaneButton,
        }
    }
}

impl OcrSourceKind {
    pub const fn label(self, locale: UiLocale) -> &'static str {
        match locale {
            UiLocale::Ja => match self {
                Self::TrayMenu => "トレイメニュー",
                Self::GlobalHotkey => "ホットキー",
                Self::InputPaneButton => "入力ペインOCRボタン",
                Self::ClipboardImage => "クリップボード画像",
                Self::ManualEdit => "手動編集",
            },
            UiLocale::En => match self {
                Self::TrayMenu => "Tray Menu",
                Self::GlobalHotkey => "Hotkey",
                Self::InputPaneButton => "Input OCR Button",
                Self::ClipboardImage => "Clipboard Image",
                Self::ManualEdit => "Manual Edit",
            },
            UiLocale::ZhHans => match self {
                Self::TrayMenu => "托盘菜单",
                Self::GlobalHotkey => "快捷键",
                Self::InputPaneButton => "输入栏 OCR 按钮",
                Self::ClipboardImage => "剪贴板图像",
                Self::ManualEdit => "手动编辑",
            },
            UiLocale::Ko => match self {
                Self::TrayMenu => "트레이 메뉴",
                Self::GlobalHotkey => "단축키",
                Self::InputPaneButton => "입력창 OCR 버튼",
                Self::ClipboardImage => "클립보드 이미지",
                Self::ManualEdit => "수동 편집",
            },
        }
    }
}

/// Pure BCP-47 / Windows locale tag resolver used for first-launch OS display language
/// initialization (`config.json` absent on disk).
pub fn resolve_os_locale_tag(raw: &str) -> UiLocale {
    let trimmed = raw.trim_ascii();
    if trimmed.is_empty() {
        return UiLocale::En;
    }
    let mut subtags = trimmed.split(['-', '_']);
    let Some(primary) = subtags.next() else {
        return UiLocale::En;
    };
    if primary.eq_ignore_ascii_case("ja") {
        return UiLocale::Ja;
    }
    if primary.eq_ignore_ascii_case("ko") {
        return UiLocale::Ko;
    }
    if primary.eq_ignore_ascii_case("zh") {
        let mut saw_rest = false;
        let mut has_simplified = false;
        let mut has_traditional = false;
        for sub in subtags {
            saw_rest = true;
            if sub.eq_ignore_ascii_case("tw")
                || sub.eq_ignore_ascii_case("hk")
                || sub.eq_ignore_ascii_case("mo")
                || sub.eq_ignore_ascii_case("hant")
                || sub.eq_ignore_ascii_case("cht")
            {
                has_traditional = true;
            }
            if sub.eq_ignore_ascii_case("cn")
                || sub.eq_ignore_ascii_case("sg")
                || sub.eq_ignore_ascii_case("hans")
                || sub.eq_ignore_ascii_case("chs")
            {
                has_simplified = true;
            }
        }
        if has_traditional {
            return UiLocale::En;
        }
        if !saw_rest || has_simplified {
            return UiLocale::ZhHans;
        }
        return UiLocale::En;
    }
    UiLocale::En
}

/// Detects the active Windows user preferred UI display language on first launch.
pub fn detect_os_ui_locale() -> UiLocale {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Globalization::{
            GetUserDefaultLocaleName, GetUserPreferredUILanguages, MUI_LANGUAGE_NAME,
        };

        let mut num_langs: u32 = 0;
        let mut cch_buf: u32 = 0;
        // SAFETY: Passing null buffer pointer with 0 length queries required UTF-16 buffer length.
        let res = unsafe {
            GetUserPreferredUILanguages(
                MUI_LANGUAGE_NAME,
                &mut num_langs,
                std::ptr::null_mut(),
                &mut cch_buf,
            )
        };
        if res != 0 && cch_buf > 0 && cch_buf <= 4096 {
            let mut buf = vec![0u16; cch_buf as usize];
            let mut fetched_langs: u32 = 0;
            let mut fetched_cch: u32 = cch_buf;
            // SAFETY: `buf` is allocated with `fetched_cch` writable `u16` elements.
            let res2 = unsafe {
                GetUserPreferredUILanguages(
                    MUI_LANGUAGE_NAME,
                    &mut fetched_langs,
                    buf.as_mut_ptr(),
                    &mut fetched_cch,
                )
            };
            if res2 != 0 && fetched_langs > 0 {
                let usable_len = (fetched_cch as usize).min(buf.len());
                let slice = &buf[..usable_len];
                let first_nul = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
                let first_tag = String::from_utf16_lossy(&slice[..first_nul]);
                if !first_tag.trim_ascii().is_empty() {
                    return resolve_os_locale_tag(&first_tag);
                }
            }
        }

        let mut locale_buf = [0u16; 85];
        // SAFETY: `locale_buf` provides 85 writable `u16` elements (`LOCALE_NAME_MAX_LENGTH`).
        let len = unsafe {
            GetUserDefaultLocaleName(locale_buf.as_mut_ptr(), locale_buf.len() as i32)
        };
        if len > 0 {
            let max_len = (len as usize).min(locale_buf.len());
            let slice = &locale_buf[..max_len];
            let first_nul = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
            let tag = String::from_utf16_lossy(&slice[..first_nul]);
            if !tag.trim_ascii().is_empty() {
                return resolve_os_locale_tag(&tag);
            }
        }

        UiLocale::En
    }
    #[cfg(not(windows))]
    {
        UiLocale::En
    }
}

/// Maps persisted `FONT_CANDIDATES` keys (and `"auto"`) to localized display names without
/// mutating the canonical `AppConfig::font_family` key stored in `config.json`.
pub fn font_family_display_name(font_key: &str, locale: UiLocale) -> &str {
    if font_key.eq_ignore_ascii_case("auto") {
        return match locale {
            UiLocale::Ja => "自動 (表示言語)",
            UiLocale::En => "Auto (UI Language)",
            UiLocale::ZhHans => "自动 (显示语言)",
            UiLocale::Ko => "자동 (표시 언어)",
        };
    }
    match locale {
        UiLocale::Ja => font_key,
        UiLocale::En => match font_key {
            "メイリオ" => "Meiryo",
            "BIZ UDゴシック" => "BIZ UDGothic",
            "游ゴシック Medium" => "Yu Gothic Medium",
            "MS ゴシック" => "MS Gothic",
            other => other,
        },
        UiLocale::ZhHans => match font_key {
            "Microsoft YaHei" => "微软雅黑",
            "メイリオ" => "Meiryo",
            "BIZ UDゴシック" => "BIZ UDGothic",
            "游ゴシック Medium" => "Yu Gothic Medium",
            "MS ゴシック" => "MS Gothic",
            other => other,
        },
        UiLocale::Ko => match font_key {
            "Malgun Gothic" => "맑은 고딕",
            "メイリオ" => "Meiryo",
            "BIZ UDゴシック" => "BIZ UDGothic",
            "游ゴシック Medium" => "Yu Gothic Medium",
            "MS ゴシック" => "MS Gothic",
            other => other,
        },
    }
}

pub const fn unassigned_hotkey_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "未設定",
        UiLocale::En => "Unassigned",
        UiLocale::ZhHans => "未设置",
        UiLocale::Ko => "미설정",
    }
}

// ============================================================================
// Startup, Chrome, Toolbar & Bottom Status Bar
// ============================================================================

pub const fn startup_status_ocr_only(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCRのみモード（ローカル抽出・API消費なし）",
        UiLocale::En => "OCR-Only Mode (local extraction, 0 API chars used)",
        UiLocale::ZhHans => "仅 OCR 模式（本地提取，不消耗 API 字符）",
        UiLocale::Ko => "OCR 전용 모드 (로컬 추출, API 글자 소모 없음)",
    }
}

pub const fn startup_status_ready_with_key(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "準備完了（Azure Translator v3.0 / Windows資格情報マネージャー連携済み）",
        UiLocale::En => "Ready (Azure Translator v3.0 / Windows Credential Manager linked)",
        UiLocale::ZhHans => "就绪（Azure Translator v3.0 / 已连接 Windows 凭据管理器）",
        UiLocale::Ko => "준비 완료 (Azure Translator v3.0 / Windows 자격 증명 관리자 연동됨)",
    }
}

pub const fn startup_status_no_api_key(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "APIキー未設定（設定から登録、または「OCRのみ」で利用可能）",
        UiLocale::En => "API key not set (configure in Settings or use \"OCR Only\" mode)",
        UiLocale::ZhHans => "未设置 API 密钥（请在设置中配置，或使用“仅 OCR”模式）",
        UiLocale::Ko => "API 키 미설정 (설정에서 등록하거나 \"OCR 전용\" 모드로 사용 가능)",
    }
}

pub fn format_bottom_quota_indicator(
    period_utc_ym: &str,
    used_chars: u64,
    pct: f64,
    locale: UiLocale,
) -> String {
    let used_fmt = format_chars_with_commas(used_chars);
    match locale {
        UiLocale::Ja => {
            format!("F0 月次消費 ({period_utc_ym} UTC): {used_fmt} / 2,000,000 文字 ({pct:.2}%)")
        }
        UiLocale::En => {
            format!(
                "F0 Monthly Quota ({period_utc_ym} UTC): {used_fmt} / 2,000,000 chars ({pct:.2}%)"
            )
        }
        UiLocale::ZhHans => {
            format!("F0 月度配额 ({period_utc_ym} UTC): {used_fmt} / 2,000,000 字符 ({pct:.2}%)")
        }
        UiLocale::Ko => {
            format!("F0 월간 쿼터 ({period_utc_ym} UTC): {used_fmt} / 2,000,000자 ({pct:.2}%)")
        }
    }
}

pub fn format_source_lang_tooltip(lang_name: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("翻訳元言語: {lang_name}"),
        UiLocale::En => format!("Source language: {lang_name}"),
        UiLocale::ZhHans => format!("源语言: {lang_name}"),
        UiLocale::Ko => format!("원본 언어: {lang_name}"),
    }
}

pub fn format_target_lang_tooltip(lang_name: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("翻訳先言語: {lang_name}"),
        UiLocale::En => format!("Target language: {lang_name}"),
        UiLocale::ZhHans => format!("目标语言: {lang_name}"),
        UiLocale::Ko => format!("대상 언어: {lang_name}"),
    }
}

pub fn format_swap_direction_tooltip(
    next_src_name: &str,
    next_tgt_name: &str,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => {
            format!("翻訳方向を入れ替え（{next_src_name} → {next_tgt_name} に切替）")
        }
        UiLocale::En => format!("Swap direction (switch to {next_src_name} → {next_tgt_name})"),
        UiLocale::ZhHans => format!("互换翻译方向（切换为 {next_src_name} → {next_tgt_name}）"),
        UiLocale::Ko => format!("번역 방향 전환 ({next_src_name} → {next_tgt_name}(으)로 전환)"),
    }
}

pub const fn split_lr_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "左右分割 (ワイド) — 長文の入力・対訳比較向け",
        UiLocale::En => "Left/Right split (Wide) — suited for long text & side-by-side reading",
        UiLocale::ZhHans => "左右分栏 (宽屏) — 适合长文输入与双语对照阅读",
        UiLocale::Ko => "좌우 분할 (와이드) — 긴 문장 입력 및 대조 읽기용",
    }
}

pub const fn split_tb_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "上下分割 (コンパクト) — 単語・短文の辞書引き向け",
        UiLocale::En => "Top/Bottom split (Compact) — suited for word & short-phrase lookup",
        UiLocale::ZhHans => "上下分栏 (紧凑) — 适合单词与短语词典查询",
        UiLocale::Ko => "상하 분할 (컴팩트) — 단어 및 짧은 구문 사전 검색용",
    }
}

pub fn format_split_ratio_reset_tooltip(
    first_pct: i32,
    second_pct: i32,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => {
            format!("現在の分割比率 {first_pct}:{second_pct} — クリックで 50:50 にリセット")
        }
        UiLocale::En => {
            format!("Current split ratio {first_pct}:{second_pct} — click to reset to 50:50")
        }
        UiLocale::ZhHans => {
            format!("当前分栏比例 {first_pct}:{second_pct} — 点击重置为 50:50")
        }
        UiLocale::Ko => {
            format!("현재 분할 비율 {first_pct}:{second_pct} — 클릭하여 50:50으로 초기화")
        }
    }
}

pub fn format_auto_resize_tooltip(enabled: bool, locale: UiLocale) -> String {
    let state = if enabled { "ON" } else { "OFF" };
    match locale {
        UiLocale::Ja => format!("切替時に窓幅も連動: {state}"),
        UiLocale::En => format!("Sync window width on split: {state}"),
        UiLocale::ZhHans => format!("切换分栏时同步窗口宽度: {state}"),
        UiLocale::Ko => format!("분할 전환 시 창 너비 연동: {state}"),
    }
}

pub fn format_query_mode_button_tooltip(
    mode_label: &str,
    mode_tooltip: &str,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("翻訳・辞書モード: {mode_label}\n{mode_tooltip}"),
        UiLocale::En => format!("Translation / Dictionary mode: {mode_label}\n{mode_tooltip}"),
        UiLocale::ZhHans => format!("翻译 / 词典模式: {mode_label}\n{mode_tooltip}"),
        UiLocale::Ko => format!("번역 / 사전 모드: {mode_label}\n{mode_tooltip}"),
    }
}

pub fn format_pair_lock_tooltip(
    locked: bool,
    base_target_name: &str,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => {
            if locked {
                "言語ペア固定: オン（ウィンドウを閉じても翻訳元・翻訳先を保持します）".to_string()
            } else {
                "言語ペア固定: オフ（ウィンドウを閉じると「自動 → アプリ設定言語」に戻ります）"
                    .to_string()
            }
        }
        UiLocale::En => {
            if locked {
                "Lock language pair: ON (preserves source & target languages on close)".to_string()
            } else {
                format!(
                    "Lock language pair: OFF (resets to \"Auto Detect → {base_target_name}\" on close)"
                )
            }
        }
        UiLocale::ZhHans => {
            if locked {
                "锁定语言对: 开启（关闭窗口后仍保留源语言与目标语言）".to_string()
            } else {
                format!("锁定语言对: 关闭（关闭窗口时重置为“自动检测 → {base_target_name}”）")
            }
        }
        UiLocale::Ko => {
            if locked {
                "언어 쌍 고정: 켜짐 (창을 닫아도 원본 및 대상 언어를 유지합니다)".to_string()
            } else {
                format!(
                    "언어 쌍 고정: 꺼짐 (창을 닫으면 \"자동 감지 → {base_target_name}\"(으)로 초기화)"
                )
            }
        }
    }
}

pub const fn settings_gear_tooltip(
    has_saved_api_key: bool,
    ocr_only_mode: bool,
    locale: UiLocale,
) -> &'static str {
    match locale {
        UiLocale::Ja => {
            if has_saved_api_key {
                "設定 (外観・常駐・ホットキー・OCR・Azure APIキー・月次クォータ)"
            } else if ocr_only_mode {
                "設定 (外観・常駐・ホットキー・OCR・Azure APIキー・月次クォータ) — OCRのみモード中"
            } else {
                "設定 (外観・常駐・ホットキー・OCR・Azure APIキー・月次クォータ) — APIキー未設定"
            }
        }
        UiLocale::En => {
            if has_saved_api_key {
                "Settings (Appearance, Tray, Hotkeys, OCR, Azure API Key & Quota)"
            } else if ocr_only_mode {
                "Settings (Appearance, Tray, Hotkeys, OCR, Azure API Key & Quota) — OCR-Only Mode"
            } else {
                "Settings (Appearance, Tray, Hotkeys, OCR, Azure API Key & Quota) — API Key Not Set"
            }
        }
        UiLocale::ZhHans => {
            if has_saved_api_key {
                "设置（外观、系统托盘、快捷键、OCR、Azure API 密钥与月度配额）"
            } else if ocr_only_mode {
                "设置（外观、系统托盘、快捷键、OCR、Azure API 密钥与月度配额）— 仅 OCR 模式"
            } else {
                "设置（外观、系统托盘、快捷键、OCR、Azure API 密钥与月度配额）— 未设置 API 密钥"
            }
        }
        UiLocale::Ko => {
            if has_saved_api_key {
                "설정 (외관, 시스템 트레이, 단축키, OCR, Azure API 키 및 월간 쿼터)"
            } else if ocr_only_mode {
                "설정 (외관, 시스템 트레이, 단축키, OCR, Azure API 키 및 월간 쿼터) — OCR 전용 모드"
            } else {
                "설정 (외관, 시스템 트레이, 단축키, OCR, Azure API 키 및 월간 쿼터) — API 키 미설정"
            }
        }
    }
}

pub fn format_always_on_top_tooltip(always_on_top: bool, locale: UiLocale) -> String {
    let state = if always_on_top { "ON" } else { "OFF" };
    match locale {
        UiLocale::Ja => format!("最前面固定: {state}"),
        UiLocale::En => format!("Always on top: {state}"),
        UiLocale::ZhHans => format!("窗口置顶: {state}"),
        UiLocale::Ko => format!("항상 위: {state}"),
    }
}

pub const fn theme_toggle_tooltip(dark_mode: bool, locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => {
            if dark_mode {
                "テーマ切替: 現在 Dark (クリックで Light)"
            } else {
                "テーマ切替: 現在 Light (クリックで Dark)"
            }
        }
        UiLocale::En => {
            if dark_mode {
                "Switch theme: Dark (click for Light)"
            } else {
                "Switch theme: Light (click for Dark)"
            }
        }
        UiLocale::ZhHans => {
            if dark_mode {
                "切换主题: 当前 Dark（点击切换为 Light）"
            } else {
                "切换主题: 当前 Light（点击切换为 Dark）"
            }
        }
        UiLocale::Ko => {
            if dark_mode {
                "테마 전환: 현재 Dark (클릭하여 Light로 전환)"
            } else {
                "테마 전환: 현재 Light (클릭하여 Dark로 전환)"
            }
        }
    }
}

// ============================================================================
// Input Pane
// ============================================================================

pub const fn input_pane_header(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "入力",
        UiLocale::En => "Input",
        UiLocale::ZhHans => "输入",
        UiLocale::Ko => "입력",
    }
}

pub fn format_input_char_count(char_count: usize, locale: UiLocale) -> String {
    let fmt_n = format_chars_with_commas(char_count as u64);
    match locale {
        UiLocale::Ja => format!("{fmt_n} 文字"),
        UiLocale::En => format!("{fmt_n} chars"),
        UiLocale::ZhHans => format!("{fmt_n} 字符"),
        UiLocale::Ko => format!("{fmt_n}자"),
    }
}

pub const fn clear_input_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "入力をクリア",
        UiLocale::En => "Clear input",
        UiLocale::ZhHans => "清空输入",
        UiLocale::Ko => "입력 지우기",
    }
}

pub fn format_ocr_viewfinder_tooltip(
    ocr_in_flight: bool,
    active_hotkey_display: Option<&str>,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => {
            if ocr_in_flight {
                "OCR認識を実行中...".to_string()
            } else if let Some(hk) = active_hotkey_display {
                format!(
                    "範囲OCR取込 ({hk}) — 左クリック: 切り取り / 右クリック: ディレイ切り取り / Ctrl+V: 画像貼付OCR"
                )
            } else {
                "範囲OCR取込 (左クリック: 切り取り / 右クリック: ディレイ切り取り / Ctrl+V: 画像貼付OCR)"
                    .to_string()
            }
        }
        UiLocale::En => {
            if ocr_in_flight {
                "Running OCR...".to_string()
            } else if let Some(hk) = active_hotkey_display {
                format!(
                    "Capture Region OCR ({hk}) — Left-click: Capture / Right-click: Delayed Capture / Ctrl+V: Paste Image OCR"
                )
            } else {
                "Capture Region OCR — Left-click: Capture / Right-click: Delayed Capture / Ctrl+V: Paste Image OCR"
                    .to_string()
            }
        }
        UiLocale::ZhHans => {
            if ocr_in_flight {
                "正在执行 OCR 识别...".to_string()
            } else if let Some(hk) = active_hotkey_display {
                format!(
                    "区域截图 OCR ({hk}) — 左键: 立即截图 / 右键: 延迟截图 / Ctrl+V: 粘贴图像 OCR"
                )
            } else {
                "区域截图 OCR — 左键: 立即截图 / 右键: 延迟截图 / Ctrl+V: 粘贴图像 OCR"
                    .to_string()
            }
        }
        UiLocale::Ko => {
            if ocr_in_flight {
                "OCR 인식 실행 중...".to_string()
            } else if let Some(hk) = active_hotkey_display {
                format!(
                    "영역 캡처 OCR ({hk}) — 좌클릭: 즉시 캡처 / 우클릭: 지연 캡처 / Ctrl+V: 이미지 붙여넣기 OCR"
                )
            } else {
                "영역 캡처 OCR — 좌클릭: 즉시 캡처 / 우클릭: 지연 캡처 / Ctrl+V: 이미지 붙여넣기 OCR"
                    .to_string()
            }
        }
    }
}

pub const fn ocr_context_capture_now(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "切り取り (即時)",
        UiLocale::En => "Capture Now",
        UiLocale::ZhHans => "立即截图",
        UiLocale::Ko => "즉시 캡처",
    }
}

pub fn format_ocr_capture_delayed(delay_secs: u32, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("{delay_secs}秒後切り取り"),
        UiLocale::En => format!("Capture in {delay_secs}s"),
        UiLocale::ZhHans => format!("{delay_secs}秒后截图"),
        UiLocale::Ko => format!("{delay_secs}초 후 캡처"),
    }
}

pub const fn ocr_combo_unloaded_short_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCR未導入",
        UiLocale::En => "No OCR",
        UiLocale::ZhHans => "未加载",
        UiLocale::Ko => "미로드",
    }
}

pub fn format_active_ocr_model_tooltip(display_name: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("使用中のOCRモデル: {display_name}"),
        UiLocale::En => format!("Active OCR model: {display_name}"),
        UiLocale::ZhHans => format!("当前 OCR 模型: {display_name}"),
        UiLocale::Ko => format!("사용 중인 OCR 모델: {display_name}"),
    }
}

pub const fn unloaded_ocr_model_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCRモデル未導入 — クリックして設定からモデルを入手",
        UiLocale::En => "No OCR model installed — click to download in Settings",
        UiLocale::ZhHans => "未安装 OCR 模型 — 点击前往设置下载模型",
        UiLocale::Ko => "OCR 모델 미설치 — 클릭하여 설정에서 모델 다운로드",
    }
}

pub const fn ocr_combo_get_models_btn(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "モデルを入手 (設定を開く)...",
        UiLocale::En => "Get OCR Models (Settings)...",
        UiLocale::ZhHans => "获取 OCR 模型 (打开设置)...",
        UiLocale::Ko => "OCR 모델 받기 (설정 열기)...",
    }
}

pub const fn ocr_combo_manage_models_btn(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "モデル追加・管理...",
        UiLocale::En => "Manage OCR Models...",
        UiLocale::ZhHans => "添加与管理 OCR 模型...",
        UiLocale::Ko => "OCR 모델 추가·관리...",
    }
}

pub const fn enter_to_submit_tooltip(enter_to_submit: bool, locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => {
            if enter_to_submit {
                "Enterで実行 (Shift+Enterで改行): ON (クリックでOFF)"
            } else {
                "Enterで実行: OFF — Ctrl+Enterのみで実行 (クリックでON)"
            }
        }
        UiLocale::En => {
            if enter_to_submit {
                "Press Enter to run (Shift+Enter for newline): ON (click to turn OFF)"
            } else {
                "Press Enter to run: OFF — Ctrl+Enter only (click to turn ON)"
            }
        }
        UiLocale::ZhHans => {
            if enter_to_submit {
                "按 Enter 执行 (Shift+Enter 换行): ON（点击关闭）"
            } else {
                "按 Enter 执行: OFF — 仅 Ctrl+Enter 执行（点击开启）"
            }
        }
        UiLocale::Ko => {
            if enter_to_submit {
                "Enter로 실행 (Shift+Enter 줄바꿈): ON (클릭하여 끄기)"
            } else {
                "Enter로 실행: OFF — Ctrl+Enter로만 실행 (클릭하여 켜기)"
            }
        }
    }
}

pub const fn play_execute_tooltip(
    ocr_only_replace_armed: bool,
    ocr_only_mode: bool,
    in_flight: bool,
    locale: UiLocale,
) -> &'static str {
    match locale {
        UiLocale::Ja => {
            if ocr_only_replace_armed {
                "編集したテキストで選択中の履歴ロウを上書き確定（Ctrl+Enter）"
            } else if ocr_only_mode {
                "OCRのみモード有効中（翻訳を実行するには「OCRのみ」をオフにしてください）"
            } else if in_flight {
                "API通信中..."
            } else {
                "翻訳 / 辞書引き実行 (Ctrl+Enter)"
            }
        }
        UiLocale::En => {
            if ocr_only_replace_armed {
                "Overwrite selected history row with edited text (Ctrl+Enter)"
            } else if ocr_only_mode {
                "OCR-Only mode active (turn off \"OCR Only\" to translate)"
            } else if in_flight {
                "Querying Azure API..."
            } else {
                "Translate / Lookup Dictionary (Ctrl+Enter)"
            }
        }
        UiLocale::ZhHans => {
            if ocr_only_replace_armed {
                "用编辑后的文本覆盖所选历史记录行 (Ctrl+Enter)"
            } else if ocr_only_mode {
                "仅 OCR 模式已开启（如需翻译请先关闭“仅 OCR”）"
            } else if in_flight {
                "正在请求 Azure API..."
            } else {
                "执行翻译 / 词典查询 (Ctrl+Enter)"
            }
        }
        UiLocale::Ko => {
            if ocr_only_replace_armed {
                "편집한 텍스트로 선택한 기록 행 덮어쓰기 (Ctrl+Enter)"
            } else if ocr_only_mode {
                "OCR 전용 모드 활성화됨 (번역하려면 \"OCR 전용\"을 끄세요)"
            } else if in_flight {
                "Azure API 요청 중..."
            } else {
                "번역 / 사전 검색 실행 (Ctrl+Enter)"
            }
        }
    }
}

pub const fn ocr_only_pill_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCRのみ",
        UiLocale::En => "OCR Only",
        UiLocale::ZhHans => "仅 OCR",
        UiLocale::Ko => "OCR 전용",
    }
}

pub const fn ocr_only_pill_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => {
            "翻訳オフ（OCR抽出テキストのみを出力・履歴へ記録します。APIキー不要・文字数消費なし）"
        }
        UiLocale::En => {
            "Translation OFF (outputs & logs extracted OCR text only; no API key or quota used)"
        }
        UiLocale::ZhHans => {
            "关闭翻译（仅输出并记录 OCR 提取文本；无需 API 密钥，不消耗字符配额）"
        }
        UiLocale::Ko => {
            "번역 끄기 (OCR 추출 텍스트만 출력·기록하며 API 키 및 쿼터를 사용하지 않음)"
        }
    }
}

pub const fn status_ocr_only_toggled(enabled: bool, locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => {
            if enabled {
                "OCRのみモードを有効にしました（翻訳オフ）"
            } else {
                "OCRのみモードを解除しました"
            }
        }
        UiLocale::En => {
            if enabled {
                "OCR-Only mode enabled (translation off)"
            } else {
                "OCR-Only mode disabled"
            }
        }
        UiLocale::ZhHans => {
            if enabled {
                "已开启仅 OCR 模式（翻译关闭）"
            } else {
                "已关闭仅 OCR 模式"
            }
        }
        UiLocale::Ko => {
            if enabled {
                "OCR 전용 모드를 켰습니다 (번역 꺼짐)"
            } else {
                "OCR 전용 모드를 껐습니다"
            }
        }
    }
}

pub const fn input_multiline_placeholder(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => {
            "翻訳または辞書引きしたいテキストを入力...\n・単語/熟語 (1〜3語 or 短語): 自動で二言語辞書引き（該当なしなら対訳へ自動フォールバック）\n・文章 / 複数文: 文単位カード対訳表示（部分範囲選択・右クリック単語辞書引き対応）"
        }
        UiLocale::En => {
            "Enter text to translate or look up...\n• Word / short phrase (1–3 words): automatic bilingual dictionary lookup (falls back to sentence translation if not found)\n• Sentence / paragraph: sentence-by-sentence bilingual cards (supports partial text selection & right-click word lookup)"
        }
        UiLocale::ZhHans => {
            "输入要翻译或查询词典的文本...\n• 单词 / 短语（1–3 个词）：自动查询双语词典（无匹配时自动回退至整句翻译）\n• 句子 / 段落：按句生成双语对照卡片（支持鼠标局部拖选与右键查词）"
        }
        UiLocale::Ko => {
            "번역하거나 사전을 검색할 텍스트를 입력하세요...\n• 단어 / 짧은 구문 (1~3단어): 자동 이중 언어 사전 검색 (결과가 없으면 문장 번역으로 자동 전환)\n• 문장 / 단락: 문장 단위 대조 카드 표시 (부분 드래그 선택 및 우클릭 단어 사전 검색 지원)"
        }
    }
}

// ============================================================================
// Output Control Bar, Badges, Result Cards, Dictionary & History UI
// ============================================================================

pub const fn copied_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "コピーしました",
        UiLocale::En => "Copied",
        UiLocale::ZhHans => "已复制",
        UiLocale::Ko => "복사됨",
    }
}

pub const fn copy_all_translations_badge_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "全訳",
        UiLocale::En => "All",
        UiLocale::ZhHans => "全部",
        UiLocale::Ko => "전체",
    }
}

pub const fn copy_all_translations_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "全カードの日本語訳をまとめてコピー",
        UiLocale::En => "Copy all translated sentences",
        UiLocale::ZhHans => "复制全部译文句子",
        UiLocale::Ko => "모든 번역 문장 한꺼번에 복사",
    }
}

pub const fn copy_bulk_badge_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "全文",
        UiLocale::En => "All",
        UiLocale::ZhHans => "全部",
        UiLocale::Ko => "전체",
    }
}

pub const fn retranslate_badge_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "文章訳",
        UiLocale::En => "Translate",
        UiLocale::ZhHans => "整句译",
        UiLocale::Ko => "문장 번역",
    }
}

pub const fn retranslate_badge_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "辞書引きではなく通常の文章翻訳 (/translate) として再取得",
        UiLocale::En => {
            "Re-run as full sentence translation (/translate) instead of dictionary lookup"
        }
        UiLocale::ZhHans => "按完整句子翻译 (/translate) 重新获取，而非词典查询",
        UiLocale::Ko => "사전 검색 대신 일반 문장 번역 (/translate)으로 다시 실행",
    }
}

pub const fn examples_badge_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "例文",
        UiLocale::En => "Examples",
        UiLocale::ZhHans => "例句",
        UiLocale::Ko => "예문",
    }
}

pub const fn examples_badge_tooltip(
    has_examples: bool,
    loading: bool,
    expanded: bool,
    locale: UiLocale,
) -> &'static str {
    match locale {
        UiLocale::Ja => {
            if !has_examples {
                "この訳語には利用可能な例文がありません"
            } else if loading {
                "例文を取得中..."
            } else if expanded {
                "例文を閉じる"
            } else {
                "使用例文を展開 (/dictionary/examples)"
            }
        }
        UiLocale::En => {
            if !has_examples {
                "No examples available for this entry"
            } else if loading {
                "Loading examples..."
            } else if expanded {
                "Hide examples"
            } else {
                "Show usage examples (/dictionary/examples)"
            }
        }
        UiLocale::ZhHans => {
            if !has_examples {
                "此词条暂无可用例句"
            } else if loading {
                "正在获取例句..."
            } else if expanded {
                "收起例句"
            } else {
                "展开用法例句 (/dictionary/examples)"
            }
        }
        UiLocale::Ko => {
            if !has_examples {
                "이 항목에는 사용 가능한 예문이 없습니다"
            } else if loading {
                "예문 불러오는 중..."
            } else if expanded {
                "예문 접기"
            } else {
                "사용 예문 펼치기 (/dictionary/examples)"
            }
        }
    }
}

pub const fn history_undo_btn_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "元に戻す",
        UiLocale::En => "Undo",
        UiLocale::ZhHans => "撤销",
        UiLocale::Ko => "실행 취소",
    }
}

pub fn format_history_retain_tooltip_locale(
    active: bool,
    entry_count: usize,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => {
            if active {
                format!(
                    "履歴保持: オン（現在 {entry_count} 件）\n翻訳・辞書引き・OCR抽出の結果を消さずに時系列で積み重ねます。"
                )
            } else {
                "履歴保持: オフ\nオンにすると翻訳・辞書引き・OCR抽出の結果を時系列リストとして保持します。"
                    .to_string()
            }
        }
        UiLocale::En => {
            if active {
                format!(
                    "Retain History: ON ({entry_count} entries)\nAccumulates translations, dictionary lookups, and OCR extractions in chronological order."
                )
            } else {
                "Retain History: OFF\nTurn on to keep translations, dictionary lookups, and OCR results as a chronological list."
                    .to_string()
            }
        }
        UiLocale::ZhHans => {
            if active {
                format!(
                    "保留历史记录: 开启（当前 {entry_count} 条）\n按时间顺序累积保留翻译、词典查询与 OCR 提取结果。"
                )
            } else {
                "保留历史记录: 关闭\n开启后将按时间顺序保留翻译、词典查询与 OCR 提取结果。"
                    .to_string()
            }
        }
        UiLocale::Ko => {
            if active {
                format!(
                    "기록 유지: 켜짐 (현재 {entry_count}건)\n번역, 사전 검색, OCR 추출 결과를 지우지 않고 시간순으로 누적합니다."
                )
            } else {
                "기록 유지: 꺼짐\n켜면 번역, 사전 검색, OCR 추출 결과를 시간순 목록으로 유지합니다."
                    .to_string()
            }
        }
    }
}

pub const fn hide_source_text_tooltip_locale(hidden: bool, locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => {
            if hidden {
                "原文非表示: オン（訳文のみ表示中）\nクリックすると対訳カードの原文を再表示します。"
            } else {
                "原文非表示: オフ（原文＋訳文を表示中）\nクリックすると対訳カードの原文を隠して訳文のみを表示します。"
            }
        }
        UiLocale::En => {
            if hidden {
                "Hide Source Text: ON (showing translations only)\nClick to show source text on translation cards again."
            } else {
                "Hide Source Text: OFF (showing source + translation)\nClick to hide source text and show translations only."
            }
        }
        UiLocale::ZhHans => {
            if hidden {
                "隐藏原文: 开启（仅显示译文）\n点击以重新显示对照卡片中的原文。"
            } else {
                "隐藏原文: 关闭（显示原文 + 译文）\n点击以隐藏原文，仅显示译文。"
            }
        }
        UiLocale::Ko => {
            if hidden {
                "원문 숨기기: 켜짐 (번역문만 표시 중)\n클릭하면 번역 카드에 원문을 다시 표시합니다."
            } else {
                "원문 숨기기: 꺼짐 (원문 + 번역문 표시 중)\n클릭하면 원문을 숨기고 번역문만 표시합니다."
            }
        }
    }
}

pub const fn history_list_edit_tooltip_locale(active: bool, locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => {
            if active {
                "履歴リスト編集: オン\nドラッグで並び替え、やり直し（差し替え）、個別削除ができます。"
            } else {
                "履歴リスト編集: オフ\nオンにすると履歴カードの並び替え・差し替え・個別削除ができます。"
            }
        }
        UiLocale::En => {
            if active {
                "Edit History List: ON\nDrag to reorder, redo (replace in place), or delete individual rows."
            } else {
                "Edit History List: OFF\nTurn on to reorder, replace, or delete history rows."
            }
        }
        UiLocale::ZhHans => {
            if active {
                "编辑历史列表: 开启\n可拖动排序、重新执行（原位替换）或删除单条记录。"
            } else {
                "编辑历史列表: 关闭\n开启后可对历史记录卡片进行排序、替换或删除。"
            }
        }
        UiLocale::Ko => {
            if active {
                "기록 목록 편집: 켜짐\n드래그하여 순서 변경, 다시 실행(제자리 교체) 또는 개별 삭제할 수 있습니다."
            } else {
                "기록 목록 편집: 꺼짐\n켜면 기록 행의 순서 변경, 교체 또는 개별 삭제가 가능합니다."
            }
        }
    }
}

pub const fn clear_output_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "出力と履歴を一括クリア",
        UiLocale::En => "Clear output and history",
        UiLocale::ZhHans => "清空输出与历史记录",
        UiLocale::Ko => "출력 및 기록 모두 지우기",
    }
}

pub const fn status_cleared_all_outputs(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "出力履歴をクリアしました。",
        UiLocale::En => "Cleared output and history.",
        UiLocale::ZhHans => "已清空输出与历史记录。",
        UiLocale::Ko => "출력 및 기록을 지웠습니다.",
    }
}

pub const fn copy_all_history_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "履歴内の全出力テキストを時系列でまとめてコピー",
        UiLocale::En => "Copy all history entries in chronological order",
        UiLocale::ZhHans => "按时间顺序复制全部历史记录内容",
        UiLocale::Ko => "기록의 모든 출력 텍스트를 시간순으로 한꺼번에 복사",
    }
}

pub fn format_status_copied_all_history(count: usize, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("履歴 {count} 件をクリップボードにコピーしました。"),
        UiLocale::En => format!("Copied {count} history entries to clipboard."),
        UiLocale::ZhHans => format!("已将 {count} 条历史记录复制到剪贴板。"),
        UiLocale::Ko => format!("기록 {count}건을 클립보드에 복사했습니다."),
    }
}

pub fn format_status_copied_all_translations(count: usize, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("全訳文（{count}文）をクリップボードにコピーしました。"),
        UiLocale::En => format!("Copied all translations ({count} sentences) to clipboard."),
        UiLocale::ZhHans => format!("已将全部译文（{count} 句）复制到剪贴板。"),
        UiLocale::Ko => format!("전체 번역문({count}문장)을 클립보드에 복사했습니다."),
    }
}

pub const fn copy_bulk_ocr_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCR抽出テキストをまとめてコピー",
        UiLocale::En => "Copy all extracted OCR text",
        UiLocale::ZhHans => "复制全部 OCR 提取文本",
        UiLocale::Ko => "추출된 OCR 텍스트 전체 복사",
    }
}

pub const fn status_copied_bulk_ocr(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCR抽出テキストをクリップボードにコピーしました。",
        UiLocale::En => "Copied extracted OCR text to clipboard.",
        UiLocale::ZhHans => "已将 OCR 提取文本复制到剪贴板。",
        UiLocale::Ko => "추출된 OCR 텍스트를 클립보드에 복사했습니다.",
    }
}

pub const fn copy_dict_summary_bulk_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "辞書引き結果の要約をコピー",
        UiLocale::En => "Copy dictionary summary",
        UiLocale::ZhHans => "复制词典释义摘要",
        UiLocale::Ko => "사전 검색 결과 요약 복사",
    }
}

pub fn format_status_copied_dict_summary_to_clipboard(
    headword: &str,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("「{headword}」の辞書要約をクリップボードにコピーしました。"),
        UiLocale::En => format!("Copied dictionary summary for \"{headword}\" to clipboard."),
        UiLocale::ZhHans => format!("已将“{headword}”的词典摘要复制到剪贴板。"),
        UiLocale::Ko => format!("\"{headword}\"의 사전 요약을 클립보드에 복사했습니다."),
    }
}

pub const fn copy_nothing_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "コピー可能な出力がありません",
        UiLocale::En => "Nothing to copy",
        UiLocale::ZhHans => "暂无可复制的输出内容",
        UiLocale::Ko => "복사할 출력 내용이 없습니다",
    }
}

pub const fn undo_banner_deleted_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "履歴ロウを削除しました",
        UiLocale::En => "History row deleted",
        UiLocale::ZhHans => "已删除历史记录行",
        UiLocale::Ko => "기록 행이 삭제됨",
    }
}

pub const fn undo_banner_dismiss_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "閉じる",
        UiLocale::En => "Close",
        UiLocale::ZhHans => "关闭",
        UiLocale::Ko => "닫기",
    }
}

pub const fn undo_banner_restore_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "直前に削除したロウを元の位置に復元 (Ctrl+Z)",
        UiLocale::En => "Restore deleted row to its original position (Ctrl+Z)",
        UiLocale::ZhHans => "将刚删除的记录行恢复到原位置 (Ctrl+Z)",
        UiLocale::Ko => "방금 삭제한 행을 원래 위치로 복원 (Ctrl+Z)",
    }
}

pub const fn empty_history_retain_title(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => {
            "履歴保持モード有効：翻訳またはOCR切り取りを行うと、ここに時系列で結果が積み重なります。"
        }
        UiLocale::En => {
            "Retain History is active: translations, dictionary lookups, and OCR captures will accumulate here chronologically."
        }
        UiLocale::ZhHans => {
            "保留历史记录已开启：执行翻译、词典查询或 OCR 截图后，结果将按时间顺序累积显示于此。"
        }
        UiLocale::Ko => {
            "기록 유지 활성화됨: 번역, 사전 검색 또는 OCR 캡처 결과가 여기에 시간순으로 누적됩니다."
        }
    }
}

pub const fn empty_history_retain_subtext(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => {
            "古い結果が上、新しい結果が下に自動追加されます。「原文非表示」で訳文のみの読書表示に切り替えられます。"
        }
        UiLocale::En => {
            "Older entries appear at the top and newer ones at the bottom. Use \"Hide Source Text\" for translation-only reading."
        }
        UiLocale::ZhHans => {
            "旧记录在上，新记录自动追加至底部。点击“隐藏原文”可切换为纯译文阅读视图。"
        }
        UiLocale::Ko => {
            "이전 결과는 위에, 새 결과는 아래에 자동으로 추가됩니다. \"원문 숨기기\"로 번역문만 읽기 모드로 전환할 수 있습니다."
        }
    }
}

pub const fn empty_oneshot_title(ocr_only_mode: bool, locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => {
            if ocr_only_mode {
                "OCR抽出テキストがここに表示されます"
            } else {
                "翻訳結果または二言語辞書がここに表示されます"
            }
        }
        UiLocale::En => {
            if ocr_only_mode {
                "Extracted OCR text will appear here"
            } else {
                "Translations or bilingual dictionary results will appear here"
            }
        }
        UiLocale::ZhHans => {
            if ocr_only_mode {
                "OCR 提取文本将显示在此处"
            } else {
                "翻译结果或双语词典释义将显示在此处"
            }
        }
        UiLocale::Ko => {
            if ocr_only_mode {
                "추출된 OCR 텍스트가 여기에 표시됩니다"
            } else {
                "번역 결과 또는 이중 언어 사전이 여기에 표시됩니다"
            }
        }
    }
}

pub const fn empty_oneshot_subtext(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => {
            "結果テキストはマウスドラッグによる部分範囲選択（Ctrl+C）や右クリックからの単語コピー・辞書引きに対応しています。"
        }
        UiLocale::En => {
            "Select text by dragging (Ctrl+C), or right-click any word to copy or look it up in the dictionary."
        }
        UiLocale::ZhHans => {
            "支持鼠标拖选局部文本（Ctrl+C），或右键点击任意单词进行复制与词典查询。"
        }
        UiLocale::Ko => {
            "마우스 드래그로 부분 선택(Ctrl+C)하거나 단어를 우클릭하여 복사 및 사전 검색을 할 수 있습니다."
        }
    }
}

pub const fn oneshot_translation_header(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "対訳結果",
        UiLocale::En => "Translation",
        UiLocale::ZhHans => "翻译结果",
        UiLocale::Ko => "번역 결과",
    }
}

pub fn format_oneshot_translation_meta(
    src_upper: &str,
    tgt_upper: &str,
    count: usize,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("[{src_upper} → {tgt_upper} / {count}文]"),
        UiLocale::En => format!("[{src_upper} → {tgt_upper} / {count} sent.]"),
        UiLocale::ZhHans => format!("[{src_upper} → {tgt_upper} / {count}句]"),
        UiLocale::Ko => format!("[{src_upper} → {tgt_upper} / {count}문장]"),
    }
}

pub fn format_history_translation_header(
    src_upper: &str,
    tgt_upper: &str,
    count: usize,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("対訳 [{src_upper} → {tgt_upper} / {count}文]"),
        UiLocale::En => format!("Translation [{src_upper} → {tgt_upper} / {count} sent.]"),
        UiLocale::ZhHans => format!("翻译 [{src_upper} → {tgt_upper} / {count}句]"),
        UiLocale::Ko => format!("번역 [{src_upper} → {tgt_upper} / {count}문장]"),
    }
}

pub const fn fallback_from_dict_badge(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "(辞書該当なし→対訳)",
        UiLocale::En => "(No dict match → Translated)",
        UiLocale::ZhHans => "(词典无匹配 → 句子翻译)",
        UiLocale::Ko => "(사전 결과 없음 → 문장 번역)",
    }
}

pub const fn fallback_from_dict_compact_badge(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "(辞書→対訳)",
        UiLocale::En => "(Dict → Trans.)",
        UiLocale::ZhHans => "(词典→翻译)",
        UiLocale::Ko => "(사전→번역)",
    }
}

pub const fn dict_empty_candidates_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "辞書に登録がありません",
        UiLocale::En => "No dictionary entries found",
        UiLocale::ZhHans => "未找到词典词条",
        UiLocale::Ko => "사전에 등록된 항목이 없습니다",
    }
}

pub const fn dict_empty_candidates_helper(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "右上の「文章訳」ボタンで通常の対訳翻訳を実行できます。",
        UiLocale::En => "Click \"Translate\" at top right to run standard sentence translation.",
        UiLocale::ZhHans => "可点击右上角的“整句译”按钮执行常规句子翻译。",
        UiLocale::Ko => "우측 상단의 \"문장 번역\" 버튼을 눌러 일반 문장 번역을 실행할 수 있습니다.",
    }
}

pub fn format_dict_confidence(confidence: f32, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("(確信度 {confidence:.2})"),
        UiLocale::En => format!("(Confidence {confidence:.2})"),
        UiLocale::ZhHans => format!("(置信度 {confidence:.2})"),
        UiLocale::Ko => format!("(신뢰도 {confidence:.2})"),
    }
}

pub const fn copy_dict_candidate_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "この訳語をコピー",
        UiLocale::En => "Copy this term",
        UiLocale::ZhHans => "复制此释义",
        UiLocale::Ko => "이 번역어 복사",
    }
}

pub fn format_status_copied_quoted(text: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("「{text}」をコピーしました。"),
        UiLocale::En => format!("Copied \"{text}\"."),
        UiLocale::ZhHans => format!("已复制“{text}”。"),
        UiLocale::Ko => format!("\"{text}\"을(를) 복사했습니다."),
    }
}

pub const fn back_translations_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "逆翻訳:",
        UiLocale::En => "Back-translations:",
        UiLocale::ZhHans => "反向译词:",
        UiLocale::Ko => "역번역:",
    }
}

pub const fn loading_examples_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "例文を取得中...",
        UiLocale::En => "Loading examples...",
        UiLocale::ZhHans => "正在获取例句...",
        UiLocale::Ko => "예문 불러오는 중...",
    }
}

pub const fn empty_examples_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "該当する例文がありませんでした。",
        UiLocale::En => "No examples available.",
        UiLocale::ZhHans => "暂无相关例句。",
        UiLocale::Ko => "해당하는 예문이 없습니다.",
    }
}

pub const fn status_set_input_text(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "原文を入力欄へセットしました。",
        UiLocale::En => "Loaded text into input box.",
        UiLocale::ZhHans => "已将文本载入输入框。",
        UiLocale::Ko => "텍스트를 입력창에 불러왔습니다.",
    }
}

pub const fn copy_sentence_card_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "この文の訳文をコピー",
        UiLocale::En => "Copy this translation",
        UiLocale::ZhHans => "复制此句译文",
        UiLocale::Ko => "이 문장의 번역문 복사",
    }
}

pub fn format_status_copied_sentence_translation(index_1based: usize, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("#{index_1based} の訳文をコピーしました。"),
        UiLocale::En => format!("Copied translation #{index_1based}."),
        UiLocale::ZhHans => format!("已复制第 #{index_1based} 句译文。"),
        UiLocale::Ko => format!("#{index_1based} 번역문을 복사했습니다."),
    }
}

pub fn format_status_copied_sentence_source(index_1based: usize, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("#{index_1based} の原文をコピーしました。"),
        UiLocale::En => format!("Copied source #{index_1based}."),
        UiLocale::ZhHans => format!("已复制第 #{index_1based} 句原文。"),
        UiLocale::Ko => format!("#{index_1based} 원문을 복사했습니다."),
    }
}

pub fn format_status_copied_sentence_pair(index_1based: usize, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("#{index_1based} の原文＋訳文ペアをコピーしました。"),
        UiLocale::En => format!("Copied source + translation #{index_1based}."),
        UiLocale::ZhHans => format!("已复制第 #{index_1based} 句原文与译文。"),
        UiLocale::Ko => format!("#{index_1based} 원문 + 번역문 쌍을 복사했습니다."),
    }
}

pub const fn ocr_card_header_badge(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCR抽出",
        UiLocale::En => "OCR",
        UiLocale::ZhHans => "OCR 提取",
        UiLocale::Ko => "OCR 추출",
    }
}

pub const fn copy_ocr_card_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "このOCR抽出テキストをコピー",
        UiLocale::En => "Copy this extracted OCR text",
        UiLocale::ZhHans => "复制此条 OCR 提取文本",
        UiLocale::Ko => "이 OCR 추출 텍스트 복사",
    }
}

pub const fn status_copied_ocr_card(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCR抽出テキストをコピーしました。",
        UiLocale::En => "Copied extracted OCR text.",
        UiLocale::ZhHans => "已复制 OCR 提取文本。",
        UiLocale::Ko => "OCR 추출 텍스트를 복사했습니다.",
    }
}

pub const fn context_menu_copy_extracted_text(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "抽出テキストをコピー",
        UiLocale::En => "Copy extracted text",
        UiLocale::ZhHans => "复制提取文本",
        UiLocale::Ko => "추출 텍스트 복사",
    }
}

pub const fn context_menu_send_text_to_input(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "このテキストを入力欄へセット",
        UiLocale::En => "Send text to input",
        UiLocale::ZhHans => "将此文本载入输入框",
        UiLocale::Ko => "이 텍스트를 입력창으로 보내기",
    }
}

pub fn format_context_menu_copy_word(word: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("「{word}」をコピー"),
        UiLocale::En => format!("Copy \"{word}\""),
        UiLocale::ZhHans => format!("复制“{word}”"),
        UiLocale::Ko => format!("\"{word}\" 복사"),
    }
}

pub fn format_context_menu_lookup_word(word: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("「{word}」を辞書引き"),
        UiLocale::En => format!("Look up \"{word}\""),
        UiLocale::ZhHans => format!("词典查询“{word}”"),
        UiLocale::Ko => format!("\"{word}\" 사전 검색"),
    }
}

pub const fn context_menu_copy_translation(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "訳文をコピー",
        UiLocale::En => "Copy translation",
        UiLocale::ZhHans => "复制译文",
        UiLocale::Ko => "번역문 복사",
    }
}

pub const fn context_menu_copy_source(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "原文をコピー",
        UiLocale::En => "Copy source",
        UiLocale::ZhHans => "复制原文",
        UiLocale::Ko => "원문 복사",
    }
}

pub const fn context_menu_copy_source_and_translation(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "原文＋訳文をペアでコピー",
        UiLocale::En => "Copy source + translation",
        UiLocale::ZhHans => "复制原文 + 译文",
        UiLocale::Ko => "원문 + 번역문 쌍으로 복사",
    }
}

pub const fn context_menu_send_source_to_input(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "この原文を入力欄へセット",
        UiLocale::En => "Send source to input",
        UiLocale::ZhHans => "将此原文载入输入框",
        UiLocale::Ko => "이 원문을 입력창으로 보내기",
    }
}

pub const fn empty_history_row_ghost_preview(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "(空のロウ)",
        UiLocale::En => "(Empty row)",
        UiLocale::ZhHans => "(空记录行)",
        UiLocale::Ko => "(빈 행)",
    }
}

pub const fn dict_card_header_badge(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "辞書",
        UiLocale::En => "Dict",
        UiLocale::ZhHans => "词典",
        UiLocale::Ko => "사전",
    }
}

pub fn format_history_dict_header(
    src_upper: &str,
    tgt_upper: &str,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("辞書 [{src_upper} → {tgt_upper}]"),
        UiLocale::En => format!("Dict [{src_upper} → {tgt_upper}]"),
        UiLocale::ZhHans => format!("词典 [{src_upper} → {tgt_upper}]"),
        UiLocale::Ko => format!("사전 [{src_upper} → {tgt_upper}]"),
    }
}

pub const fn copy_this_dict_summary_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "この辞書要約をコピー",
        UiLocale::En => "Copy this dictionary summary",
        UiLocale::ZhHans => "复制此条词典摘要",
        UiLocale::Ko => "이 사전 요약 복사",
    }
}

pub fn format_status_copied_dict_summary_short(headword: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("「{headword}」の辞書要約をコピーしました。"),
        UiLocale::En => format!("Copied dictionary summary for \"{headword}\"."),
        UiLocale::ZhHans => format!("已复制“{headword}”的词典摘要。"),
        UiLocale::Ko => format!("\"{headword}\"의 사전 요약을 복사했습니다."),
    }
}

pub const fn history_drag_grip_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "ドラッグして順番を入れ替え",
        UiLocale::En => "Drag to reorder",
        UiLocale::ZhHans => "拖动以调整顺序",
        UiLocale::Ko => "드래그하여 순서 변경",
    }
}

pub const fn history_armed_replace_badge(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "差し替え待機中",
        UiLocale::En => "Armed for Replace",
        UiLocale::ZhHans => "等待替换",
        UiLocale::Ko => "교체 대기 중",
    }
}

pub const fn history_delete_row_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "このロウを削除",
        UiLocale::En => "Delete this row",
        UiLocale::ZhHans => "删除此行",
        UiLocale::Ko => "이 행 삭제",
    }
}

pub const fn history_redo_row_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "やり直し（原文を入力欄へ戻す／再OCRで上書き）",
        UiLocale::En => "Redo (load source into input / overwrite via re-OCR)",
        UiLocale::ZhHans => "重新执行（将原文载入输入框 / 重新 OCR 覆盖）",
        UiLocale::Ko => "다시 실행 (원문을 입력창에 불러오기 / 재캡처 OCR로 덮어쓰기)",
    }
}

pub const fn status_history_rows_reordered(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "履歴ロウの順番を入れ替えました。",
        UiLocale::En => "Reordered history rows.",
        UiLocale::ZhHans => "已调整历史记录行顺序。",
        UiLocale::Ko => "기록 행의 순서를 변경했습니다.",
    }
}

pub const fn status_list_edit_entered(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "リスト編集モード：ロウの並び替え・やり直し・削除が可能です。",
        UiLocale::En => "List Edit Mode: drag to reorder, redo, or delete rows.",
        UiLocale::ZhHans => "列表编辑模式：可拖动排序、重新执行或删除记录行。",
        UiLocale::Ko => "목록 편집 모드: 드래그하여 순서를 바꾸거나 다시 실행·삭제할 수 있습니다.",
    }
}

pub const fn status_list_edit_exited(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "リスト編集モードを終了しました。",
        UiLocale::En => "Exited List Edit Mode.",
        UiLocale::ZhHans => "已退出列表编辑模式。",
        UiLocale::Ko => "목록 편집 모드를 종료했습니다.",
    }
}

pub const fn status_history_row_deleted(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "履歴ロウを削除しました（「元に戻す」または Ctrl+Z で復元可能）。",
        UiLocale::En => "Deleted history row (click \"Undo\" or press Ctrl+Z to restore).",
        UiLocale::ZhHans => "已删除历史记录行（点击“撤销”或按 Ctrl+Z 可恢复）。",
        UiLocale::Ko => "기록 행을 삭제했습니다 (\"실행 취소\" 또는 Ctrl+Z로 복원 가능).",
    }
}

pub const fn status_history_row_restored(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "削除した履歴ロウを元の位置に復元しました。",
        UiLocale::En => "Restored deleted history row to its original position.",
        UiLocale::ZhHans => "已将删除的历史记录行恢复至原位置。",
        UiLocale::Ko => "삭제한 기록 행을 원래 위치로 복원했습니다.",
    }
}

pub const fn status_history_replace_canceled(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "ロウの差し替え待機を解除しました。",
        UiLocale::En => "Canceled history row replacement.",
        UiLocale::ZhHans => "已取消历史记录行替换。",
        UiLocale::Ko => "기록 행 교체 대기를 취소했습니다.",
    }
}

pub const fn status_history_replace_armed(
    ocr_only_mode: bool,
    locale: UiLocale,
) -> &'static str {
    match locale {
        UiLocale::Ja => {
            if ocr_only_mode {
                "差し替え待機中：入力欄を編集して実行（▶ / Ctrl+Enter）するか、再OCRで上書きします。"
            } else {
                "差し替え待機中：入力欄を編集して翻訳するか、再OCRで元のロウを上書きします。"
            }
        }
        UiLocale::En => {
            if ocr_only_mode {
                "Armed for replace: edit input and run (▶ / Ctrl+Enter), or re-capture OCR to overwrite."
            } else {
                "Armed for replace: edit input and translate, or re-capture OCR to overwrite the row."
            }
        }
        UiLocale::ZhHans => {
            if ocr_only_mode {
                "等待替换：请编辑输入框并执行（▶ / Ctrl+Enter），或重新截图 OCR 覆盖。"
            } else {
                "等待替换：请编辑输入框并翻译，或重新截图 OCR 覆盖该记录行。"
            }
        }
        UiLocale::Ko => {
            if ocr_only_mode {
                "교체 대기 중: 입력창을 편집하고 실행(▶ / Ctrl+Enter)하거나 재캡처 OCR로 덮어쓰세요."
            } else {
                "교체 대기 중: 입력창을 편집하고 번역하거나 재캡처 OCR로 해당 행을 덮어쓰세요."
            }
        }
    }
}

pub const fn status_cannot_overwrite_empty_input(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "入力テキストが空のため上書きできません。",
        UiLocale::En => "Cannot overwrite with empty input text.",
        UiLocale::ZhHans => "输入文本为空，无法覆盖。",
        UiLocale::Ko => "입력 텍스트가 비어 있어 덮어쓸 수 없습니다.",
    }
}

pub const fn status_history_row_overwritten_locally(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "選択中の履歴ロウを上書き更新しました。",
        UiLocale::En => "Updated selected history row in place.",
        UiLocale::ZhHans => "已原位更新所选历史记录行。",
        UiLocale::Ko => "선택한 기록 행을 덮어써서 업데이트했습니다.",
    }
}

// ============================================================================
// Settings Modal (All 4 Tabs)
// ============================================================================

pub const fn settings_window_title(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "設定",
        UiLocale::En => "Settings",
        UiLocale::ZhHans => "设置",
        UiLocale::Ko => "설정",
    }
}

pub const fn settings_tab_appearance_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "外観・常駐",
        UiLocale::En => "Appearance",
        UiLocale::ZhHans => "外观与托盘",
        UiLocale::Ko => "외관·트레이",
    }
}

pub const fn settings_tab_languages_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "翻訳・言語",
        UiLocale::En => "Languages",
        UiLocale::ZhHans => "翻译与语言",
        UiLocale::Ko => "번역·언어",
    }
}

pub const fn settings_tab_ocr_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCR",
        UiLocale::En => "OCR",
        UiLocale::ZhHans => "OCR",
        UiLocale::Ko => "OCR",
    }
}

pub const fn settings_tab_api_quota_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "API・クォータ",
        UiLocale::En => "API & Quota",
        UiLocale::ZhHans => "API与配额",
        UiLocale::Ko => "API·쿼터",
    }
}

pub const fn settings_app_language_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "表示言語",
        UiLocale::En => "App Language",
        UiLocale::ZhHans => "显示语言",
        UiLocale::Ko => "표시 언어",
    }
}

pub const fn status_app_language_switched(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "表示言語を日本語に切り替えました。",
        UiLocale::En => "App language switched to English.",
        UiLocale::ZhHans => "已将显示语言切换为简体中文。",
        UiLocale::Ko => "표시 언어를 한국어로 전환했습니다.",
    }
}

pub const fn settings_appearance_card_title(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "外観・フォント設定",
        UiLocale::En => "Appearance & Fonts",
        UiLocale::ZhHans => "外观与字体设置",
        UiLocale::Ko => "외관 및 글꼴 설정",
    }
}

pub const fn settings_cjk_font_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "表示フォント",
        UiLocale::En => "UI Font",
        UiLocale::ZhHans => "界面字体",
        UiLocale::Ko => "표시 글꼴",
    }
}

pub const fn settings_ui_font_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => {
            "「自動」は表示言語に合わせてWindows標準フォントを自動選択します。一覧にはこのPCにインストール済みのフォントのみ表示されます。"
        }
        UiLocale::En => {
            "\"Auto\" selects the standard Windows font matching the display language. Only fonts installed on this PC are listed."
        }
        UiLocale::ZhHans => {
            "“自动”会根据显示语言自动匹配 Windows 标准字体。列表中仅显示当前电脑已安装的字体。"
        }
        UiLocale::Ko => {
            "\"자동\"은 표시 언어에 맞춰 Windows 표준 글꼴을 자동으로 선택합니다. 목록에는 이 PC에 설치된 글꼴만 표시됩니다."
        }
    }
}

pub const fn settings_unify_latin_checkbox(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "英数字も同フォントで統一",
        UiLocale::En => "Use for Latin text",
        UiLocale::ZhHans => "西文与数字也使用该字体",
        UiLocale::Ko => "영숫자에도 동일 글꼴 적용",
    }
}

pub const fn settings_font_size_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "文字サイズ",
        UiLocale::En => "Font Size",
        UiLocale::ZhHans => "字体大小",
        UiLocale::Ko => "글꼴 크기",
    }
}

pub const fn settings_font_size_reset_btn(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "標準 (15px) に戻す",
        UiLocale::En => "Reset (15px)",
        UiLocale::ZhHans => "重置 (15px)",
        UiLocale::Ko => "기본값 (15px)",
    }
}

pub const fn settings_color_theme_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "カラーテーマ",
        UiLocale::En => "Color Theme",
        UiLocale::ZhHans => "颜色主题",
        UiLocale::Ko => "색상 테마",
    }
}

pub const fn settings_window_behavior_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "ウィンドウ動作",
        UiLocale::En => "Window Behavior",
        UiLocale::ZhHans => "窗口行为",
        UiLocale::Ko => "창 동작",
    }
}

pub const fn settings_sync_width_checkbox(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "切替時に窓幅も連動",
        UiLocale::En => "Sync width on split",
        UiLocale::ZhHans => "分栏切换时同步窗宽",
        UiLocale::Ko => "분할 전환 시 창 너비 연동",
    }
}

pub const fn settings_always_on_top_checkbox(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "最前面固定",
        UiLocale::En => "Always on top",
        UiLocale::ZhHans => "窗口置顶",
        UiLocale::Ko => "항상 위",
    }
}

pub const fn settings_tray_hotkeys_card_title(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "常駐・ホットキー設定",
        UiLocale::En => "System Tray & Hotkeys",
        UiLocale::ZhHans => "系统托盘与快捷键设置",
        UiLocale::Ko => "시스템 트레이 및 단축키 설정",
    }
}

pub const fn settings_tray_hotkeys_card_subtitle(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => {
            "タスクトレイ格納時の動作と、グローバルホットキー (初期値OFF) を設定します。"
        }
        UiLocale::En => {
            "Configure close-to-tray behavior and global hotkeys (off by default)."
        }
        UiLocale::ZhHans => "配置关闭最小化至系统托盘行为，以及全局快捷键（默认关闭）。",
        UiLocale::Ko => {
            "시스템 트레이 최소화 동작 및 전역 단축키(기본값 꺼짐)를 설정합니다."
        }
    }
}

pub const fn settings_close_button_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "閉じるボタン (×)",
        UiLocale::En => "Close Button (×)",
        UiLocale::ZhHans => "关闭按钮 (×)",
        UiLocale::Ko => "닫기 버튼 (×)",
    }
}

pub const fn settings_close_to_tray_checkbox(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "タスクトレイに格納する (完全終了はトレイ右クリック「終了」から)",
        UiLocale::En => "Minimize to system tray (use tray right-click \"Exit\" to quit)",
        UiLocale::ZhHans => "最小化到系统托盘（完全退出请右键点击托盘图标并选择“退出”）",
        UiLocale::Ko => "시스템 트레이로 최소화 (완전 종료는 트레이 우클릭 \"종료\" 사용)",
    }
}

pub const fn settings_toggle_hotkey_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "表示切替ホットキー",
        UiLocale::En => "Toggle Hotkey",
        UiLocale::ZhHans => "显示切换快捷键",
        UiLocale::Ko => "표시 전환 단축키",
    }
}

pub const fn settings_ocr_hotkey_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "範囲OCRホットキー",
        UiLocale::En => "Region OCR Hotkey",
        UiLocale::ZhHans => "区域 OCR 快捷键",
        UiLocale::Ko => "영역 OCR 단축키",
    }
}

pub const fn hotkey_enable_checkbox(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "有効",
        UiLocale::En => "Enable",
        UiLocale::ZhHans => "启用",
        UiLocale::Ko => "사용",
    }
}

pub const fn hotkey_recording_prompt(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "キーを入力... (Esc中止)",
        UiLocale::En => "Press keys... (Esc)",
        UiLocale::ZhHans => "请按键... (Esc)",
        UiLocale::Ko => "키 입력... (Esc)",
    }
}

pub const fn hotkey_clear_btn(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "解除",
        UiLocale::En => "Clear",
        UiLocale::ZhHans => "清除",
        UiLocale::Ko => "해제",
    }
}

pub const fn hotkey_status_disabled(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "無効",
        UiLocale::En => "Disabled",
        UiLocale::ZhHans => "未启用",
        UiLocale::Ko => "비활성",
    }
}

pub const fn hotkey_status_registered(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "● 登録済み",
        UiLocale::En => "● Active",
        UiLocale::ZhHans => "● 已注册",
        UiLocale::Ko => "● 등록됨",
    }
}

pub const fn hotkey_reject_missing_modifier(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => {
            "Ctrl / Alt / Shift のいずれかと組み合わせて押してください (Escでキャンセル)"
        }
        UiLocale::En => "Combine with Ctrl, Alt, or Shift (Esc to cancel)",
        UiLocale::ZhHans => "请与 Ctrl / Alt / Shift 组合按键（按 Esc 取消）",
        UiLocale::Ko => "Ctrl / Alt / Shift 중 하나와 조합하여 누르세요 (Esc로 취소)",
    }
}

pub const fn hotkey_reject_duplicate_combo(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "もう一方のホットキーと同じ組み合わせは設定できません",
        UiLocale::En => "Cannot use the same shortcut as the other hotkey",
        UiLocale::ZhHans => "不能与另一个快捷键使用相同的按键组合",
        UiLocale::Ko => "다른 단축키와 동일한 키 조합은 설정할 수 없습니다",
    }
}

pub const fn settings_languages_card_title(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "翻訳・言語設定",
        UiLocale::En => "Translation & Language Settings",
        UiLocale::ZhHans => "翻译与语言设置",
        UiLocale::Ko => "번역 및 언어 설정",
    }
}

pub const fn settings_auto_swap_lang_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "自動時の入れ替え先言語",
        UiLocale::En => "Auto-Swap Language",
        UiLocale::ZhHans => "自动互换目标语言",
        UiLocale::Ko => "자동 전환 대상 언어",
    }
}

pub fn format_settings_auto_swap_tooltip(base_target: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => {
            "「翻訳元: 自動 → 翻訳先: アプリ設定言語」の状態で入れ替えボタン（⇄）を押した際、翻訳先に設定される第2言語を選択します。"
                .to_string()
        }
        UiLocale::En => {
            format!(
                "Selects the partner target language used when pressing Swap (⇄) from \"Auto Detect → {base_target}\"."
            )
        }
        UiLocale::ZhHans => {
            format!(
                "选择处于“自动检测 → {base_target}”状态时点击互换按钮 (⇄) 所切换到的第二目标语言。"
            )
        }
        UiLocale::Ko => {
            format!(
                "\"자동 감지 → {base_target}\" 상태에서 전환 버튼(⇄)을 눌렀을 때 대상 언어로 설정될 보조 언어를 선택합니다."
            )
        }
    }
}

pub fn format_settings_auto_swap_caption(base_target: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => {
            "※「自動 ⇄ アプリ設定言語」の状態で中央の「⇄」を押すと「アプリ設定言語 ⇄ この言語」に切り替わります。"
                .to_string()
        }
        UiLocale::En => {
            format!(
                "* Pressing Swap (⇄) while set to \"Auto Detect ⇄ {base_target}\" switches to \"{base_target} ⇄ this language\"."
            )
        }
        UiLocale::ZhHans => {
            format!(
                "* 当处于“自动检测 ⇄ {base_target}”时，点击中间的“⇄”将切换为“{base_target} ⇄ 此语言”。"
            )
        }
        UiLocale::Ko => {
            format!(
                "* \"자동 감지 ⇄ {base_target}\" 상태에서 가운데 \"⇄\" 버튼을 누르면 \"{base_target} ⇄ 이 언어\"로 전환됩니다."
            )
        }
    }
}

pub const fn settings_priority_header_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "プルダウン上位表示言語",
        UiLocale::En => "Pinned Dropdown Languages",
        UiLocale::ZhHans => "下拉列表置顶语言",
        UiLocale::Ko => "드롭다운 상단 고정 언어",
    }
}

pub fn format_settings_priority_count(len: usize, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("({len}件)"),
        UiLocale::En => format!("({len})"),
        UiLocale::ZhHans => format!("({len}项)"),
        UiLocale::Ko => format!("({len}개)"),
    }
}

pub const fn settings_restore_defaults_btn(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "初期値に戻す",
        UiLocale::En => "Restore Defaults",
        UiLocale::ZhHans => "恢复默认",
        UiLocale::Ko => "기본값 복원",
    }
}

pub const fn settings_restore_defaults_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "上位表示言語リストを初期設定の主要10言語に戻します。",
        UiLocale::En => "Restore the pinned list to the default 10 languages.",
        UiLocale::ZhHans => "将置顶语言列表恢复为默认的 10 种常用语言。",
        UiLocale::Ko => "상단 고정 언어 목록을 기본 10개 주요 언어로 복원합니다.",
    }
}

pub const fn settings_priority_left_header(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "上位に表示（上から順）",
        UiLocale::En => "Pinned (Top to Bottom)",
        UiLocale::ZhHans => "置顶显示（由上至下）",
        UiLocale::Ko => "상단 고정 (위에서 아래 순)",
    }
}

pub const fn settings_priority_empty_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "（上位表示なし）",
        UiLocale::En => "(No pinned languages)",
        UiLocale::ZhHans => "（无置顶语言）",
        UiLocale::Ko => "(상단 고정 언어 없음)",
    }
}

pub const fn settings_priority_add_btn(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "← 追加",
        UiLocale::En => "← Add",
        UiLocale::ZhHans => "← 添加",
        UiLocale::Ko => "← 추가",
    }
}

pub const fn settings_priority_add_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => {
            "選択した対応言語を上位リストの末尾に追加します（ダブルクリックでも追加可能）"
        }
        UiLocale::En => {
            "Add the selected language to the end of the pinned list (or double-click)"
        }
        UiLocale::ZhHans => "将所选语言添加到置顶列表末尾（也可双击添加）",
        UiLocale::Ko => "선택한 언어를 상단 고정 목록 끝에 추가합니다 (더블 클릭으로도 추가 가능)",
    }
}

pub const fn settings_priority_remove_btn(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "除外 →",
        UiLocale::En => "Remove →",
        UiLocale::ZhHans => "移除 →",
        UiLocale::Ko => "제거 →",
    }
}

pub const fn settings_priority_remove_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => {
            "選択した言語を上位リストから外し、通常の名前順リストへ戻します（ダブルクリックでも除外可能）"
        }
        UiLocale::En => {
            "Remove the selected language from the pinned list back to the alphabetical list (or double-click)"
        }
        UiLocale::ZhHans => "将所选语言从置顶列表移回常规按名称排序列表（也可双击移除）",
        UiLocale::Ko => {
            "선택한 언어를 상단 고정 목록에서 제거하여 일반 목록으로 되돌립니다 (더블 클릭 가능)"
        }
    }
}

pub const fn settings_priority_up_btn(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "↑ 上へ",
        UiLocale::En => "↑ Up",
        UiLocale::ZhHans => "↑ 上移",
        UiLocale::Ko => "↑ 위로",
    }
}

pub const fn settings_priority_up_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "選択した上位言語の表示順を1つ上へ移動します",
        UiLocale::En => "Move the selected pinned language up one position",
        UiLocale::ZhHans => "将所选置顶语言向上移动一位",
        UiLocale::Ko => "선택한 고정 언어의 순서를 한 칸 위로 이동합니다",
    }
}

pub const fn settings_priority_down_btn(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "↓ 下へ",
        UiLocale::En => "↓ Down",
        UiLocale::ZhHans => "↓ 下移",
        UiLocale::Ko => "↓ 아래로",
    }
}

pub const fn settings_priority_down_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "選択した上位言語の表示順を1つ下へ移動します",
        UiLocale::En => "Move the selected pinned language down one position",
        UiLocale::ZhHans => "将所选置顶语言向下移动一位",
        UiLocale::Ko => "선택한 고정 언어의 순서를 한 칸 아래로 이동합니다",
    }
}

pub const fn settings_lang_search_clear_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "検索キーワードをクリア",
        UiLocale::En => "Clear search query",
        UiLocale::ZhHans => "清空搜索关键词",
        UiLocale::Ko => "검색어 지우기",
    }
}

pub const fn settings_lang_search_placeholder(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "言語名・よみ・コード検索",
        UiLocale::En => "Search name or code...",
        UiLocale::ZhHans => "搜索语言名称、拼音或代码...",
        UiLocale::Ko => "언어 이름 또는 코드 검색...",
    }
}

pub const fn settings_lang_search_empty_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "（該当する言語がありません）",
        UiLocale::En => "(No matching languages)",
        UiLocale::ZhHans => "（无匹配语言）",
        UiLocale::Ko => "(일치하는 언어 없음)",
    }
}

pub const fn settings_ocr_behavior_card_title(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCR動作設定",
        UiLocale::En => "OCR Behavior",
        UiLocale::ZhHans => "OCR 行为设置",
        UiLocale::Ko => "OCR 동작 설정",
    }
}

pub const fn settings_ocr_behavior_card_subtitle(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "範囲OCRのディレイ秒数や、テキスト抽出後の自動動作を設定します。",
        UiLocale::En => "Configure delayed region capture and post-extraction actions.",
        UiLocale::ZhHans => "配置区域 OCR 延迟截图秒数以及提取文本后的自动操作。",
        UiLocale::Ko => "영역 OCR 지연 캡처 시간 및 텍스트 추출 후 자동 동작을 설정합니다.",
    }
}

pub const fn settings_capture_delay_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "ディレイ切り取り",
        UiLocale::En => "Capture Delay",
        UiLocale::ZhHans => "延迟截图",
        UiLocale::Ko => "지연 캡처",
    }
}

pub const fn settings_capture_delay_suffix(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => " 秒",
        UiLocale::En => " s",
        UiLocale::ZhHans => " 秒",
        UiLocale::Ko => " 초",
    }
}

pub fn format_settings_capture_delay_helper(secs: u32, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("(トレイ / OCRボタン右クリック: 「{secs}秒後切り取り」)"),
        UiLocale::En => format!("(Tray / OCR right-click: \"Capture in {secs}s\")"),
        UiLocale::ZhHans => format!("(托盘 / OCR 按钮右键: “{secs}秒后截图”)"),
        UiLocale::Ko => format!("(트레이 / OCR 버튼 우클릭: \"{secs}초 후 캡처\")"),
    }
}

pub const fn settings_after_ocr_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCR読取後の動作",
        UiLocale::En => "After OCR",
        UiLocale::ZhHans => "OCR 识别后",
        UiLocale::Ko => "OCR 인식 후",
    }
}

pub const fn settings_ocr_auto_translate_checkbox(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "読み取り完了後に自動で翻訳 / 辞書引きを実行する",
        UiLocale::En => "Automatically run translation / dictionary lookup",
        UiLocale::ZhHans => "识别完成后自动执行翻译 / 词典查询",
        UiLocale::Ko => "인식 완료 후 자동으로 번역 / 사전 검색 실행",
    }
}

pub const fn settings_ocr_auto_translate_caption(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "※ OFF時は入力欄へのテキスト反映のみで停止 (F0枠節約)",
        UiLocale::En => {
            "* When off, extracted text is placed in the input box only (saves F0 quota)"
        }
        UiLocale::ZhHans => "* 关闭时仅将提取文本填入输入框（节省 F0 免费配额）",
        UiLocale::Ko => "* 꺼진 경우 추출 텍스트를 입력창에만 채우고 멈춥니다 (F0 쿼터 절약)",
    }
}

pub const fn settings_ocr_auto_copy_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "抽出時自動コピー",
        UiLocale::En => "Auto-Copy",
        UiLocale::ZhHans => "自动复制",
        UiLocale::Ko => "자동 복사",
    }
}

pub const fn settings_ocr_auto_copy_checkbox(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCR抽出テキストを自動でクリップボードにコピーする",
        UiLocale::En => "Automatically copy extracted OCR text to clipboard",
        UiLocale::ZhHans => "自动将 OCR 提取文本复制到剪贴板",
        UiLocale::Ko => "추출된 OCR 텍스트를 자동으로 클립보드에 복사",
    }
}

pub const fn settings_ocr_models_card_title(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCRモデル管理",
        UiLocale::En => "OCR Model Management",
        UiLocale::ZhHans => "OCR 模型管理",
        UiLocale::Ko => "OCR 모델 관리",
    }
}

pub const fn settings_ocr_catalog_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCRカタログ",
        UiLocale::En => "Model Catalog",
        UiLocale::ZhHans => "模型目录",
        UiLocale::Ko => "모델 카탈로그",
    }
}

pub const fn settings_ocr_catalog_url_placeholder(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "外部カタログURL (任意・https://.../models_manifest.json)",
        UiLocale::En => "External catalog URL (optional, https://.../models_manifest.json)",
        UiLocale::ZhHans => "外部目录 URL（可选，https://.../models_manifest.json）",
        UiLocale::Ko => "외부 카탈로그 URL (선택 사항, https://.../models_manifest.json)",
    }
}

pub const fn settings_ocr_catalog_check_btn(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "更新確認",
        UiLocale::En => "Check",
        UiLocale::ZhHans => "检查更新",
        UiLocale::Ko => "확인",
    }
}

pub const fn settings_ocr_catalog_checking_btn(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "確認中...",
        UiLocale::En => "Checking...",
        UiLocale::ZhHans => "检查中...",
        UiLocale::Ko => "확인 중...",
    }
}

pub const fn settings_ocr_models_list_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCRモデル",
        UiLocale::En => "OCR Models",
        UiLocale::ZhHans => "OCR 模型",
        UiLocale::Ko => "OCR 모델",
    }
}

pub const fn ocr_model_badge_incompatible(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "非対応",
        UiLocale::En => "Incompatible",
        UiLocale::ZhHans => "不兼容",
        UiLocale::Ko => "호환 불가",
    }
}

pub fn format_ocr_model_badge_update(ver: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("更新あり v{ver}"),
        UiLocale::En => format!("Update v{ver}"),
        UiLocale::ZhHans => format!("可更新 v{ver}"),
        UiLocale::Ko => format!("업데이트 v{ver}"),
    }
}

pub const fn ocr_model_badge_active(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "使用中",
        UiLocale::En => "Active",
        UiLocale::ZhHans => "使用中",
        UiLocale::Ko => "사용 중",
    }
}

pub const fn ocr_model_badge_installed(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "導入済",
        UiLocale::En => "Installed",
        UiLocale::ZhHans => "已安装",
        UiLocale::Ko => "설치됨",
    }
}

pub const fn ocr_model_badge_not_installed(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "未導入",
        UiLocale::En => "Not Installed",
        UiLocale::ZhHans => "未安装",
        UiLocale::Ko => "미설치",
    }
}

pub const fn ocr_download_preparing(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "ダウンロードを準備中...",
        UiLocale::En => "Preparing download...",
        UiLocale::ZhHans => "正在准备下载...",
        UiLocale::Ko => "다운로드 준비 중...",
    }
}

pub const fn ocr_model_btn_cancel(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "中止",
        UiLocale::En => "Cancel",
        UiLocale::ZhHans => "取消",
        UiLocale::Ko => "취소",
    }
}

pub const fn ocr_model_btn_download(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "ダウンロード",
        UiLocale::En => "Download",
        UiLocale::ZhHans => "下载",
        UiLocale::Ko => "다운로드",
    }
}

pub const fn ocr_model_btn_update(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "更新",
        UiLocale::En => "Update",
        UiLocale::ZhHans => "更新",
        UiLocale::Ko => "업데이트",
    }
}

pub const fn ocr_model_btn_activate(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "切替",
        UiLocale::En => "Activate",
        UiLocale::ZhHans => "启用",
        UiLocale::Ko => "전환",
    }
}

pub const fn ocr_model_btn_delete(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "削除",
        UiLocale::En => "Delete",
        UiLocale::ZhHans => "删除",
        UiLocale::Ko => "삭제",
    }
}

pub const fn settings_open_models_folder_btn(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "配置先フォルダを開く",
        UiLocale::En => "Open Models Folder",
        UiLocale::ZhHans => "打开模型文件夹",
        UiLocale::Ko => "모델 폴더 열기",
    }
}

pub fn format_status_opened_models_folder(dir_display: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("モデル配置先フォルダを開きました: {dir_display}"),
        UiLocale::En => format!("Opened models folder: {dir_display}"),
        UiLocale::ZhHans => format!("已打开模型文件夹: {dir_display}"),
        UiLocale::Ko => format!("모델 폴더를 열었습니다: {dir_display}"),
    }
}

pub const fn settings_api_auth_card_title(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "Azure API 認証設定 (Translator v3.0)",
        UiLocale::En => "Azure API Authentication (Translator v3.0)",
        UiLocale::ZhHans => "Azure API 身份验证 (Translator v3.0)",
        UiLocale::Ko => "Azure API 인증 설정 (Translator v3.0)",
    }
}

pub const fn settings_api_auth_card_subtitle(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => {
            "APIキーは config.json には一切書き込まれず、Windows資格情報マネージャー (DPAPI暗号化) にのみ保存されます。"
        }
        UiLocale::En => {
            "API keys are never written to config.json; they are stored only in Windows Credential Manager (DPAPI-encrypted)."
        }
        UiLocale::ZhHans => {
            "API 密钥绝不会写入 config.json，仅加密保存在 Windows 凭据管理器 (DPAPI) 中。"
        }
        UiLocale::Ko => {
            "API 키는 config.json에 저장되지 않으며 Windows 자격 증명 관리자(DPAPI 암호화)에만 안전하게 보관됩니다."
        }
    }
}

pub const fn settings_endpoint_url_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "エンドポイントURL",
        UiLocale::En => "Endpoint URL",
        UiLocale::ZhHans => "终结点 URL",
        UiLocale::Ko => "엔드포인트 URL",
    }
}

pub const fn settings_region_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "リージョン (Region)",
        UiLocale::En => "Region",
        UiLocale::ZhHans => "区域 (Region)",
        UiLocale::Ko => "리전 (Region)",
    }
}

pub const fn settings_region_placeholder(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "例: japaneast (グローバルリソースは空欄可)",
        UiLocale::En => "e.g. japaneast (leave blank for Global resource)",
        UiLocale::ZhHans => "例: japaneast（全局资源可留空）",
        UiLocale::Ko => "예: japaneast (글로벌 리소스는 비워 둘 수 있음)",
    }
}

pub const fn settings_region_caption(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "※ リージョン指定リソースでは必須、Global リソースでは省略可",
        UiLocale::En => "* Required for regional resources; optional for Global resources",
        UiLocale::ZhHans => "* 区域资源必填，Global 全局资源可留空",
        UiLocale::Ko => "* 리전 지정 리소스는 필수이며 Global 리소스는 생략 가능",
    }
}

pub const fn settings_key_status_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "保存状態",
        UiLocale::En => "Key Status",
        UiLocale::ZhHans => "密钥状态",
        UiLocale::Ko => "키 상태",
    }
}

pub const fn settings_key_status_saved(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "● Windows資格情報マネージャーに保存済み",
        UiLocale::En => "● Saved in Windows Credential Manager",
        UiLocale::ZhHans => "● 已保存在 Windows 凭据管理器中",
        UiLocale::Ko => "● Windows 자격 증명 관리자에 저장됨",
    }
}

pub const fn settings_key_status_unset(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "▲ 未設定",
        UiLocale::En => "▲ Not Configured",
        UiLocale::ZhHans => "▲ 未设置",
        UiLocale::Ko => "▲ 미설정",
    }
}

pub const fn settings_api_key_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "API キー",
        UiLocale::En => "API Key",
        UiLocale::ZhHans => "API 密钥",
        UiLocale::Ko => "API 키",
    }
}

pub const fn settings_api_key_placeholder(
    has_saved_api_key: bool,
    locale: UiLocale,
) -> &'static str {
    match locale {
        UiLocale::Ja => {
            if has_saved_api_key {
                "保存済み（更新する場合のみ新しいキーを入力）"
            } else {
                "Azure Translator サブスクリプションキーを入力"
            }
        }
        UiLocale::En => {
            if has_saved_api_key {
                "Saved (enter a new key only to replace)"
            } else {
                "Enter Azure Translator subscription key"
            }
        }
        UiLocale::ZhHans => {
            if has_saved_api_key {
                "已保存（仅在更换密钥时输入新密钥）"
            } else {
                "输入 Azure Translator 订阅密钥"
            }
        }
        UiLocale::Ko => {
            if has_saved_api_key {
                "저장됨 (변경할 경우에만 새 키 입력)"
            } else {
                "Azure Translator 구독 키 입력"
            }
        }
    }
}

pub const fn settings_api_key_toggle_btn(show_api_key: bool, locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => {
            if show_api_key {
                "隠す"
            } else {
                "表示"
            }
        }
        UiLocale::En => {
            if show_api_key {
                "Hide"
            } else {
                "Show"
            }
        }
        UiLocale::ZhHans => {
            if show_api_key {
                "隐藏"
            } else {
                "显示"
            }
        }
        UiLocale::Ko => {
            if show_api_key {
                "숨기기"
            } else {
                "표시"
            }
        }
    }
}

pub const fn settings_save_key_btn(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "キーを保存",
        UiLocale::En => "Save Key",
        UiLocale::ZhHans => "保存密钥",
        UiLocale::Ko => "키 저장",
    }
}

pub const fn status_api_key_saved(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "APIキーをWindows資格情報マネージャーに保存しました。",
        UiLocale::En => "API key saved to Windows Credential Manager.",
        UiLocale::ZhHans => "已将 API 密钥保存到 Windows 凭据管理器。",
        UiLocale::Ko => "API 키를 Windows 자격 증명 관리자에 저장했습니다.",
    }
}

pub const fn settings_test_connection_btn(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "接続テスト (0文字消費)",
        UiLocale::En => "Test Connection (0 chars)",
        UiLocale::ZhHans => "连接测试 (0 字符消耗)",
        UiLocale::Ko => "연결 테스트 (0자 소모)",
    }
}

pub const fn settings_delete_saved_key_btn(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "保存済みキーを削除",
        UiLocale::En => "Delete Saved Key",
        UiLocale::ZhHans => "删除已保存密钥",
        UiLocale::Ko => "저장된 키 삭제",
    }
}

pub const fn status_api_key_deleted(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "Windows資格情報マネージャーから保存済みキーを削除しました。",
        UiLocale::En => "Deleted saved API key from Windows Credential Manager.",
        UiLocale::ZhHans => "已从 Windows 凭据管理器删除保存的 API 密钥。",
        UiLocale::Ko => "Windows 자격 증명 관리자에서 저장된 API 키를 삭제했습니다.",
    }
}

pub const fn settings_quota_card_title(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "月間 F0 無料枠クォータ管理 (UTC月次自動リセット)",
        UiLocale::En => "Monthly F0 Free Quota (Auto-Resets Monthly in UTC)",
        UiLocale::ZhHans => "月度 F0 免费配额管理 (按 UTC 月份自动重置)",
        UiLocale::Ko => "월간 F0 무료 쿼터 관리 (UTC 기준 매월 자동 초기화)",
    }
}

pub const fn settings_quota_period_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "対象期間:",
        UiLocale::En => "Period:",
        UiLocale::ZhHans => "统计周期:",
        UiLocale::Ko => "대상 기간:",
    }
}

pub const fn settings_quota_used_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "  |  累積文字数:",
        UiLocale::En => "  |  Used:",
        UiLocale::ZhHans => "  |  已用字符:",
        UiLocale::Ko => "  |  누적 글자 수:",
    }
}

pub fn format_settings_quota_used_value(
    used_chars: u64,
    limit_chars: u64,
    pct: f64,
    locale: UiLocale,
) -> String {
    let used_fmt = format_chars_with_commas(used_chars);
    let limit_fmt = format_chars_with_commas(limit_chars);
    match locale {
        UiLocale::Ja => format!("{used_fmt} / {limit_fmt} 文字 ({pct:.2}%)"),
        UiLocale::En => format!("{used_fmt} / {limit_fmt} chars ({pct:.2}%)"),
        UiLocale::ZhHans => format!("{used_fmt} / {limit_fmt} 字符 ({pct:.2}%)"),
        UiLocale::Ko => format!("{used_fmt} / {limit_fmt}자 ({pct:.2}%)"),
    }
}

pub const fn settings_quota_requests_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "  |  課金対象リクエスト数:",
        UiLocale::En => "  |  Billable Requests:",
        UiLocale::ZhHans => "  |  计费请求数:",
        UiLocale::Ko => "  |  과금 대상 요청 수:",
    }
}

pub fn format_settings_quota_requests_value(request_count: u64, locale: UiLocale) -> String {
    let cnt_fmt = format_chars_with_commas(request_count);
    match locale {
        UiLocale::Ja => format!("{cnt_fmt} 回"),
        UiLocale::En => cnt_fmt,
        UiLocale::ZhHans => format!("{cnt_fmt} 次"),
        UiLocale::Ko => format!("{cnt_fmt}회"),
    }
}

pub const fn settings_quota_hard_guard_checkbox(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "ローカル集計が200万文字に達したら送信をブロック",
        UiLocale::En => "Block requests when local count reaches 2,000,000 characters",
        UiLocale::ZhHans => "本地累计达到 2,000,000 字符时拦截请求",
        UiLocale::Ko => "로컬 집계량이 2,000,000자에 도달하면 요청 차단",
    }
}

pub const fn settings_portal_override_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "Portal実績値で手動補正",
        UiLocale::En => "Portal Override",
        UiLocale::ZhHans => "Portal 手动校准",
        UiLocale::Ko => "Portal 수동 보정",
    }
}

pub const fn settings_portal_override_placeholder(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "例: 45000",
        UiLocale::En => "e.g. 45000",
        UiLocale::ZhHans => "例: 42000",
        UiLocale::Ko => "예: 42000",
    }
}

pub const fn settings_portal_override_apply_btn(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "現在値を補正",
        UiLocale::En => "Apply",
        UiLocale::ZhHans => "应用校准",
        UiLocale::Ko => "적용",
    }
}

pub fn format_status_manual_quota_applied(chars: u64, locale: UiLocale) -> String {
    let chars_fmt = format_chars_with_commas(chars);
    match locale {
        UiLocale::Ja => format!("今月の使用文字数を {chars_fmt} 文字に補正しました。"),
        UiLocale::En => format!("Updated this month's used character count to {chars_fmt} chars."),
        UiLocale::ZhHans => format!("已将本月已用字符数校准为 {chars_fmt} 字符。"),
        UiLocale::Ko => format!("이번 달 사용 글자 수를 {chars_fmt}자로 보정했습니다."),
    }
}

pub const fn status_manual_quota_invalid(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "手動補正値には0以上の整数を入力してください。",
        UiLocale::En => "Enter a non-negative integer for manual quota override.",
        UiLocale::ZhHans => "手动校准值请输入大于或等于 0 的整数。",
        UiLocale::Ko => "수동 보정 값에는 0 이상의 정수를 입력하세요.",
    }
}

pub const fn settings_quota_reset_btn(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "0にリセット",
        UiLocale::En => "Reset to 0",
        UiLocale::ZhHans => "重置为 0",
        UiLocale::Ko => "0으로 초기화",
    }
}

pub const fn settings_quota_confirm_reset_btn(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "本当に0にリセットする",
        UiLocale::En => "Confirm Reset to 0",
        UiLocale::ZhHans => "确认重置为 0",
        UiLocale::Ko => "정말 0으로 초기화",
    }
}

pub const fn status_quota_reset_done(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "今月のローカル消費文字数を 0 文字にリセットしました。",
        UiLocale::En => "Reset this month's local character count to 0.",
        UiLocale::ZhHans => "已将本月本地已用字符数重置为 0。",
        UiLocale::Ko => "이번 달 로컬 사용 글자 수를 0으로 초기화했습니다.",
    }
}

pub const fn settings_cancel_btn(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "キャンセル",
        UiLocale::En => "Cancel",
        UiLocale::ZhHans => "取消",
        UiLocale::Ko => "취소",
    }
}

// ============================================================================
// UI-Thread Worker & OCR Lifecycle Status Messages
// ============================================================================

pub const fn status_missing_api_key_open_settings(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "APIキーが設定されていません。「⚙ 設定」からキーを保存してください。",
        UiLocale::En => "API key is not configured. Please save your key in \"⚙ Settings\".",
        UiLocale::ZhHans => "未配置 API 密钥，请在“⚙ 设置”中保存您的密钥。",
        UiLocale::Ko => "API 키가 설정되지 않았습니다. \"⚙ 설정\"에서 키를 저장해 주세요.",
    }
}

pub const fn status_query_blocked_by_ocr_only(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => {
            "OCRのみモード有効中です。翻訳・辞書引きを実行するには「OCRのみ」をオフにしてください。"
        }
        UiLocale::En => {
            "OCR-Only mode is active. Turn off \"OCR Only\" to run translation or dictionary lookup."
        }
        UiLocale::ZhHans => "当前处于仅 OCR 模式。如需执行翻译或词典查询，请先关闭“仅 OCR”。",
        UiLocale::Ko => {
            "OCR 전용 모드가 켜져 있습니다. 번역이나 사전 검색을 실행하려면 \"OCR 전용\"을 꺼 주세요."
        }
    }
}

pub const fn status_enter_text_to_query(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "翻訳・辞書引きするテキストを入力してください。",
        UiLocale::En => "Enter text to translate or look up.",
        UiLocale::ZhHans => "请输入要翻译或查询词典的文本。",
        UiLocale::Ko => "번역하거나 사전을 검색할 텍스트를 입력하세요.",
    }
}

pub fn format_status_preflight_quota_blocked(estimated_min_cost: u64, locale: UiLocale) -> String {
    let cost_fmt = format_chars_with_commas(estimated_min_cost);
    match locale {
        UiLocale::Ja => format!(
            "ローカルクォータ保護により送信をブロックしました（予想消費 +{cost_fmt} 文字で上限 2,000,000 文字を超過します）。"
        ),
        UiLocale::En => format!(
            "Blocked by local quota guard (estimated +{cost_fmt} chars would exceed the 2,000,000-char limit)."
        ),
        UiLocale::ZhHans => format!(
            "已被本地配额保护拦截（预计消耗 +{cost_fmt} 字符，将超过 2,000,000 字符上限）。"
        ),
        UiLocale::Ko => format!(
            "로컬 쿼터 보호에 의해 차단되었습니다 (예상 소모 +{cost_fmt}자로 2,000,000자 한도를 초과함)."
        ),
    }
}

pub const fn status_querying_azure(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "Azure Translator v3.0 へ問い合わせ中...",
        UiLocale::En => "Querying Azure Translator v3.0...",
        UiLocale::ZhHans => "正在请求 Azure Translator v3.0...",
        UiLocale::Ko => "Azure Translator v3.0에 요청 중...",
    }
}

pub const fn status_worker_send_failed(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "バックグラウンド通信スレッドへの送信に失敗しました。",
        UiLocale::En => "Failed to send request to background worker thread.",
        UiLocale::ZhHans => "向后台工作线程发送请求失败。",
        UiLocale::Ko => "백그라운드 작업 스레드로 요청을 전송하지 못했습니다.",
    }
}

pub const fn status_connection_test_running(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "接続テスト実行中 (/detect?api-version=3.0, 0文字消費)...",
        UiLocale::En => "Testing connection (/detect?api-version=3.0, 0 chars used)...",
        UiLocale::ZhHans => "正在执行连接测试 (/detect?api-version=3.0, 0 字符消耗)...",
        UiLocale::Ko => "연결 테스트 실행 중 (/detect?api-version=3.0, 0자 소모)...",
    }
}

pub fn format_status_examples_quota_blocked(ex_cost: u64, locale: UiLocale) -> String {
    let cost_fmt = format_chars_with_commas(ex_cost);
    match locale {
        UiLocale::Ja => {
            format!(
                "ローカルクォータ保護により例文取得をブロックしました（予想消費 +{cost_fmt} 文字）。"
            )
        }
        UiLocale::En => {
            format!(
                "Blocked examples fetch due to local quota guard (estimated +{cost_fmt} chars)."
            )
        }
        UiLocale::ZhHans => {
            format!("已被本地配额保护拦截例句请求（预计消耗 +{cost_fmt} 字符）。")
        }
        UiLocale::Ko => {
            format!("로컬 쿼터 보호로 인해 예문 요청이 차단되었습니다 (예상 소모 +{cost_fmt}자).")
        }
    }
}

pub const fn status_examples_send_failed(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "例文取得リクエストの送信に失敗しました。",
        UiLocale::En => "Failed to send examples request.",
        UiLocale::ZhHans => "发送例句请求失败。",
        UiLocale::Ko => "예문 요청 전송에 실패했습니다.",
    }
}

pub const fn status_history_row_retranslated(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "選択中の履歴ロウを再翻訳して上書きしました。",
        UiLocale::En => "Re-translated and updated selected history row.",
        UiLocale::ZhHans => "已重新翻译并更新所选历史记录行。",
        UiLocale::Ko => "선택한 기록 행을 다시 번역하여 덮어썼습니다.",
    }
}

pub fn format_status_translation_fallback_done(
    source_lang_badge: &str,
    target_lang: &str,
    card_count: usize,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!(
            "辞書該当なしのため対訳翻訳へ自動フォールバックしました（{source_lang_badge} → {target_lang}, {card_count}文）。"
        ),
        UiLocale::En => format!(
            "No dictionary match; automatically fell back to sentence translation ({source_lang_badge} → {target_lang}, {card_count} sent.)."
        ),
        UiLocale::ZhHans => format!(
            "词典无匹配项，已自动回退至句子翻译（{source_lang_badge} → {target_lang}, {card_count}句）。"
        ),
        UiLocale::Ko => format!(
            "사전 일치 항목이 없어 문장 번역으로 자동 전환했습니다 ({source_lang_badge} → {target_lang}, {card_count}문장)."
        ),
    }
}

pub fn format_status_translation_done(
    source_lang_badge: &str,
    target_lang: &str,
    card_count: usize,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => {
            format!("対訳翻訳完了（{source_lang_badge} → {target_lang}, {card_count}文）")
        }
        UiLocale::En => {
            format!("Translation complete ({source_lang_badge} → {target_lang}, {card_count} sent.)")
        }
        UiLocale::ZhHans => {
            format!("翻译完成（{source_lang_badge} → {target_lang}, {card_count}句）")
        }
        UiLocale::Ko => {
            format!("번역 완료 ({source_lang_badge} → {target_lang}, {card_count}문장)")
        }
    }
}

pub const fn status_history_row_dict_updated(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "選択中の履歴ロウを辞書引き結果で上書きしました。",
        UiLocale::En => "Updated selected history row with dictionary lookup.",
        UiLocale::ZhHans => "已用词典查询结果更新所选历史记录行。",
        UiLocale::Ko => "선택한 기록 행을 사전 검색 결과로 덮어썼습니다.",
    }
}

pub fn format_status_dict_no_entries(
    from_lang: &str,
    to_lang: &str,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("辞書に登録がありません（{from_lang} → {to_lang}）。"),
        UiLocale::En => format!("No dictionary entries found ({from_lang} → {to_lang})."),
        UiLocale::ZhHans => format!("未找到词典词条（{from_lang} → {to_lang}）。"),
        UiLocale::Ko => format!("사전 항목을 찾을 수 없습니다 ({from_lang} → {to_lang})."),
    }
}

pub fn format_status_dict_done(
    from_lang: &str,
    to_lang: &str,
    count: usize,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("辞書引き完了（{from_lang} → {to_lang}, {count}件の訳語候補）"),
        UiLocale::En => {
            format!("Dictionary lookup complete ({from_lang} → {to_lang}, {count} candidates)")
        }
        UiLocale::ZhHans => format!("词典查询完成（{from_lang} → {to_lang}, {count} 个候选释义）"),
        UiLocale::Ko => format!("사전 검색 완료 ({from_lang} → {to_lang}, 후보 {count}개)"),
    }
}

pub fn format_status_examples_loaded(
    normalized_target: &str,
    count: usize,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!(
            "「{normalized_target}」の例文を {count} 件取得しました（メモリキャッシュ済み）。"
        ),
        UiLocale::En => {
            format!("Loaded {count} usage examples for \"{normalized_target}\" (cached in memory).")
        }
        UiLocale::ZhHans => {
            format!("已加载“{normalized_target}”的 {count} 条用法例句（已缓存于内存）。")
        }
        UiLocale::Ko => {
            format!("\"{normalized_target}\"의 예문 {count}건을 불러왔습니다 (메모리 캐시됨).")
        }
    }
}

pub fn format_status_ocr_model_switched(display_name: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("OCRモデルを「{display_name}」に切り替えました。"),
        UiLocale::En => format!("Switched OCR model to \"{display_name}\"."),
        UiLocale::ZhHans => format!("已将 OCR 模型切换为“{display_name}”。"),
        UiLocale::Ko => format!("OCR 모델을 \"{display_name}\"(으)로 전환했습니다."),
    }
}

pub const fn status_ocr_model_missing(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => {
            "OCRモデルが未導入です。設定画面の「OCRモデル」からダウンロードしてください。"
        }
        UiLocale::En => {
            "No OCR model installed. Please download a model under \"OCR Models\" in Settings."
        }
        UiLocale::ZhHans => "未安装 OCR 模型。请在设置中的“OCR 模型”下下载模型。",
        UiLocale::Ko => "설치된 OCR 모델이 없습니다. 설정의 \"OCR 모델\"에서 모델을 다운로드하세요.",
    }
}

pub fn format_status_ocr_model_incompatible(display_name: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("「{display_name}」は現在のアプリバージョンでは非対応です。"),
        UiLocale::En => format!("\"{display_name}\" is incompatible with this app version."),
        UiLocale::ZhHans => format!("“{display_name}”与当前应用版本不兼容。"),
        UiLocale::Ko => format!("\"{display_name}\"은(는) 현재 앱 버전과 호환되지 않습니다."),
    }
}

pub fn format_status_ocr_download_started(display_name: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("OCRモデル「{display_name}」のダウンロードを開始しました..."),
        UiLocale::En => format!("Started downloading OCR model \"{display_name}\"..."),
        UiLocale::ZhHans => format!("开始下载 OCR 模型“{display_name}”..."),
        UiLocale::Ko => format!("OCR 모델 \"{display_name}\" 다운로드를 시작했습니다..."),
    }
}

pub fn format_status_ocr_download_canceling(display_name: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("「{display_name}」のダウンロード中止を要求しました..."),
        UiLocale::En => format!("Canceling download of \"{display_name}\"..."),
        UiLocale::ZhHans => format!("正在取消下载“{display_name}”..."),
        UiLocale::Ko => format!("\"{display_name}\" 다운로드 취소 중..."),
    }
}

pub fn format_status_ocr_model_deleted(display_name: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("OCRモデル「{display_name}」を削除しました。"),
        UiLocale::En => format!("Deleted OCR model \"{display_name}\"."),
        UiLocale::ZhHans => format!("已删除 OCR 模型“{display_name}”。"),
        UiLocale::Ko => format!("OCR 모델 \"{display_name}\"을(를) 삭제했습니다."),
    }
}

pub const fn status_ocr_builtin_catalog_refreshed(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "内蔵OCRカタログと導入済みモデルの状態を更新しました。",
        UiLocale::En => "Refreshed built-in OCR catalog and installed model status.",
        UiLocale::ZhHans => "已刷新内置 OCR 模型目录与已安装模型状态。",
        UiLocale::Ko => "내장 OCR 카탈로그 및 설치된 모델 상태를 새로 고쳤습니다.",
    }
}

pub const fn status_ocr_remote_catalog_checking(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "外部OCRカタログの更新を確認中...",
        UiLocale::En => "Checking external OCR catalog for updates...",
        UiLocale::ZhHans => "正在检查外部 OCR 模型目录更新...",
        UiLocale::Ko => "외부 OCR 카탈로그 업데이트 확인 중...",
    }
}

pub fn format_status_ocr_download_canceled(label: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("「{label}」のダウンロードを中止しました。"),
        UiLocale::En => format!("Canceled download of \"{label}\"."),
        UiLocale::ZhHans => format!("已取消下载“{label}”。"),
        UiLocale::Ko => format!("\"{label}\" 다운로드를 취소했습니다."),
    }
}

pub fn format_status_ocr_download_finished(label: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("OCRモデル「{label}」のダウンロードと検証が完了しました。"),
        UiLocale::En => format!("Downloaded and verified OCR model \"{label}\"."),
        UiLocale::ZhHans => format!("OCR 模型“{label}”下载并校验完成。"),
        UiLocale::Ko => format!("OCR 모델 \"{label}\" 다운로드 및 검증이 완료되었습니다."),
    }
}

pub fn format_status_ocr_catalog_updated(count: usize, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("OCRモデルカタログを更新しました ({count} 件のモデル定義)。"),
        UiLocale::En => format!("Updated OCR model catalog ({count} model definitions)."),
        UiLocale::ZhHans => format!("已更新 OCR 模型目录（共 {count} 项模型定义）。"),
        UiLocale::Ko => format!("OCR 모델 카탈로그를 업데이트했습니다 (모델 정의 {count}개)."),
    }
}

pub fn format_status_ocr_running(
    source: OcrSourceKind,
    short_label: &str,
    width: u32,
    height: u32,
    locale: UiLocale,
) -> String {
    if matches!(source, OcrSourceKind::ClipboardImage) {
        match locale {
            UiLocale::Ja => format!("クリップボード画像のOCRを実行中 ({short_label})..."),
            UiLocale::En => format!("Running OCR on clipboard image ({short_label})..."),
            UiLocale::ZhHans => format!("正在识别剪贴板图像 ({short_label})..."),
            UiLocale::Ko => format!("클립보드 이미지 OCR 실행 중 ({short_label})..."),
        }
    } else {
        let src_lbl = source.label(locale);
        match locale {
            UiLocale::Ja => {
                format!("[{src_lbl}] OCR認識を実行中 ({short_label}, {width}×{height} px)...")
            }
            UiLocale::En => format!("[{src_lbl}] Running OCR ({short_label}, {width}×{height} px)..."),
            UiLocale::ZhHans => {
                format!("[{src_lbl}] 正在执行 OCR 识别 ({short_label}, {width}×{height} px)...")
            }
            UiLocale::Ko => {
                format!("[{src_lbl}] OCR 인식 실행 중 ({short_label}, {width}×{height} px)...")
            }
        }
    }
}

pub const fn status_ocr_worker_send_failed(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCRワーカーへの画像送信に失敗しました。",
        UiLocale::En => "Failed to send image to OCR worker.",
        UiLocale::ZhHans => "向 OCR 工作线程发送图像失败。",
        UiLocale::Ko => "OCR 작업 스레드로 이미지를 전송하지 못했습니다.",
    }
}

pub const fn status_ocr_already_in_flight(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCRの認識処理を実行中です。完了までお待ちください。",
        UiLocale::En => "OCR is already in progress. Please wait for it to finish.",
        UiLocale::ZhHans => "OCR 识别正在进行中，请稍候。",
        UiLocale::Ko => "OCR 인식이 이미 진행 중입니다. 완료될 때까지 기다려 주세요.",
    }
}

pub fn format_status_delayed_capture_started(
    source: OcrSourceKind,
    delay_secs: u32,
    locale: UiLocale,
) -> String {
    let src_lbl = source.label(locale);
    match locale {
        UiLocale::Ja => format!(
            "[{src_lbl}] {delay_secs}秒後に範囲切り取りを開始します（トレイアイコンに残り秒数を表示 / Escで中止）。"
        ),
        UiLocale::En => format!(
            "[{src_lbl}] Starting region capture in {delay_secs}s (countdown shown on tray icon / press Esc to cancel)."
        ),
        UiLocale::ZhHans => format!(
            "[{src_lbl}] 将在 {delay_secs} 秒后开始区域截图（托盘图标显示倒计时 / 按 Esc 取消）。"
        ),
        UiLocale::Ko => format!(
            "[{src_lbl}] {delay_secs}초 후 영역 캡처를 시작합니다 (트레이 아이콘에 남은 시간 표시 / Esc로 취소)."
        ),
    }
}

pub const fn status_capture_controller_unavailable(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "画面キャプチャコントローラが利用できません。",
        UiLocale::En => "Screen capture controller is unavailable.",
        UiLocale::ZhHans => "屏幕截图控制器不可用。",
        UiLocale::Ko => "화면 캡처 컨트롤러를 사용할 수 없습니다.",
    }
}

pub fn format_status_capture_canceled(source: OcrSourceKind, locale: UiLocale) -> String {
    let src_lbl = source.label(locale);
    match locale {
        UiLocale::Ja => format!("[{src_lbl}] 範囲切り取りをキャンセルしました。"),
        UiLocale::En => format!("[{src_lbl}] Region capture canceled."),
        UiLocale::ZhHans => format!("[{src_lbl}] 已取消区域截图。"),
        UiLocale::Ko => format!("[{src_lbl}] 영역 캡처를 취소했습니다."),
    }
}

pub const fn status_ocr_no_text_detected(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "画像内にテキストが検出されませんでした。",
        UiLocale::En => "No text detected in image.",
        UiLocale::ZhHans => "未在图像中检测到文本。",
        UiLocale::Ko => "이미지에서 텍스트가 감지되지 않았습니다.",
    }
}

pub fn format_status_re_ocr_replaced_in_place(
    prefix: &str,
    char_count_fmt: &str,
    auto_copied: bool,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => {
            let copy_suffix = if auto_copied {
                "・クリップボードへコピー済"
            } else {
                ""
            };
            format!(
                "{prefix}選択中の履歴ロウを再OCRで上書きしました ({char_count_fmt} 文字{copy_suffix})"
            )
        }
        UiLocale::En => {
            let copy_suffix = if auto_copied {
                ", copied to clipboard"
            } else {
                ""
            };
            format!(
                "{prefix}Overwrote selected history row with re-captured OCR ({char_count_fmt} chars{copy_suffix})"
            )
        }
        UiLocale::ZhHans => {
            let copy_suffix = if auto_copied {
                "，已复制到剪贴板"
            } else {
                ""
            };
            format!(
                "{prefix}已用重新截图的 OCR 结果覆盖所选历史记录行 ({char_count_fmt} 字符{copy_suffix})"
            )
        }
        UiLocale::Ko => {
            let copy_suffix = if auto_copied {
                ", 클립보드에 복사됨"
            } else {
                ""
            };
            format!(
                "{prefix}선택한 기록 행을 재캡처 OCR 결과로 덮어썼습니다 ({char_count_fmt}자{copy_suffix})"
            )
        }
    }
}

pub fn format_status_re_ocr_loaded_into_input(
    prefix: &str,
    auto_copied: bool,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => {
            let copy_suffix = if auto_copied { "・コピー済" } else { "" };
            format!(
                "{prefix}再OCRテキストを入力欄に反映しました（翻訳実行で選択ロウを上書きします）{copy_suffix}"
            )
        }
        UiLocale::En => {
            let copy_suffix = if auto_copied { ", copied" } else { "" };
            format!(
                "{prefix}Loaded re-captured OCR text into input (run translation to overwrite selected row){copy_suffix}"
            )
        }
        UiLocale::ZhHans => {
            let copy_suffix = if auto_copied { "，已复制" } else { "" };
            format!(
                "{prefix}已将重新 OCR 的文本载入输入框（执行翻译即可覆盖所选记录行）{copy_suffix}"
            )
        }
        UiLocale::Ko => {
            let copy_suffix = if auto_copied { ", 복사됨" } else { "" };
            format!(
                "{prefix}재캡처 OCR 텍스트를 입력창에 불러왔습니다 (번역 실행 시 선택한 행 덮어쓰기){copy_suffix}"
            )
        }
    }
}

pub fn format_status_ocr_only_extraction_done(
    prefix: &str,
    char_count_fmt: &str,
    auto_copied: bool,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => {
            let copy_suffix = if auto_copied {
                "・クリップボードへコピー済"
            } else {
                ""
            };
            format!("{prefix}OCR抽出完了 ({char_count_fmt} 文字{copy_suffix})")
        }
        UiLocale::En => {
            let copy_suffix = if auto_copied {
                ", copied to clipboard"
            } else {
                ""
            };
            format!("{prefix}OCR extraction complete ({char_count_fmt} chars{copy_suffix})")
        }
        UiLocale::ZhHans => {
            let copy_suffix = if auto_copied {
                "，已复制到剪贴板"
            } else {
                ""
            };
            format!("{prefix}OCR 提取完成 ({char_count_fmt} 字符{copy_suffix})")
        }
        UiLocale::Ko => {
            let copy_suffix = if auto_copied {
                ", 클립보드에 복사됨"
            } else {
                ""
            };
            format!("{prefix}OCR 추출 완료 ({char_count_fmt}자{copy_suffix})")
        }
    }
}

pub fn format_status_ocr_skipped_auto_translate_no_key(
    auto_copied: bool,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => {
            let copy_suffix = if auto_copied { "・コピー済" } else { "" };
            format!("OCR抽出完了（APIキー未設定のため自動翻訳をスキップしました）{copy_suffix}")
        }
        UiLocale::En => {
            let copy_suffix = if auto_copied { ", copied" } else { "" };
            format!(
                "OCR extraction complete (auto-translation skipped: API key not set){copy_suffix}"
            )
        }
        UiLocale::ZhHans => {
            let copy_suffix = if auto_copied { "，已复制" } else { "" };
            format!("OCR 提取完成（未设置 API 密钥，已跳过自动翻译）{copy_suffix}")
        }
        UiLocale::Ko => {
            let copy_suffix = if auto_copied { ", 복사됨" } else { "" };
            format!("OCR 추출 완료 (API 키 미설정으로 자동 번역 건너뜀){copy_suffix}")
        }
    }
}

pub fn format_status_ocr_placed_in_input(
    prefix: &str,
    char_count_fmt: &str,
    auto_copied: bool,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => {
            let copy_suffix = if auto_copied {
                "・クリップボードへコピー済"
            } else {
                ""
            };
            format!(
                "{prefix}OCR完了 ({char_count_fmt} 文字を入力欄に反映しました{copy_suffix} — Enter または ▶ で翻訳)"
            )
        }
        UiLocale::En => {
            let copy_suffix = if auto_copied {
                ", copied to clipboard"
            } else {
                ""
            };
            format!(
                "{prefix}OCR complete ({char_count_fmt} chars placed in input{copy_suffix} — press Enter or ▶ to translate)"
            )
        }
        UiLocale::ZhHans => {
            let copy_suffix = if auto_copied {
                "，已复制到剪贴板"
            } else {
                ""
            };
            format!(
                "{prefix}OCR 完成（已将 {char_count_fmt} 字符填入输入框{copy_suffix} — 按 Enter 或 ▶ 翻译）"
            )
        }
        UiLocale::Ko => {
            let copy_suffix = if auto_copied {
                ", 클립보드에 복사됨"
            } else {
                ""
            };
            format!(
                "{prefix}OCR 완료 ({char_count_fmt}자를 입력창에 채웠습니다{copy_suffix} — Enter 또는 ▶로 번역)"
            )
        }
    }
}

// ============================================================================
// System Tray Context Menu & Countdown Tooltip
// ============================================================================

pub const fn tray_toggle_visibility_label(visible_on_screen: bool, locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => {
            if visible_on_screen {
                "トレイに格納"
            } else {
                "ウィンドウを表示"
            }
        }
        UiLocale::En => {
            if visible_on_screen {
                "Hide to Tray"
            } else {
                "Show Window"
            }
        }
        UiLocale::ZhHans => {
            if visible_on_screen {
                "隐藏到托盘"
            } else {
                "显示主窗口"
            }
        }
        UiLocale::Ko => {
            if visible_on_screen {
                "트레이로 숨기기"
            } else {
                "창 표시"
            }
        }
    }
}

pub fn format_tray_cancel_countdown(active_countdown: u32, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("切り取り待機を中止 (残り {active_countdown}秒)"),
        UiLocale::En => format!("Cancel Capture ({active_countdown}s left)"),
        UiLocale::ZhHans => format!("取消延迟截图 (剩余 {active_countdown}秒)"),
        UiLocale::Ko => format!("캡처 취소 ({active_countdown}초 남음)"),
    }
}

pub const fn tray_capture_now_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "切り取り",
        UiLocale::En => "Capture Region",
        UiLocale::ZhHans => "区域截图",
        UiLocale::Ko => "영역 캡처",
    }
}

pub fn format_tray_capture_delayed_label(delay_secs: u32, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("{delay_secs}秒後切り取り"),
        UiLocale::En => format!("Capture in {delay_secs}s"),
        UiLocale::ZhHans => format!("{delay_secs}秒后截图"),
        UiLocale::Ko => format!("{delay_secs}초 후 캡처"),
    }
}

pub const fn tray_no_models_installed_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "モデル未導入 (設定を開く)...",
        UiLocale::En => "No Models Installed (Settings)...",
        UiLocale::ZhHans => "未安装模型 (打开设置)...",
        UiLocale::Ko => "설치된 모델 없음 (설정 열기)...",
    }
}

pub const fn tray_manage_ocr_models_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCRモデル管理...",
        UiLocale::En => "Manage OCR Models...",
        UiLocale::ZhHans => "管理 OCR 模型...",
        UiLocale::Ko => "OCR 모델 관리...",
    }
}

pub const fn tray_switch_ocr_model_submenu_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCRモデル切替",
        UiLocale::En => "Switch OCR Model",
        UiLocale::ZhHans => "切换 OCR 模型",
        UiLocale::Ko => "OCR 모델 전환",
    }
}

pub const fn tray_always_on_top_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "最前面固定",
        UiLocale::En => "Always on Top",
        UiLocale::ZhHans => "窗口置顶",
        UiLocale::Ko => "항상 위",
    }
}

pub const fn tray_settings_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "設定...",
        UiLocale::En => "Settings...",
        UiLocale::ZhHans => "设置...",
        UiLocale::Ko => "설정...",
    }
}

pub const fn tray_exit_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "終了",
        UiLocale::En => "Exit",
        UiLocale::ZhHans => "退出",
        UiLocale::Ko => "종료",
    }
}

pub fn format_tray_countdown_tooltip(
    base_tooltip: &str,
    remaining_secs: u32,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("{base_tooltip} — {remaining_secs}秒後に切り取り (Escで中止)"),
        UiLocale::En => format!("{base_tooltip} — Capturing in {remaining_secs}s (Esc to cancel)"),
        UiLocale::ZhHans => format!("{base_tooltip} — {remaining_secs}秒后截图 (按 Esc 取消)"),
        UiLocale::Ko => format!("{base_tooltip} — {remaining_secs}초 후 캡처 (Esc로 취소)"),
    }
}

// ============================================================================
// Step 2: Typed Hotkey Registration Failure Reason
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyFailReason {
    AlreadyInUse,
    DuplicateToggleHotkey,
    Win32Error(u32),
}

impl HotkeyFailReason {
    pub fn message(self, locale: UiLocale) -> String {
        match locale {
            UiLocale::Ja => match self {
                Self::AlreadyInUse => "他アプリで使用中のため登録不可".to_string(),
                Self::DuplicateToggleHotkey => "表示切替ホットキーと重複しています".to_string(),
                Self::Win32Error(err) => format!("登録失敗 (Win32 error {err})"),
            },
            UiLocale::En => match self {
                Self::AlreadyInUse => "Already in use by another app".to_string(),
                Self::DuplicateToggleHotkey => "Duplicates the toggle window hotkey".to_string(),
                Self::Win32Error(err) => format!("Registration failed (Win32 error {err})"),
            },
            UiLocale::ZhHans => match self {
                Self::AlreadyInUse => "已被其他程序占用，无法注册".to_string(),
                Self::DuplicateToggleHotkey => "与显示切换快捷键重复".to_string(),
                Self::Win32Error(err) => format!("注册失败 (Win32 error {err})"),
            },
            UiLocale::Ko => match self {
                Self::AlreadyInUse => "다른 앱에서 사용 중이므로 등록할 수 없음".to_string(),
                Self::DuplicateToggleHotkey => "표시 전환 단축키와 중복됨".to_string(),
                Self::Win32Error(err) => format!("등록 실패 (Win32 error {err})"),
            },
        }
    }
}

// ============================================================================
// Step 2: Azure Translator v3.0 HTTP Client (`src/azure.rs`)
// ============================================================================

pub const fn azure_err_401(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => {
            "認証エラー (401): APIキーまたはリージョン指定が無効です。⚙ 設定からキーとリージョンを確認してください。"
        }
        UiLocale::En => {
            "Authentication error (401): Invalid API key or region. Check your key and region in Settings."
        }
        UiLocale::ZhHans => {
            "身份验证错误 (401): API 密钥或区域无效。请在“⚙ 设置”中检查您的密钥和区域。"
        }
        UiLocale::Ko => {
            "인증 오류 (401): API 키 또는 리전이 올바르지 않습니다. 설정에서 키와 리전을 확인하세요."
        }
    }
}

pub const fn azure_err_403_403001(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => {
            "月間クォータ上限または制限超過 (403 / code 403001): Azure F0 無料枠の上限に達したか、サブスクリプションが制限されています。"
        }
        UiLocale::En => {
            "Monthly quota or limit exceeded (403 / code 403001): Azure F0 free tier limit reached or subscription restricted."
        }
        UiLocale::ZhHans => {
            "超出月度配额或限制 (403 / code 403001): 已达到 Azure F0 免费额度上限，或订阅受限。"
        }
        UiLocale::Ko => {
            "월간 쿼터 또는 한도 초과 (403 / code 403001): Azure F0 무료 한도에 도달했거나 구독이 제한되었습니다."
        }
    }
}

pub const fn azure_err_403_quota(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "月間クォータ上限超過 (403): Azure F0 無料枠の上限に達した可能性があります。",
        UiLocale::En => {
            "Monthly quota exceeded (403): You may have reached the Azure F0 free tier limit."
        }
        UiLocale::ZhHans => "超出月度配额 (403): 可能已达到 Azure F0 免费层上限。",
        UiLocale::Ko => "월간 쿼터 초과 (403): Azure F0 무료 한도에 도달했을 수 있습니다.",
    }
}

pub const fn azure_err_403_access_denied(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => {
            "アクセス拒否 (403): APIキー・リージョンまたはリソース権限を確認してください。"
        }
        UiLocale::En => {
            "Access denied (403): Check your API key, region, or resource permissions."
        }
        UiLocale::ZhHans => "访问被拒绝 (403): 请检查 API 密钥、区域或资源权限。",
        UiLocale::Ko => "액세스 거부됨 (403): API 키, 리전 또는 리소스 권한을 확인하세요.",
    }
}

pub const fn azure_err_429(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => {
            "レート制限 (429): 短時間の送信上限（約3.3万文字/分）に達しました。少し待ってから再実行してください。"
        }
        UiLocale::En => {
            "Rate limit (429): Short-term request limit (~33k chars/min) reached. Wait a moment and try again."
        }
        UiLocale::ZhHans => {
            "请求速率受限 (429): 已达到短时发送上限（约 3.3 万字符/分钟），请稍候重试。"
        }
        UiLocale::Ko => {
            "요청 속도 제한 (429): 단시간 요청 한도(약 3.3만 자/분)에 도달했습니다. 잠시 후 다시 시도하세요."
        }
    }
}

pub fn format_azure_err_400(detail_msg: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => {
            if detail_msg.is_empty() {
                "リクエスト不正 (400): 言語指定または入力テキストを確認してください。".to_string()
            } else {
                format!("リクエスト不正 (400): {detail_msg}")
            }
        }
        UiLocale::En => {
            if detail_msg.is_empty() {
                "Bad request (400): Check the selected languages or input text.".to_string()
            } else {
                format!("Bad request (400): {detail_msg}")
            }
        }
        UiLocale::ZhHans => {
            if detail_msg.is_empty() {
                "请求无效 (400): 请检查所选语言或输入文本。".to_string()
            } else {
                format!("请求无效 (400): {detail_msg}")
            }
        }
        UiLocale::Ko => {
            if detail_msg.is_empty() {
                "잘못된 요청 (400): 선택한 언어 또는 입력 텍스트를 확인하세요.".to_string()
            } else {
                format!("잘못된 요청 (400): {detail_msg}")
            }
        }
    }
}

pub fn format_azure_err_5xx(http_status: u16, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => {
            format!("Azure サーバーエラー ({http_status}): しばらく待ってから再試行してください。")
        }
        UiLocale::En => format!("Azure server error ({http_status}): Please wait and try again."),
        UiLocale::ZhHans => format!("Azure 服务器错误 ({http_status}): 请稍后重试。"),
        UiLocale::Ko => format!("Azure 서버 오류 ({http_status}): 잠시 후 다시 시도하세요."),
    }
}

pub fn format_azure_err_other_http(
    http_status: u16,
    detail_msg: &str,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => {
            if detail_msg.is_empty() {
                format!("Azure API エラー (HTTP {http_status})")
            } else {
                format!("Azure API エラー (HTTP {http_status}): {detail_msg}")
            }
        }
        UiLocale::En => {
            if detail_msg.is_empty() {
                format!("Azure API error (HTTP {http_status})")
            } else {
                format!("Azure API error (HTTP {http_status}): {detail_msg}")
            }
        }
        UiLocale::ZhHans => {
            if detail_msg.is_empty() {
                format!("Azure API 错误 (HTTP {http_status})")
            } else {
                format!("Azure API 错误 (HTTP {http_status}): {detail_msg}")
            }
        }
        UiLocale::Ko => {
            if detail_msg.is_empty() {
                format!("Azure API 오류 (HTTP {http_status})")
            } else {
                format!("Azure API 오류 (HTTP {http_status}): {detail_msg}")
            }
        }
    }
}

pub const fn azure_err_timeout(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "通信タイムアウト: Azure Translator から時間内に応答がありませんでした。",
        UiLocale::En => "Request timed out: Azure Translator did not respond in time.",
        UiLocale::ZhHans => "请求超时: Azure Translator 未在限定时间内响应。",
        UiLocale::Ko => "요청 시간 초과: Azure Translator가 시간 내에 응답하지 않았습니다.",
    }
}

pub const fn azure_err_connect(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => {
            "接続エラー: エンドポイントへ接続できませんでした。URLおよびネットワーク接続を確認してください。"
        }
        UiLocale::En => {
            "Connection error: Could not connect to endpoint. Check the URL and your network connection."
        }
        UiLocale::ZhHans => "连接错误: 无法连接到终结点，请检查 URL 与网络连接。",
        UiLocale::Ko => "연결 오류: 엔드포인트에 연결할 수 없습니다. URL과 네트워크 연결을 확인하세요.",
    }
}

pub fn format_azure_err_network(sanitized: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("通信エラー: {sanitized}"),
        UiLocale::En => format!("Network error: {sanitized}"),
        UiLocale::ZhHans => format!("网络错误: {sanitized}"),
        UiLocale::Ko => format!("네트워크 오류: {sanitized}"),
    }
}

pub fn format_http_client_init_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("HTTPクライアントの初期化に失敗しました: {err}"),
        UiLocale::En => format!("Failed to initialize HTTP client: {err}"),
        UiLocale::ZhHans => format!("初始化 HTTP 客户端失败: {err}"),
        UiLocale::Ko => format!("HTTP 클라이언트 초기화 실패: {err}"),
    }
}

pub fn format_azure_detect_parse_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("言語検出レスポンスの解析に失敗しました: {err}"),
        UiLocale::En => format!("Failed to parse language detection response: {err}"),
        UiLocale::ZhHans => format!("解析语言检测响应失败: {err}"),
        UiLocale::Ko => format!("언어 감지 응답 구문 분석 실패: {err}"),
    }
}

pub const fn azure_detect_empty_err(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "言語検出レスポンスが空でした。",
        UiLocale::En => "Language detection response was empty.",
        UiLocale::ZhHans => "语言检测响应为空。",
        UiLocale::Ko => "언어 감지 응답이 비어 있습니다.",
    }
}

pub fn format_azure_translate_parse_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("翻訳レスポンスの解析に失敗しました: {err}"),
        UiLocale::En => format!("Failed to parse translation response: {err}"),
        UiLocale::ZhHans => format!("解析翻译响应失败: {err}"),
        UiLocale::Ko => format!("번역 응답 구문 분석 실패: {err}"),
    }
}

pub const fn azure_translate_empty_err(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "翻訳結果が空でした。",
        UiLocale::En => "Translation response was empty.",
        UiLocale::ZhHans => "翻译结果为空。",
        UiLocale::Ko => "번역 응답이 비어 있습니다.",
    }
}

pub fn format_azure_dict_lookup_parse_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("辞書レスポンスの解析に失敗しました: {err}"),
        UiLocale::En => format!("Failed to parse dictionary lookup response: {err}"),
        UiLocale::ZhHans => format!("解析词典查询响应失败: {err}"),
        UiLocale::Ko => format!("사전 검색 응답 구문 분석 실패: {err}"),
    }
}

pub const fn azure_dict_lookup_empty_err(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "辞書レスポンスが空でした。",
        UiLocale::En => "Dictionary lookup response was empty.",
        UiLocale::ZhHans => "词典查询响应为空。",
        UiLocale::Ko => "사전 검색 응답이 비어 있습니다.",
    }
}

pub fn format_azure_dict_examples_parse_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("辞書例文レスポンスの解析に失敗しました: {err}"),
        UiLocale::En => format!("Failed to parse dictionary examples response: {err}"),
        UiLocale::ZhHans => format!("解析词典例句响应失败: {err}"),
        UiLocale::Ko => format!("사전 예문 응답 구문 분석 실패: {err}"),
    }
}

// ============================================================================
// Step 2: Routing & Input Validation (`src/routing.rs`)
// ============================================================================

pub fn format_routing_err_translate_too_long(full_chars: usize, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => {
            format!("入力文字数が上限（50,000文字）を超えています（現在 {full_chars} 文字）。")
        }
        UiLocale::En => {
            format!("Input exceeds the 50,000-character limit (currently {full_chars} chars).")
        }
        UiLocale::ZhHans => {
            format!("输入字数超过 50,000 字符上限（当前 {full_chars} 字符）。")
        }
        UiLocale::Ko => {
            format!("입력 글자 수가 50,000자 한도를 초과했습니다 (현재 {full_chars}자).")
        }
    }
}

pub const fn routing_err_dict_requires_english(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => {
            "辞書引きは英語（en）を含む言語ペアのみ対応しています。自動または対訳翻訳モードをご利用ください。"
        }
        UiLocale::En => {
            "Dictionary lookup only supports language pairs that include English (en). Switch to Auto or Sentence Translation mode."
        }
        UiLocale::ZhHans => {
            "词典查询仅支持包含英语 (en) 的语言对。请切换为“自动”或“仅句子翻译”模式。"
        }
        UiLocale::Ko => {
            "사전 검색은 영어(en)를 포함한 언어 쌍만 지원합니다. 자동 또는 문장 번역 전용 모드를 이용하세요."
        }
    }
}

pub fn format_routing_err_dict_too_long(trimmed_chars: usize, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!(
            "辞書引きの上限は100文字です（現在 {trimmed_chars} 文字）。対訳翻訳モードをご利用ください。"
        ),
        UiLocale::En => format!(
            "Dictionary lookup is limited to 100 characters (currently {trimmed_chars} chars). Switch to Sentence Translation mode."
        ),
        UiLocale::ZhHans => format!(
            "词典查询上限为 100 字符（当前 {trimmed_chars} 字符）。请切换至句子翻译模式。"
        ),
        UiLocale::Ko => format!(
            "사전 검색은 최대 100자까지 가능합니다 (현재 {trimmed_chars}자). 문장 번역 모드를 이용하세요."
        ),
    }
}

pub fn format_routing_err_unsupported_target(code: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("翻訳先言語コード「{code}」は未対応です。"),
        UiLocale::En => format!("Unsupported target language code \"{code}\"."),
        UiLocale::ZhHans => format!("不支持的目标语言代码“{code}”。"),
        UiLocale::Ko => format!("지원하지 않는 대상 언어 코드입니다: \"{code}\"."),
    }
}

pub fn format_routing_err_unsupported_source(code: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("翻訳元言語コード「{code}」は未対応です。"),
        UiLocale::En => format!("Unsupported source language code \"{code}\"."),
        UiLocale::ZhHans => format!("不支持的源语言代码“{code}”。"),
        UiLocale::Ko => format!("지원하지 않는 원본 언어 코드입니다: \"{code}\"."),
    }
}

pub const fn routing_err_same_lang_explicit(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => {
            "翻訳元と翻訳先に同じ言語が指定されているため辞書引きできません。中央の入れ替えボタン（⇄）で翻訳方向を切り替えてください。"
        }
        UiLocale::En => {
            "Cannot look up in dictionary when source and target languages are identical. Click the swap button (⇄) to switch direction."
        }
        UiLocale::ZhHans => {
            "源语言与目标语言相同时无法查询词典。请点击中间的互换按钮 (⇄) 切换翻译方向。"
        }
        UiLocale::Ko => {
            "원본 언어와 대상 언어가 동일하여 사전을 검색할 수 없습니다. 가운데 전환 버튼(⇄)을 눌러 방향을 전환하세요."
        }
    }
}

pub const fn routing_err_same_lang_kana_ja(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => {
            "翻訳元と翻訳先が同じ言語（日本語）のため辞書引きできません。中央の入れ替えボタン（⇄）で翻訳方向を切り替えてください。"
        }
        UiLocale::En => {
            "Cannot look up in dictionary because both source and target languages are Japanese. Click the swap button (⇄) to switch direction."
        }
        UiLocale::ZhHans => {
            "源语言与目标语言均为日语，无法查询词典。请点击中间的互换按钮 (⇄) 切换翻译方向。"
        }
        UiLocale::Ko => {
            "원본 언어와 대상 언어가 모두 일본어이므로 사전을 검색할 수 없습니다. 가운데 전환 버튼(⇄)을 눌러 방향을 전환하세요."
        }
    }
}

pub const fn routing_err_same_lang_detected(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => {
            "翻訳元と翻訳先が同じ言語と判定されたため辞書引きできません。中央の入れ替えボタン（⇄）またはプルダウンで言語を切り替えてください。"
        }
        UiLocale::En => {
            "Cannot look up in dictionary because the detected source language matches the target language. Use the swap button (⇄) or dropdowns to change languages."
        }
        UiLocale::ZhHans => {
            "检测到的源语言与目标语言相同，无法查询词典。请点击互换按钮 (⇄) 或使用下拉菜单更改语言。"
        }
        UiLocale::Ko => {
            "감지된 원본 언어가 대상 언어와 동일하여 사전을 검색할 수 없습니다. 전환 버튼(⇄)이나 드롭다운에서 언어를 변경하세요."
        }
    }
}

// ============================================================================
// Step 2: Background Azure Worker (`src/app/worker.rs`)
// ============================================================================

pub fn format_worker_connection_test_ok(
    language: &str,
    score: f32,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!(
            "接続テスト成功 (HTTP 200 / detect=\"{language}\", score={score:.2}, 消費 0 文字)"
        ),
        UiLocale::En => format!(
            "Connection test succeeded (HTTP 200 / detect=\"{language}\", score={score:.2}, 0 chars billed)"
        ),
        UiLocale::ZhHans => format!(
            "连接测试成功 (HTTP 200 / detect=\"{language}\", score={score:.2}, 计费 0 字符)"
        ),
        UiLocale::Ko => format!(
            "연결 테스트 성공 (HTTP 200 / detect=\"{language}\", score={score:.2}, 과금 0자)"
        ),
    }
}

pub const fn worker_err_empty_input(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "入力テキストが空です。",
        UiLocale::En => "Input text is empty.",
        UiLocale::ZhHans => "输入文本为空。",
        UiLocale::Ko => "입력 텍스트가 비어 있습니다.",
    }
}

pub fn format_worker_err_quota_blocked(limit: u64, locale: UiLocale) -> String {
    let limit_fmt = format_chars_with_commas(limit);
    match locale {
        UiLocale::Ja => format!(
            "ローカルクォータ保護により送信をブロックしました（月間上限 {limit_fmt} 文字を超過します）。"
        ),
        UiLocale::En => {
            format!("Blocked by local quota guard (would exceed the monthly {limit_fmt}-char limit).")
        }
        UiLocale::ZhHans => {
            format!("已被本地配额保护拦截（将超过每月 {limit_fmt} 字符上限）。")
        }
        UiLocale::Ko => {
            format!("로컬 쿼터 보호에 의해 차단되었습니다 (월간 {limit_fmt}자 한도 초과).")
        }
    }
}

pub fn format_worker_err_dict_unsupported_pair(
    from: &str,
    to: &str,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!(
            "選択された言語ペア（{from} → {to}）は Azure 二言語辞書に対応していません。モードを「自動」または「対訳翻訳のみ」に切り替えてください。"
        ),
        UiLocale::En => format!(
            "The selected language pair ({from} → {to}) is not supported by the Azure bilingual dictionary. Switch mode to \"Auto\" or \"Sentence Translation Only\"."
        ),
        UiLocale::ZhHans => format!(
            "所选语言对（{from} → {to}）不支持 Azure 双语词典。请将模式切换为“自动”或“仅句子翻译”。"
        ),
        UiLocale::Ko => format!(
            "선택한 언어 쌍({from} → {to})은 Azure 이중 언어 사전을 지원하지 않습니다. 모드를 \"자동\" 또는 \"문장 번역 전용\"으로 전환하세요."
        ),
    }
}

pub fn format_worker_err_fallback_quota_blocked(limit: u64, locale: UiLocale) -> String {
    let limit_fmt = format_chars_with_commas(limit);
    match locale {
        UiLocale::Ja => format!(
            "辞書該当なし後の対訳フォールバックがローカルクォータ上限（{limit_fmt} 文字）を超えるため停止しました。"
        ),
        UiLocale::En => format!(
            "Stopped fallback translation after empty dictionary result because it would exceed the local quota limit ({limit_fmt} chars)."
        ),
        UiLocale::ZhHans => format!(
            "词典无结果后准备回退至句子翻译时，因将超过本地配额上限（{limit_fmt} 字符）而停止。"
        ),
        UiLocale::Ko => format!(
            "사전 검색 결과가 없어 문장 번역으로 전환하려 했으나 로컬 쿼터 한도({limit_fmt}자)를 초과하여 중단했습니다."
        ),
    }
}

// ============================================================================
// Step 2: Portable Config & Atomic JSON Storage (`src/config.rs`)
// ============================================================================

pub fn format_storage_exe_path_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("実行ファイルパスの取得に失敗しました: {err}"),
        UiLocale::En => format!("Failed to get executable path: {err}"),
        UiLocale::ZhHans => format!("获取可执行文件路径失败: {err}"),
        UiLocale::Ko => format!("실행 파일 경로를 가져오지 못했습니다: {err}"),
    }
}

pub const fn storage_exe_parent_dir_err(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "実行ファイルの親ディレクトリを特定できません",
        UiLocale::En => "Could not determine executable parent directory",
        UiLocale::ZhHans => "无法确定可执行文件的上级目录",
        UiLocale::Ko => "실행 파일의 상위 디렉터리를 확인할 수 없습니다",
    }
}

pub fn format_storage_create_config_dir_err(
    dir: &dyn fmt::Display,
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("設定ディレクトリ {dir} の作成に失敗しました: {err}"),
        UiLocale::En => format!("Failed to create config directory {dir}: {err}"),
        UiLocale::ZhHans => format!("创建配置目录 {dir} 失败: {err}"),
        UiLocale::Ko => format!("설정 디렉터리 {dir} 생성 실패: {err}"),
    }
}

pub fn format_storage_create_dir_err(
    dir: &dyn fmt::Display,
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("ディレクトリ {dir} の作成に失敗しました: {err}"),
        UiLocale::En => format!("Failed to create directory {dir}: {err}"),
        UiLocale::ZhHans => format!("创建目录 {dir} 失败: {err}"),
        UiLocale::Ko => format!("디렉터리 {dir} 생성 실패: {err}"),
    }
}

pub fn format_storage_create_temp_file_err(
    path: &dyn fmt::Display,
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("一時ファイル {path} の作成に失敗しました: {err}"),
        UiLocale::En => format!("Failed to create temporary file {path}: {err}"),
        UiLocale::ZhHans => format!("创建临时文件 {path} 失败: {err}"),
        UiLocale::Ko => format!("임시 파일 {path} 생성 실패: {err}"),
    }
}

pub fn format_storage_write_temp_file_err(
    path: &dyn fmt::Display,
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("一時ファイル {path} への書き込みに失敗しました: {err}"),
        UiLocale::En => format!("Failed to write temporary file {path}: {err}"),
        UiLocale::ZhHans => format!("写入临时文件 {path} 失败: {err}"),
        UiLocale::Ko => format!("임시 파일 {path} 쓰기 실패: {err}"),
    }
}

pub fn format_storage_flush_temp_file_err(
    path: &dyn fmt::Display,
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("一時ファイル {path} のフラッシュに失敗しました: {err}"),
        UiLocale::En => format!("Failed to flush temporary file {path}: {err}"),
        UiLocale::ZhHans => format!("刷新临时文件 {path} 缓冲区失败: {err}"),
        UiLocale::Ko => format!("임시 파일 {path} 플러시 실패: {err}"),
    }
}

pub fn format_storage_atomic_replace_err(
    path: &dyn fmt::Display,
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("ファイル {path} へのアトミック置換に失敗しました: {err}"),
        UiLocale::En => format!("Failed to atomically replace file {path}: {err}"),
        UiLocale::ZhHans => format!("原子替换文件 {path} 失败: {err}"),
        UiLocale::Ko => format!("파일 {path} 원자적 교체 실패: {err}"),
    }
}

pub fn format_storage_read_config_err(
    path: &dyn fmt::Display,
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("設定ファイル {path} の読み込みに失敗しました: {err}"),
        UiLocale::En => format!("Failed to read config file {path}: {err}"),
        UiLocale::ZhHans => format!("读取配置文件 {path} 失败: {err}"),
        UiLocale::Ko => format!("설정 파일 {path} 읽기 실패: {err}"),
    }
}

pub fn format_storage_parse_config_err(
    path: &dyn fmt::Display,
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("設定ファイル {path} のJSON解析に失敗しました: {err}"),
        UiLocale::En => format!("Failed to parse JSON in config file {path}: {err}"),
        UiLocale::ZhHans => format!("解析配置文件 {path} 的 JSON 失败: {err}"),
        UiLocale::Ko => format!("설정 파일 {path}의 JSON 구문 분석 실패: {err}"),
    }
}

pub fn format_storage_serialize_config_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("設定JSONのシリアライズに失敗しました: {err}"),
        UiLocale::En => format!("Failed to serialize config JSON: {err}"),
        UiLocale::ZhHans => format!("序列化配置 JSON 失败: {err}"),
        UiLocale::Ko => format!("설정 JSON 직렬화 실패: {err}"),
    }
}

// ============================================================================
// Step 2: Windows Credential Manager & In-Memory Store (`src/credentials.rs`)
// ============================================================================

pub fn format_cred_win32_read_err(err: u32, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => {
            format!("Windows資格情報マネージャーからの読み取りに失敗しました (Win32 Error: {err})")
        }
        UiLocale::En => {
            format!("Failed to read from Windows Credential Manager (Win32 Error: {err})")
        }
        UiLocale::ZhHans => {
            format!("从 Windows 凭据管理器读取失败 (Win32 Error: {err})")
        }
        UiLocale::Ko => {
            format!("Windows 자격 증명 관리자에서 읽기 실패 (Win32 Error: {err})")
        }
    }
}

pub const fn cred_utf8_decode_err(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "保存されているAPIキーのUTF-8デコードに失敗しました",
        UiLocale::En => "Failed to decode stored API key as UTF-8",
        UiLocale::ZhHans => "无法将已保存的 API 密钥解码为 UTF-8",
        UiLocale::Ko => "저장된 API 키를 UTF-8로 디코딩하지 못했습니다",
    }
}

pub const fn cred_empty_key_err(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "APIキーが空です。有効なAPIキーを入力してください。",
        UiLocale::En => "API key is empty. Please enter a valid API key.",
        UiLocale::ZhHans => "API 密钥为空，请输入有效的 API 密钥。",
        UiLocale::Ko => "API 키가 비어 있습니다. 유효한 API 키를 입력하세요.",
    }
}

pub const fn cred_size_overflow_err(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "APIキーのサイズが上限を超えています。",
        UiLocale::En => "API key size exceeds the maximum limit.",
        UiLocale::ZhHans => "API 密钥长度超过上限。",
        UiLocale::Ko => "API 키 크기가 최대 한도를 초과했습니다.",
    }
}

pub fn format_cred_win32_write_err(err: u32, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => {
            format!("Windows資格情報マネージャーへの保存に失敗しました (Win32 Error: {err})")
        }
        UiLocale::En => {
            format!("Failed to save to Windows Credential Manager (Win32 Error: {err})")
        }
        UiLocale::ZhHans => {
            format!("保存到 Windows 凭据管理器失败 (Win32 Error: {err})")
        }
        UiLocale::Ko => {
            format!("Windows 자격 증명 관리자에 저장 실패 (Win32 Error: {err})")
        }
    }
}

pub fn format_cred_win32_delete_err(err: u32, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => {
            format!("Windows資格情報マネージャーからの削除に失敗しました (Win32 Error: {err})")
        }
        UiLocale::En => {
            format!("Failed to delete from Windows Credential Manager (Win32 Error: {err})")
        }
        UiLocale::ZhHans => {
            format!("从 Windows 凭据管理器删除失败 (Win32 Error: {err})")
        }
        UiLocale::Ko => {
            format!("Windows 자격 증명 관리자에서 삭제 실패 (Win32 Error: {err})")
        }
    }
}

#[cfg_attr(not(test), allow(dead_code))]
pub const fn cred_in_memory_lock_err(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "資格情報メモリストアのロックに失敗しました",
        UiLocale::En => "Failed to lock in-memory credential store",
        UiLocale::ZhHans => "锁定内存凭据存储失败",
        UiLocale::Ko => "인메모리 자격 증명 저장소 잠금 실패",
    }
}

// ============================================================================
// Step 2: Monthly F0 Quota Persistence (`src/quota.rs`)
// ============================================================================

pub fn format_quota_create_dir_err(
    dir: &dyn fmt::Display,
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("クォータ保存ディレクトリ {dir} の作成に失敗しました: {err}"),
        UiLocale::En => format!("Failed to create quota directory {dir}: {err}"),
        UiLocale::ZhHans => format!("创建配额保存目录 {dir} 失败: {err}"),
        UiLocale::Ko => format!("쿼터 저장 디렉터리 {dir} 생성 실패: {err}"),
    }
}

pub fn format_quota_read_file_err(
    path: &dyn fmt::Display,
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("使用量ファイル {path} の読み込みに失敗しました: {err}"),
        UiLocale::En => format!("Failed to read quota usage file {path}: {err}"),
        UiLocale::ZhHans => format!("读取配额用量文件 {path} 失败: {err}"),
        UiLocale::Ko => format!("쿼터 사용량 파일 {path} 읽기 실패: {err}"),
    }
}

pub fn format_quota_parse_file_err(
    path: &dyn fmt::Display,
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("使用量ファイル {path} のJSON解析に失敗しました: {err}"),
        UiLocale::En => format!("Failed to parse JSON in quota usage file {path}: {err}"),
        UiLocale::ZhHans => format!("解析配额用量文件 {path} 的 JSON 失败: {err}"),
        UiLocale::Ko => format!("쿼터 사용량 파일 {path}의 JSON 구문 분석 실패: {err}"),
    }
}

pub fn format_quota_serialize_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("使用量JSONのシリアライズに失敗しました: {err}"),
        UiLocale::En => format!("Failed to serialize quota usage JSON: {err}"),
        UiLocale::ZhHans => format!("序列化配额用量 JSON 失败: {err}"),
        UiLocale::Ko => format!("쿼터 사용량 JSON 직렬화 실패: {err}"),
    }
}

// ============================================================================
// Step 2: Screen Capture Overlay & Clipboard DIB/PNG Decoder (`src/capture.rs`)
// ============================================================================

pub const fn capture_err_virtual_screen_metrics(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "仮想デスクトップの画面サイズ取得に失敗しました。",
        UiLocale::En => "Failed to query virtual desktop screen dimensions.",
        UiLocale::ZhHans => "获取虚拟桌面屏幕尺寸失败。",
        UiLocale::Ko => "가상 데스크톱 화면 크기를 가져오지 못했습니다.",
    }
}

pub const fn capture_err_virtual_screen_too_large(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "仮想デスクトップ解像度が大きすぎます。",
        UiLocale::En => "Virtual desktop resolution is too large.",
        UiLocale::ZhHans => "虚拟桌面分辨率过大。",
        UiLocale::Ko => "가상 데스크톱 해상도가 너무 큽니다.",
    }
}

pub const fn capture_err_get_dc(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "画面デバイスコンテキスト (GetDC) の取得に失敗しました。",
        UiLocale::En => "Failed to acquire screen device context (GetDC).",
        UiLocale::ZhHans => "获取屏幕设备上下文 (GetDC) 失败。",
        UiLocale::Ko => "화면 디바이스 컨텍스트(GetDC)를 가져오지 못했습니다.",
    }
}

pub const fn capture_err_create_compatible_dc(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "互換DC (CreateCompatibleDC) の作成に失敗しました。",
        UiLocale::En => "Failed to create compatible device context (CreateCompatibleDC).",
        UiLocale::ZhHans => "创建兼容设备上下文 (CreateCompatibleDC) 失败。",
        UiLocale::Ko => "호환 디바이스 컨텍스트(CreateCompatibleDC) 생성에 실패했습니다.",
    }
}

pub const fn capture_err_create_dib_section(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "画面キャプチャ用 DIBSection の作成に失敗しました。",
        UiLocale::En => "Failed to create DIBSection for screen capture.",
        UiLocale::ZhHans => "创建屏幕截图 DIBSection 失败。",
        UiLocale::Ko => "화면 캡처용 DIBSection 생성에 실패했습니다.",
    }
}

pub const fn capture_err_bitblt(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "画面キャプチャ (BitBlt) に失敗しました。",
        UiLocale::En => "Screen capture (BitBlt) failed.",
        UiLocale::ZhHans => "屏幕截图 (BitBlt) 失败。",
        UiLocale::Ko => "화면 캡처(BitBlt)에 실패했습니다.",
    }
}

pub const fn capture_err_overlay_canvas(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "範囲選択オーバーレイ用キャンバスの作成に失敗しました。",
        UiLocale::En => "Failed to create region-selection overlay canvas.",
        UiLocale::ZhHans => "创建区域框选遮罩画布失败。",
        UiLocale::Ko => "영역 선택 오버레이 캔버스 생성에 실패했습니다.",
    }
}

pub const fn capture_err_overlay_window(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "範囲選択オーバーレイウィンドウの作成に失敗しました。",
        UiLocale::En => "Failed to create region-selection overlay window.",
        UiLocale::ZhHans => "创建区域框选遮罩窗口失败。",
        UiLocale::Ko => "영역 선택 오버레이 창 생성에 실패했습니다.",
    }
}

pub const fn capture_err_dib_header_too_short(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "クリップボード DIB ヘッダーが短すぎます。",
        UiLocale::En => "Clipboard DIB header is too short.",
        UiLocale::ZhHans => "剪贴板 DIB 文件头过短。",
        UiLocale::Ko => "클립보드 DIB 헤더가 너무 짧습니다.",
    }
}

pub fn format_capture_err_dib_invalid_header_size(bi_size: usize, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("不正な DIB ヘッダーサイズです (biSize={bi_size})"),
        UiLocale::En => format!("Invalid DIB header size (biSize={bi_size})"),
        UiLocale::ZhHans => format!("无效的 DIB 文件头大小 (biSize={bi_size})"),
        UiLocale::Ko => format!("잘못된 DIB 헤더 크기입니다 (biSize={bi_size})"),
    }
}

pub const fn capture_err_dib_dimensions_unsupported(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "DIB 画像の寸法またはプレーン数がサポート範囲外です。",
        UiLocale::En => "DIB image dimensions or plane count are out of supported range.",
        UiLocale::ZhHans => "DIB 图像尺寸或平面数超出支持范围。",
        UiLocale::Ko => "DIB 이미지 크기 또는 평면 수가 지원 범위를 벗어났습니다.",
    }
}

pub const fn capture_err_dib_height_unsupported(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "DIB 画像の高さがサポート範囲外です。",
        UiLocale::En => "DIB image height is out of supported range.",
        UiLocale::ZhHans => "DIB 图像高度超出支持范围。",
        UiLocale::Ko => "DIB 이미지 높이가 지원 범위를 벗어났습니다.",
    }
}

pub const fn capture_err_dib_offset_overflow(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "DIB オフセット計算がオーバーフローしました。",
        UiLocale::En => "DIB pixel offset calculation overflowed.",
        UiLocale::ZhHans => "DIB 像素偏移量计算溢出。",
        UiLocale::Ko => "DIB 픽셀 오프셋 계산에서 오버플로가 발생했습니다.",
    }
}

pub const fn capture_err_dib_buffer_len_overflow(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "DIB バッファ長計算がオーバーフローしました。",
        UiLocale::En => "DIB buffer length calculation overflowed.",
        UiLocale::ZhHans => "DIB 缓冲区长度计算溢出。",
        UiLocale::Ko => "DIB 버퍼 길이 계산에서 오버플로가 발생했습니다.",
    }
}

pub const fn capture_err_dib_24bit_truncated(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "24-bit DIB のピクセルデータが不足しています。",
        UiLocale::En => "24-bit DIB pixel data is truncated.",
        UiLocale::ZhHans => "24 位 DIB 像素数据不完整。",
        UiLocale::Ko => "24비트 DIB 픽셀 데이터가 잘렸습니다.",
    }
}

pub const fn capture_err_dib_pixel_size_too_large(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "DIB ピクセルサイズが大きすぎます。",
        UiLocale::En => "DIB pixel buffer size is too large.",
        UiLocale::ZhHans => "DIB 像素缓冲区过大。",
        UiLocale::Ko => "DIB 픽셀 버퍼 크기가 너무 큽니다.",
    }
}

pub const fn capture_err_dib_32bit_bitfields_missing(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "32-bit BI_BITFIELDS マスクが不足しています。",
        UiLocale::En => "32-bit BI_BITFIELDS color masks are missing.",
        UiLocale::ZhHans => "缺少 32 位 BI_BITFIELDS 颜色掩码。",
        UiLocale::Ko => "32비트 BI_BITFIELDS 색상 마스크가 누락되었습니다.",
    }
}

pub const fn capture_err_dib_32bit_truncated(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "32-bit DIB のピクセルデータが不足しています。",
        UiLocale::En => "32-bit DIB pixel data is truncated.",
        UiLocale::ZhHans => "32 位 DIB 像素数据不完整。",
        UiLocale::Ko => "32비트 DIB 픽셀 데이터가 잘렸습니다.",
    }
}

pub fn format_capture_err_dib_unsupported_format(
    bi_bit_count: u16,
    bi_compression: u32,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!(
            "未対応のクリップボード DIB 形式です ({bi_bit_count}bpp, compression={bi_compression})"
        ),
        UiLocale::En => format!(
            "Unsupported clipboard DIB format ({bi_bit_count}bpp, compression={bi_compression})"
        ),
        UiLocale::ZhHans => format!(
            "不支持的剪贴板 DIB 格式 ({bi_bit_count}bpp, compression={bi_compression})"
        ),
        UiLocale::Ko => format!(
            "지원하지 않는 클립보드 DIB 형식입니다 ({bi_bit_count}bpp, compression={bi_compression})"
        ),
    }
}

pub const fn capture_err_clipboard_busy(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "クリップボードが他アプリで使用中のため開けませんでした。",
        UiLocale::En => "Could not open clipboard because it is in use by another application.",
        UiLocale::ZhHans => "剪贴板正被其他应用程序占用，无法打开。",
        UiLocale::Ko => "다른 애플리케이션에서 클립보드를 사용 중이므로 열 수 없습니다.",
    }
}

pub fn format_capture_err_clipboard_png_decode(
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("クリップボード PNG のデコードに失敗しました: {err}"),
        UiLocale::En => format!("Failed to decode clipboard PNG image: {err}"),
        UiLocale::ZhHans => format!("解码剪贴板 PNG 图像失败: {err}"),
        UiLocale::Ko => format!("클립보드 PNG 이미지 디코딩 실패: {err}"),
    }
}

// ============================================================================
// Step 2: ONNX OCR Pipeline, Manifest, Storage, Downloader & Engines (`src/ocr/*`)
// ============================================================================

// --- `src/ocr/sha256.rs` ---

pub fn format_ocr_sha256_read_err(
    path: &dyn fmt::Display,
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("ファイル {path} の読み込みに失敗しました: {err}"),
        UiLocale::En => format!("Failed to read file {path}: {err}"),
        UiLocale::ZhHans => format!("读取文件 {path} 失败: {err}"),
        UiLocale::Ko => format!("파일 {path} 읽기 실패: {err}"),
    }
}

pub fn format_ocr_sha256_hash_err(
    path: &dyn fmt::Display,
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("ファイル {path} のハッシュ計算中にエラーが発生しました: {err}"),
        UiLocale::En => format!("Error while hashing file {path}: {err}"),
        UiLocale::ZhHans => format!("计算文件 {path} 哈希值时出错: {err}"),
        UiLocale::Ko => format!("파일 {path} 해시 계산 중 오류 발생: {err}"),
    }
}

// --- `src/ocr/mod.rs` ---

pub fn format_ocr_create_models_dir_err(
    dir: &dyn fmt::Display,
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("モデル配置フォルダ {dir} の作成に失敗しました: {err}"),
        UiLocale::En => format!("Failed to create models folder {dir}: {err}"),
        UiLocale::ZhHans => format!("创建模型文件夹 {dir} 失败: {err}"),
        UiLocale::Ko => format!("모델 폴더 {dir} 생성 실패: {err}"),
    }
}

pub fn format_ocr_open_explorer_err(
    dir: &dyn fmt::Display,
    code: isize,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => {
            format!("エクスプローラーでフォルダ {dir} を開けませんでした (code={code})")
        }
        UiLocale::En => format!("Failed to open folder {dir} in Explorer (code={code})"),
        UiLocale::ZhHans => format!("无法在资源管理器中打开文件夹 {dir} (code={code})"),
        UiLocale::Ko => format!("파일 탐색기에서 폴더 {dir}을(를) 열지 못했습니다 (code={code})"),
    }
}

pub const fn ocr_err_invalid_image_dimensions(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "画像サイズが不正です。",
        UiLocale::En => "Invalid image dimensions.",
        UiLocale::ZhHans => "图像尺寸无效。",
        UiLocale::Ko => "이미지 크기가 올바르지 않습니다.",
    }
}

pub const fn ocr_err_empty_or_invalid_image_buffer(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCR対象の画像バッファが空または不正なサイズです。",
        UiLocale::En => "OCR image buffer is empty or has an invalid size.",
        UiLocale::ZhHans => "OCR 图像缓冲区为空或大小无效。",
        UiLocale::Ko => "OCR 이미지 버퍼가 비어 있거나 크기가 올바르지 않습니다.",
    }
}

pub const fn ocr_err_build_preprocessed_image(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCR前処理画像の構築に失敗しました。",
        UiLocale::En => "Failed to construct preprocessed OCR image.",
        UiLocale::ZhHans => "构建 OCR 预处理图像失败。",
        UiLocale::Ko => "OCR 전처리 이미지 구성에 실패했습니다.",
    }
}

pub fn format_ocr_cannot_read_model_file(
    path: &dyn fmt::Display,
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("モデルファイル {path} が読み込めません: {err}"),
        UiLocale::En => format!("Cannot read model file {path}: {err}"),
        UiLocale::ZhHans => format!("无法读取模型文件 {path}: {err}"),
        UiLocale::Ko => format!("모델 파일 {path}을(를) 읽을 수 없습니다: {err}"),
    }
}

pub fn format_ocr_unsupported_engine_for_model(model_id: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => {
            format!("モデル {model_id} のOCRエンジン形式はこのバージョンでは非対応です。")
        }
        UiLocale::En => {
            format!("OCR engine type for model {model_id} is not supported in this version.")
        }
        UiLocale::ZhHans => format!("当前版本不支持模型 {model_id} 的 OCR 引擎类型。"),
        UiLocale::Ko => format!("모델 {model_id}의 OCR 엔진 형식은 이 버전에서 지원되지 않습니다."),
    }
}

pub const fn ocr_err_session_uninitialized(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCRエンジンセッションが未初期化です。",
        UiLocale::En => "OCR engine session is not initialized.",
        UiLocale::ZhHans => "OCR 引擎会话尚未初始化。",
        UiLocale::Ko => "OCR 엔진 세션이 초기화되지 않았습니다.",
    }
}

// --- `src/ocr/manifest.rs` ---

pub fn format_ocr_semver_invalid_format(raw: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("不正なバージョン形式です: {raw}"),
        UiLocale::En => format!("Invalid version format: {raw}"),
        UiLocale::ZhHans => format!("无效的版本号格式: {raw}"),
        UiLocale::Ko => format!("잘못된 버전 형식입니다: {raw}"),
    }
}

pub fn format_ocr_semver_invalid_version(raw: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("不正なセマンティックバージョンです: {raw}"),
        UiLocale::En => format!("Invalid semantic version: {raw}"),
        UiLocale::ZhHans => format!("无效的语义化版本号: {raw}"),
        UiLocale::Ko => format!("잘못된 시맨틱 버전입니다: {raw}"),
    }
}

pub fn format_ocr_semver_major_out_of_range(raw: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("メジャーバージョンが範囲外です: {raw}"),
        UiLocale::En => format!("Major version out of range: {raw}"),
        UiLocale::ZhHans => format!("主版本号超出范围: {raw}"),
        UiLocale::Ko => format!("주 버전이 범위를 벗어났습니다: {raw}"),
    }
}

pub fn format_ocr_semver_minor_out_of_range(raw: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("マイナーバージョンが範囲外です: {raw}"),
        UiLocale::En => format!("Minor version out of range: {raw}"),
        UiLocale::ZhHans => format!("次版本号超出范围: {raw}"),
        UiLocale::Ko => format!("부 버전이 범위를 벗어났습니다: {raw}"),
    }
}

pub fn format_ocr_semver_patch_out_of_range(raw: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("パッチバージョンが範囲外です: {raw}"),
        UiLocale::En => format!("Patch version out of range: {raw}"),
        UiLocale::ZhHans => format!("修订版本号超出范围: {raw}"),
        UiLocale::Ko => format!("패치 버전이 범위를 벗어났습니다: {raw}"),
    }
}

pub fn format_ocr_invalid_sha256_string(trimmed: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("不正なSHA-256ハッシュ文字列です: {trimmed}"),
        UiLocale::En => format!("Invalid SHA-256 hash string: {trimmed}"),
        UiLocale::ZhHans => format!("无效的 SHA-256 哈希字符串: {trimmed}"),
        UiLocale::Ko => format!("잘못된 SHA-256 해시 문자열입니다: {trimmed}"),
    }
}

pub fn format_ocr_invalid_model_id(model_id: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("不正なモデルIDです: {model_id}"),
        UiLocale::En => format!("Invalid model ID: {model_id}"),
        UiLocale::ZhHans => format!("无效的模型 ID: {model_id}"),
        UiLocale::Ko => format!("잘못된 모델 ID입니다: {model_id}"),
    }
}

pub fn format_ocr_empty_model_files(model_id: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("モデル {model_id} のファイル定義が空です。"),
        UiLocale::En => format!("Model {model_id} has no file definitions."),
        UiLocale::ZhHans => format!("模型 {model_id} 的文件定义为空。"),
        UiLocale::Ko => format!("모델 {model_id}에 파일 정의가 없습니다."),
    }
}

pub fn format_ocr_invalid_model_filename(
    model_id: &str,
    fname: &str,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("モデル {model_id} に不正なファイル名が含まれています: {fname}"),
        UiLocale::En => format!("Model {model_id} contains an invalid filename: {fname}"),
        UiLocale::ZhHans => format!("模型 {model_id} 包含无效文件名: {fname}"),
        UiLocale::Ko => format!("모델 {model_id}에 잘못된 파일 이름이 포함되어 있습니다: {fname}"),
    }
}

pub fn format_ocr_duplicate_model_filename(
    model_id: &str,
    fname: &str,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("モデル {model_id} に重複するファイル名が含まれています: {fname}"),
        UiLocale::En => format!("Model {model_id} contains a duplicate filename: {fname}"),
        UiLocale::ZhHans => format!("模型 {model_id} 包含重复文件名: {fname}"),
        UiLocale::Ko => format!("모델 {model_id}에 중복된 파일 이름이 포함되어 있습니다: {fname}"),
    }
}

pub const fn ocr_err_catalog_url_scheme(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => {
            "カタログURLは https:// (またはローカル検証用 http://127.0.0.1) で始まる必要があります。"
        }
        UiLocale::En => {
            "Catalog URL must start with https:// (or http://127.0.0.1 for local testing)."
        }
        UiLocale::ZhHans => "目录 URL 必须以 https:// 开头（本地测试可使用 http://127.0.0.1）。",
        UiLocale::Ko => "카탈로그 URL은 https:// (또는 로컬 테스트용 http://127.0.0.1)로 시작해야 합니다.",
    }
}

pub fn format_ocr_catalog_fetch_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("OCRカタログの取得通信に失敗しました: {err}"),
        UiLocale::En => format!("Failed to fetch OCR catalog: {err}"),
        UiLocale::ZhHans => format!("获取 OCR 模型目录失败: {err}"),
        UiLocale::Ko => format!("OCR 카탈로그 가져오기 실패: {err}"),
    }
}

pub fn format_ocr_catalog_http_status_err(
    status: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("OCRカタログの取得に失敗しました (HTTP {status})"),
        UiLocale::En => format!("Failed to fetch OCR catalog (HTTP {status})"),
        UiLocale::ZhHans => format!("获取 OCR 模型目录失败 (HTTP {status})"),
        UiLocale::Ko => format!("OCR 카탈로그 가져오기 실패 (HTTP {status})"),
    }
}

pub fn format_ocr_catalog_read_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("OCRカタログの受信中にエラーが発生しました: {err}"),
        UiLocale::En => format!("Error while receiving OCR catalog: {err}"),
        UiLocale::ZhHans => format!("接收 OCR 模型目录数据时出错: {err}"),
        UiLocale::Ko => format!("OCR 카탈로그 수신 중 오류 발생: {err}"),
    }
}

pub const fn ocr_err_catalog_size_exceeded(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCRカタログJSONのサイズが上限 (1 MB) を超えています。",
        UiLocale::En => "OCR catalog JSON exceeds the 1 MB size limit.",
        UiLocale::ZhHans => "OCR 模型目录 JSON 超过 1 MB 大小上限。",
        UiLocale::Ko => "OCR 카탈로그 JSON 크기가 한도(1 MB)를 초과했습니다.",
    }
}

pub fn format_ocr_catalog_parse_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("OCRカタログJSONの解析に失敗しました: {err}"),
        UiLocale::En => format!("Failed to parse OCR catalog JSON: {err}"),
        UiLocale::ZhHans => format!("解析 OCR 模型目录 JSON 失败: {err}"),
        UiLocale::Ko => format!("OCR 카탈로그 JSON 구문 분석 실패: {err}"),
    }
}

pub const fn ocr_err_catalog_no_models(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCRカタログ内にモデル定義が含まれていません。",
        UiLocale::En => "OCR catalog contains no model definitions.",
        UiLocale::ZhHans => "OCR 模型目录中未包含任何模型定义。",
        UiLocale::Ko => "OCR 카탈로그에 모델 정의가 포함되어 있지 않습니다.",
    }
}

pub fn format_ocr_catalog_disallowed_file_url(
    model_id: &str,
    filename: &str,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!(
            "モデル {model_id} のファイル {filename} に許可されていないURLスキームが指定されています。"
        ),
        UiLocale::En => {
            format!("Disallowed URL scheme for file {filename} in model {model_id}.")
        }
        UiLocale::ZhHans => format!("模型 {model_id} 的文件 {filename} 使用了不允许的 URL 协议。"),
        UiLocale::Ko => format!("모델 {model_id}의 파일 {filename}에 허용되지 않는 URL 스킴이 지정되었습니다."),
    }
}

pub fn format_ocr_catalog_cache_serialize_err(
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("OCRカタログキャッシュのシリアライズに失敗しました: {err}"),
        UiLocale::En => format!("Failed to serialize OCR catalog cache: {err}"),
        UiLocale::ZhHans => format!("序列化 OCR 模型目录缓存失败: {err}"),
        UiLocale::Ko => format!("OCR 카탈로그 캐시 직렬화 실패: {err}"),
    }
}

// --- `src/ocr/storage.rs` ---

pub fn format_ocr_migrate_copy_err(
    src: &dyn fmt::Display,
    dst: &dyn fmt::Display,
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("モデルファイル {src} から {dst} への移行コピーに失敗しました: {err}"),
        UiLocale::En => format!("Failed to migrate model file from {src} to {dst}: {err}"),
        UiLocale::ZhHans => format!("从 {src} 迁移复制模型文件到 {dst} 失败: {err}"),
        UiLocale::Ko => format!("모델 파일을 {src}에서 {dst}(으)로 마이그레이션 복사 실패: {err}"),
    }
}

pub fn format_ocr_installed_config_missing_or_corrupt(
    expected_id: &str,
    model_dir: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!(
            "OCRモデル {expected_id} ({model_dir}) の構成ファイルまたはモデル本体が見つからないか破損しています。"
        ),
        UiLocale::En => format!(
            "OCR model {expected_id} ({model_dir}) configuration or model files are missing or corrupted."
        ),
        UiLocale::ZhHans => format!(
            "OCR 模型 {expected_id} ({model_dir}) 的配置文件或模型文件缺失或已损坏。"
        ),
        UiLocale::Ko => format!(
            "OCR 모델 {expected_id} ({model_dir})의 구성 파일 또는 모델 파일이 없거나 손상되었습니다."
        ),
    }
}

pub fn format_ocr_installed_engine_unsupported(expected_id: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => {
            format!("OCRモデル {expected_id} のエンジン形式はこのバージョンでは非対応です。")
        }
        UiLocale::En => format!(
            "OCR model {expected_id} uses an engine format not supported in this version."
        ),
        UiLocale::ZhHans => format!("当前版本不支持 OCR 模型 {expected_id} 的引擎格式。"),
        UiLocale::Ko => format!("OCR 모델 {expected_id}의 엔진 형식은 이 버전에서 지원되지 않습니다."),
    }
}

pub fn format_ocr_installed_requires_newer_app(
    expected_id: &str,
    min_app_version: &str,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!(
            "OCRモデル {expected_id} はアプリのバージョン v{min_app_version} 以上が必要です。"
        ),
        UiLocale::En => {
            format!("OCR model {expected_id} requires app version v{min_app_version} or newer.")
        }
        UiLocale::ZhHans => format!("OCR 模型 {expected_id} 需要应用版本 v{min_app_version} 或更高版本。"),
        UiLocale::Ko => format!("OCR 모델 {expected_id}은(는) 앱 버전 v{min_app_version} 이상이 필요합니다."),
    }
}

pub fn format_ocr_delete_invalid_id(model_id: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("不正なモデルIDのため削除を拒否しました: {model_id}"),
        UiLocale::En => format!("Refused deletion due to invalid model ID: {model_id}"),
        UiLocale::ZhHans => format!("因模型 ID 无效而拒绝删除: {model_id}"),
        UiLocale::Ko => format!("잘못된 모델 ID로 인해 삭제가 거부되었습니다: {model_id}"),
    }
}

pub fn format_ocr_delete_path_verify_err(
    target: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("モデル削除先パスの検証に失敗しました: {target}"),
        UiLocale::En => format!("Failed to verify model deletion target path: {target}"),
        UiLocale::ZhHans => format!("校验模型删除目标路径失败: {target}"),
        UiLocale::Ko => format!("모델 삭제 대상 경로 검증 실패: {target}"),
    }
}

pub fn format_ocr_delete_symlink_refused(
    target: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("シンボリックリンク {target} の削除は許可されていません。"),
        UiLocale::En => format!("Refusing to delete symbolic link {target}."),
        UiLocale::ZhHans => format!("拒绝删除符号链接 {target}。"),
        UiLocale::Ko => format!("심볼릭 링크 {target} 삭제는 허용되지 않습니다."),
    }
}

pub fn format_ocr_delete_dir_err(
    target: &dyn fmt::Display,
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("モデルフォルダ {target} の削除に失敗しました: {err}"),
        UiLocale::En => format!("Failed to delete model folder {target}: {err}"),
        UiLocale::ZhHans => format!("删除模型文件夹 {target} 失败: {err}"),
        UiLocale::Ko => format!("모델 폴더 {target} 삭제 실패: {err}"),
    }
}

// --- `src/ocr/downloader.rs` ---

pub fn format_ocr_dl_prepare_onnx_verify_err(
    part_path: &dyn fmt::Display,
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("一時ファイル {part_path} のONNX検証準備に失敗しました: {err}"),
        UiLocale::En => {
            format!("Failed to prepare temporary file {part_path} for ONNX validation: {err}")
        }
        UiLocale::ZhHans => format!("准备临时文件 {part_path} 进行 ONNX 校验失败: {err}"),
        UiLocale::Ko => format!("임시 파일 {part_path}의 ONNX 검증 준비 실패: {err}"),
    }
}

pub fn format_ocr_dl_onnx_verify_err(
    filename: &str,
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => {
            format!("{filename} のONNXモデル検証に失敗しました (破損または不正なデータ): {err}")
        }
        UiLocale::En => {
            format!("ONNX model validation failed for {filename} (corrupted or invalid data): {err}")
        }
        UiLocale::ZhHans => format!("{filename} 的 ONNX 模型校验失败（数据损坏或无效）: {err}"),
        UiLocale::Ko => format!("{filename}의 ONNX 모델 검증 실패 (손상되었거나 잘못된 데이터): {err}"),
    }
}

pub fn format_ocr_dl_restore_temp_err(
    part_path: &dyn fmt::Display,
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("検証済み一時ファイル {part_path} の復元に失敗しました: {err}"),
        UiLocale::En => format!("Failed to restore validated temporary file {part_path}: {err}"),
        UiLocale::ZhHans => format!("恢复已校验的临时文件 {part_path} 失败: {err}"),
        UiLocale::Ko => format!("검증된 임시 파일 {part_path} 복원 실패: {err}"),
    }
}

pub fn format_ocr_dl_read_verify_err(
    filename: &str,
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("{filename} の検証用読み込みに失敗しました: {err}"),
        UiLocale::En => format!("Failed to read {filename} for validation: {err}"),
        UiLocale::ZhHans => format!("读取 {filename} 进行校验失败: {err}"),
        UiLocale::Ko => format!("검증을 위해 {filename} 읽기 실패: {err}"),
    }
}

pub fn format_ocr_dl_empty_file_err(filename: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("{filename} が空ファイルです。"),
        UiLocale::En => format!("{filename} is empty."),
        UiLocale::ZhHans => format!("{filename} 为空文件。"),
        UiLocale::Ko => format!("{filename} 파일이 비어 있습니다."),
    }
}

pub fn format_ocr_dl_invalid_utf8_err(
    filename: &str,
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("{filename} が有効なUTF-8テキストではありません: {err}"),
        UiLocale::En => format!("{filename} is not valid UTF-8 text: {err}"),
        UiLocale::ZhHans => format!("{filename} 不是有效的 UTF-8 文本: {err}"),
        UiLocale::Ko => format!("{filename}이(가) 유효한 UTF-8 텍스트가 아닙니다: {err}"),
    }
}

pub fn format_ocr_dl_empty_dict_or_vocab_err(filename: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("{filename} の辞書・語彙データが空です。"),
        UiLocale::En => format!("Dictionary or vocabulary data in {filename} is empty."),
        UiLocale::ZhHans => format!("{filename} 中的字符字典或词表数据为空。"),
        UiLocale::Ko => format!("{filename}의 사전 또는 어휘 데이터가 비어 있습니다."),
    }
}

pub fn format_ocr_dl_dict_too_few_entries(
    filename: &str,
    count: usize,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => {
            format!("{filename} の文字辞書エントリ数が不足しています ({count} 件 < 最小 10 件)")
        }
        UiLocale::En => {
            format!("Character dictionary {filename} has too few entries ({count} < minimum 10)")
        }
        UiLocale::ZhHans => {
            format!("字符字典 {filename} 条目数不足 ({count} < 最少 10)")
        }
        UiLocale::Ko => {
            format!("문자 사전 {filename}의 항목 수가 부족합니다 ({count} < 최소 10)")
        }
    }
}

pub fn format_ocr_dl_vocab_too_few_entries(
    filename: &str,
    count: usize,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => {
            format!("{filename} の語彙エントリ数が不足しています ({count} 件 < 最小 100 件)")
        }
        UiLocale::En => {
            format!("Vocabulary file {filename} has too few entries ({count} < minimum 100)")
        }
        UiLocale::ZhHans => {
            format!("词表文件 {filename} 条目数不足 ({count} < 最少 100)")
        }
        UiLocale::Ko => {
            format!("어휘 파일 {filename}의 항목 수가 부족합니다 ({count} < 최소 100)")
        }
    }
}

pub fn format_ocr_dl_unsupported_engine(display_name: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => {
            format!("モデル「{display_name}」のエンジン形式はこのバージョンでは非対応です。")
        }
        UiLocale::En => format!(
            "The engine format of model \"{display_name}\" is not supported in this version."
        ),
        UiLocale::ZhHans => format!("当前版本不支持模型“{display_name}”的引擎格式。"),
        UiLocale::Ko => format!("모델 \"{display_name}\"의 엔진 형식은 이 버전에서 지원되지 않습니다."),
    }
}

pub fn format_ocr_dl_requires_newer_app(
    display_name: &str,
    min_app_version: &str,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!(
            "モデル「{display_name}」を利用するにはアプリの新しいバージョン (v{min_app_version} 以上) が必要です。"
        ),
        UiLocale::En => {
            format!("Model \"{display_name}\" requires a newer app version (v{min_app_version} or later).")
        }
        UiLocale::ZhHans => {
            format!("模型“{display_name}”需要更新版本的应用 (v{min_app_version} 或更高版本)。")
        }
        UiLocale::Ko => {
            format!("모델 \"{display_name}\"은(는) 더 최신 앱 버전(v{min_app_version} 이상)이 필요합니다.")
        }
    }
}

pub fn format_ocr_dl_invalid_url(filename: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("{filename} のダウンロードURLが不正または非HTTPSです。"),
        UiLocale::En => format!("Download URL for {filename} is invalid or not HTTPS."),
        UiLocale::ZhHans => format!("{filename} 的下载 URL 无效或未使用 HTTPS。"),
        UiLocale::Ko => format!("{filename}의 다운로드 URL이 잘못되었거나 HTTPS가 아닙니다."),
    }
}

pub fn format_ocr_dl_create_model_dir_err(
    dir: &dyn fmt::Display,
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("モデル保存先 {dir} の作成に失敗しました: {err}"),
        UiLocale::En => format!("Failed to create model directory {dir}: {err}"),
        UiLocale::ZhHans => format!("创建模型目录 {dir} 失败: {err}"),
        UiLocale::Ko => format!("모델 디렉터리 {dir} 생성 실패: {err}"),
    }
}

pub fn format_ocr_dl_request_err(
    filename: &str,
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("{filename} のダウンロード通信に失敗しました: {err}"),
        UiLocale::En => format!("Download request failed for {filename}: {err}"),
        UiLocale::ZhHans => format!("请求下载 {filename} 失败: {err}"),
        UiLocale::Ko => format!("{filename} 다운로드 요청 실패: {err}"),
    }
}

pub fn format_ocr_dl_http_status_err(
    filename: &str,
    status: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("{filename} のダウンロードに失敗しました (HTTP {status})"),
        UiLocale::En => format!("Failed to download {filename} (HTTP {status})"),
        UiLocale::ZhHans => format!("下载 {filename} 失败 (HTTP {status})"),
        UiLocale::Ko => format!("{filename} 다운로드 실패 (HTTP {status})"),
    }
}

pub fn format_ocr_dl_stream_read_err(
    filename: &str,
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("{filename} の受信中に通信エラーが発生しました: {err}"),
        UiLocale::En => format!("Network error while downloading {filename}: {err}"),
        UiLocale::ZhHans => format!("下载 {filename} 过程中发生网络错误: {err}"),
        UiLocale::Ko => format!("{filename} 다운로드 중 네트워크 오류 발생: {err}"),
    }
}

pub fn format_ocr_dl_file_too_small(
    filename: &str,
    downloaded_bytes: u64,
    min_bytes: u64,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!(
            "{filename} のファイルサイズが小さすぎます ({downloaded_bytes} bytes < 最小 {min_bytes} bytes)"
        ),
        UiLocale::En => format!(
            "File size of {filename} is too small ({downloaded_bytes} bytes < minimum {min_bytes} bytes)"
        ),
        UiLocale::ZhHans => format!(
            "{filename} 文件大小过小 ({downloaded_bytes} bytes < 最小 {min_bytes} bytes)"
        ),
        UiLocale::Ko => format!(
            "{filename}의 파일 크기가 너무 작습니다 ({downloaded_bytes} bytes < 최소 {min_bytes} bytes)"
        ),
    }
}

pub fn format_ocr_dl_sha256_mismatch(
    filename: &str,
    expected_sha: &str,
    actual_sha: &str,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!(
            "{filename} のSHA-256ハッシュ検証に失敗しました (期待値: {expected_sha}, 実際: {actual_sha})"
        ),
        UiLocale::En => format!(
            "SHA-256 checksum mismatch for {filename} (expected: {expected_sha}, actual: {actual_sha})"
        ),
        UiLocale::ZhHans => format!(
            "{filename} 的 SHA-256 校验和不匹配 (期望: {expected_sha}, 实际: {actual_sha})"
        ),
        UiLocale::Ko => format!(
            "{filename}의 SHA-256 해시 불일치 (예상: {expected_sha}, 실제: {actual_sha})"
        ),
    }
}

pub fn format_ocr_dl_atomic_promote_err(
    final_path: &dyn fmt::Display,
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("{final_path} へのアトミック配置に失敗しました: {err}"),
        UiLocale::En => format!("Failed to atomically promote file to {final_path}: {err}"),
        UiLocale::ZhHans => format!("原子替换部署文件到 {final_path} 失败: {err}"),
        UiLocale::Ko => format!("{final_path}(으)로 파일 원자적 배치 실패: {err}"),
    }
}

pub fn format_ocr_dl_serialize_config_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("model_config.json のシリアライズに失敗しました: {err}"),
        UiLocale::En => format!("Failed to serialize model_config.json: {err}"),
        UiLocale::ZhHans => format!("序列化 model_config.json 失败: {err}"),
        UiLocale::Ko => format!("model_config.json 직렬화 실패: {err}"),
    }
}

// --- `src/ocr/dict_loader.rs` ---

pub fn format_ocr_dict_read_err(
    path: &dyn fmt::Display,
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("文字辞書ファイル ({path}) の読み込みに失敗しました: {err}"),
        UiLocale::En => format!("Failed to read character dictionary file ({path}): {err}"),
        UiLocale::ZhHans => format!("读取字符字典文件 ({path}) 失败: {err}"),
        UiLocale::Ko => format!("문자 사전 파일 ({path}) 읽기 실패: {err}"),
    }
}

pub fn format_ocr_dict_utf8_err(
    path: &dyn fmt::Display,
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => {
            format!("文字辞書ファイル ({path}) が有効なUTF-8テキストではありません: {err}")
        }
        UiLocale::En => {
            format!("Character dictionary file ({path}) is not valid UTF-8 text: {err}")
        }
        UiLocale::ZhHans => format!("字符字典文件 ({path}) 不是有效的 UTF-8 文本: {err}"),
        UiLocale::Ko => format!("문자 사전 파일 ({path})이(가) 유효한 UTF-8 텍스트가 아닙니다: {err}"),
    }
}

pub fn format_ocr_dict_missing_yaml_section(filename: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("{filename} 内に `character_dict:` セクションが見つかりません。"),
        UiLocale::En => format!("`character_dict:` section not found in {filename}."),
        UiLocale::ZhHans => format!("在 {filename} 中未找到 `character_dict:` 字段。"),
        UiLocale::Ko => format!("{filename}에서 `character_dict:` 섹션을 찾을 수 없습니다."),
    }
}

pub fn format_ocr_dict_invalid_yaml_seq_line(
    filename: &str,
    trimmed: &str,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => {
            format!("{filename} の `character_dict` に不正なYAMLシーケンス行があります: {trimmed}")
        }
        UiLocale::En => {
            format!("Invalid YAML sequence line in `character_dict` of {filename}: {trimmed}")
        }
        UiLocale::ZhHans => {
            format!("{filename} 的 `character_dict` 中存在无效的 YAML 序列行: {trimmed}")
        }
        UiLocale::Ko => {
            format!("{filename}의 `character_dict`에 잘못된 YAML 시퀀스 줄이 있습니다: {trimmed}")
        }
    }
}

pub fn format_ocr_dict_empty_yaml_section(filename: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("{filename} の `character_dict` が空です。"),
        UiLocale::En => format!("`character_dict` in {filename} is empty."),
        UiLocale::ZhHans => format!("{filename} 中的 `character_dict` 为空。"),
        UiLocale::Ko => format!("{filename}의 `character_dict`가 비어 있습니다."),
    }
}

pub fn format_ocr_dict_trailing_quote_token(
    filename: &str,
    rest: &str,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => {
            format!("{filename} のクォート文字列末尾に不正なトークンがあります: {rest}")
        }
        UiLocale::En => format!("Unexpected trailing token after quoted string in {filename}: {rest}"),
        UiLocale::ZhHans => format!("{filename} 中引号字符串末尾存在多余标记: {rest}"),
        UiLocale::Ko => format!("{filename}의 따옴표 문자열 뒤에 잘못된 토큰이 있습니다: {rest}"),
    }
}

pub fn format_ocr_dict_unclosed_single_quote(
    filename: &str,
    raw_val: &str,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => {
            format!("{filename} のシングルクォート文字列が閉じられていません: {raw_val}")
        }
        UiLocale::En => format!("Unclosed single-quoted string in {filename}: {raw_val}"),
        UiLocale::ZhHans => format!("{filename} 中的单引号字符串未闭合: {raw_val}"),
        UiLocale::Ko => format!("{filename}에 닫히지 않은 작은따옴표 문자열이 있습니다: {raw_val}"),
    }
}

pub fn format_ocr_dict_short_hex_escape(filename: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("{filename} のUnicode/16進エスケープの桁数が不足しています。"),
        UiLocale::En => format!("Incomplete Unicode/hex escape sequence in {filename}."),
        UiLocale::ZhHans => format!("{filename} 中的 Unicode/十六进制转义序列不完整。"),
        UiLocale::Ko => format!("{filename}의 유니코드/16진수 이스케이프 시퀀스가 불완전합니다."),
    }
}

pub fn format_ocr_dict_invalid_hex_char(
    filename: &str,
    ch: char,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => {
            format!("{filename} の16進エスケープに不正な文字 `{ch}` が含まれています。")
        }
        UiLocale::En => format!("Invalid character `{ch}` in hex escape in {filename}."),
        UiLocale::ZhHans => format!("{filename} 的十六进制转义中包含无效字符 `{ch}`。"),
        UiLocale::Ko => format!("{filename}의 16진수 이스케이프에 잘못된 문자 `{ch}`가 포함되어 있습니다."),
    }
}

pub fn format_ocr_dict_incomplete_double_quote_escape(
    filename: &str,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => {
            format!("{filename} のダブルクォート文字列末尾に未完了のエスケープがあります。")
        }
        UiLocale::En => {
            format!("Incomplete escape sequence at end of double-quoted string in {filename}.")
        }
        UiLocale::ZhHans => format!("{filename} 中双引号字符串末尾存在未完成的转义序列。"),
        UiLocale::Ko => format!("{filename}의 큰따옴표 문자열 끝에 불완전한 이스케이프가 있습니다."),
    }
}

pub fn format_ocr_dict_invalid_hex_byte(
    filename: &str,
    code: u32,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("{filename} の \\x{code:02X} が無効な文字コードです。"),
        UiLocale::En => format!("Invalid character code \\x{code:02X} in {filename}."),
        UiLocale::ZhHans => format!("{filename} 中的 \\x{code:02X} 是无效字符代码。"),
        UiLocale::Ko => format!("{filename}의 \\x{code:02X}은(는) 유효하지 않은 문자 코드입니다."),
    }
}

pub fn format_ocr_dict_lone_high_surrogate(
    filename: &str,
    cu1: u16,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => {
            format!("{filename} に単独の上位サロゲート \\u{cu1:04X} が含まれています。")
        }
        UiLocale::En => format!("Lone UTF-16 high surrogate \\u{cu1:04X} in {filename}."),
        UiLocale::ZhHans => format!("{filename} 中包含孤立的 UTF-16 高位代理项 \\u{cu1:04X}。"),
        UiLocale::Ko => format!("{filename}에 단독 UTF-16 상위 서로게이트 \\u{cu1:04X}가 포함되어 있습니다."),
    }
}

pub fn format_ocr_dict_invalid_low_surrogate(
    filename: &str,
    cu2: u16,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => {
            format!("{filename} のサロゲートペア下位コード \\u{cu2:04X} が不正です。")
        }
        UiLocale::En => format!("Invalid UTF-16 low surrogate \\u{cu2:04X} in {filename}."),
        UiLocale::ZhHans => format!("{filename} 中的 UTF-16 低位代理项 \\u{cu2:04X} 无效。"),
        UiLocale::Ko => format!("{filename}의 UTF-16 하위 서로게이트 \\u{cu2:04X}가 올바르지 않습니다."),
    }
}

pub fn format_ocr_dict_invalid_surrogate_pair(
    filename: &str,
    scalar: u32,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("{filename} のサロゲートペア U+{scalar:04X} が不正です。"),
        UiLocale::En => format!("Invalid surrogate pair U+{scalar:04X} in {filename}."),
        UiLocale::ZhHans => format!("{filename} 中的代理项对 U+{scalar:04X} 无效。"),
        UiLocale::Ko => format!("{filename}의 서로게이트 쌍 U+{scalar:04X}가 올바르지 않습니다."),
    }
}

pub fn format_ocr_dict_lone_low_surrogate(
    filename: &str,
    cu1: u16,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => {
            format!("{filename} に単独の下位サロゲート \\u{cu1:04X} が含まれています。")
        }
        UiLocale::En => format!("Lone UTF-16 low surrogate \\u{cu1:04X} in {filename}."),
        UiLocale::ZhHans => format!("{filename} 中包含孤立的 UTF-16 低位代理项 \\u{cu1:04X}。"),
        UiLocale::Ko => format!("{filename}에 단독 UTF-16 하위 서로게이트 \\u{cu1:04X}가 포함되어 있습니다."),
    }
}

pub fn format_ocr_dict_invalid_u16_scalar(
    filename: &str,
    cu1: u16,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("{filename} の \\u{cu1:04X} が無効なUnicode値です。"),
        UiLocale::En => format!("Invalid Unicode value \\u{cu1:04X} in {filename}."),
        UiLocale::ZhHans => format!("{filename} 中的 \\u{cu1:04X} 是无效的 Unicode 值。"),
        UiLocale::Ko => format!("{filename}의 \\u{cu1:04X}은(는) 유효하지 않은 유니코드 값입니다."),
    }
}

pub fn format_ocr_dict_invalid_u32_scalar(
    filename: &str,
    scalar: u32,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("{filename} の \\U{scalar:08X} が無効なUnicodeスカラ値です。"),
        UiLocale::En => format!("Invalid Unicode scalar value \\U{scalar:08X} in {filename}."),
        UiLocale::ZhHans => format!("{filename} 中的 \\U{scalar:08X} 是无效的 Unicode 标量值。"),
        UiLocale::Ko => format!("{filename}의 \\U{scalar:08X}은(는) 유효하지 않은 유니코드 스칼라 값입니다."),
    }
}

pub fn format_ocr_dict_unsupported_yaml_escape(
    filename: &str,
    other: char,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => {
            format!("{filename} に未対応のYAMLエスケープシーケンス `\\{other}` があります。")
        }
        UiLocale::En => format!("Unsupported YAML escape sequence `\\{other}` in {filename}."),
        UiLocale::ZhHans => format!("{filename} 中存在不支持的 YAML 转义序列 `\\{other}`。"),
        UiLocale::Ko => format!("{filename}에 지원되지 않는 YAML 이스케이프 시퀀스 `\\{other}`가 있습니다."),
    }
}

pub fn format_ocr_dict_unclosed_double_quote(filename: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("{filename} のダブルクォート文字列が閉じられていません。"),
        UiLocale::En => format!("Unclosed double-quoted string in {filename}."),
        UiLocale::ZhHans => format!("{filename} 中的双引号字符串未闭合。"),
        UiLocale::Ko => format!("{filename}에 닫히지 않은 큰따옴표 문자열이 있습니다."),
    }
}

pub fn format_ocr_dict_empty_plain(filename: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("{filename} の文字辞書が空です。"),
        UiLocale::En => format!("Character dictionary {filename} is empty."),
        UiLocale::ZhHans => format!("字符字典 {filename} 为空。"),
        UiLocale::Ko => format!("문자 사전 {filename}이(가) 비어 있습니다."),
    }
}

// --- `src/ocr/engine_ocrs.rs` & `src/ocr/engine_paddle.rs` shared model-load helpers ---

pub fn format_ocr_missing_det_onnx_def(model_id: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("モデル {model_id} に検出用ONNXファイル定義がありません。"),
        UiLocale::En => format!("Model {model_id} is missing a detection ONNX file definition."),
        UiLocale::ZhHans => format!("模型 {model_id} 缺少检测 ONNX 文件定义。"),
        UiLocale::Ko => format!("모델 {model_id}에 검출용 ONNX 파일 정의가 없습니다."),
    }
}

pub fn format_ocr_missing_rec_onnx_def(model_id: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("モデル {model_id} に認識用ONNXファイル定義がありません。"),
        UiLocale::En => format!("Model {model_id} is missing a recognition ONNX file definition."),
        UiLocale::ZhHans => format!("模型 {model_id} 缺少识别 ONNX 文件定义。"),
        UiLocale::Ko => format!("모델 {model_id}에 인식용 ONNX 파일 정의가 없습니다."),
    }
}

pub fn format_ocr_missing_dict_def(model_id: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("モデル {model_id} に文字辞書ファイル定義がありません。"),
        UiLocale::En => {
            format!("Model {model_id} is missing a character dictionary file definition.")
        }
        UiLocale::ZhHans => format!("模型 {model_id} 缺少字符字典文件定义。"),
        UiLocale::Ko => format!("모델 {model_id}에 문자 사전 파일 정의가 없습니다."),
    }
}

pub fn format_ocr_det_onnx_init_err(
    path: &dyn fmt::Display,
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("検出モデル ({path}) のONNX初期化に失敗しました: {err}"),
        UiLocale::En => format!("Failed to initialize detection ONNX model ({path}): {err}"),
        UiLocale::ZhHans => format!("初始化检测 ONNX 模型 ({path}) 失败: {err}"),
        UiLocale::Ko => format!("검출 ONNX 모델 ({path}) 초기화 실패: {err}"),
    }
}

pub fn format_ocr_rec_onnx_init_err(
    path: &dyn fmt::Display,
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("認識モデル ({path}) のONNX初期化に失敗しました: {err}"),
        UiLocale::En => format!("Failed to initialize recognition ONNX model ({path}): {err}"),
        UiLocale::ZhHans => format!("初始化识别 ONNX 模型 ({path}) 失败: {err}"),
        UiLocale::Ko => format!("인식 ONNX 모델 ({path}) 초기화 실패: {err}"),
    }
}

pub fn format_ocr_ocrs_engine_init_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("OCRエンジンの初期化に失敗しました: {err}"),
        UiLocale::En => format!("Failed to initialize OCR engine: {err}"),
        UiLocale::ZhHans => format!("初始化 OCR 引擎失败: {err}"),
        UiLocale::Ko => format!("OCR 엔진 초기화 실패: {err}"),
    }
}

pub fn format_ocr_ocrs_image_source_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("OCR入力画像の変換に失敗しました: {err}"),
        UiLocale::En => format!("Failed to convert OCR input image: {err}"),
        UiLocale::ZhHans => format!("转换 OCR 输入图像失败: {err}"),
        UiLocale::Ko => format!("OCR 입력 이미지 변환 실패: {err}"),
    }
}

pub fn format_ocr_ocrs_prepare_input_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("OCR入力テンソルの生成に失敗しました: {err}"),
        UiLocale::En => format!("Failed to prepare OCR input tensor: {err}"),
        UiLocale::ZhHans => format!("构建 OCR 输入张量失败: {err}"),
        UiLocale::Ko => format!("OCR 입력 텐서 준비 실패: {err}"),
    }
}

pub fn format_ocr_ocrs_detect_words_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("テキスト領域検出に失敗しました: {err}"),
        UiLocale::En => format!("Failed to detect text regions: {err}"),
        UiLocale::ZhHans => format!("检测文本区域失败: {err}"),
        UiLocale::Ko => format!("텍스트 영역 검출 실패: {err}"),
    }
}

pub fn format_ocr_ocrs_recognize_text_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("OCRテキスト認識に失敗しました: {err}"),
        UiLocale::En => format!("Failed to recognize OCR text: {err}"),
        UiLocale::ZhHans => format!("OCR 文本识别失败: {err}"),
        UiLocale::Ko => format!("OCR 텍스트 인식 실패: {err}"),
    }
}

// --- `src/ocr/engine_paddle.rs` ---

pub fn format_ocr_paddle_empty_dict(path: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("文字辞書 ({path}) のエントリが空です。"),
        UiLocale::En => format!("Character dictionary ({path}) has no entries."),
        UiLocale::ZhHans => format!("字符字典 ({path}) 条目为空。"),
        UiLocale::Ko => format!("문자 사전 ({path})에 항목이 없습니다."),
    }
}

pub const fn ocr_detection_model_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "検出モデル",
        UiLocale::En => "Detection model",
        UiLocale::ZhHans => "检测模型",
        UiLocale::Ko => "검출 모델",
    }
}

pub const fn ocr_recognition_model_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "認識モデル",
        UiLocale::En => "Recognition model",
        UiLocale::ZhHans => "识别模型",
        UiLocale::Ko => "인식 모델",
    }
}

pub fn format_ocr_paddle_input_node_not_found(
    model_label: &str,
    name: &str,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("{model_label}に入力ノード `{name}` が見つかりません。"),
        UiLocale::En => format!("Input node `{name}` not found in {model_label}."),
        UiLocale::ZhHans => format!("在{model_label}中未找到输入节点 `{name}`。"),
        UiLocale::Ko => format!("{model_label}에서 입력 노드 `{name}`을(를) 찾을 수 없습니다."),
    }
}

pub fn format_ocr_paddle_no_input_nodes(model_label: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("{model_label}に入力ノードが存在しません。"),
        UiLocale::En => format!("{model_label} has no input nodes."),
        UiLocale::ZhHans => format!("{model_label}没有输入节点。"),
        UiLocale::Ko => format!("{model_label}에 입력 노드가 없습니다."),
    }
}

pub fn format_ocr_paddle_det_output_node_not_found(name: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("検出モデルに出力ノード `{name}` が見つかりません。"),
        UiLocale::En => format!("Output node `{name}` not found in detection model."),
        UiLocale::ZhHans => format!("在检测模型中未找到输出节点 `{name}`。"),
        UiLocale::Ko => format!("검출 모델에서 출력 노드 `{name}`을(를) 찾을 수 없습니다."),
    }
}

pub const fn ocr_paddle_det_no_output_nodes(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "検出モデルに出力ノードが存在しません。",
        UiLocale::En => "Detection model has no output nodes.",
        UiLocale::ZhHans => "检测模型没有输出节点。",
        UiLocale::Ko => "검출 모델에 출력 노드가 없습니다.",
    }
}

pub fn format_ocr_paddle_rec_output_node_not_found(name: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("認識モデルに出力ノード `{name}` が見つかりません。"),
        UiLocale::En => format!("Output node `{name}` not found in recognition model."),
        UiLocale::ZhHans => format!("在识别模型中未找到输出节点 `{name}`。"),
        UiLocale::Ko => format!("인식 모델에서 출력 노드 `{name}`을(를) 찾을 수 없습니다."),
    }
}

pub const fn ocr_paddle_rec_no_output_nodes(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "認識モデルに出力ノードが存在しません。",
        UiLocale::En => "Recognition model has no output nodes.",
        UiLocale::ZhHans => "识别模型没有输出节点。",
        UiLocale::Ko => "인식 모델에 출력 노드가 없습니다.",
    }
}

pub fn format_ocr_paddle_dbnet_input_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("DBNet入力テンソルの構築に失敗しました: {err}"),
        UiLocale::En => format!("Failed to construct DBNet input tensor: {err}"),
        UiLocale::ZhHans => format!("构建 DBNet 输入张量失败: {err}"),
        UiLocale::Ko => format!("DBNet 입력 텐서 구성 실패: {err}"),
    }
}

pub fn format_ocr_paddle_dbnet_run_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("DBNetテキスト検出の推論に失敗しました: {err}"),
        UiLocale::En => format!("DBNet text detection inference failed: {err}"),
        UiLocale::ZhHans => format!("DBNet 文本检测推理失败: {err}"),
        UiLocale::Ko => format!("DBNet 텍스트 검출 추론 실패: {err}"),
    }
}

pub fn format_ocr_paddle_ctc_input_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("CTC認識入力テンソルの構築に失敗しました: {err}"),
        UiLocale::En => format!("Failed to construct CTC recognition input tensor: {err}"),
        UiLocale::ZhHans => format!("构建 CTC 识别输入张量失败: {err}"),
        UiLocale::Ko => format!("CTC 인식 입력 텐서 구성 실패: {err}"),
    }
}

pub fn format_ocr_paddle_ctc_run_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("CTCテキスト認識の推論に失敗しました: {err}"),
        UiLocale::En => format!("CTC text recognition inference failed: {err}"),
        UiLocale::ZhHans => format!("CTC 文本识别推理失败: {err}"),
        UiLocale::Ko => format!("CTC 텍스트 인식 추론 실패: {err}"),
    }
}

pub fn format_ocr_paddle_ctc_output_shape_err(
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("CTC認識出力テンソル形状の展開に失敗しました: {err}"),
        UiLocale::En => format!("Failed to unpack CTC recognition output tensor shape: {err}"),
        UiLocale::ZhHans => format!("解析 CTC 识别输出张量形状失败: {err}"),
        UiLocale::Ko => format!("CTC 인식 출력 텐서 형상 언패킹 실패: {err}"),
    }
}

pub fn format_ocr_paddle_ctc_invalid_batch(
    d0: usize,
    d1: usize,
    num_classes: usize,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => {
            format!("CTC認識出力テンソルのバッチ次元が不正です: [{d0}, {d1}, {num_classes}]")
        }
        UiLocale::En => format!(
            "Invalid batch dimension in CTC recognition output tensor: [{d0}, {d1}, {num_classes}]"
        ),
        UiLocale::ZhHans => {
            format!("CTC 识别输出张量的批次维度无效: [{d0}, {d1}, {num_classes}]")
        }
        UiLocale::Ko => {
            format!("CTC 인식 출력 텐서의 배치 차원이 올바르지 않습니다: [{d0}, {d1}, {num_classes}]")
        }
    }
}

pub fn format_ocr_paddle_dbnet_4d_unpack_err(
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("DBNet 4D出力テンソルの展開に失敗しました: {err}"),
        UiLocale::En => format!("Failed to unpack DBNet 4D output tensor: {err}"),
        UiLocale::ZhHans => format!("解析 DBNet 4D 输出张量失败: {err}"),
        UiLocale::Ko => format!("DBNet 4D 출력 텐서 언패킹 실패: {err}"),
    }
}

pub fn format_ocr_paddle_dbnet_4d_empty(
    b: usize,
    c: usize,
    map_h: usize,
    map_w: usize,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("DBNet出力テンソルの形状が空です: [{b}, {c}, {map_h}, {map_w}]"),
        UiLocale::En => format!("DBNet output tensor shape is empty: [{b}, {c}, {map_h}, {map_w}]"),
        UiLocale::ZhHans => format!("DBNet 输出张量形状为空: [{b}, {c}, {map_h}, {map_w}]"),
        UiLocale::Ko => format!("DBNet 출력 텐서 형상이 비어 있습니다: [{b}, {c}, {map_h}, {map_w}]"),
    }
}

pub fn format_ocr_paddle_dbnet_3d_unpack_err(
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("DBNet 3D出力テンソルの展開に失敗しました: {err}"),
        UiLocale::En => format!("Failed to unpack DBNet 3D output tensor: {err}"),
        UiLocale::ZhHans => format!("解析 DBNet 3D 输出张量失败: {err}"),
        UiLocale::Ko => format!("DBNet 3D 출력 텐서 언패킹 실패: {err}"),
    }
}

pub fn format_ocr_paddle_dbnet_3d_empty(
    b: usize,
    map_h: usize,
    map_w: usize,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("DBNet出力テンソルの形状が空です: [{b}, {map_h}, {map_w}]"),
        UiLocale::En => format!("DBNet output tensor shape is empty: [{b}, {map_h}, {map_w}]"),
        UiLocale::ZhHans => format!("DBNet 输出张量形状为空: [{b}, {map_h}, {map_w}]"),
        UiLocale::Ko => format!("DBNet 출력 텐서 형상이 비어 있습니다: [{b}, {map_h}, {map_w}]"),
    }
}

// --- `src/ocr/engine_manga.rs` ---

pub const fn ocr_manga_vocab_empty_err(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "語彙データ (vocab.txt) が空です。",
        UiLocale::En => "Vocabulary data (vocab.txt) is empty.",
        UiLocale::ZhHans => "词表数据 (vocab.txt) 为空。",
        UiLocale::Ko => "어휘 데이터(vocab.txt)가 비어 있습니다.",
    }
}

pub fn format_ocr_manga_vocab_too_few_entries(count: usize, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => {
            format!("語彙データ (vocab.txt) のエントリ数が不足しています ({count} 件 < 最小 10 件)")
        }
        UiLocale::En => {
            format!("Vocabulary data (vocab.txt) has too few entries ({count} < minimum 10)")
        }
        UiLocale::ZhHans => {
            format!("词表数据 (vocab.txt) 条目数不足 ({count} < 最少 10)")
        }
        UiLocale::Ko => {
            format!("어휘 데이터(vocab.txt)의 항목 수가 부족합니다 ({count} < 최소 10)")
        }
    }
}

pub fn format_ocr_manga_missing_encoder_def(model_id: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("モデル {model_id} にエンコーダONNXファイル定義がありません。"),
        UiLocale::En => format!("Model {model_id} is missing an encoder ONNX file definition."),
        UiLocale::ZhHans => format!("模型 {model_id} 缺少编码器 ONNX 文件定义。"),
        UiLocale::Ko => format!("모델 {model_id}에 인코더 ONNX 파일 정의가 없습니다."),
    }
}

pub fn format_ocr_manga_missing_decoder_def(model_id: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("モデル {model_id} にデコーダONNXファイル定義がありません。"),
        UiLocale::En => format!("Model {model_id} is missing a decoder ONNX file definition."),
        UiLocale::ZhHans => format!("模型 {model_id} 缺少解码器 ONNX 文件定义。"),
        UiLocale::Ko => format!("모델 {model_id}에 디코더 ONNX 파일 정의가 없습니다."),
    }
}

pub fn format_ocr_manga_missing_vocab_def(model_id: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => {
            format!("モデル {model_id} に語彙ファイル (vocab.txt) 定義がありません。")
        }
        UiLocale::En => {
            format!("Model {model_id} is missing a vocabulary file (vocab.txt) definition.")
        }
        UiLocale::ZhHans => format!("模型 {model_id} 缺少词表文件 (vocab.txt) 定义。"),
        UiLocale::Ko => format!("모델 {model_id}에 어휘 파일(vocab.txt) 정의가 없습니다."),
    }
}

pub fn format_ocr_manga_encoder_init_err(
    path: &dyn fmt::Display,
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("エンコーダモデル ({path}) のONNX初期化に失敗しました: {err}"),
        UiLocale::En => format!("Failed to initialize encoder ONNX model ({path}): {err}"),
        UiLocale::ZhHans => format!("初始化编码器 ONNX 模型 ({path}) 失败: {err}"),
        UiLocale::Ko => format!("인코더 ONNX 모델 ({path}) 초기화 실패: {err}"),
    }
}

pub fn format_ocr_manga_decoder_init_err(
    path: &dyn fmt::Display,
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("デコーダモデル ({path}) のONNX初期化に失敗しました: {err}"),
        UiLocale::En => format!("Failed to initialize decoder ONNX model ({path}): {err}"),
        UiLocale::ZhHans => format!("初始化解码器 ONNX 模型 ({path}) 失败: {err}"),
        UiLocale::Ko => format!("디코더 ONNX 모델 ({path}) 초기화 실패: {err}"),
    }
}

pub fn format_ocr_manga_vocab_read_err(
    path: &dyn fmt::Display,
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("語彙ファイル ({path}) の読み込みに失敗しました: {err}"),
        UiLocale::En => format!("Failed to read vocabulary file ({path}): {err}"),
        UiLocale::ZhHans => format!("读取词表文件 ({path}) 失败: {err}"),
        UiLocale::Ko => format!("어휘 파일 ({path}) 읽기 실패: {err}"),
    }
}

pub const fn ocr_manga_encoder_no_input_node(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "エンコーダモデルに入力ノードが存在しません。",
        UiLocale::En => "Encoder model has no input nodes.",
        UiLocale::ZhHans => "编码器模型没有输入节点。",
        UiLocale::Ko => "인코더 모델에 입력 노드가 없습니다.",
    }
}

pub const fn ocr_manga_encoder_no_output_node(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "エンコーダモデルに出力ノードが存在しません。",
        UiLocale::En => "Encoder model has no output nodes.",
        UiLocale::ZhHans => "编码器模型没有输出节点。",
        UiLocale::Ko => "인코더 모델에 출력 노드가 없습니다.",
    }
}

pub const fn ocr_manga_decoder_no_input_ids_node(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "デコーダモデルに input_ids 入力ノードが存在しません。",
        UiLocale::En => "Decoder model has no input_ids input node.",
        UiLocale::ZhHans => "解码器模型缺少 input_ids 输入节点。",
        UiLocale::Ko => "디코더 모델에 input_ids 입력 노드가 없습니다.",
    }
}

pub const fn ocr_manga_decoder_no_enc_hidden_node(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "デコーダモデルに encoder_hidden_states 入力ノードが存在しません。",
        UiLocale::En => "Decoder model has no encoder_hidden_states input node.",
        UiLocale::ZhHans => "解码器模型缺少 encoder_hidden_states 输入节点。",
        UiLocale::Ko => "디코더 모델에 encoder_hidden_states 입력 노드가 없습니다.",
    }
}

pub const fn ocr_manga_decoder_no_logits_node(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "デコーダモデルに出力 logits ノードが存在しません。",
        UiLocale::En => "Decoder model has no output logits node.",
        UiLocale::ZhHans => "解码器模型缺少 logits 输出节点。",
        UiLocale::Ko => "디코더 모델에 출력 logits 노드가 없습니다.",
    }
}

pub fn format_ocr_manga_vit_input_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("ViT入力テンソルの構築に失敗しました: {err}"),
        UiLocale::En => format!("Failed to construct ViT input tensor: {err}"),
        UiLocale::ZhHans => format!("构建 ViT 输入张量失败: {err}"),
        UiLocale::Ko => format!("ViT 입력 텐서 구성 실패: {err}"),
    }
}

pub fn format_ocr_manga_vit_run_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("ViTエンコーダ推論に失敗しました: {err}"),
        UiLocale::En => format!("ViT encoder inference failed: {err}"),
        UiLocale::ZhHans => format!("ViT 编码器推理失败: {err}"),
        UiLocale::Ko => format!("ViT 인코더 추론 실패: {err}"),
    }
}

pub fn format_ocr_manga_dec_input_ids_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("デコーダ input_ids テンソルの構築に失敗しました: {err}"),
        UiLocale::En => format!("Failed to construct decoder input_ids tensor: {err}"),
        UiLocale::ZhHans => format!("构建解码器 input_ids 张量失败: {err}"),
        UiLocale::Ko => format!("디코더 input_ids 텐서 구성 실패: {err}"),
    }
}

pub fn format_ocr_manga_dec_attn_mask_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("デコーダ attention_mask テンソルの構築に失敗しました: {err}"),
        UiLocale::En => format!("Failed to construct decoder attention_mask tensor: {err}"),
        UiLocale::ZhHans => format!("构建解码器 attention_mask 张量失败: {err}"),
        UiLocale::Ko => format!("디코더 attention_mask 텐서 구성 실패: {err}"),
    }
}

pub fn format_ocr_manga_bert_run_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("BERTデコーダ推論に失敗しました: {err}"),
        UiLocale::En => format!("BERT decoder inference failed: {err}"),
        UiLocale::ZhHans => format!("BERT 解码器推理失败: {err}"),
        UiLocale::Ko => format!("BERT 디코더 추론 실패: {err}"),
    }
}

pub const fn ocr_manga_bert_no_logits_err(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "BERTデコーダから logits 出力が得られませんでした。",
        UiLocale::En => "BERT decoder did not return logits output.",
        UiLocale::ZhHans => "BERT 解码器未返回 logits 输出。",
        UiLocale::Ko => "BERT 디코더가 logits 출력을 반환하지 않았습니다.",
    }
}

pub fn format_ocr_manga_logits_unpack_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("BERTデコーダ logits テンソル形状の展開に失敗しました: {err}"),
        UiLocale::En => format!("Failed to unpack BERT decoder logits tensor shape: {err}"),
        UiLocale::ZhHans => format!("解析 BERT 解码器 logits 张量形状失败: {err}"),
        UiLocale::Ko => format!("BERT 디코더 logits 텐서 형상 언패킹 실패: {err}"),
    }
}

pub fn format_ocr_manga_logits_invalid_shape(
    batch: usize,
    seq_out: usize,
    vocab_dim: usize,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => {
            format!("BERTデコーダ logits テンソル形状が不正です: [{batch}, {seq_out}, {vocab_dim}]")
        }
        UiLocale::En => {
            format!("Invalid BERT decoder logits tensor shape: [{batch}, {seq_out}, {vocab_dim}]")
        }
        UiLocale::ZhHans => {
            format!("BERT 解码器 logits 张量形状无效: [{batch}, {seq_out}, {vocab_dim}]")
        }
        UiLocale::Ko => {
            format!("BERT 디코더 logits 텐서 형상이 올바르지 않습니다: [{batch}, {seq_out}, {vocab_dim}]")
        }
    }
}

pub const fn ocr_manga_token_id_out_of_range(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "デコーダ出力のトークンIDが範囲外です。",
        UiLocale::En => "Decoder output token ID is out of range.",
        UiLocale::ZhHans => "解码器输出的词元 ID 超出范围。",
        UiLocale::Ko => "디코더 출력 토큰 ID가 범위를 벗어났습니다.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ui_locale_serde_round_trip_case_insensitive_parsing_and_lossy_fallback() {
        assert_eq!(UiLocale::default(), UiLocale::Ja);
        assert_eq!(
            UiLocale::ALL,
            &[UiLocale::Ja, UiLocale::En, UiLocale::ZhHans, UiLocale::Ko]
        );
        assert_eq!(UiLocale::Ja.code(), "ja");
        assert_eq!(UiLocale::En.code(), "en");
        assert_eq!(UiLocale::ZhHans.code(), "zh-Hans");
        assert_eq!(UiLocale::Ko.code(), "ko");
        assert_eq!(UiLocale::Ja.endonym(), "日本語");
        assert_eq!(UiLocale::En.endonym(), "English");
        assert_eq!(UiLocale::ZhHans.endonym(), "简体中文");
        assert_eq!(UiLocale::Ko.endonym(), "한국어");

        assert_eq!(serde_json::to_string(&UiLocale::Ja).unwrap(), "\"ja\"");
        assert_eq!(serde_json::to_string(&UiLocale::En).unwrap(), "\"en\"");
        assert_eq!(
            serde_json::to_string(&UiLocale::ZhHans).unwrap(),
            "\"zh-Hans\""
        );
        assert_eq!(serde_json::to_string(&UiLocale::Ko).unwrap(), "\"ko\"");

        for en_raw in ["\"en\"", "\"EN\"", "\" en-US \"", "\"en_GB\"", "\"En-ca\""] {
            let parsed: UiLocale = serde_json::from_str(en_raw).unwrap();
            assert_eq!(parsed, UiLocale::En, "Expected En for {en_raw}");
        }

        for zh_raw in [
            "\"zh-Hans\"",
            "\"ZH-HANS\"",
            "\"zh_hans\"",
            "\"zh-CN\"",
            "\"zh_sg\"",
            "\"zh\"",
            "\"  zh-Hans-CN  \"",
            "\"zh-CHS\"",
        ] {
            let parsed: UiLocale = serde_json::from_str(zh_raw).unwrap();
            assert_eq!(parsed, UiLocale::ZhHans, "Expected ZhHans for {zh_raw}");
        }

        for ko_raw in ["\"ko\"", "\"KO\"", "\"ko-KR\"", "\"KO_kr\"", "\"  ko_KP \""] {
            let parsed: UiLocale = serde_json::from_str(ko_raw).unwrap();
            assert_eq!(parsed, UiLocale::Ko, "Expected Ko for {ko_raw}");
        }

        for ja_or_unknown in [
            "\"ja\"",
            "\"JA\"",
            "\"ja-JP\"",
            "\"ja_JP\"",
            "\"\"",
            "\"   \"",
            "\"unknown\"",
            "\"fr-FR\"",
            "\"english\"",
            "\"zh-TW\"",
            "\"zh-HK\"",
            "\"zh-MO\"",
            "\"zh-Hant\"",
            "\"zh-Hant-TW\"",
            "\"zh-CHT\"",
            "\"zh-unknown\"",
        ] {
            let parsed: UiLocale = serde_json::from_str(ja_or_unknown).unwrap();
            assert_eq!(parsed, UiLocale::Ja, "Expected lossy Ja for {ja_or_unknown}");
        }

        // Font display names map to localized labels without mutating canonical FONT_CANDIDATES keys.
        assert_eq!(
            font_family_display_name("auto", UiLocale::Ja),
            "自動 (表示言語)"
        );
        assert_eq!(
            font_family_display_name("AUTO", UiLocale::Ja),
            "自動 (表示言語)"
        );
        assert_eq!(
            font_family_display_name("auto", UiLocale::En),
            "Auto (UI Language)"
        );
        assert_eq!(
            font_family_display_name("AUTO", UiLocale::En),
            "Auto (UI Language)"
        );
        assert_eq!(
            font_family_display_name("auto", UiLocale::ZhHans),
            "自动 (显示语言)"
        );
        assert_eq!(
            font_family_display_name("AUTO", UiLocale::ZhHans),
            "自动 (显示语言)"
        );
        assert_eq!(
            font_family_display_name("auto", UiLocale::Ko),
            "자동 (표시 언어)"
        );
        assert_eq!(
            font_family_display_name("AUTO", UiLocale::Ko),
            "자동 (표시 언어)"
        );
        for &locale in UiLocale::ALL {
            assert_eq!(font_family_display_name("Segoe UI", locale), "Segoe UI");
            assert_eq!(
                font_family_display_name("Custom Font", locale),
                "Custom Font"
            );
        }
        assert_eq!(
            font_family_display_name("Microsoft YaHei", UiLocale::Ja),
            "Microsoft YaHei"
        );
        assert_eq!(
            font_family_display_name("Microsoft YaHei", UiLocale::En),
            "Microsoft YaHei"
        );
        assert_eq!(
            font_family_display_name("Microsoft YaHei", UiLocale::ZhHans),
            "微软雅黑"
        );
        assert_eq!(
            font_family_display_name("Microsoft YaHei", UiLocale::Ko),
            "Microsoft YaHei"
        );
        assert_eq!(
            font_family_display_name("Malgun Gothic", UiLocale::Ja),
            "Malgun Gothic"
        );
        assert_eq!(
            font_family_display_name("Malgun Gothic", UiLocale::En),
            "Malgun Gothic"
        );
        assert_eq!(
            font_family_display_name("Malgun Gothic", UiLocale::ZhHans),
            "Malgun Gothic"
        );
        assert_eq!(
            font_family_display_name("Malgun Gothic", UiLocale::Ko),
            "맑은 고딕"
        );
        assert_eq!(font_family_display_name("メイリオ", UiLocale::Ja), "メイリオ");
        for locale in [UiLocale::En, UiLocale::ZhHans, UiLocale::Ko] {
            assert_eq!(font_family_display_name("メイリオ", locale), "Meiryo");
            assert_eq!(
                font_family_display_name("BIZ UDゴシック", locale),
                "BIZ UDGothic"
            );
            assert_eq!(
                font_family_display_name("游ゴシック Medium", locale),
                "Yu Gothic Medium"
            );
            assert_eq!(
                font_family_display_name("MS ゴシック", locale),
                "MS Gothic"
            );
        }

        assert_eq!(settings_cjk_font_label(UiLocale::Ja), "表示フォント");
        assert_eq!(settings_cjk_font_label(UiLocale::En), "UI Font");
        assert_eq!(settings_cjk_font_label(UiLocale::ZhHans), "界面字体");
        assert_eq!(settings_cjk_font_label(UiLocale::Ko), "표시 글꼴");
        assert!(settings_ui_font_tooltip(UiLocale::Ja).contains("「自動」"));
        assert!(settings_ui_font_tooltip(UiLocale::En).contains("\"Auto\""));
        assert!(settings_ui_font_tooltip(UiLocale::ZhHans).contains("“自动”"));
        assert!(settings_ui_font_tooltip(UiLocale::Ko).contains("\"자동\""));
        assert_eq!(UiLocale::Ja.primary_font_script(), LocaleFontScript::Japanese);
        assert_eq!(
            UiLocale::En.primary_font_script(),
            LocaleFontScript::LatinCyrillic
        );
        assert_eq!(
            UiLocale::ZhHans.primary_font_script(),
            LocaleFontScript::SimplifiedChinese
        );
        assert_eq!(UiLocale::Ko.primary_font_script(), LocaleFontScript::Korean);

        // OcrSourceKind conversion & 4-locale labels.
        assert_eq!(
            OcrSourceKind::from(OcrTriggerSource::TrayMenu),
            OcrSourceKind::TrayMenu
        );
        assert_eq!(
            OcrSourceKind::from(OcrTriggerSource::GlobalHotkey),
            OcrSourceKind::GlobalHotkey
        );
        assert_eq!(
            OcrSourceKind::from(OcrTriggerSource::InputPaneButton),
            OcrSourceKind::InputPaneButton
        );
        assert_eq!(OcrSourceKind::TrayMenu.label(UiLocale::Ja), "トレイメニュー");
        assert_eq!(OcrSourceKind::TrayMenu.label(UiLocale::En), "Tray Menu");
        assert_eq!(OcrSourceKind::TrayMenu.label(UiLocale::ZhHans), "托盘菜单");
        assert_eq!(OcrSourceKind::TrayMenu.label(UiLocale::Ko), "트레이 메뉴");
        assert_eq!(
            OcrSourceKind::ClipboardImage.label(UiLocale::Ja),
            "クリップボード画像"
        );
        assert_eq!(
            OcrSourceKind::ClipboardImage.label(UiLocale::En),
            "Clipboard Image"
        );
        assert_eq!(
            OcrSourceKind::ClipboardImage.label(UiLocale::ZhHans),
            "剪贴板图像"
        );
        assert_eq!(
            OcrSourceKind::ClipboardImage.label(UiLocale::Ko),
            "클립보드 이미지"
        );
        assert_eq!(OcrSourceKind::ManualEdit.label(UiLocale::Ja), "手動編集");
        assert_eq!(OcrSourceKind::ManualEdit.label(UiLocale::En), "Manual Edit");
        assert_eq!(OcrSourceKind::ManualEdit.label(UiLocale::ZhHans), "手动编辑");
        assert_eq!(OcrSourceKind::ManualEdit.label(UiLocale::Ko), "수동 편집");

        // System tray menu & live countdown tooltip helpers.
        assert_eq!(tray_toggle_visibility_label(true, UiLocale::En), "Hide to Tray");
        assert_eq!(tray_toggle_visibility_label(false, UiLocale::En), "Show Window");
        assert_eq!(
            tray_toggle_visibility_label(true, UiLocale::ZhHans),
            "隐藏到托盘"
        );
        assert_eq!(
            tray_toggle_visibility_label(false, UiLocale::ZhHans),
            "显示主窗口"
        );
        assert_eq!(
            tray_toggle_visibility_label(true, UiLocale::Ko),
            "트레이로 숨기기"
        );
        assert_eq!(tray_toggle_visibility_label(false, UiLocale::Ko), "창 표시");
        assert_eq!(
            format_tray_cancel_countdown(7, UiLocale::En),
            "Cancel Capture (7s left)"
        );
        assert_eq!(
            format_tray_cancel_countdown(7, UiLocale::ZhHans),
            "取消延迟截图 (剩余 7秒)"
        );
        assert_eq!(
            format_tray_cancel_countdown(7, UiLocale::Ko),
            "캡처 취소 (7초 남음)"
        );
        assert_eq!(
            format_tray_countdown_tooltip("Azure Translator Tool", 4, UiLocale::En),
            "Azure Translator Tool — Capturing in 4s (Esc to cancel)"
        );
        assert_eq!(
            format_tray_countdown_tooltip("Azure Translator Tool", 4, UiLocale::Ja),
            "Azure Translator Tool — 4秒後に切り取り (Escで中止)"
        );
        assert_eq!(
            format_tray_countdown_tooltip("Azure Translator Tool", 4, UiLocale::ZhHans),
            "Azure Translator Tool — 4秒后截图 (按 Esc 取消)"
        );
        assert_eq!(
            format_tray_countdown_tooltip("Azure Translator Tool", 4, UiLocale::Ko),
            "Azure Translator Tool — 4초 후 캡처 (Esc로 취소)"
        );
    }

    #[test]
    fn step2_backend_worker_hotkey_and_storage_formatters_are_bilingual() {
        assert_eq!(
            HotkeyFailReason::AlreadyInUse.message(UiLocale::Ja),
            "他アプリで使用中のため登録不可"
        );
        assert_eq!(
            HotkeyFailReason::AlreadyInUse.message(UiLocale::En),
            "Already in use by another app"
        );
        assert_eq!(
            HotkeyFailReason::AlreadyInUse.message(UiLocale::ZhHans),
            "已被其他程序占用，无法注册"
        );
        assert_eq!(
            HotkeyFailReason::AlreadyInUse.message(UiLocale::Ko),
            "다른 앱에서 사용 중이므로 등록할 수 없음"
        );
        assert_eq!(
            HotkeyFailReason::DuplicateToggleHotkey.message(UiLocale::Ja),
            "表示切替ホットキーと重複しています"
        );
        assert_eq!(
            HotkeyFailReason::DuplicateToggleHotkey.message(UiLocale::En),
            "Duplicates the toggle window hotkey"
        );
        assert_eq!(
            HotkeyFailReason::DuplicateToggleHotkey.message(UiLocale::ZhHans),
            "与显示切换快捷键重复"
        );
        assert_eq!(
            HotkeyFailReason::DuplicateToggleHotkey.message(UiLocale::Ko),
            "표시 전환 단축키와 중복됨"
        );
        assert_eq!(
            HotkeyFailReason::Win32Error(1409).message(UiLocale::Ja),
            "登録失敗 (Win32 error 1409)"
        );
        assert_eq!(
            HotkeyFailReason::Win32Error(1409).message(UiLocale::En),
            "Registration failed (Win32 error 1409)"
        );
        assert_eq!(
            HotkeyFailReason::Win32Error(1409).message(UiLocale::ZhHans),
            "注册失败 (Win32 error 1409)"
        );
        assert_eq!(
            HotkeyFailReason::Win32Error(1409).message(UiLocale::Ko),
            "등록 실패 (Win32 error 1409)"
        );

        assert_eq!(
            format_worker_connection_test_ok("en", 1.0, UiLocale::Ja),
            "接続テスト成功 (HTTP 200 / detect=\"en\", score=1.00, 消費 0 文字)"
        );
        assert_eq!(
            format_worker_connection_test_ok("en", 1.0, UiLocale::En),
            "Connection test succeeded (HTTP 200 / detect=\"en\", score=1.00, 0 chars billed)"
        );
        assert_eq!(
            format_worker_connection_test_ok("en", 1.0, UiLocale::ZhHans),
            "连接测试成功 (HTTP 200 / detect=\"en\", score=1.00, 计费 0 字符)"
        );
        assert_eq!(
            format_worker_connection_test_ok("en", 1.0, UiLocale::Ko),
            "연결 테스트 성공 (HTTP 200 / detect=\"en\", score=1.00, 과금 0자)"
        );

        assert_eq!(
            format_worker_err_quota_blocked(2_000_000, UiLocale::Ja),
            "ローカルクォータ保護により送信をブロックしました（月間上限 2,000,000 文字を超過します）。"
        );
        assert_eq!(
            format_worker_err_quota_blocked(2_000_000, UiLocale::En),
            "Blocked by local quota guard (would exceed the monthly 2,000,000-char limit)."
        );
        assert_eq!(
            format_worker_err_quota_blocked(2_000_000, UiLocale::ZhHans),
            "已被本地配额保护拦截（将超过每月 2,000,000 字符上限）。"
        );
        assert_eq!(
            format_worker_err_quota_blocked(2_000_000, UiLocale::Ko),
            "로컬 쿼터 보호에 의해 차단되었습니다 (월간 2,000,000자 한도 초과)."
        );

        assert_eq!(
            format_worker_err_dict_unsupported_pair("iu-Latn", "en", UiLocale::Ja),
            "選択された言語ペア（iu-Latn → en）は Azure 二言語辞書に対応していません。モードを「自動」または「対訳翻訳のみ」に切り替えてください。"
        );
        assert_eq!(
            format_worker_err_dict_unsupported_pair("iu-Latn", "en", UiLocale::En),
            "The selected language pair (iu-Latn → en) is not supported by the Azure bilingual dictionary. Switch mode to \"Auto\" or \"Sentence Translation Only\"."
        );
        let zh_unsupported =
            format_worker_err_dict_unsupported_pair("iu-Latn", "en", UiLocale::ZhHans);
        let ko_unsupported =
            format_worker_err_dict_unsupported_pair("iu-Latn", "en", UiLocale::Ko);
        assert!(zh_unsupported.contains("iu-Latn → en") && zh_unsupported.contains("Azure"));
        assert!(ko_unsupported.contains("iu-Latn → en") && ko_unsupported.contains("Azure"));
        assert_ne!(zh_unsupported, ko_unsupported);

        assert_eq!(
            format_worker_err_fallback_quota_blocked(2_000_000, UiLocale::Ja),
            "辞書該当なし後の対訳フォールバックがローカルクォータ上限（2,000,000 文字）を超えるため停止しました。"
        );
        assert_eq!(
            format_worker_err_fallback_quota_blocked(2_000_000, UiLocale::En),
            "Stopped fallback translation after empty dictionary result because it would exceed the local quota limit (2,000,000 chars)."
        );
        assert!(
            format_worker_err_fallback_quota_blocked(2_000_000, UiLocale::ZhHans)
                .contains("2,000,000")
        );
        assert!(
            format_worker_err_fallback_quota_blocked(2_000_000, UiLocale::Ko)
                .contains("2,000,000")
        );

        // Width-constrained UI budgets for ZhHans and Ko (Section 3.2).
        assert_eq!(copy_all_translations_badge_label(UiLocale::ZhHans), "全部");
        assert_eq!(copy_bulk_badge_label(UiLocale::ZhHans), "全部");
        assert_eq!(copy_all_translations_badge_label(UiLocale::Ko), "전체");
        assert_eq!(copy_bulk_badge_label(UiLocale::Ko), "전체");
        assert_eq!(settings_tab_appearance_label(UiLocale::ZhHans), "外观与托盘");
        assert_eq!(settings_tab_languages_label(UiLocale::ZhHans), "翻译与语言");
        assert_eq!(settings_tab_ocr_label(UiLocale::ZhHans), "OCR");
        assert_eq!(settings_tab_api_quota_label(UiLocale::ZhHans), "API与配额");
        assert_eq!(settings_tab_appearance_label(UiLocale::Ko), "외관·트레이");
        assert_eq!(settings_tab_languages_label(UiLocale::Ko), "번역·언어");
        assert_eq!(settings_tab_ocr_label(UiLocale::Ko), "OCR");
        assert_eq!(settings_tab_api_quota_label(UiLocale::Ko), "API·쿼터");
        for locale in [UiLocale::ZhHans, UiLocale::Ko] {
            assert_eq!(copy_all_translations_badge_label(locale).chars().count(), 2);
            assert_eq!(copy_bulk_badge_label(locale).chars().count(), 2);
            assert!(settings_tab_appearance_label(locale).chars().count() <= 6);
            assert!(settings_tab_languages_label(locale).chars().count() <= 5);
            assert!(settings_tab_ocr_label(locale).chars().count() <= 5);
            assert!(settings_tab_api_quota_label(locale).chars().count() <= 6);
            assert!(settings_portal_override_placeholder(locale).chars().count() <= 10);
        }
    }

    #[test]
    fn os_locale_tag_resolution_handles_ja_en_zh_hans_ko_traditional_chinese_fallback_and_unknown_tags()
    {
        for ja_tag in ["ja", "ja-JP", "ja_JP", "JA-jp", "  ja-JP  "] {
            assert_eq!(
                resolve_os_locale_tag(ja_tag),
                UiLocale::Ja,
                "Expected UiLocale::Ja for OS tag {ja_tag:?}"
            );
        }

        for zh_hans_tag in [
            "zh",
            "zh-CN",
            "zh_CN",
            "zh-SG",
            "zh-Hans",
            "zh-Hans-CN",
            "zh-Hans-SG",
            "zh-CHS",
            "  ZH_hans_cn  ",
        ] {
            assert_eq!(
                resolve_os_locale_tag(zh_hans_tag),
                UiLocale::ZhHans,
                "Expected UiLocale::ZhHans for OS tag {zh_hans_tag:?}"
            );
        }

        for ko_tag in ["ko", "ko-KR", "ko_KP", "KO-kr", "  ko-KR  "] {
            assert_eq!(
                resolve_os_locale_tag(ko_tag),
                UiLocale::Ko,
                "Expected UiLocale::Ko for OS tag {ko_tag:?}"
            );
        }

        for en_or_fallback_tag in [
            "en",
            "en-US",
            "en-GB",
            "zh-TW",
            "zh-HK",
            "zh-MO",
            "zh-Hant",
            "zh-Hant-TW",
            "zh-Hant-HK",
            "zh-CHT",
            "zh-unknown",
            "de-DE",
            "ru-RU",
            "",
            "   ",
        ] {
            assert_eq!(
                resolve_os_locale_tag(en_or_fallback_tag),
                UiLocale::En,
                "Expected UiLocale::En for OS tag {en_or_fallback_tag:?}"
            );
        }
    }
}
