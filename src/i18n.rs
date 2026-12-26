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
}

/// Primary script priority mode governing CJK Han-unification and Hangul/Latin
/// fallback ordering in `egui::FontDefinitions`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LocaleFontScript {
    LatinCyrillic,
    Japanese,
    #[cfg_attr(not(test), allow(dead_code))]
    SimplifiedChinese,
    #[cfg_attr(not(test), allow(dead_code))]
    Korean,
}

impl UiLocale {
    pub const ALL: &'static [UiLocale] = &[UiLocale::Ja, UiLocale::En];

    pub const fn code(self) -> &'static str {
        match self {
            Self::Ja => "ja",
            Self::En => "en",
        }
    }

    pub const fn primary_font_script(self) -> LocaleFontScript {
        match self {
            Self::Ja => LocaleFontScript::Japanese,
            Self::En => LocaleFontScript::LatinCyrillic,
        }
    }

    /// Self-identifying autonym displayed in the language selector regardless of active UI locale.
    pub const fn endonym(self) -> &'static str {
        match self {
            Self::Ja => "日本語",
            Self::En => "English",
        }
    }

    /// Parses `"en"`, `"en-*"`, `"en_*"` (ASCII case-insensitive) as `UiLocale::En`,
    /// and maps `"ja"`, `"ja-*"`, `"ja_*"`, or any unrecognized value lossily to `UiLocale::Ja`.
    pub fn from_code_lossy(raw: &str) -> Self {
        let bytes = raw.trim().as_bytes();
        if bytes.len() == 2 && bytes.eq_ignore_ascii_case(b"en") {
            return Self::En;
        }
        if bytes.len() >= 3
            && bytes[..2].eq_ignore_ascii_case(b"en")
            && (bytes[2] == b'-' || bytes[2] == b'_')
        {
            return Self::En;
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
        formatter.write_str("a UI locale code string (e.g. \"ja\" or \"en\")")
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
    if primary.eq_ignore_ascii_case("zh") {
        let is_traditional = subtags.any(|sub| {
            sub.eq_ignore_ascii_case("TW")
                || sub.eq_ignore_ascii_case("HK")
                || sub.eq_ignore_ascii_case("MO")
                || sub.eq_ignore_ascii_case("Hant")
                || sub.eq_ignore_ascii_case("CHT")
        });
        if is_traditional {
            return UiLocale::En;
        }
        // Step 1-2 will map Simplified Chinese tags (`zh`, `zh-CN`, `zh-SG`, `zh-Hans`, etc.)
        // to `UiLocale::ZhHans` while keeping Traditional Chinese mapped to `UiLocale::En`.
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
    }
}

pub const fn unassigned_hotkey_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "未設定",
        UiLocale::En => "Unassigned",
    }
}

// ============================================================================
// Startup, Chrome, Toolbar & Bottom Status Bar
// ============================================================================

pub const fn startup_status_ocr_only(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCRのみモード（ローカル抽出・API消費なし）",
        UiLocale::En => "OCR-Only Mode (local extraction, 0 API chars used)",
    }
}

pub const fn startup_status_ready_with_key(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "準備完了（Azure Translator v3.0 / Windows資格情報マネージャー連携済み）",
        UiLocale::En => "Ready (Azure Translator v3.0 / Windows Credential Manager linked)",
    }
}

pub const fn startup_status_no_api_key(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "APIキー未設定（設定から登録、または「OCRのみ」で利用可能）",
        UiLocale::En => "API key not set (configure in Settings or use \"OCR Only\" mode)",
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
    }
}

pub fn format_source_lang_tooltip(lang_name: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("翻訳元言語: {lang_name}"),
        UiLocale::En => format!("Source language: {lang_name}"),
    }
}

pub fn format_target_lang_tooltip(lang_name: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("翻訳先言語: {lang_name}"),
        UiLocale::En => format!("Target language: {lang_name}"),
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
    }
}

pub const fn split_lr_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "左右分割 (ワイド) — 長文の入力・対訳比較向け",
        UiLocale::En => "Left/Right split (Wide) — suited for long text & side-by-side reading",
    }
}

pub const fn split_tb_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "上下分割 (コンパクト) — 単語・短文の辞書引き向け",
        UiLocale::En => "Top/Bottom split (Compact) — suited for word & short-phrase lookup",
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
    }
}

pub fn format_auto_resize_tooltip(enabled: bool, locale: UiLocale) -> String {
    let state = if enabled { "ON" } else { "OFF" };
    match locale {
        UiLocale::Ja => format!("切替時に窓幅も連動: {state}"),
        UiLocale::En => format!("Sync window width on split: {state}"),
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
    }
}

pub fn format_always_on_top_tooltip(always_on_top: bool, locale: UiLocale) -> String {
    let state = if always_on_top { "ON" } else { "OFF" };
    match locale {
        UiLocale::Ja => format!("最前面固定: {state}"),
        UiLocale::En => format!("Always on top: {state}"),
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
    }
}

// ============================================================================
// Input Pane
// ============================================================================

pub const fn input_pane_header(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "入力",
        UiLocale::En => "Input",
    }
}

pub fn format_input_char_count(char_count: usize, locale: UiLocale) -> String {
    let fmt_n = format_chars_with_commas(char_count as u64);
    match locale {
        UiLocale::Ja => format!("{fmt_n} 文字"),
        UiLocale::En => format!("{fmt_n} chars"),
    }
}

pub const fn clear_input_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "入力をクリア",
        UiLocale::En => "Clear input",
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
    }
}

pub const fn ocr_context_capture_now(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "切り取り (即時)",
        UiLocale::En => "Capture Now",
    }
}

pub fn format_ocr_capture_delayed(delay_secs: u32, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("{delay_secs}秒後切り取り"),
        UiLocale::En => format!("Capture in {delay_secs}s"),
    }
}

pub const fn ocr_combo_unloaded_short_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCR未導入",
        UiLocale::En => "No OCR",
    }
}

pub fn format_active_ocr_model_tooltip(display_name: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("使用中のOCRモデル: {display_name}"),
        UiLocale::En => format!("Active OCR model: {display_name}"),
    }
}

pub const fn unloaded_ocr_model_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCRモデル未導入 — クリックして設定からモデルを入手",
        UiLocale::En => "No OCR model installed — click to download in Settings",
    }
}

pub const fn ocr_combo_get_models_btn(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "モデルを入手 (設定を開く)...",
        UiLocale::En => "Get OCR Models (Settings)...",
    }
}

pub const fn ocr_combo_manage_models_btn(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "モデル追加・管理...",
        UiLocale::En => "Manage OCR Models...",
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
    }
}

pub const fn ocr_only_pill_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCRのみ",
        UiLocale::En => "OCR Only",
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
    }
}

// ============================================================================
// Output Control Bar, Badges, Result Cards, Dictionary & History UI
// ============================================================================

pub const fn copied_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "コピーしました",
        UiLocale::En => "Copied",
    }
}

pub const fn copy_all_translations_badge_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "全訳",
        UiLocale::En => "All",
    }
}

pub const fn copy_all_translations_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "全カードの日本語訳をまとめてコピー",
        UiLocale::En => "Copy all translated sentences",
    }
}

pub const fn copy_bulk_badge_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "全文",
        UiLocale::En => "All",
    }
}

pub const fn retranslate_badge_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "文章訳",
        UiLocale::En => "Translate",
    }
}

pub const fn retranslate_badge_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "辞書引きではなく通常の文章翻訳 (/translate) として再取得",
        UiLocale::En => {
            "Re-run as full sentence translation (/translate) instead of dictionary lookup"
        }
    }
}

pub const fn examples_badge_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "例文",
        UiLocale::En => "Examples",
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
    }
}

pub const fn history_undo_btn_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "元に戻す",
        UiLocale::En => "Undo",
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
    }
}

pub const fn clear_output_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "出力と履歴を一括クリア",
        UiLocale::En => "Clear output and history",
    }
}

pub const fn status_cleared_all_outputs(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "出力履歴をクリアしました。",
        UiLocale::En => "Cleared output and history.",
    }
}

pub const fn copy_all_history_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "履歴内の全出力テキストを時系列でまとめてコピー",
        UiLocale::En => "Copy all history entries in chronological order",
    }
}

pub fn format_status_copied_all_history(count: usize, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("履歴 {count} 件をクリップボードにコピーしました。"),
        UiLocale::En => format!("Copied {count} history entries to clipboard."),
    }
}

pub fn format_status_copied_all_translations(count: usize, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("全訳文（{count}文）をクリップボードにコピーしました。"),
        UiLocale::En => format!("Copied all translations ({count} sentences) to clipboard."),
    }
}

pub const fn copy_bulk_ocr_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCR抽出テキストをまとめてコピー",
        UiLocale::En => "Copy all extracted OCR text",
    }
}

pub const fn status_copied_bulk_ocr(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCR抽出テキストをクリップボードにコピーしました。",
        UiLocale::En => "Copied extracted OCR text to clipboard.",
    }
}

pub const fn copy_dict_summary_bulk_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "辞書引き結果の要約をコピー",
        UiLocale::En => "Copy dictionary summary",
    }
}

pub fn format_status_copied_dict_summary_to_clipboard(
    headword: &str,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("「{headword}」の辞書要約をクリップボードにコピーしました。"),
        UiLocale::En => format!("Copied dictionary summary for \"{headword}\" to clipboard."),
    }
}

pub const fn copy_nothing_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "コピー可能な出力がありません",
        UiLocale::En => "Nothing to copy",
    }
}

pub const fn undo_banner_deleted_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "履歴ロウを削除しました",
        UiLocale::En => "History row deleted",
    }
}

pub const fn undo_banner_dismiss_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "閉じる",
        UiLocale::En => "Close",
    }
}

pub const fn undo_banner_restore_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "直前に削除したロウを元の位置に復元 (Ctrl+Z)",
        UiLocale::En => "Restore deleted row to its original position (Ctrl+Z)",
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
    }
}

pub const fn oneshot_translation_header(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "対訳結果",
        UiLocale::En => "Translation",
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
    }
}

pub const fn fallback_from_dict_badge(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "(辞書該当なし→対訳)",
        UiLocale::En => "(No dict match → Translated)",
    }
}

pub const fn fallback_from_dict_compact_badge(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "(辞書→対訳)",
        UiLocale::En => "(Dict → Trans.)",
    }
}

pub const fn dict_empty_candidates_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "辞書に登録がありません",
        UiLocale::En => "No dictionary entries found",
    }
}

pub const fn dict_empty_candidates_helper(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "右上の「文章訳」ボタンで通常の対訳翻訳を実行できます。",
        UiLocale::En => "Click \"Translate\" at top right to run standard sentence translation.",
    }
}

pub fn format_dict_confidence(confidence: f32, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("(確信度 {confidence:.2})"),
        UiLocale::En => format!("(Confidence {confidence:.2})"),
    }
}

pub const fn copy_dict_candidate_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "この訳語をコピー",
        UiLocale::En => "Copy this term",
    }
}

pub fn format_status_copied_quoted(text: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("「{text}」をコピーしました。"),
        UiLocale::En => format!("Copied \"{text}\"."),
    }
}

pub const fn back_translations_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "逆翻訳:",
        UiLocale::En => "Back-translations:",
    }
}

pub const fn loading_examples_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "例文を取得中...",
        UiLocale::En => "Loading examples...",
    }
}

pub const fn empty_examples_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "該当する例文がありませんでした。",
        UiLocale::En => "No examples available.",
    }
}

pub const fn status_set_input_text(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "原文を入力欄へセットしました。",
        UiLocale::En => "Loaded text into input box.",
    }
}

pub const fn copy_sentence_card_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "この文の訳文をコピー",
        UiLocale::En => "Copy this translation",
    }
}

pub fn format_status_copied_sentence_translation(index_1based: usize, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("#{index_1based} の訳文をコピーしました。"),
        UiLocale::En => format!("Copied translation #{index_1based}."),
    }
}

pub fn format_status_copied_sentence_source(index_1based: usize, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("#{index_1based} の原文をコピーしました。"),
        UiLocale::En => format!("Copied source #{index_1based}."),
    }
}

pub fn format_status_copied_sentence_pair(index_1based: usize, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("#{index_1based} の原文＋訳文ペアをコピーしました。"),
        UiLocale::En => format!("Copied source + translation #{index_1based}."),
    }
}

pub const fn ocr_card_header_badge(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCR抽出",
        UiLocale::En => "OCR",
    }
}

pub const fn copy_ocr_card_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "このOCR抽出テキストをコピー",
        UiLocale::En => "Copy this extracted OCR text",
    }
}

pub const fn status_copied_ocr_card(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCR抽出テキストをコピーしました。",
        UiLocale::En => "Copied extracted OCR text.",
    }
}

pub const fn context_menu_copy_extracted_text(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "抽出テキストをコピー",
        UiLocale::En => "Copy extracted text",
    }
}

pub const fn context_menu_send_text_to_input(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "このテキストを入力欄へセット",
        UiLocale::En => "Send text to input",
    }
}

pub fn format_context_menu_copy_word(word: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("「{word}」をコピー"),
        UiLocale::En => format!("Copy \"{word}\""),
    }
}

pub fn format_context_menu_lookup_word(word: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("「{word}」を辞書引き"),
        UiLocale::En => format!("Look up \"{word}\""),
    }
}

pub const fn context_menu_copy_translation(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "訳文をコピー",
        UiLocale::En => "Copy translation",
    }
}

pub const fn context_menu_copy_source(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "原文をコピー",
        UiLocale::En => "Copy source",
    }
}

pub const fn context_menu_copy_source_and_translation(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "原文＋訳文をペアでコピー",
        UiLocale::En => "Copy source + translation",
    }
}

pub const fn context_menu_send_source_to_input(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "この原文を入力欄へセット",
        UiLocale::En => "Send source to input",
    }
}

pub const fn empty_history_row_ghost_preview(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "(空のロウ)",
        UiLocale::En => "(Empty row)",
    }
}

pub const fn dict_card_header_badge(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "辞書",
        UiLocale::En => "Dict",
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
    }
}

pub const fn copy_this_dict_summary_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "この辞書要約をコピー",
        UiLocale::En => "Copy this dictionary summary",
    }
}

pub fn format_status_copied_dict_summary_short(headword: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("「{headword}」の辞書要約をコピーしました。"),
        UiLocale::En => format!("Copied dictionary summary for \"{headword}\"."),
    }
}

pub const fn history_drag_grip_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "ドラッグして順番を入れ替え",
        UiLocale::En => "Drag to reorder",
    }
}

pub const fn history_armed_replace_badge(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "差し替え待機中",
        UiLocale::En => "Armed for Replace",
    }
}

pub const fn history_delete_row_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "このロウを削除",
        UiLocale::En => "Delete this row",
    }
}

pub const fn history_redo_row_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "やり直し（原文を入力欄へ戻す／再OCRで上書き）",
        UiLocale::En => "Redo (load source into input / overwrite via re-OCR)",
    }
}

pub const fn status_history_rows_reordered(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "履歴ロウの順番を入れ替えました。",
        UiLocale::En => "Reordered history rows.",
    }
}

pub const fn status_list_edit_entered(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "リスト編集モード：ロウの並び替え・やり直し・削除が可能です。",
        UiLocale::En => "List Edit Mode: drag to reorder, redo, or delete rows.",
    }
}

pub const fn status_list_edit_exited(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "リスト編集モードを終了しました。",
        UiLocale::En => "Exited List Edit Mode.",
    }
}

pub const fn status_history_row_deleted(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "履歴ロウを削除しました（「元に戻す」または Ctrl+Z で復元可能）。",
        UiLocale::En => "Deleted history row (click \"Undo\" or press Ctrl+Z to restore).",
    }
}

pub const fn status_history_row_restored(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "削除した履歴ロウを元の位置に復元しました。",
        UiLocale::En => "Restored deleted history row to its original position.",
    }
}

pub const fn status_history_replace_canceled(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "ロウの差し替え待機を解除しました。",
        UiLocale::En => "Canceled history row replacement.",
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
    }
}

pub const fn status_cannot_overwrite_empty_input(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "入力テキストが空のため上書きできません。",
        UiLocale::En => "Cannot overwrite with empty input text.",
    }
}

pub const fn status_history_row_overwritten_locally(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "選択中の履歴ロウを上書き更新しました。",
        UiLocale::En => "Updated selected history row in place.",
    }
}

// ============================================================================
// Settings Modal (All 4 Tabs)
// ============================================================================

pub const fn settings_window_title(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "設定",
        UiLocale::En => "Settings",
    }
}

pub const fn settings_tab_appearance_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "外観・常駐",
        UiLocale::En => "Appearance",
    }
}

pub const fn settings_tab_languages_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "翻訳・言語",
        UiLocale::En => "Languages",
    }
}

pub const fn settings_tab_ocr_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCR",
        UiLocale::En => "OCR",
    }
}

pub const fn settings_tab_api_quota_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "API・クォータ",
        UiLocale::En => "API & Quota",
    }
}

pub const fn settings_app_language_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "表示言語",
        UiLocale::En => "App Language",
    }
}

pub const fn status_app_language_switched(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "表示言語を日本語に切り替えました。",
        UiLocale::En => "App language switched to English.",
    }
}

pub const fn settings_appearance_card_title(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "外観・フォント設定",
        UiLocale::En => "Appearance & Fonts",
    }
}

pub const fn settings_cjk_font_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "表示フォント",
        UiLocale::En => "UI Font",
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
    }
}

pub const fn settings_unify_latin_checkbox(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "英数字も同フォントで統一",
        UiLocale::En => "Use for Latin text",
    }
}

pub const fn settings_font_size_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "文字サイズ",
        UiLocale::En => "Font Size",
    }
}

pub const fn settings_font_size_reset_btn(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "標準 (15px) に戻す",
        UiLocale::En => "Reset (15px)",
    }
}

pub const fn settings_color_theme_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "カラーテーマ",
        UiLocale::En => "Color Theme",
    }
}

pub const fn settings_window_behavior_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "ウィンドウ動作",
        UiLocale::En => "Window Behavior",
    }
}

pub const fn settings_sync_width_checkbox(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "切替時に窓幅も連動",
        UiLocale::En => "Sync width on split",
    }
}

pub const fn settings_always_on_top_checkbox(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "最前面固定",
        UiLocale::En => "Always on top",
    }
}

pub const fn settings_tray_hotkeys_card_title(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "常駐・ホットキー設定",
        UiLocale::En => "System Tray & Hotkeys",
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
    }
}

pub const fn settings_close_button_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "閉じるボタン (×)",
        UiLocale::En => "Close Button (×)",
    }
}

pub const fn settings_close_to_tray_checkbox(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "タスクトレイに格納する (完全終了はトレイ右クリック「終了」から)",
        UiLocale::En => "Minimize to system tray (use tray right-click \"Exit\" to quit)",
    }
}

pub const fn settings_toggle_hotkey_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "表示切替ホットキー",
        UiLocale::En => "Toggle Hotkey",
    }
}

pub const fn settings_ocr_hotkey_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "範囲OCRホットキー",
        UiLocale::En => "Region OCR Hotkey",
    }
}

pub const fn hotkey_enable_checkbox(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "有効",
        UiLocale::En => "Enable",
    }
}

pub const fn hotkey_recording_prompt(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "キーを入力... (Esc中止)",
        UiLocale::En => "Press keys... (Esc)",
    }
}

pub const fn hotkey_clear_btn(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "解除",
        UiLocale::En => "Clear",
    }
}

pub const fn hotkey_status_disabled(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "無効",
        UiLocale::En => "Disabled",
    }
}

pub const fn hotkey_status_registered(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "● 登録済み",
        UiLocale::En => "● Active",
    }
}

pub const fn hotkey_reject_missing_modifier(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => {
            "Ctrl / Alt / Shift のいずれかと組み合わせて押してください (Escでキャンセル)"
        }
        UiLocale::En => "Combine with Ctrl, Alt, or Shift (Esc to cancel)",
    }
}

pub const fn hotkey_reject_duplicate_combo(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "もう一方のホットキーと同じ組み合わせは設定できません",
        UiLocale::En => "Cannot use the same shortcut as the other hotkey",
    }
}

pub const fn settings_languages_card_title(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "翻訳・言語設定",
        UiLocale::En => "Translation & Language Settings",
    }
}

pub const fn settings_auto_swap_lang_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "自動時の入れ替え先言語",
        UiLocale::En => "Auto-Swap Language",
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
    }
}

pub const fn settings_priority_header_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "プルダウン上位表示言語",
        UiLocale::En => "Pinned Dropdown Languages",
    }
}

pub fn format_settings_priority_count(len: usize, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("({len}件)"),
        UiLocale::En => format!("({len})"),
    }
}

pub const fn settings_restore_defaults_btn(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "初期値に戻す",
        UiLocale::En => "Restore Defaults",
    }
}

pub const fn settings_restore_defaults_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "上位表示言語リストを初期設定の主要10言語に戻します。",
        UiLocale::En => "Restore the pinned list to the default 10 languages.",
    }
}

pub const fn settings_priority_left_header(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "上位に表示（上から順）",
        UiLocale::En => "Pinned (Top to Bottom)",
    }
}

pub const fn settings_priority_empty_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "（上位表示なし）",
        UiLocale::En => "(No pinned languages)",
    }
}

pub const fn settings_priority_add_btn(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "← 追加",
        UiLocale::En => "← Add",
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
    }
}

pub const fn settings_priority_remove_btn(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "除外 →",
        UiLocale::En => "Remove →",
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
    }
}

pub const fn settings_priority_up_btn(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "↑ 上へ",
        UiLocale::En => "↑ Up",
    }
}

pub const fn settings_priority_up_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "選択した上位言語の表示順を1つ上へ移動します",
        UiLocale::En => "Move the selected pinned language up one position",
    }
}

pub const fn settings_priority_down_btn(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "↓ 下へ",
        UiLocale::En => "↓ Down",
    }
}

pub const fn settings_priority_down_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "選択した上位言語の表示順を1つ下へ移動します",
        UiLocale::En => "Move the selected pinned language down one position",
    }
}

pub const fn settings_lang_search_clear_tooltip(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "検索キーワードをクリア",
        UiLocale::En => "Clear search query",
    }
}

pub const fn settings_lang_search_placeholder(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "言語名・よみ・コード検索",
        UiLocale::En => "Search name or code...",
    }
}

pub const fn settings_lang_search_empty_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "（該当する言語がありません）",
        UiLocale::En => "(No matching languages)",
    }
}

pub const fn settings_ocr_behavior_card_title(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCR動作設定",
        UiLocale::En => "OCR Behavior",
    }
}

pub const fn settings_ocr_behavior_card_subtitle(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "範囲OCRのディレイ秒数や、テキスト抽出後の自動動作を設定します。",
        UiLocale::En => "Configure delayed region capture and post-extraction actions.",
    }
}

pub const fn settings_capture_delay_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "ディレイ切り取り",
        UiLocale::En => "Capture Delay",
    }
}

pub const fn settings_capture_delay_suffix(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => " 秒",
        UiLocale::En => " s",
    }
}

pub fn format_settings_capture_delay_helper(secs: u32, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("(トレイ / OCRボタン右クリック: 「{secs}秒後切り取り」)"),
        UiLocale::En => format!("(Tray / OCR right-click: \"Capture in {secs}s\")"),
    }
}

pub const fn settings_after_ocr_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCR読取後の動作",
        UiLocale::En => "After OCR",
    }
}

pub const fn settings_ocr_auto_translate_checkbox(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "読み取り完了後に自動で翻訳 / 辞書引きを実行する",
        UiLocale::En => "Automatically run translation / dictionary lookup",
    }
}

pub const fn settings_ocr_auto_translate_caption(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "※ OFF時は入力欄へのテキスト反映のみで停止 (F0枠節約)",
        UiLocale::En => {
            "* When off, extracted text is placed in the input box only (saves F0 quota)"
        }
    }
}

pub const fn settings_ocr_auto_copy_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "抽出時自動コピー",
        UiLocale::En => "Auto-Copy",
    }
}

pub const fn settings_ocr_auto_copy_checkbox(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCR抽出テキストを自動でクリップボードにコピーする",
        UiLocale::En => "Automatically copy extracted OCR text to clipboard",
    }
}

pub const fn settings_ocr_models_card_title(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCRモデル管理",
        UiLocale::En => "OCR Model Management",
    }
}

pub const fn settings_ocr_catalog_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCRカタログ",
        UiLocale::En => "Model Catalog",
    }
}

pub const fn settings_ocr_catalog_url_placeholder(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "外部カタログURL (任意・https://.../models_manifest.json)",
        UiLocale::En => "External catalog URL (optional, https://.../models_manifest.json)",
    }
}

pub const fn settings_ocr_catalog_check_btn(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "更新確認",
        UiLocale::En => "Check",
    }
}

pub const fn settings_ocr_catalog_checking_btn(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "確認中...",
        UiLocale::En => "Checking...",
    }
}

pub const fn settings_ocr_models_list_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCRモデル",
        UiLocale::En => "OCR Models",
    }
}

pub const fn ocr_model_badge_incompatible(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "非対応",
        UiLocale::En => "Incompatible",
    }
}

pub fn format_ocr_model_badge_update(ver: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("更新あり v{ver}"),
        UiLocale::En => format!("Update v{ver}"),
    }
}

pub const fn ocr_model_badge_active(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "使用中",
        UiLocale::En => "Active",
    }
}

pub const fn ocr_model_badge_installed(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "導入済",
        UiLocale::En => "Installed",
    }
}

pub const fn ocr_model_badge_not_installed(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "未導入",
        UiLocale::En => "Not Installed",
    }
}

pub const fn ocr_download_preparing(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "ダウンロードを準備中...",
        UiLocale::En => "Preparing download...",
    }
}

pub const fn ocr_model_btn_cancel(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "中止",
        UiLocale::En => "Cancel",
    }
}

pub const fn ocr_model_btn_download(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "ダウンロード",
        UiLocale::En => "Download",
    }
}

pub const fn ocr_model_btn_update(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "更新",
        UiLocale::En => "Update",
    }
}

pub const fn ocr_model_btn_activate(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "切替",
        UiLocale::En => "Activate",
    }
}

pub const fn ocr_model_btn_delete(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "削除",
        UiLocale::En => "Delete",
    }
}

pub const fn settings_open_models_folder_btn(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "配置先フォルダを開く",
        UiLocale::En => "Open Models Folder",
    }
}

pub fn format_status_opened_models_folder(dir_display: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("モデル配置先フォルダを開きました: {dir_display}"),
        UiLocale::En => format!("Opened models folder: {dir_display}"),
    }
}

pub const fn settings_api_auth_card_title(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "Azure API 認証設定 (Translator v3.0)",
        UiLocale::En => "Azure API Authentication (Translator v3.0)",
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
    }
}

pub const fn settings_endpoint_url_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "エンドポイントURL",
        UiLocale::En => "Endpoint URL",
    }
}

pub const fn settings_region_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "リージョン (Region)",
        UiLocale::En => "Region",
    }
}

pub const fn settings_region_placeholder(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "例: japaneast (グローバルリソースは空欄可)",
        UiLocale::En => "e.g. japaneast (leave blank for Global resource)",
    }
}

pub const fn settings_region_caption(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "※ リージョン指定リソースでは必須、Global リソースでは省略可",
        UiLocale::En => "* Required for regional resources; optional for Global resources",
    }
}

pub const fn settings_key_status_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "保存状態",
        UiLocale::En => "Key Status",
    }
}

pub const fn settings_key_status_saved(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "● Windows資格情報マネージャーに保存済み",
        UiLocale::En => "● Saved in Windows Credential Manager",
    }
}

pub const fn settings_key_status_unset(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "▲ 未設定",
        UiLocale::En => "▲ Not Configured",
    }
}

pub const fn settings_api_key_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "API キー",
        UiLocale::En => "API Key",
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
    }
}

pub const fn settings_save_key_btn(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "キーを保存",
        UiLocale::En => "Save Key",
    }
}

pub const fn status_api_key_saved(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "APIキーをWindows資格情報マネージャーに保存しました。",
        UiLocale::En => "API key saved to Windows Credential Manager.",
    }
}

pub const fn settings_test_connection_btn(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "接続テスト (0文字消費)",
        UiLocale::En => "Test Connection (0 chars)",
    }
}

pub const fn settings_delete_saved_key_btn(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "保存済みキーを削除",
        UiLocale::En => "Delete Saved Key",
    }
}

pub const fn status_api_key_deleted(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "Windows資格情報マネージャーから保存済みキーを削除しました。",
        UiLocale::En => "Deleted saved API key from Windows Credential Manager.",
    }
}

pub const fn settings_quota_card_title(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "月間 F0 無料枠クォータ管理 (UTC月次自動リセット)",
        UiLocale::En => "Monthly F0 Free Quota (Auto-Resets Monthly in UTC)",
    }
}

pub const fn settings_quota_period_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "対象期間:",
        UiLocale::En => "Period:",
    }
}

pub const fn settings_quota_used_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "  |  累積文字数:",
        UiLocale::En => "  |  Used:",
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
    }
}

pub const fn settings_quota_requests_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "  |  課金対象リクエスト数:",
        UiLocale::En => "  |  Billable Requests:",
    }
}

pub fn format_settings_quota_requests_value(request_count: u64, locale: UiLocale) -> String {
    let cnt_fmt = format_chars_with_commas(request_count);
    match locale {
        UiLocale::Ja => format!("{cnt_fmt} 回"),
        UiLocale::En => cnt_fmt,
    }
}

pub const fn settings_quota_hard_guard_checkbox(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "ローカル集計が200万文字に達したら送信をブロック",
        UiLocale::En => "Block requests when local count reaches 2,000,000 characters",
    }
}

pub const fn settings_portal_override_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "Portal実績値で手動補正",
        UiLocale::En => "Portal Override",
    }
}

pub const fn settings_portal_override_placeholder(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "例: 45000",
        UiLocale::En => "e.g. 45000",
    }
}

pub const fn settings_portal_override_apply_btn(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "現在値を補正",
        UiLocale::En => "Apply",
    }
}

pub fn format_status_manual_quota_applied(chars: u64, locale: UiLocale) -> String {
    let chars_fmt = format_chars_with_commas(chars);
    match locale {
        UiLocale::Ja => format!("今月の使用文字数を {chars_fmt} 文字に補正しました。"),
        UiLocale::En => format!("Updated this month's used character count to {chars_fmt} chars."),
    }
}

pub const fn status_manual_quota_invalid(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "手動補正値には0以上の整数を入力してください。",
        UiLocale::En => "Enter a non-negative integer for manual quota override.",
    }
}

pub const fn settings_quota_reset_btn(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "0にリセット",
        UiLocale::En => "Reset to 0",
    }
}

pub const fn settings_quota_confirm_reset_btn(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "本当に0にリセットする",
        UiLocale::En => "Confirm Reset to 0",
    }
}

pub const fn status_quota_reset_done(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "今月のローカル消費文字数を 0 文字にリセットしました。",
        UiLocale::En => "Reset this month's local character count to 0.",
    }
}

pub const fn settings_cancel_btn(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "キャンセル",
        UiLocale::En => "Cancel",
    }
}

// ============================================================================
// UI-Thread Worker & OCR Lifecycle Status Messages
// ============================================================================

pub const fn status_missing_api_key_open_settings(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "APIキーが設定されていません。「⚙ 設定」からキーを保存してください。",
        UiLocale::En => "API key is not configured. Please save your key in \"⚙ Settings\".",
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
    }
}

pub const fn status_enter_text_to_query(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "翻訳・辞書引きするテキストを入力してください。",
        UiLocale::En => "Enter text to translate or look up.",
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
    }
}

pub const fn status_querying_azure(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "Azure Translator v3.0 へ問い合わせ中...",
        UiLocale::En => "Querying Azure Translator v3.0...",
    }
}

pub const fn status_worker_send_failed(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "バックグラウンド通信スレッドへの送信に失敗しました。",
        UiLocale::En => "Failed to send request to background worker thread.",
    }
}

pub const fn status_connection_test_running(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "接続テスト実行中 (/detect?api-version=3.0, 0文字消費)...",
        UiLocale::En => "Testing connection (/detect?api-version=3.0, 0 chars used)...",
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
    }
}

pub const fn status_examples_send_failed(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "例文取得リクエストの送信に失敗しました。",
        UiLocale::En => "Failed to send examples request.",
    }
}

pub const fn status_history_row_retranslated(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "選択中の履歴ロウを再翻訳して上書きしました。",
        UiLocale::En => "Re-translated and updated selected history row.",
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
    }
}

pub const fn status_history_row_dict_updated(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "選択中の履歴ロウを辞書引き結果で上書きしました。",
        UiLocale::En => "Updated selected history row with dictionary lookup.",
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
    }
}

pub fn format_status_ocr_model_switched(display_name: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("OCRモデルを「{display_name}」に切り替えました。"),
        UiLocale::En => format!("Switched OCR model to \"{display_name}\"."),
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
    }
}

pub fn format_status_ocr_model_incompatible(display_name: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("「{display_name}」は現在のアプリバージョンでは非対応です。"),
        UiLocale::En => format!("\"{display_name}\" is incompatible with this app version."),
    }
}

pub fn format_status_ocr_download_started(display_name: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("OCRモデル「{display_name}」のダウンロードを開始しました..."),
        UiLocale::En => format!("Started downloading OCR model \"{display_name}\"..."),
    }
}

pub fn format_status_ocr_download_canceling(display_name: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("「{display_name}」のダウンロード中止を要求しました..."),
        UiLocale::En => format!("Canceling download of \"{display_name}\"..."),
    }
}

pub fn format_status_ocr_model_deleted(display_name: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("OCRモデル「{display_name}」を削除しました。"),
        UiLocale::En => format!("Deleted OCR model \"{display_name}\"."),
    }
}

pub const fn status_ocr_builtin_catalog_refreshed(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "内蔵OCRカタログと導入済みモデルの状態を更新しました。",
        UiLocale::En => "Refreshed built-in OCR catalog and installed model status.",
    }
}

pub const fn status_ocr_remote_catalog_checking(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "外部OCRカタログの更新を確認中...",
        UiLocale::En => "Checking external OCR catalog for updates...",
    }
}

pub fn format_status_ocr_download_canceled(label: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("「{label}」のダウンロードを中止しました。"),
        UiLocale::En => format!("Canceled download of \"{label}\"."),
    }
}

pub fn format_status_ocr_download_finished(label: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("OCRモデル「{label}」のダウンロードと検証が完了しました。"),
        UiLocale::En => format!("Downloaded and verified OCR model \"{label}\"."),
    }
}

pub fn format_status_ocr_catalog_updated(count: usize, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("OCRモデルカタログを更新しました ({count} 件のモデル定義)。"),
        UiLocale::En => format!("Updated OCR model catalog ({count} model definitions)."),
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
        }
    } else {
        let src_lbl = source.label(locale);
        match locale {
            UiLocale::Ja => {
                format!("[{src_lbl}] OCR認識を実行中 ({short_label}, {width}×{height} px)...")
            }
            UiLocale::En => format!("[{src_lbl}] Running OCR ({short_label}, {width}×{height} px)..."),
        }
    }
}

pub const fn status_ocr_worker_send_failed(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCRワーカーへの画像送信に失敗しました。",
        UiLocale::En => "Failed to send image to OCR worker.",
    }
}

pub const fn status_ocr_already_in_flight(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCRの認識処理を実行中です。完了までお待ちください。",
        UiLocale::En => "OCR is already in progress. Please wait for it to finish.",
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
    }
}

pub const fn status_capture_controller_unavailable(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "画面キャプチャコントローラが利用できません。",
        UiLocale::En => "Screen capture controller is unavailable.",
    }
}

pub fn format_status_capture_canceled(source: OcrSourceKind, locale: UiLocale) -> String {
    let src_lbl = source.label(locale);
    match locale {
        UiLocale::Ja => format!("[{src_lbl}] 範囲切り取りをキャンセルしました。"),
        UiLocale::En => format!("[{src_lbl}] Region capture canceled."),
    }
}

pub const fn status_ocr_no_text_detected(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "画像内にテキストが検出されませんでした。",
        UiLocale::En => "No text detected in image.",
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
    }
}

pub fn format_tray_cancel_countdown(active_countdown: u32, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("切り取り待機を中止 (残り {active_countdown}秒)"),
        UiLocale::En => format!("Cancel Capture ({active_countdown}s left)"),
    }
}

pub const fn tray_capture_now_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "切り取り",
        UiLocale::En => "Capture Region",
    }
}

pub fn format_tray_capture_delayed_label(delay_secs: u32, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("{delay_secs}秒後切り取り"),
        UiLocale::En => format!("Capture in {delay_secs}s"),
    }
}

pub const fn tray_no_models_installed_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "モデル未導入 (設定を開く)...",
        UiLocale::En => "No Models Installed (Settings)...",
    }
}

pub const fn tray_manage_ocr_models_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCRモデル管理...",
        UiLocale::En => "Manage OCR Models...",
    }
}

pub const fn tray_switch_ocr_model_submenu_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCRモデル切替",
        UiLocale::En => "Switch OCR Model",
    }
}

pub const fn tray_always_on_top_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "最前面固定",
        UiLocale::En => "Always on Top",
    }
}

pub const fn tray_settings_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "設定...",
        UiLocale::En => "Settings...",
    }
}

pub const fn tray_exit_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "終了",
        UiLocale::En => "Exit",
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
    }
}

pub const fn azure_err_403_quota(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "月間クォータ上限超過 (403): Azure F0 無料枠の上限に達した可能性があります。",
        UiLocale::En => {
            "Monthly quota exceeded (403): You may have reached the Azure F0 free tier limit."
        }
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
    }
}

pub fn format_azure_err_5xx(http_status: u16, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => {
            format!("Azure サーバーエラー ({http_status}): しばらく待ってから再試行してください。")
        }
        UiLocale::En => format!("Azure server error ({http_status}): Please wait and try again."),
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
    }
}

pub const fn azure_err_timeout(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "通信タイムアウト: Azure Translator から時間内に応答がありませんでした。",
        UiLocale::En => "Request timed out: Azure Translator did not respond in time.",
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
    }
}

pub fn format_azure_err_network(sanitized: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("通信エラー: {sanitized}"),
        UiLocale::En => format!("Network error: {sanitized}"),
    }
}

pub fn format_http_client_init_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("HTTPクライアントの初期化に失敗しました: {err}"),
        UiLocale::En => format!("Failed to initialize HTTP client: {err}"),
    }
}

pub fn format_azure_detect_parse_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("言語検出レスポンスの解析に失敗しました: {err}"),
        UiLocale::En => format!("Failed to parse language detection response: {err}"),
    }
}

pub const fn azure_detect_empty_err(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "言語検出レスポンスが空でした。",
        UiLocale::En => "Language detection response was empty.",
    }
}

pub fn format_azure_translate_parse_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("翻訳レスポンスの解析に失敗しました: {err}"),
        UiLocale::En => format!("Failed to parse translation response: {err}"),
    }
}

pub const fn azure_translate_empty_err(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "翻訳結果が空でした。",
        UiLocale::En => "Translation response was empty.",
    }
}

pub fn format_azure_dict_lookup_parse_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("辞書レスポンスの解析に失敗しました: {err}"),
        UiLocale::En => format!("Failed to parse dictionary lookup response: {err}"),
    }
}

pub const fn azure_dict_lookup_empty_err(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "辞書レスポンスが空でした。",
        UiLocale::En => "Dictionary lookup response was empty.",
    }
}

pub fn format_azure_dict_examples_parse_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("辞書例文レスポンスの解析に失敗しました: {err}"),
        UiLocale::En => format!("Failed to parse dictionary examples response: {err}"),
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
    }
}

pub fn format_routing_err_unsupported_target(code: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("翻訳先言語コード「{code}」は未対応です。"),
        UiLocale::En => format!("Unsupported target language code \"{code}\"."),
    }
}

pub fn format_routing_err_unsupported_source(code: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("翻訳元言語コード「{code}」は未対応です。"),
        UiLocale::En => format!("Unsupported source language code \"{code}\"."),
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
    }
}

pub const fn worker_err_empty_input(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "入力テキストが空です。",
        UiLocale::En => "Input text is empty.",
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
    }
}

// ============================================================================
// Step 2: Portable Config & Atomic JSON Storage (`src/config.rs`)
// ============================================================================

pub fn format_storage_exe_path_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("実行ファイルパスの取得に失敗しました: {err}"),
        UiLocale::En => format!("Failed to get executable path: {err}"),
    }
}

pub const fn storage_exe_parent_dir_err(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "実行ファイルの親ディレクトリを特定できません",
        UiLocale::En => "Could not determine executable parent directory",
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
    }
}

pub fn format_storage_serialize_config_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("設定JSONのシリアライズに失敗しました: {err}"),
        UiLocale::En => format!("Failed to serialize config JSON: {err}"),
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
    }
}

pub const fn cred_utf8_decode_err(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "保存されているAPIキーのUTF-8デコードに失敗しました",
        UiLocale::En => "Failed to decode stored API key as UTF-8",
    }
}

pub const fn cred_empty_key_err(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "APIキーが空です。有効なAPIキーを入力してください。",
        UiLocale::En => "API key is empty. Please enter a valid API key.",
    }
}

pub const fn cred_size_overflow_err(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "APIキーのサイズが上限を超えています。",
        UiLocale::En => "API key size exceeds the maximum limit.",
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
    }
}

#[cfg_attr(not(test), allow(dead_code))]
pub const fn cred_in_memory_lock_err(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "資格情報メモリストアのロックに失敗しました",
        UiLocale::En => "Failed to lock in-memory credential store",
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
    }
}

pub fn format_quota_serialize_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("使用量JSONのシリアライズに失敗しました: {err}"),
        UiLocale::En => format!("Failed to serialize quota usage JSON: {err}"),
    }
}

// ============================================================================
// Step 2: Screen Capture Overlay & Clipboard DIB/PNG Decoder (`src/capture.rs`)
// ============================================================================

pub const fn capture_err_virtual_screen_metrics(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "仮想デスクトップの画面サイズ取得に失敗しました。",
        UiLocale::En => "Failed to query virtual desktop screen dimensions.",
    }
}

pub const fn capture_err_virtual_screen_too_large(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "仮想デスクトップ解像度が大きすぎます。",
        UiLocale::En => "Virtual desktop resolution is too large.",
    }
}

pub const fn capture_err_get_dc(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "画面デバイスコンテキスト (GetDC) の取得に失敗しました。",
        UiLocale::En => "Failed to acquire screen device context (GetDC).",
    }
}

pub const fn capture_err_create_compatible_dc(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "互換DC (CreateCompatibleDC) の作成に失敗しました。",
        UiLocale::En => "Failed to create compatible device context (CreateCompatibleDC).",
    }
}

pub const fn capture_err_create_dib_section(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "画面キャプチャ用 DIBSection の作成に失敗しました。",
        UiLocale::En => "Failed to create DIBSection for screen capture.",
    }
}

pub const fn capture_err_bitblt(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "画面キャプチャ (BitBlt) に失敗しました。",
        UiLocale::En => "Screen capture (BitBlt) failed.",
    }
}

pub const fn capture_err_overlay_canvas(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "範囲選択オーバーレイ用キャンバスの作成に失敗しました。",
        UiLocale::En => "Failed to create region-selection overlay canvas.",
    }
}

pub const fn capture_err_overlay_window(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "範囲選択オーバーレイウィンドウの作成に失敗しました。",
        UiLocale::En => "Failed to create region-selection overlay window.",
    }
}

pub const fn capture_err_dib_header_too_short(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "クリップボード DIB ヘッダーが短すぎます。",
        UiLocale::En => "Clipboard DIB header is too short.",
    }
}

pub fn format_capture_err_dib_invalid_header_size(bi_size: usize, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("不正な DIB ヘッダーサイズです (biSize={bi_size})"),
        UiLocale::En => format!("Invalid DIB header size (biSize={bi_size})"),
    }
}

pub const fn capture_err_dib_dimensions_unsupported(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "DIB 画像の寸法またはプレーン数がサポート範囲外です。",
        UiLocale::En => "DIB image dimensions or plane count are out of supported range.",
    }
}

pub const fn capture_err_dib_height_unsupported(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "DIB 画像の高さがサポート範囲外です。",
        UiLocale::En => "DIB image height is out of supported range.",
    }
}

pub const fn capture_err_dib_offset_overflow(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "DIB オフセット計算がオーバーフローしました。",
        UiLocale::En => "DIB pixel offset calculation overflowed.",
    }
}

pub const fn capture_err_dib_buffer_len_overflow(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "DIB バッファ長計算がオーバーフローしました。",
        UiLocale::En => "DIB buffer length calculation overflowed.",
    }
}

pub const fn capture_err_dib_24bit_truncated(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "24-bit DIB のピクセルデータが不足しています。",
        UiLocale::En => "24-bit DIB pixel data is truncated.",
    }
}

pub const fn capture_err_dib_pixel_size_too_large(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "DIB ピクセルサイズが大きすぎます。",
        UiLocale::En => "DIB pixel buffer size is too large.",
    }
}

pub const fn capture_err_dib_32bit_bitfields_missing(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "32-bit BI_BITFIELDS マスクが不足しています。",
        UiLocale::En => "32-bit BI_BITFIELDS color masks are missing.",
    }
}

pub const fn capture_err_dib_32bit_truncated(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "32-bit DIB のピクセルデータが不足しています。",
        UiLocale::En => "32-bit DIB pixel data is truncated.",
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
    }
}

pub const fn capture_err_clipboard_busy(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "クリップボードが他アプリで使用中のため開けませんでした。",
        UiLocale::En => "Could not open clipboard because it is in use by another application.",
    }
}

pub fn format_capture_err_clipboard_png_decode(
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("クリップボード PNG のデコードに失敗しました: {err}"),
        UiLocale::En => format!("Failed to decode clipboard PNG image: {err}"),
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
    }
}

pub const fn ocr_err_invalid_image_dimensions(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "画像サイズが不正です。",
        UiLocale::En => "Invalid image dimensions.",
    }
}

pub const fn ocr_err_empty_or_invalid_image_buffer(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCR対象の画像バッファが空または不正なサイズです。",
        UiLocale::En => "OCR image buffer is empty or has an invalid size.",
    }
}

pub const fn ocr_err_build_preprocessed_image(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCR前処理画像の構築に失敗しました。",
        UiLocale::En => "Failed to construct preprocessed OCR image.",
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
    }
}

pub const fn ocr_err_session_uninitialized(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCRエンジンセッションが未初期化です。",
        UiLocale::En => "OCR engine session is not initialized.",
    }
}

// --- `src/ocr/manifest.rs` ---

pub fn format_ocr_semver_invalid_format(raw: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("不正なバージョン形式です: {raw}"),
        UiLocale::En => format!("Invalid version format: {raw}"),
    }
}

pub fn format_ocr_semver_invalid_version(raw: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("不正なセマンティックバージョンです: {raw}"),
        UiLocale::En => format!("Invalid semantic version: {raw}"),
    }
}

pub fn format_ocr_semver_major_out_of_range(raw: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("メジャーバージョンが範囲外です: {raw}"),
        UiLocale::En => format!("Major version out of range: {raw}"),
    }
}

pub fn format_ocr_semver_minor_out_of_range(raw: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("マイナーバージョンが範囲外です: {raw}"),
        UiLocale::En => format!("Minor version out of range: {raw}"),
    }
}

pub fn format_ocr_semver_patch_out_of_range(raw: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("パッチバージョンが範囲外です: {raw}"),
        UiLocale::En => format!("Patch version out of range: {raw}"),
    }
}

pub fn format_ocr_invalid_sha256_string(trimmed: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("不正なSHA-256ハッシュ文字列です: {trimmed}"),
        UiLocale::En => format!("Invalid SHA-256 hash string: {trimmed}"),
    }
}

pub fn format_ocr_invalid_model_id(model_id: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("不正なモデルIDです: {model_id}"),
        UiLocale::En => format!("Invalid model ID: {model_id}"),
    }
}

pub fn format_ocr_empty_model_files(model_id: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("モデル {model_id} のファイル定義が空です。"),
        UiLocale::En => format!("Model {model_id} has no file definitions."),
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
    }
}

pub fn format_ocr_catalog_fetch_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("OCRカタログの取得通信に失敗しました: {err}"),
        UiLocale::En => format!("Failed to fetch OCR catalog: {err}"),
    }
}

pub fn format_ocr_catalog_http_status_err(
    status: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("OCRカタログの取得に失敗しました (HTTP {status})"),
        UiLocale::En => format!("Failed to fetch OCR catalog (HTTP {status})"),
    }
}

pub fn format_ocr_catalog_read_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("OCRカタログの受信中にエラーが発生しました: {err}"),
        UiLocale::En => format!("Error while receiving OCR catalog: {err}"),
    }
}

pub const fn ocr_err_catalog_size_exceeded(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCRカタログJSONのサイズが上限 (1 MB) を超えています。",
        UiLocale::En => "OCR catalog JSON exceeds the 1 MB size limit.",
    }
}

pub fn format_ocr_catalog_parse_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("OCRカタログJSONの解析に失敗しました: {err}"),
        UiLocale::En => format!("Failed to parse OCR catalog JSON: {err}"),
    }
}

pub const fn ocr_err_catalog_no_models(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "OCRカタログ内にモデル定義が含まれていません。",
        UiLocale::En => "OCR catalog contains no model definitions.",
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
    }
}

pub fn format_ocr_catalog_cache_serialize_err(
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("OCRカタログキャッシュのシリアライズに失敗しました: {err}"),
        UiLocale::En => format!("Failed to serialize OCR catalog cache: {err}"),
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
    }
}

pub fn format_ocr_delete_invalid_id(model_id: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("不正なモデルIDのため削除を拒否しました: {model_id}"),
        UiLocale::En => format!("Refused deletion due to invalid model ID: {model_id}"),
    }
}

pub fn format_ocr_delete_path_verify_err(
    target: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("モデル削除先パスの検証に失敗しました: {target}"),
        UiLocale::En => format!("Failed to verify model deletion target path: {target}"),
    }
}

pub fn format_ocr_delete_symlink_refused(
    target: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("シンボリックリンク {target} の削除は許可されていません。"),
        UiLocale::En => format!("Refusing to delete symbolic link {target}."),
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
    }
}

pub fn format_ocr_dl_empty_file_err(filename: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("{filename} が空ファイルです。"),
        UiLocale::En => format!("{filename} is empty."),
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
    }
}

pub fn format_ocr_dl_empty_dict_or_vocab_err(filename: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("{filename} の辞書・語彙データが空です。"),
        UiLocale::En => format!("Dictionary or vocabulary data in {filename} is empty."),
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
    }
}

pub fn format_ocr_dl_invalid_url(filename: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("{filename} のダウンロードURLが不正または非HTTPSです。"),
        UiLocale::En => format!("Download URL for {filename} is invalid or not HTTPS."),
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
    }
}

pub fn format_ocr_dl_serialize_config_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("model_config.json のシリアライズに失敗しました: {err}"),
        UiLocale::En => format!("Failed to serialize model_config.json: {err}"),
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
    }
}

pub fn format_ocr_dict_missing_yaml_section(filename: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("{filename} 内に `character_dict:` セクションが見つかりません。"),
        UiLocale::En => format!("`character_dict:` section not found in {filename}."),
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
    }
}

pub fn format_ocr_dict_empty_yaml_section(filename: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("{filename} の `character_dict` が空です。"),
        UiLocale::En => format!("`character_dict` in {filename} is empty."),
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
    }
}

pub fn format_ocr_dict_short_hex_escape(filename: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("{filename} のUnicode/16進エスケープの桁数が不足しています。"),
        UiLocale::En => format!("Incomplete Unicode/hex escape sequence in {filename}."),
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
    }
}

pub fn format_ocr_dict_unclosed_double_quote(filename: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("{filename} のダブルクォート文字列が閉じられていません。"),
        UiLocale::En => format!("Unclosed double-quoted string in {filename}."),
    }
}

pub fn format_ocr_dict_empty_plain(filename: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("{filename} の文字辞書が空です。"),
        UiLocale::En => format!("Character dictionary {filename} is empty."),
    }
}

// --- `src/ocr/engine_ocrs.rs` & `src/ocr/engine_paddle.rs` shared model-load helpers ---

pub fn format_ocr_missing_det_onnx_def(model_id: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("モデル {model_id} に検出用ONNXファイル定義がありません。"),
        UiLocale::En => format!("Model {model_id} is missing a detection ONNX file definition."),
    }
}

pub fn format_ocr_missing_rec_onnx_def(model_id: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("モデル {model_id} に認識用ONNXファイル定義がありません。"),
        UiLocale::En => format!("Model {model_id} is missing a recognition ONNX file definition."),
    }
}

pub fn format_ocr_missing_dict_def(model_id: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("モデル {model_id} に文字辞書ファイル定義がありません。"),
        UiLocale::En => {
            format!("Model {model_id} is missing a character dictionary file definition.")
        }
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
    }
}

pub fn format_ocr_ocrs_engine_init_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("OCRエンジンの初期化に失敗しました: {err}"),
        UiLocale::En => format!("Failed to initialize OCR engine: {err}"),
    }
}

pub fn format_ocr_ocrs_image_source_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("OCR入力画像の変換に失敗しました: {err}"),
        UiLocale::En => format!("Failed to convert OCR input image: {err}"),
    }
}

pub fn format_ocr_ocrs_prepare_input_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("OCR入力テンソルの生成に失敗しました: {err}"),
        UiLocale::En => format!("Failed to prepare OCR input tensor: {err}"),
    }
}

pub fn format_ocr_ocrs_detect_words_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("テキスト領域検出に失敗しました: {err}"),
        UiLocale::En => format!("Failed to detect text regions: {err}"),
    }
}

pub fn format_ocr_ocrs_recognize_text_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("OCRテキスト認識に失敗しました: {err}"),
        UiLocale::En => format!("Failed to recognize OCR text: {err}"),
    }
}

// --- `src/ocr/engine_paddle.rs` ---

pub fn format_ocr_paddle_empty_dict(path: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("文字辞書 ({path}) のエントリが空です。"),
        UiLocale::En => format!("Character dictionary ({path}) has no entries."),
    }
}

pub const fn ocr_detection_model_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "検出モデル",
        UiLocale::En => "Detection model",
    }
}

pub const fn ocr_recognition_model_label(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "認識モデル",
        UiLocale::En => "Recognition model",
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
    }
}

pub fn format_ocr_paddle_no_input_nodes(model_label: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("{model_label}に入力ノードが存在しません。"),
        UiLocale::En => format!("{model_label} has no input nodes."),
    }
}

pub fn format_ocr_paddle_det_output_node_not_found(name: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("検出モデルに出力ノード `{name}` が見つかりません。"),
        UiLocale::En => format!("Output node `{name}` not found in detection model."),
    }
}

pub const fn ocr_paddle_det_no_output_nodes(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "検出モデルに出力ノードが存在しません。",
        UiLocale::En => "Detection model has no output nodes.",
    }
}

pub fn format_ocr_paddle_rec_output_node_not_found(name: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("認識モデルに出力ノード `{name}` が見つかりません。"),
        UiLocale::En => format!("Output node `{name}` not found in recognition model."),
    }
}

pub const fn ocr_paddle_rec_no_output_nodes(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "認識モデルに出力ノードが存在しません。",
        UiLocale::En => "Recognition model has no output nodes.",
    }
}

pub fn format_ocr_paddle_dbnet_input_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("DBNet入力テンソルの構築に失敗しました: {err}"),
        UiLocale::En => format!("Failed to construct DBNet input tensor: {err}"),
    }
}

pub fn format_ocr_paddle_dbnet_run_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("DBNetテキスト検出の推論に失敗しました: {err}"),
        UiLocale::En => format!("DBNet text detection inference failed: {err}"),
    }
}

pub fn format_ocr_paddle_ctc_input_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("CTC認識入力テンソルの構築に失敗しました: {err}"),
        UiLocale::En => format!("Failed to construct CTC recognition input tensor: {err}"),
    }
}

pub fn format_ocr_paddle_ctc_run_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("CTCテキスト認識の推論に失敗しました: {err}"),
        UiLocale::En => format!("CTC text recognition inference failed: {err}"),
    }
}

pub fn format_ocr_paddle_ctc_output_shape_err(
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("CTC認識出力テンソル形状の展開に失敗しました: {err}"),
        UiLocale::En => format!("Failed to unpack CTC recognition output tensor shape: {err}"),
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
    }
}

pub fn format_ocr_paddle_dbnet_4d_unpack_err(
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("DBNet 4D出力テンソルの展開に失敗しました: {err}"),
        UiLocale::En => format!("Failed to unpack DBNet 4D output tensor: {err}"),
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
    }
}

pub fn format_ocr_paddle_dbnet_3d_unpack_err(
    err: &dyn fmt::Display,
    locale: UiLocale,
) -> String {
    match locale {
        UiLocale::Ja => format!("DBNet 3D出力テンソルの展開に失敗しました: {err}"),
        UiLocale::En => format!("Failed to unpack DBNet 3D output tensor: {err}"),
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
    }
}

// --- `src/ocr/engine_manga.rs` ---

pub const fn ocr_manga_vocab_empty_err(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "語彙データ (vocab.txt) が空です。",
        UiLocale::En => "Vocabulary data (vocab.txt) is empty.",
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
    }
}

pub fn format_ocr_manga_missing_encoder_def(model_id: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("モデル {model_id} にエンコーダONNXファイル定義がありません。"),
        UiLocale::En => format!("Model {model_id} is missing an encoder ONNX file definition."),
    }
}

pub fn format_ocr_manga_missing_decoder_def(model_id: &str, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("モデル {model_id} にデコーダONNXファイル定義がありません。"),
        UiLocale::En => format!("Model {model_id} is missing a decoder ONNX file definition."),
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
    }
}

pub const fn ocr_manga_encoder_no_input_node(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "エンコーダモデルに入力ノードが存在しません。",
        UiLocale::En => "Encoder model has no input nodes.",
    }
}

pub const fn ocr_manga_encoder_no_output_node(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "エンコーダモデルに出力ノードが存在しません。",
        UiLocale::En => "Encoder model has no output nodes.",
    }
}

pub const fn ocr_manga_decoder_no_input_ids_node(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "デコーダモデルに input_ids 入力ノードが存在しません。",
        UiLocale::En => "Decoder model has no input_ids input node.",
    }
}

pub const fn ocr_manga_decoder_no_enc_hidden_node(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "デコーダモデルに encoder_hidden_states 入力ノードが存在しません。",
        UiLocale::En => "Decoder model has no encoder_hidden_states input node.",
    }
}

pub const fn ocr_manga_decoder_no_logits_node(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "デコーダモデルに出力 logits ノードが存在しません。",
        UiLocale::En => "Decoder model has no output logits node.",
    }
}

pub fn format_ocr_manga_vit_input_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("ViT入力テンソルの構築に失敗しました: {err}"),
        UiLocale::En => format!("Failed to construct ViT input tensor: {err}"),
    }
}

pub fn format_ocr_manga_vit_run_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("ViTエンコーダ推論に失敗しました: {err}"),
        UiLocale::En => format!("ViT encoder inference failed: {err}"),
    }
}

pub fn format_ocr_manga_dec_input_ids_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("デコーダ input_ids テンソルの構築に失敗しました: {err}"),
        UiLocale::En => format!("Failed to construct decoder input_ids tensor: {err}"),
    }
}

pub fn format_ocr_manga_dec_attn_mask_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("デコーダ attention_mask テンソルの構築に失敗しました: {err}"),
        UiLocale::En => format!("Failed to construct decoder attention_mask tensor: {err}"),
    }
}

pub fn format_ocr_manga_bert_run_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("BERTデコーダ推論に失敗しました: {err}"),
        UiLocale::En => format!("BERT decoder inference failed: {err}"),
    }
}

pub const fn ocr_manga_bert_no_logits_err(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "BERTデコーダから logits 出力が得られませんでした。",
        UiLocale::En => "BERT decoder did not return logits output.",
    }
}

pub fn format_ocr_manga_logits_unpack_err(err: &dyn fmt::Display, locale: UiLocale) -> String {
    match locale {
        UiLocale::Ja => format!("BERTデコーダ logits テンソル形状の展開に失敗しました: {err}"),
        UiLocale::En => format!("Failed to unpack BERT decoder logits tensor shape: {err}"),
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
    }
}

pub const fn ocr_manga_token_id_out_of_range(locale: UiLocale) -> &'static str {
    match locale {
        UiLocale::Ja => "デコーダ出力のトークンIDが範囲外です。",
        UiLocale::En => "Decoder output token ID is out of range.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ui_locale_serde_round_trip_case_insensitive_parsing_and_lossy_fallback() {
        assert_eq!(UiLocale::default(), UiLocale::Ja);
        assert_eq!(UiLocale::ALL, &[UiLocale::Ja, UiLocale::En]);
        assert_eq!(UiLocale::Ja.code(), "ja");
        assert_eq!(UiLocale::En.code(), "en");
        assert_eq!(UiLocale::Ja.endonym(), "日本語");
        assert_eq!(UiLocale::En.endonym(), "English");

        assert_eq!(serde_json::to_string(&UiLocale::Ja).unwrap(), "\"ja\"");
        assert_eq!(serde_json::to_string(&UiLocale::En).unwrap(), "\"en\"");

        for en_raw in ["\"en\"", "\"EN\"", "\" en-US \"", "\"en_GB\"", "\"En-ca\""] {
            let parsed: UiLocale = serde_json::from_str(en_raw).unwrap();
            assert_eq!(parsed, UiLocale::En, "Expected En for {en_raw}");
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
        ] {
            let parsed: UiLocale = serde_json::from_str(ja_or_unknown).unwrap();
            assert_eq!(parsed, UiLocale::Ja, "Expected lossy Ja for {ja_or_unknown}");
        }

        // Font display names map to English without mutating canonical FONT_CANDIDATES keys.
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
            font_family_display_name("Segoe UI", UiLocale::Ja),
            "Segoe UI"
        );
        assert_eq!(
            font_family_display_name("Segoe UI", UiLocale::En),
            "Segoe UI"
        );
        assert_eq!(
            font_family_display_name("Microsoft YaHei", UiLocale::Ja),
            "Microsoft YaHei"
        );
        assert_eq!(
            font_family_display_name("Microsoft YaHei", UiLocale::En),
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
        assert_eq!(font_family_display_name("メイリオ", UiLocale::Ja), "メイリオ");
        assert_eq!(font_family_display_name("メイリオ", UiLocale::En), "Meiryo");
        assert_eq!(
            font_family_display_name("BIZ UDゴシック", UiLocale::En),
            "BIZ UDGothic"
        );
        assert_eq!(
            font_family_display_name("游ゴシック Medium", UiLocale::En),
            "Yu Gothic Medium"
        );
        assert_eq!(
            font_family_display_name("MS ゴシック", UiLocale::En),
            "MS Gothic"
        );
        assert_eq!(
            font_family_display_name("Custom Font", UiLocale::En),
            "Custom Font"
        );
        assert_eq!(settings_cjk_font_label(UiLocale::Ja), "表示フォント");
        assert_eq!(settings_cjk_font_label(UiLocale::En), "UI Font");
        assert!(settings_ui_font_tooltip(UiLocale::Ja).contains("「自動」"));
        assert!(settings_ui_font_tooltip(UiLocale::En).contains("\"Auto\""));
        assert_eq!(UiLocale::Ja.primary_font_script(), LocaleFontScript::Japanese);
        assert_eq!(
            UiLocale::En.primary_font_script(),
            LocaleFontScript::LatinCyrillic
        );

        // OcrSourceKind conversion & bilingual labels.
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
        assert_eq!(
            OcrSourceKind::ClipboardImage.label(UiLocale::Ja),
            "クリップボード画像"
        );
        assert_eq!(
            OcrSourceKind::ClipboardImage.label(UiLocale::En),
            "Clipboard Image"
        );
        assert_eq!(OcrSourceKind::ManualEdit.label(UiLocale::Ja), "手動編集");
        assert_eq!(OcrSourceKind::ManualEdit.label(UiLocale::En), "Manual Edit");

        // System tray menu & live countdown tooltip helpers.
        assert_eq!(tray_toggle_visibility_label(true, UiLocale::En), "Hide to Tray");
        assert_eq!(tray_toggle_visibility_label(false, UiLocale::En), "Show Window");
        assert_eq!(
            format_tray_cancel_countdown(7, UiLocale::En),
            "Cancel Capture (7s left)"
        );
        assert_eq!(
            format_tray_countdown_tooltip("Azure Translator Tool", 4, UiLocale::En),
            "Azure Translator Tool — Capturing in 4s (Esc to cancel)"
        );
        assert_eq!(
            format_tray_countdown_tooltip("Azure Translator Tool", 4, UiLocale::Ja),
            "Azure Translator Tool — 4秒後に切り取り (Escで中止)"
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
            HotkeyFailReason::DuplicateToggleHotkey.message(UiLocale::Ja),
            "表示切替ホットキーと重複しています"
        );
        assert_eq!(
            HotkeyFailReason::DuplicateToggleHotkey.message(UiLocale::En),
            "Duplicates the toggle window hotkey"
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
            format_worker_connection_test_ok("en", 1.0, UiLocale::Ja),
            "接続テスト成功 (HTTP 200 / detect=\"en\", score=1.00, 消費 0 文字)"
        );
        assert_eq!(
            format_worker_connection_test_ok("en", 1.0, UiLocale::En),
            "Connection test succeeded (HTTP 200 / detect=\"en\", score=1.00, 0 chars billed)"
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
            format_worker_err_dict_unsupported_pair("iu-Latn", "en", UiLocale::Ja),
            "選択された言語ペア（iu-Latn → en）は Azure 二言語辞書に対応していません。モードを「自動」または「対訳翻訳のみ」に切り替えてください。"
        );
        assert_eq!(
            format_worker_err_dict_unsupported_pair("iu-Latn", "en", UiLocale::En),
            "The selected language pair (iu-Latn → en) is not supported by the Azure bilingual dictionary. Switch mode to \"Auto\" or \"Sentence Translation Only\"."
        );

        assert_eq!(
            format_worker_err_fallback_quota_blocked(2_000_000, UiLocale::Ja),
            "辞書該当なし後の対訳フォールバックがローカルクォータ上限（2,000,000 文字）を超えるため停止しました。"
        );
        assert_eq!(
            format_worker_err_fallback_quota_blocked(2_000_000, UiLocale::En),
            "Stopped fallback translation after empty dictionary result because it would exceed the local quota limit (2,000,000 chars)."
        );
    }

    #[test]
    fn os_locale_tag_resolution_handles_ja_en_traditional_chinese_fallback_and_unknown_tags() {
        for ja_tag in ["ja", "ja-JP", "ja_JP", "JA-jp", "  ja-JP  "] {
            assert_eq!(
                resolve_os_locale_tag(ja_tag),
                UiLocale::Ja,
                "Expected UiLocale::Ja for OS tag {ja_tag:?}"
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
            "zh-CHT",
            "zh-CN",
            "ko-KR",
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
