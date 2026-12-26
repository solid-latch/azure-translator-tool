mod worker;
mod lifecycle;
mod toolbar;
mod input_pane;
mod result_pane;
mod history_ui;
mod settings_modal;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use eframe::egui::text::LayoutJob;
use eframe::egui::{
    self, Align, Color32, CursorIcon, FontData, FontDefinitions, FontFamily, FontId, Id, Key,
    Layout, Pos2, Rect, RichText, Sense, Stroke, TextFormat, TextStyle, Ui, UiBuilder, Vec2,
    Visuals,
};

use crate::alignment::SentenceCard;
use crate::azure::{DictionaryExample, DictionaryLookupItem};
use crate::capture::{CaptureController, CaptureOutcomeEvent};
use crate::config::{
    AUTO_FONT_FAMILY, AppConfig, ConfigStore, FONT_CANDIDATES, FONT_SIZE_MAX, FONT_SIZE_MIN,
    MIN_WINDOW_HEIGHT, MIN_WINDOW_WIDTH, SPLIT_RATIO_MAX, SPLIT_RATIO_MIN, SplitOrientation,
    default_swap_partner_for_ui,
};
use crate::credentials::CredentialStore;
use crate::history::{DeletedHistoryEntry, HistoryEntryId, HistoryLog};
use crate::i18n::{self, LocaleFontScript, OcrSourceKind, UiLocale};
use crate::languages::{
    AUTO_LANG_CODE, DEFAULT_PRIORITY_LANGS, build_source_dropdown_groups_locale,
    canonical_lang_code, language_display_name_locale, matches_language_search,
};
use crate::ocr::{
    InstalledOcrModel, ModelsManifest, OcrWorkerCommand, OcrWorkerEvent,
    list_ready_installed_models, load_effective_manifest, resolve_models_dir_locale,
    spawn_ocr_worker,
};
use crate::quota::{QuotaStore, QuotaUsage};
use crate::routing::QueryMode;
use crate::tray::{HotkeyRegStatus, TrayHandle};

use worker::{WorkerCommand, WorkerEvent, spawn_azure_worker};

#[cfg(test)]
use std::sync::atomic::Ordering;
#[cfg(test)]
use crate::alignment::build_sentence_cards;
#[cfg(test)]
use crate::config::{
    DEFAULT_SETTINGS_WINDOW_SIZE, HotkeyBinding, SETTINGS_MIN_WINDOW_HEIGHT,
    SETTINGS_MIN_WINDOW_WIDTH,
};
#[cfg(test)]
use crate::history::{
    DictionarySummaryGroup, HistoryEntryKind, extract_entry_redo_input_text,
    format_entry_primary_text,
};
#[cfg(test)]
use crate::languages::build_source_dropdown_groups;
#[cfg(test)]
use crate::ocr::OcrModelCatalogEntry;
#[cfg(test)]
use history_ui::{DraggedHistoryRow, render_dictionary_summary_card};
#[cfg(test)]
use input_pane::{
    SubmitTrigger, TestInputPaneMetrics, evaluate_ime_safe_submit,
    filter_input_ime_and_enter_events,
};
#[cfg(test)]
use result_pane::{
    TestResultPaneMetrics, render_dictionary_examples_list, render_ocr_only_card,
    render_sentence_card,
};
#[cfg(test)]
use settings_modal::SettingsModalLayoutMetrics;
#[cfg(test)]
use toolbar::TestToolbarMetrics;
#[cfg(test)]
use worker::{execute_query_on_worker, execute_query_on_worker_locale};

const SPLITTER_THICKNESS: f32 = 10.0;
const INPUT_TEXT_EDIT_ID: &str = "primary_source_input_text_edit";
const COPY_FEEDBACK_DURATION: Duration = Duration::from_millis(1200);
const SETTINGS_LABEL_COL_WIDTH: f32 = 144.0;
const SETTINGS_GRID_COL_GAP: f32 = 12.0;
const SETTINGS_GRID_ROW_GAP: f32 = 10.0;
const SETTINGS_API_TOGGLE_BTN_WIDTH: f32 = 54.0;
const INPUT_HEADER_OCR_COMBO_WIDTH: f32 = 88.0;

pub(crate) const SETTINGS_VIEWPORT_ID_STR: &str = "settings_viewport";

pub(crate) fn settings_viewport_id() -> egui::ViewportId {
    egui::ViewportId::from_hash_of(SETTINGS_VIEWPORT_ID_STR)
}

const FALLBACK_SLOT_LATIN: (&str, &[&str]) = ("fallback_latin", &["segoeui.ttf"]);
const FALLBACK_SLOT_JA: (&str, &[&str]) = (
    "fallback_ja",
    &[
        "meiryo.ttc",
        "YuGothM.ttc",
        "YuGothR.ttc",
        "BIZ-UDGothicR.ttc",
        "msgothic.ttc",
    ],
);
const FALLBACK_SLOT_ZH_HANS: (&str, &[&str]) = ("fallback_zh_hans", &["msyh.ttc", "simsun.ttc"]);
const FALLBACK_SLOT_ZH_HANT: (&str, &[&str]) = ("fallback_zh_hant", &["msjh.ttc", "mingliu.ttc"]);
const FALLBACK_SLOT_KO: (&str, &[&str]) = ("fallback_ko", &["malgun.ttf"]);

const FALLBACK_FONT_SLOTS: &[(&str, &[&str])] = &[
    FALLBACK_SLOT_LATIN,
    FALLBACK_SLOT_JA,
    FALLBACK_SLOT_ZH_HANS,
    FALLBACK_SLOT_ZH_HANT,
    FALLBACK_SLOT_KO,
];

pub fn reading_palette(dark_mode: bool) -> (Color32, Color32, Color32) {
    if dark_mode {
        (
            Color32::from_rgb(243, 246, 252),
            Color32::from_rgb(243, 246, 252),
            Color32::from_rgb(186, 198, 216),
        )
    } else {
        (
            Color32::from_rgb(15, 23, 42),
            Color32::from_rgb(15, 23, 42),
            Color32::from_rgb(71, 85, 105),
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CopyTargetId {
    AllTranslations,
    SentenceCard(usize),
    OcrOnlyCard,
    DictionaryCandidate(usize),
    HistoryEntry(HistoryEntryId),
    HistorySentenceCard(HistoryEntryId, usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeySlot {
    ToggleWindow,
    OcrCapture,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub(crate) enum SettingsTab {
    #[default]
    AppearanceTray,
    TranslationLanguage,
    Ocr,
    ApiQuota,
}

impl SettingsTab {
    pub(crate) const ALL: [Self; 4] = [
        Self::AppearanceTray,
        Self::TranslationLanguage,
        Self::Ocr,
        Self::ApiQuota,
    ];

    pub(crate) const fn label_locale(self, locale: UiLocale) -> &'static str {
        match self {
            Self::AppearanceTray => i18n::settings_tab_appearance_label(locale),
            Self::TranslationLanguage => i18n::settings_tab_languages_label(locale),
            Self::Ocr => i18n::settings_tab_ocr_label(locale),
            Self::ApiQuota => i18n::settings_tab_api_quota_label(locale),
        }
    }
}

struct DictionaryViewState {
    raw_input: String,
    from_lang: String,
    to_lang: String,
    lookup: DictionaryLookupItem,
    expanded_targets: HashSet<String>,
    examples_cache: HashMap<String, Vec<DictionaryExample>>,
    loading_examples_for: HashSet<String>,
}

enum ResultView {
    Empty,
    Translation {
        source_lang_badge: String,
        target_lang: String,
        cards: Vec<SentenceCard>,
        fallback_from_dictionary: bool,
    },
    OcrOnly {
        extracted_text: String,
        source: OcrSourceKind,
    },
    Dictionary(Box<DictionaryViewState>),
}

enum DeferredUiAction {
    RetranslateSentence(String),
    LookupWordInDictionary(String),
    SetInputText(String),
    ToggleExample {
        normalized_source: String,
        normalized_target: String,
        from_lang: String,
        to_lang: String,
    },
}

struct ActiveOcrDownloadState {
    model_id: String,
    display_name: String,
    file_index: usize,
    file_count: usize,
    filename: String,
    downloaded_bytes: u64,
    total_bytes: Option<u64>,
    cancel_flag: Arc<AtomicBool>,
}

impl ActiveOcrDownloadState {
    fn progress_bar_and_label(&self, locale: UiLocale) -> (f32, String) {
        let dl_mb = self.downloaded_bytes as f64 / (1024.0 * 1024.0);
        let idx = self.file_index.max(1);
        let count = self.file_count.max(1);
        if let Some(total) = self.total_bytes.filter(|&t| t > 0) {
            let tot_mb = total as f64 / (1024.0 * 1024.0);
            let frac = (self.downloaded_bytes as f32 / total as f32).clamp(0.0, 1.0);
            let pct = (frac * 100.0).round() as u32;
            (
                frac,
                format!("{idx}/{count}: {dl_mb:.1} / {tot_mb:.1} MB ({pct}%)"),
            )
        } else if self.filename.is_empty() {
            (0.0, i18n::ocr_download_preparing(locale).to_string())
        } else {
            (0.0, format!("{idx}/{count}: {dl_mb:.1} MB"))
        }
    }
}

pub struct TranslatorApp {
    config: AppConfig,
    config_store: Option<ConfigStore>,
    quota_store: Option<QuotaStore>,
    fallback_quota: QuotaUsage,
    cred_store: Arc<dyn CredentialStore>,

    loaded_system_fonts: HashMap<String, Arc<FontData>>,
    loaded_cjk_fallback_fonts: Vec<(String, Arc<FontData>)>,
    applied_font_key: Option<(String, bool, UiLocale)>,
    applied_theme_key: Option<(bool, i32)>,

    source_lang: String,
    target_lang: String,
    query_mode: QueryMode,
    input_text: String,
    ime_preedit_active: bool,
    suppress_ime_enter_until_release: bool,

    result_view: ResultView,
    history_log: HistoryLog,
    hide_source_text: bool,
    list_edit_mode: bool,
    pending_replace_entry_id: Option<HistoryEntryId>,
    in_flight_replace_entry_id: Option<HistoryEntryId>,
    last_deleted_entry: Option<DeletedHistoryEntry>,
    drag_ghost_anchor: Option<(HistoryEntryId, Vec2, f32)>,
    scroll_history_to_bottom: bool,
    latched_context_words: HashMap<(Option<HistoryEntryId>, usize), String>,
    copy_feedback: Option<(CopyTargetId, Instant)>,

    worker_tx: Sender<WorkerCommand>,
    worker_rx: Receiver<WorkerEvent>,
    next_request_id: u64,
    active_query_id: Option<u64>,
    active_conn_test_id: Option<u64>,

    show_settings_modal: bool,
    pub(crate) settings_viewport_open_initial_size: [f32; 2],
    pub(crate) pending_focus_settings_viewport: bool,
    pub(crate) active_settings_tab: SettingsTab,
    pub(super) settings_lang_search_query: String,
    pub(super) settings_selected_priority_lang: Option<String>,
    pub(super) settings_selected_available_lang: Option<String>,
    #[cfg(test)]
    pub(super) last_toolbar_metrics: TestToolbarMetrics,
    endpoint_draft: String,
    region_draft: String,
    api_key_draft: String,
    show_api_key: bool,
    has_saved_api_key: bool,
    manual_quota_draft: String,
    confirm_quota_reset: bool,

    status_message: String,
    status_is_error: bool,
    pending_programmatic_resize_frames: u8,

    tray_handle: Option<TrayHandle>,
    window_hidden: Arc<AtomicBool>,
    exit_requested: bool,
    recording_hotkey: Option<HotkeySlot>,
    hotkey_record_hint: Option<(HotkeySlot, String)>,
    toggle_hotkey_status: HotkeyRegStatus,
    ocr_hotkey_status: HotkeyRegStatus,

    capture_ctrl: Option<Arc<CaptureController>>,
    capture_rx: Receiver<CaptureOutcomeEvent>,
    ocr_tx: Sender<OcrWorkerCommand>,
    ocr_evt_tx: Sender<OcrWorkerEvent>,
    ocr_rx: Receiver<OcrWorkerEvent>,
    ocr_in_flight: bool,
    ocr_models_dir: PathBuf,
    ocr_manifest: ModelsManifest,
    installed_ocr_models: Vec<InstalledOcrModel>,
    active_ocr_model_id_shared: Arc<Mutex<String>>,
    ocr_manifest_url_draft: String,
    ocr_manifest_fetch_in_flight: bool,
    active_ocr_download: Option<ActiveOcrDownloadState>,
    ctrl_v_down_latched: bool,
}

impl TranslatorApp {
    pub fn new(
        ctx: &egui::Context,
        mut config: AppConfig,
        config_store: Option<ConfigStore>,
        quota_store: Option<QuotaStore>,
        cred_store: Arc<dyn CredentialStore>,
        startup_warning: Option<String>,
        tray_handle: Option<TrayHandle>,
    ) -> Self {
        let (loaded_system_fonts, loaded_cjk_fallback_fonts) = load_windows_fonts_single_pass();
        let window_hidden = Arc::new(AtomicBool::new(false));
        let (worker_tx, worker_rx) = spawn_azure_worker(Arc::clone(&window_hidden));
        let (ocr_tx, ocr_evt_tx, ocr_rx) = spawn_ocr_worker(Arc::clone(&window_hidden));

        let needs_base_lang_heal = !config
            .ui_language
            .trim()
            .eq_ignore_ascii_case(config.app_language.code());
        if needs_base_lang_heal {
            config.ui_language = config.app_language.code().to_string();
        }
        config.sanitize();
        if needs_base_lang_heal
            && startup_warning.is_none()
            && let Some(store) = &config_store
        {
            let _ = store.save_locale(&config, config.app_language);
        }
        let sanitized_config = config;
        let app_dir_override = config_store.as_ref().map(|s| s.dir().to_path_buf());
        let ocr_models_dir =
            resolve_models_dir_locale(app_dir_override.as_deref(), sanitized_config.app_language)
                .unwrap_or_else(|_| PathBuf::from("models"));
        let ocr_manifest = load_effective_manifest(&ocr_models_dir);
        let installed_ocr_models = list_ready_installed_models(&ocr_models_dir, &ocr_manifest);
        let active_ocr_model_id_shared =
            Arc::new(Mutex::new(sanitized_config.active_ocr_model_id.clone()));

        let (capture_tx, capture_rx) = mpsc::channel();
        let capture_ctrl = tray_handle.as_ref().map(|tray| {
            let ctrl = CaptureController::new(
                tray.main_hwnd_raw(),
                tray.helper_hwnd_arc(),
                Arc::clone(&window_hidden),
                tray.exit_requested_arc(),
                app_dir_override.clone(),
                Arc::clone(&active_ocr_model_id_shared),
                ctx.clone(),
                capture_tx,
            );
            tray.attach_capture_controller(Arc::clone(&ctrl));
            ctrl
        });

        let has_saved_api_key = cred_store
            .get_api_key_locale(sanitized_config.app_language)
            .ok()
            .flatten()
            .is_some();

        let (initial_source_lang, initial_target_lang) = if sanitized_config.pair_locked {
            (
                sanitized_config.source_lang.clone(),
                sanitized_config.target_lang.clone(),
            )
        } else {
            (
                AUTO_LANG_CODE.to_string(),
                sanitized_config.ui_language.clone(),
            )
        };
        let endpoint_draft = sanitized_config.azure_endpoint.clone();
        let region_draft = sanitized_config.azure_region.clone();
        let ocr_manifest_url_draft = sanitized_config.ocr_manifest_url.clone();
        let settings_viewport_open_initial_size = sanitized_config.saved_settings_size;
        let initial_used = quota_store
            .as_ref()
            .map(|q| q.usage().used_chars)
            .unwrap_or(0);

        let app_locale = sanitized_config.app_language;
        let (status_message, status_is_error) = if let Some(warn) = startup_warning {
            (warn, true)
        } else if sanitized_config.ocr_only_mode {
            (i18n::startup_status_ocr_only(app_locale).to_string(), false)
        } else if has_saved_api_key {
            (
                i18n::startup_status_ready_with_key(app_locale).to_string(),
                false,
            )
        } else {
            (
                i18n::startup_status_no_api_key(app_locale).to_string(),
                false,
            )
        };

        let mut app = Self {
            config: sanitized_config,
            config_store,
            quota_store,
            fallback_quota: QuotaUsage::default(),
            cred_store,
            loaded_system_fonts,
            loaded_cjk_fallback_fonts,
            applied_font_key: None,
            applied_theme_key: None,
            source_lang: initial_source_lang,
            target_lang: initial_target_lang,
            query_mode: QueryMode::Auto,
            input_text: String::new(),
            ime_preedit_active: false,
            suppress_ime_enter_until_release: false,
            result_view: ResultView::Empty,
            history_log: HistoryLog::new(),
            hide_source_text: false,
            list_edit_mode: false,
            pending_replace_entry_id: None,
            in_flight_replace_entry_id: None,
            last_deleted_entry: None,
            drag_ghost_anchor: None,
            scroll_history_to_bottom: false,
            latched_context_words: HashMap::new(),
            copy_feedback: None,
            worker_tx,
            worker_rx,
            next_request_id: 1,
            active_query_id: None,
            active_conn_test_id: None,
            show_settings_modal: false,
            settings_viewport_open_initial_size,
            pending_focus_settings_viewport: false,
            active_settings_tab: SettingsTab::default(),
            settings_lang_search_query: String::new(),
            settings_selected_priority_lang: None,
            settings_selected_available_lang: None,
            #[cfg(test)]
            last_toolbar_metrics: TestToolbarMetrics::default(),
            endpoint_draft,
            region_draft,
            api_key_draft: String::new(),
            show_api_key: false,
            has_saved_api_key,
            manual_quota_draft: initial_used.to_string(),
            confirm_quota_reset: false,
            status_message,
            status_is_error,
            pending_programmatic_resize_frames: 0,
            tray_handle,
            window_hidden,
            exit_requested: false,
            recording_hotkey: None,
            hotkey_record_hint: None,
            toggle_hotkey_status: HotkeyRegStatus::Disabled,
            ocr_hotkey_status: HotkeyRegStatus::Disabled,
            capture_ctrl,
            capture_rx,
            ocr_tx,
            ocr_evt_tx,
            ocr_rx,
            ocr_in_flight: false,
            ocr_models_dir,
            ocr_manifest,
            installed_ocr_models,
            active_ocr_model_id_shared,
            ocr_manifest_url_draft,
            ocr_manifest_fetch_in_flight: false,
            active_ocr_download: None,
            ctrl_v_down_latched: false,
        };

        app.refresh_ocr_model_status();
        app.refresh_fallback_hotkey_statuses();
        app.sync_tray_state();
        app.sync_fonts_and_visuals(ctx);
        app
    }

    fn set_status(&mut self, msg: impl Into<String>, is_error: bool) {
        self.status_message = msg.into();
        self.status_is_error = is_error;
    }

    pub(super) fn reset_unlocked_pair_to_defaults(&mut self) {
        if !self.config.pair_locked {
            self.source_lang = AUTO_LANG_CODE.to_string();
            self.target_lang = self.config.ui_language.clone();
        }
    }

    pub(crate) fn apply_app_language_change(&mut self, new_locale: UiLocale) {
        if self.config.app_language == new_locale
            && self
                .config
                .ui_language
                .eq_ignore_ascii_case(new_locale.code())
        {
            return;
        }
        self.config.app_language = new_locale;
        self.config.ui_language = new_locale.code().to_string();
        self.config.sanitize();
        if !self.config.pair_locked {
            self.reset_unlocked_pair_to_defaults();
        }
        self.save_config();
        self.set_status(i18n::status_app_language_switched(new_locale), false);
    }

    pub(super) fn resolve_auto_swap_partner_lang(&self) -> String {
        if let Some(code) = canonical_lang_code(&self.config.fallback_target_lang)
            && !code.eq_ignore_ascii_case(&self.config.ui_language)
        {
            code.to_string()
        } else {
            default_swap_partner_for_ui(&self.config.ui_language).to_string()
        }
    }

    fn compute_next_swapped_pair(&self) -> (String, String) {
        if self.source_lang.trim().eq_ignore_ascii_case(AUTO_LANG_CODE) {
            if self
                .target_lang
                .trim()
                .eq_ignore_ascii_case(&self.config.ui_language)
            {
                (
                    self.config.ui_language.clone(),
                    self.resolve_auto_swap_partner_lang(),
                )
            } else {
                (self.target_lang.clone(), self.config.ui_language.clone())
            }
        } else {
            (self.target_lang.clone(), self.source_lang.clone())
        }
    }

    pub(super) fn swap_translation_languages(&mut self) {
        let (next_src, next_tgt) = self.compute_next_swapped_pair();
        self.source_lang = next_src;
        self.target_lang = next_tgt;
        if self.config.pair_locked {
            self.save_config();
        }
    }

    pub(super) fn swap_button_tooltip(&self) -> String {
        let (next_src, next_tgt) = self.compute_next_swapped_pair();
        let locale = self.config.app_language;
        i18n::format_swap_direction_tooltip(
            language_display_name_locale(&next_src, locale),
            language_display_name_locale(&next_tgt, locale),
            locale,
        )
    }

    pub(super) fn is_default_priority_languages(&self) -> bool {
        self.config.priority_languages.len() == DEFAULT_PRIORITY_LANGS.len()
            && self
                .config
                .priority_languages
                .iter()
                .zip(DEFAULT_PRIORITY_LANGS.iter())
                .all(|(a, b)| a == b)
    }

    pub(super) fn settings_add_priority_language(&mut self, code: &str) -> bool {
        let Some(canon) = canonical_lang_code(code) else {
            return false;
        };
        if self
            .config
            .priority_languages
            .iter()
            .any(|c| c.eq_ignore_ascii_case(canon))
        {
            return false;
        }

        if self
            .settings_selected_available_lang
            .as_deref()
            .and_then(canonical_lang_code)
            == Some(canon)
        {
            let (_, remaining_group) = build_source_dropdown_groups_locale(
                &self.config.priority_languages,
                self.config.app_language,
            );
            let filtered_available: Vec<&'static str> = remaining_group
                .into_iter()
                .filter(|info| matches_language_search(info, &self.settings_lang_search_query))
                .map(|info| info.code)
                .collect();
            self.settings_selected_available_lang =
                if let Some(pos) = filtered_available.iter().position(|&c| c == canon) {
                    if pos + 1 < filtered_available.len() {
                        Some(filtered_available[pos + 1].to_string())
                    } else if pos > 0 {
                        Some(filtered_available[pos - 1].to_string())
                    } else {
                        None
                    }
                } else {
                    None
                };
        }

        self.config.priority_languages.push(canon.to_string());
        self.settings_selected_priority_lang = Some(canon.to_string());
        self.save_config();
        true
    }

    pub(super) fn settings_remove_priority_language(&mut self, code: &str) -> bool {
        let target = canonical_lang_code(code).unwrap_or_else(|| code.trim());
        let Some(idx) = self
            .config
            .priority_languages
            .iter()
            .position(|c| c.eq_ignore_ascii_case(target))
        else {
            return false;
        };
        let removed = self.config.priority_languages.remove(idx);
        self.settings_selected_priority_lang = if self.config.priority_languages.is_empty() {
            None
        } else {
            let next_idx = idx.min(self.config.priority_languages.len() - 1);
            Some(self.config.priority_languages[next_idx].clone())
        };
        self.settings_selected_available_lang = Some(removed);
        self.save_config();
        true
    }

    pub(super) fn settings_move_priority_language_up(&mut self) -> bool {
        let Some(selected) = self.settings_selected_priority_lang.as_deref() else {
            return false;
        };
        let Some(idx) = self
            .config
            .priority_languages
            .iter()
            .position(|c| c.eq_ignore_ascii_case(selected))
        else {
            return false;
        };
        if idx == 0 {
            return false;
        }
        self.config.priority_languages.swap(idx, idx - 1);
        let moved_code = self.config.priority_languages[idx - 1].clone();
        self.settings_selected_priority_lang = Some(moved_code);
        self.save_config();
        true
    }

    pub(super) fn settings_move_priority_language_down(&mut self) -> bool {
        let Some(selected) = self.settings_selected_priority_lang.as_deref() else {
            return false;
        };
        let Some(idx) = self
            .config
            .priority_languages
            .iter()
            .position(|c| c.eq_ignore_ascii_case(selected))
        else {
            return false;
        };
        if idx + 1 >= self.config.priority_languages.len() {
            return false;
        }
        self.config.priority_languages.swap(idx, idx + 1);
        let moved_code = self.config.priority_languages[idx + 1].clone();
        self.settings_selected_priority_lang = Some(moved_code);
        self.save_config();
        true
    }

    pub(super) fn settings_restore_default_priority_languages(&mut self) -> bool {
        if self.is_default_priority_languages() {
            return false;
        }
        self.config.priority_languages = DEFAULT_PRIORITY_LANGS
            .iter()
            .map(|s| (*s).to_string())
            .collect();
        if let Some(sel_prio) = self.settings_selected_priority_lang.as_deref()
            && !self
                .config
                .priority_languages
                .iter()
                .any(|c| c.eq_ignore_ascii_case(sel_prio))
        {
            self.settings_selected_priority_lang = None;
        }
        if let Some(sel_avail) = self.settings_selected_available_lang.as_deref()
            && self
                .config
                .priority_languages
                .iter()
                .any(|c| c.eq_ignore_ascii_case(sel_avail))
        {
            self.settings_selected_available_lang = None;
        }
        self.save_config();
        true
    }

    fn sync_settings_drafts_into_config(&mut self) -> bool {
        let trimmed_ep = self.endpoint_draft.trim().trim_end_matches('/').trim();
        let next_endpoint = if trimmed_ep.is_empty() {
            AppConfig::default().azure_endpoint
        } else {
            trimmed_ep.to_string()
        };
        let next_region = self.region_draft.trim().to_string();
        let next_manifest_url = self.ocr_manifest_url_draft.trim().to_string();

        let changed = next_endpoint != self.config.azure_endpoint
            || next_region != self.config.azure_region
            || next_manifest_url != self.config.ocr_manifest_url;

        if changed {
            self.config.azure_endpoint = next_endpoint;
            self.config.azure_region = next_region;
            self.config.ocr_manifest_url = next_manifest_url;
        } else {
            self.endpoint_draft = self.config.azure_endpoint.clone();
            self.region_draft = self.config.azure_region.clone();
            self.ocr_manifest_url_draft = self.config.ocr_manifest_url.clone();
        }

        changed
    }

    pub(crate) fn flush_settings_text_drafts(&mut self) -> bool {
        if self.sync_settings_drafts_into_config() {
            self.save_config();
            self.endpoint_draft = self.config.azure_endpoint.clone();
            self.region_draft = self.config.azure_region.clone();
            self.ocr_manifest_url_draft = self.config.ocr_manifest_url.clone();
            true
        } else {
            false
        }
    }

    pub(crate) fn cleanup_settings_transient_substates(&mut self) {
        self.recording_hotkey = None;
        self.hotkey_record_hint = None;
        self.confirm_quota_reset = false;
        self.show_api_key = false;
    }

    pub(crate) fn switch_settings_tab(&mut self, next_tab: SettingsTab) {
        if next_tab == self.active_settings_tab {
            return;
        }
        self.flush_settings_text_drafts();
        self.cleanup_settings_transient_substates();
        self.active_settings_tab = next_tab;
        if next_tab == SettingsTab::Ocr {
            self.refresh_ocr_model_status();
        }
    }

    pub(crate) fn open_settings_modal(&mut self, target_tab: Option<SettingsTab>) {
        let was_open = self.show_settings_modal;
        if !was_open {
            self.settings_viewport_open_initial_size = self.config.saved_settings_size;
        }
        let dest_tab = target_tab.unwrap_or(self.active_settings_tab);
        if was_open && dest_tab != self.active_settings_tab {
            self.flush_settings_text_drafts();
            self.cleanup_settings_transient_substates();
        }
        self.active_settings_tab = dest_tab;
        if !was_open || dest_tab == SettingsTab::Ocr {
            self.refresh_ocr_model_status();
        }
        self.show_settings_modal = true;
        self.pending_focus_settings_viewport = true;
    }

    pub(crate) fn close_settings_modal(&mut self) {
        let flushed = self.flush_settings_text_drafts();
        self.cleanup_settings_transient_substates();
        let size_changed = (self.config.saved_settings_size[0]
            - self.settings_viewport_open_initial_size[0])
            .abs()
            > 0.5
            || (self.config.saved_settings_size[1] - self.settings_viewport_open_initial_size[1])
                .abs()
                > 0.5;
        if !flushed && size_changed {
            self.save_config();
        }
        self.show_settings_modal = false;
        self.pending_focus_settings_viewport = false;
    }

    fn save_config(&mut self) {
        if self.config.pair_locked {
            self.config.source_lang = self.source_lang.clone();
            self.config.target_lang = self.target_lang.clone();
        } else {
            self.config.source_lang = AUTO_LANG_CODE.to_string();
            self.config.target_lang = self.config.ui_language.clone();
        }
        self.config.sanitize();
        if self.config.pair_locked {
            self.source_lang = self.config.source_lang.clone();
            self.target_lang = self.config.target_lang.clone();
        }
        self.refresh_fallback_hotkey_statuses();
        self.sync_tray_state();
        if let Some(store) = &self.config_store
            && let Err(err) = store.save_locale(&self.config, self.config.app_language)
        {
            self.set_status(err, true);
        }
    }

    fn sync_fonts_and_visuals(&mut self, ctx: &egui::Context) {
        let desired_font_key = (
            self.config.font_family.clone(),
            self.config.unify_latin_font,
            self.config.app_language,
        );
        if self.applied_font_key.as_ref() != Some(&desired_font_key) {
            let defs = build_font_definitions_for_script(
                &self.config.font_family,
                self.config.unify_latin_font,
                self.config.app_language.primary_font_script(),
                &self.loaded_system_fonts,
                &self.loaded_cjk_fallback_fonts,
            );
            ctx.set_fonts(defs);
            self.applied_font_key = Some(desired_font_key);
        }

        let size_tenths = (self.config.font_size * 10.0).round() as i32;
        let desired_theme_key = (self.config.dark_mode, size_tenths);
        if self.applied_theme_key != Some(desired_theme_key) {
            let mut visuals = if self.config.dark_mode {
                let mut v = Visuals::dark();
                v.extreme_bg_color = Color32::from_rgb(13, 17, 23);
                v.widgets.noninteractive.fg_stroke.color = Color32::from_rgb(226, 232, 240);
                v.widgets.inactive.fg_stroke.color = Color32::from_rgb(232, 238, 246);
                v.widgets.hovered.fg_stroke.color = Color32::from_rgb(248, 250, 252);
                v.widgets.active.fg_stroke.color = Color32::WHITE;
                v.selection.bg_fill = Color32::from_rgb(37, 99, 235);
                v.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
                v
            } else {
                let mut v = Visuals::light();
                v.widgets.noninteractive.fg_stroke.color = Color32::from_rgb(30, 41, 59);
                v.widgets.inactive.fg_stroke.color = Color32::from_rgb(15, 23, 42);
                v.selection.bg_fill = Color32::from_rgb(191, 219, 254);
                v.selection.stroke = Stroke::new(1.0_f32, Color32::from_rgb(15, 23, 42));
                v
            };
            visuals.interact_cursor = Some(CursorIcon::PointingHand);
            ctx.set_visuals(visuals);

            let base = self.config.font_size.clamp(FONT_SIZE_MIN, FONT_SIZE_MAX);
            ctx.all_styles_mut(|style| {
                style
                    .text_styles
                    .insert(TextStyle::Body, FontId::proportional(base));
                style.text_styles.insert(
                    TextStyle::Button,
                    FontId::proportional((base - 0.5).max(11.5)),
                );
                style.text_styles.insert(
                    TextStyle::Monospace,
                    FontId::monospace((base - 1.0).max(11.0)),
                );
                style
                    .text_styles
                    .insert(TextStyle::Heading, FontId::proportional(base + 3.0));
                style.text_styles.insert(
                    TextStyle::Small,
                    FontId::proportional((base - 2.5).max(10.5)),
                );
            });

            self.applied_theme_key = Some(desired_theme_key);
        }
    }

    fn switch_orientation(&mut self, ctx: &egui::Context, target: SplitOrientation) {
        if self.config.split_orientation == target {
            return;
        }
        if let Some(inner_rect) = ctx.input(|i| i.viewport().inner_rect) {
            let sz = [inner_rect.width(), inner_rect.height()];
            match self.config.split_orientation {
                SplitOrientation::LeftRight => self.config.saved_lr_size = sz,
                SplitOrientation::TopBottom => self.config.saved_tb_size = sz,
            }
        }
        self.config.split_orientation = target;
        if self.config.auto_resize_window {
            let next_sz = match target {
                SplitOrientation::LeftRight => self.config.saved_lr_size,
                SplitOrientation::TopBottom => self.config.saved_tb_size,
            };
            self.pending_programmatic_resize_frames = 4;
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(
                next_sz[0], next_sz[1],
            )));
        }
        self.save_config();
    }

    fn track_viewport_size(&mut self, ctx: &egui::Context) {
        if self.pending_programmatic_resize_frames > 0 {
            self.pending_programmatic_resize_frames -= 1;
            return;
        }
        if let Some(inner_rect) = ctx.input(|i| i.viewport().inner_rect) {
            let w = inner_rect.width();
            let h = inner_rect.height();
            if w >= MIN_WINDOW_WIDTH && h >= MIN_WINDOW_HEIGHT {
                match self.config.split_orientation {
                    SplitOrientation::LeftRight => self.config.saved_lr_size = [w, h],
                    SplitOrientation::TopBottom => self.config.saved_tb_size = [w, h],
                }
            }
        }
    }

    fn highlight_palette(&self) -> (Color32, Color32) {
        if self.config.dark_mode {
            (
                Color32::from_rgb(217, 119, 6),
                Color32::from_rgb(255, 251, 235),
            )
        } else {
            (
                Color32::from_rgb(254, 240, 138),
                Color32::from_rgb(15, 23, 42),
            )
        }
    }
}

impl eframe::App for TranslatorApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_tray_events(ctx);
        self.poll_capture_events(ctx);
        self.poll_ocr_events(ctx);

        if ctx.input(|i| i.viewport().close_requested()) {
            if !self.is_exit_requested() && self.config.close_to_tray {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.hide_window_to_tray(ctx);
            } else if let Some(tray) = &self.tray_handle {
                tray.mark_exit_requested();
            }
        }

        if !egui::DragAndDrop::has_any_payload(ctx) {
            self.drag_ghost_anchor = None;
        }

        let embedded_modal_blocks_root = self.show_settings_modal && ctx.embed_viewports();
        if self.recording_hotkey.is_some() {
            ctx.input_mut(|i| {
                self.handle_hotkey_recording_input(&mut i.events);
            });
        } else if !embedded_modal_blocks_root && !egui::DragAndDrop::has_any_payload(ctx) {
            if self.pending_replace_entry_id.is_some()
                && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape))
            {
                self.pending_replace_entry_id = None;
                self.set_status(
                    i18n::status_history_replace_canceled(self.config.app_language),
                    false,
                );
            } else if self.config.history_retain_mode
                && self.list_edit_mode
                && self.last_deleted_entry.is_some()
                && !ctx.wants_keyboard_input()
                && !ctx.memory(|m| m.has_focus(Id::new(INPUT_TEXT_EDIT_ID)))
                && ctx.input_mut(|i| {
                    i.consume_key(egui::Modifiers::CTRL, Key::Z)
                        || i.consume_key(egui::Modifiers::COMMAND, Key::Z)
                })
            {
                let _ = self.restore_last_deleted_history_entry();
            }
        }

        self.poll_clipboard_image_paste(ctx);
        self.expire_copy_feedback();
        self.poll_worker_events();
        self.sync_fonts_and_visuals(ctx);
        self.track_viewport_size(ctx);

        egui::TopBottomPanel::top("top_toolbar_panel")
            .frame(
                egui::Frame::side_top_panel(&ctx.style())
                    .inner_margin(egui::Margin::symmetric(8, 4)),
            )
            .show(ctx, |ui| {
                self.render_top_toolbar(ctx, ui);
            });

        egui::TopBottomPanel::bottom("bottom_status_bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                let usage = self.current_quota_usage();
                let pct = usage.usage_percentage();
                let quota_color = if usage.used_chars >= usage.monthly_limit_chars {
                    Color32::from_rgb(239, 68, 68)
                } else if pct >= 85.0 {
                    Color32::from_rgb(245, 158, 11)
                } else {
                    ui.visuals().text_color()
                };

                ui.label(
                    RichText::new(i18n::format_bottom_quota_indicator(
                        &usage.period_utc_ym,
                        usage.used_chars,
                        pct,
                        self.config.app_language,
                    ))
                    .color(quota_color)
                    .strong(),
                );

                ui.separator();

                let msg_color = if self.status_is_error {
                    Color32::from_rgb(239, 68, 68)
                } else {
                    ui.visuals().weak_text_color()
                };
                ui.add(
                    egui::Label::new(RichText::new(&self.status_message).color(msg_color))
                        .truncate(),
                );
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            let full_rect = ui.available_rect_before_wrap();
            let ratio = self.config.active_split_ratio();

            match self.config.split_orientation {
                SplitOrientation::LeftRight => {
                    let usable_w = (full_rect.width() - SPLITTER_THICKNESS).max(20.0);
                    let left_w = (usable_w * ratio).round();
                    let left_rect = Rect::from_min_max(
                        full_rect.min,
                        Pos2::new(full_rect.min.x + left_w, full_rect.max.y),
                    );
                    let splitter_rect = Rect::from_min_max(
                        Pos2::new(left_rect.max.x, full_rect.min.y),
                        Pos2::new(left_rect.max.x + SPLITTER_THICKNESS, full_rect.max.y),
                    );
                    let right_rect = Rect::from_min_max(
                        Pos2::new(splitter_rect.max.x, full_rect.min.y),
                        full_rect.max,
                    );

                    let mut left_ui = ui.new_child(
                        UiBuilder::new()
                            .max_rect(left_rect)
                            .layout(Layout::top_down(Align::Min)),
                    );
                    self.render_input_pane(ctx, &mut left_ui);

                    let splitter_resp = ui.interact(
                        splitter_rect,
                        Id::new("central_lr_splitter"),
                        Sense::click_and_drag(),
                    );
                    if splitter_resp.hovered() || splitter_resp.dragged() {
                        ctx.set_cursor_icon(CursorIcon::ResizeHorizontal);
                    }
                    if splitter_resp.double_clicked() {
                        self.config.set_active_split_ratio(0.50);
                        self.save_config();
                    } else if splitter_resp.dragged()
                        && let Some(pos) = ctx.input(|i| i.pointer.interact_pos())
                    {
                        let new_ratio = ((pos.x - full_rect.min.x - SPLITTER_THICKNESS * 0.5)
                            / usable_w)
                            .clamp(SPLIT_RATIO_MIN, SPLIT_RATIO_MAX);
                        self.config.set_active_split_ratio(new_ratio);
                    }
                    if splitter_resp.drag_stopped() {
                        self.save_config();
                    }
                    paint_splitter_handle(ui, splitter_rect, true, &splitter_resp);

                    let mut right_ui = ui.new_child(
                        UiBuilder::new()
                            .max_rect(right_rect)
                            .layout(Layout::top_down(Align::Min)),
                    );
                    self.render_result_pane(ctx, &mut right_ui);
                }

                SplitOrientation::TopBottom => {
                    let usable_h = (full_rect.height() - SPLITTER_THICKNESS).max(20.0);
                    let top_h = (usable_h * ratio).round();
                    let top_rect = Rect::from_min_max(
                        full_rect.min,
                        Pos2::new(full_rect.max.x, full_rect.min.y + top_h),
                    );
                    let splitter_rect = Rect::from_min_max(
                        Pos2::new(full_rect.min.x, top_rect.max.y),
                        Pos2::new(full_rect.max.x, top_rect.max.y + SPLITTER_THICKNESS),
                    );
                    let bottom_rect = Rect::from_min_max(
                        Pos2::new(full_rect.min.x, splitter_rect.max.y),
                        full_rect.max,
                    );

                    let mut top_ui = ui.new_child(
                        UiBuilder::new()
                            .max_rect(top_rect)
                            .layout(Layout::top_down(Align::Min)),
                    );
                    self.render_input_pane(ctx, &mut top_ui);

                    let splitter_resp = ui.interact(
                        splitter_rect,
                        Id::new("central_tb_splitter"),
                        Sense::click_and_drag(),
                    );
                    if splitter_resp.hovered() || splitter_resp.dragged() {
                        ctx.set_cursor_icon(CursorIcon::ResizeVertical);
                    }
                    if splitter_resp.double_clicked() {
                        self.config.set_active_split_ratio(0.50);
                        self.save_config();
                    } else if splitter_resp.dragged()
                        && let Some(pos) = ctx.input(|i| i.pointer.interact_pos())
                    {
                        let new_ratio = ((pos.y - full_rect.min.y - SPLITTER_THICKNESS * 0.5)
                            / usable_h)
                            .clamp(SPLIT_RATIO_MIN, SPLIT_RATIO_MAX);
                        self.config.set_active_split_ratio(new_ratio);
                    }
                    if splitter_resp.drag_stopped() {
                        self.save_config();
                    }
                    paint_splitter_handle(ui, splitter_rect, false, &splitter_resp);

                    let mut bottom_ui = ui.new_child(
                        UiBuilder::new()
                            .max_rect(bottom_rect)
                            .layout(Layout::top_down(Align::Min)),
                    );
                    self.render_result_pane(ctx, &mut bottom_ui);
                }
            }
        });

        self.render_settings_modal(ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        let _ = self.sync_settings_drafts_into_config();
        self.reset_unlocked_pair_to_defaults();
        self.save_config();
        if let Some(tray) = &mut self.tray_handle {
            tray.shutdown();
        }
    }
}

fn paint_splitter_handle(ui: &mut Ui, rect: Rect, vertical_bar: bool, resp: &egui::Response) {
    let active = resp.hovered() || resp.dragged();
    let line_color = if active {
        ui.visuals().selection.bg_fill
    } else {
        ui.visuals().widgets.noninteractive.bg_stroke.color
    };
    let thickness: f32 = if active { 2.0 } else { 1.0 };
    let center = rect.center();
    if vertical_bar {
        ui.painter().line_segment(
            [
                Pos2::new(center.x, rect.min.y + 4.0),
                Pos2::new(center.x, rect.max.y - 4.0),
            ],
            Stroke::new(thickness, line_color),
        );
    } else {
        ui.painter().line_segment(
            [
                Pos2::new(rect.min.x + 4.0, center.y),
                Pos2::new(rect.max.x - 4.0, center.y),
            ],
            Stroke::new(thickness, line_color),
        );
    }
}

fn render_sentence_label(
    ui: &mut Ui,
    text: &str,
    fg_color: Color32,
    font_size: f32,
    selectable: bool,
) -> (egui::Response, Arc<egui::Galley>) {
    let mut job = LayoutJob::default();
    job.wrap.max_width = ui.available_width().max(40.0);
    job.append(
        text,
        0.0,
        TextFormat {
            font_id: FontId::proportional(font_size),
            color: fg_color,
            ..Default::default()
        },
    );
    let galley = ui.fonts(|f| f.layout_job(job));
    let resp = ui.add(egui::Label::new(Arc::clone(&galley)).selectable(selectable));
    (resp, galley)
}

fn paint_subtle_card_divider(ui: &mut Ui, dark: bool) {
    let width = ui.available_width().max(1.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 1.0), Sense::hover());
    let div_color = if dark {
        Color32::from_rgba_unmultiplied(148, 163, 184, 36)
    } else {
        Color32::from_rgba_unmultiplied(100, 116, 139, 36)
    };
    ui.painter().line_segment(
        [
            Pos2::new(rect.min.x, rect.center().y),
            Pos2::new(rect.max.x, rect.center().y),
        ],
        Stroke::new(1.0_f32, div_color),
    );
}


pub(crate) fn is_valid_sfnt_font_bytes(bytes: &[u8]) -> bool {
    if bytes.len() < 12 {
        return false;
    }
    match &bytes[0..4] {
        [0x00, 0x01, 0x00, 0x00] | b"OTTO" | b"true" => true,
        b"ttcf" => u32::from_be_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) >= 1,
        _ => false,
    }
}

pub(crate) type LoadedSystemFonts = HashMap<String, Arc<FontData>>;
pub(crate) type LoadedFallbackFonts = Vec<(String, Arc<FontData>)>;

pub(crate) fn load_fonts_from_dir_single_pass(
    fonts_dir: &std::path::Path,
) -> (LoadedSystemFonts, LoadedFallbackFonts) {
    let mut file_cache: HashMap<String, Option<Arc<FontData>>> = HashMap::new();

    let mut load_cached = |filename: &str| -> Option<Arc<FontData>> {
        let cache_key = filename.to_ascii_lowercase();
        if let Some(cached) = file_cache.get(&cache_key) {
            return cached.clone();
        }
        let full_path = fonts_dir.join(filename);
        let parsed = fs::read(&full_path).ok().and_then(|bytes| {
            if is_valid_sfnt_font_bytes(&bytes) {
                Some(Arc::new(FontData::from_owned(bytes)))
            } else {
                None
            }
        });
        file_cache.insert(cache_key, parsed.clone());
        parsed
    };

    let mut loaded_system_fonts = HashMap::with_capacity(FONT_CANDIDATES.len());
    for &(family_label, filename) in FONT_CANDIDATES {
        if let Some(data) = load_cached(filename) {
            loaded_system_fonts.insert(family_label.to_string(), data);
        }
    }

    let mut loaded_fallback_fonts = Vec::with_capacity(FALLBACK_FONT_SLOTS.len());
    for &(slot_key, candidates) in FALLBACK_FONT_SLOTS {
        for &filename in candidates {
            if let Some(data) = load_cached(filename) {
                loaded_fallback_fonts.push((slot_key.to_string(), data));
                break;
            }
        }
    }

    (loaded_system_fonts, loaded_fallback_fonts)
}

fn load_windows_fonts_single_pass() -> (LoadedSystemFonts, LoadedFallbackFonts) {
    let fonts_dir = std::env::var_os("WINDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
        .join("Fonts");
    load_fonts_from_dir_single_pass(&fonts_dir)
}

pub(crate) fn build_font_definitions_for_script(
    font_family: &str,
    unify_latin_font: bool,
    script: LocaleFontScript,
    loaded_system_fonts: &HashMap<String, Arc<FontData>>,
    loaded_fallback_fonts: &[(String, Arc<FontData>)],
) -> FontDefinitions {
    fn insert_font_dedup(
        defs: &mut FontDefinitions,
        preferred_key: &str,
        data: &Arc<FontData>,
    ) -> String {
        for (existing_key, existing_data) in &defs.font_data {
            if Arc::ptr_eq(existing_data, data) {
                return existing_key.clone();
            }
        }
        let key = preferred_key.to_string();
        defs.font_data.insert(key.clone(), Arc::clone(data));
        key
    }

    fn push_unique(list: &mut Vec<String>, name: &str) {
        if !list.iter().any(|existing| existing == name) {
            list.push(name.to_string());
        }
    }

    let mut defs = FontDefinitions::default();

    let find_fallback_slot = |slot_name: &str| -> Option<&Arc<FontData>> {
        loaded_fallback_fonts
            .iter()
            .find(|(k, _)| k == slot_name)
            .map(|(_, data)| data)
    };

    let cjk_slot_order: [&str; 4] = match script {
        LocaleFontScript::Japanese | LocaleFontScript::LatinCyrillic => [
            "fallback_ja",
            "fallback_zh_hans",
            "fallback_zh_hant",
            "fallback_ko",
        ],
        LocaleFontScript::SimplifiedChinese => [
            "fallback_zh_hans",
            "fallback_ja",
            "fallback_zh_hant",
            "fallback_ko",
        ],
        LocaleFontScript::Korean => [
            "fallback_ko",
            "fallback_ja",
            "fallback_zh_hans",
            "fallback_zh_hant",
        ],
    };

    let trimmed_family = font_family.trim();
    let manual_selection = if !trimmed_family.is_empty()
        && !trimmed_family.eq_ignore_ascii_case(AUTO_FONT_FAMILY)
    {
        loaded_system_fonts
            .get(font_family)
            .or_else(|| loaded_system_fonts.get(trimmed_family))
    } else {
        None
    };

    let mut prop_prefix: Vec<String> = Vec::new();

    if let Some(manual_data) = manual_selection {
        let manual_key = insert_font_dedup(&mut defs, "selected_manual_font", manual_data);
        let latin_key =
            find_fallback_slot("fallback_latin").map(|d| insert_font_dedup(&mut defs, "fallback_latin", d));

        let mut resolved_cjk_keys = Vec::with_capacity(cjk_slot_order.len());
        for slot_name in cjk_slot_order {
            if let Some(slot_data) = find_fallback_slot(slot_name) {
                let key = insert_font_dedup(&mut defs, slot_name, slot_data);
                push_unique(&mut resolved_cjk_keys, &key);
            }
        }

        if trimmed_family == "Segoe UI" {
            push_unique(&mut prop_prefix, &manual_key);
            if defs.font_data.contains_key("Ubuntu-Light") {
                push_unique(&mut prop_prefix, "Ubuntu-Light");
            }
            for key in &resolved_cjk_keys {
                push_unique(&mut prop_prefix, key);
            }
        } else if unify_latin_font {
            push_unique(&mut prop_prefix, &manual_key);
            if let Some(ref lk) = latin_key {
                push_unique(&mut prop_prefix, lk);
            }
            if defs.font_data.contains_key("Ubuntu-Light") {
                push_unique(&mut prop_prefix, "Ubuntu-Light");
            }
            for key in &resolved_cjk_keys {
                push_unique(&mut prop_prefix, key);
            }
        } else {
            if let Some(ref lk) = latin_key {
                push_unique(&mut prop_prefix, lk);
            }
            if defs.font_data.contains_key("Ubuntu-Light") {
                push_unique(&mut prop_prefix, "Ubuntu-Light");
            }
            push_unique(&mut prop_prefix, &manual_key);
            for key in &resolved_cjk_keys {
                push_unique(&mut prop_prefix, key);
            }
        }
    } else {
        let latin_key =
            find_fallback_slot("fallback_latin").map(|d| insert_font_dedup(&mut defs, "fallback_latin", d));

        let mut resolved_cjk_keys = Vec::with_capacity(cjk_slot_order.len());
        for slot_name in cjk_slot_order {
            if let Some(slot_data) = find_fallback_slot(slot_name) {
                let key = insert_font_dedup(&mut defs, slot_name, slot_data);
                push_unique(&mut resolved_cjk_keys, &key);
            }
        }

        if script == LocaleFontScript::LatinCyrillic {
            if let Some(ref lk) = latin_key {
                push_unique(&mut prop_prefix, lk);
            }
            if defs.font_data.contains_key("Ubuntu-Light") {
                push_unique(&mut prop_prefix, "Ubuntu-Light");
            }
            for key in &resolved_cjk_keys {
                push_unique(&mut prop_prefix, key);
            }
        } else {
            let primary_cjk = resolved_cjk_keys.first();
            let rest_cjk = if resolved_cjk_keys.len() > 1 {
                &resolved_cjk_keys[1..]
            } else {
                &[]
            };

            if unify_latin_font {
                if let Some(pk) = primary_cjk {
                    push_unique(&mut prop_prefix, pk);
                }
                if let Some(ref lk) = latin_key {
                    push_unique(&mut prop_prefix, lk);
                }
                if defs.font_data.contains_key("Ubuntu-Light") {
                    push_unique(&mut prop_prefix, "Ubuntu-Light");
                }
                for key in rest_cjk {
                    push_unique(&mut prop_prefix, key);
                }
            } else {
                if let Some(ref lk) = latin_key {
                    push_unique(&mut prop_prefix, lk);
                }
                if defs.font_data.contains_key("Ubuntu-Light") {
                    push_unique(&mut prop_prefix, "Ubuntu-Light");
                }
                if let Some(pk) = primary_cjk {
                    push_unique(&mut prop_prefix, pk);
                }
                for key in rest_cjk {
                    push_unique(&mut prop_prefix, key);
                }
            }
        }
    }

    let custom_keys_in_prop_order: Vec<String> = prop_prefix
        .iter()
        .filter(|name| {
            !matches!(
                name.as_str(),
                "Ubuntu-Light" | "Hack" | "NotoEmoji-Regular" | "emoji-icon-font"
            )
        })
        .cloned()
        .collect();

    let mut prop_final = prop_prefix;
    for emoji_name in ["NotoEmoji-Regular", "emoji-icon-font"] {
        if defs.font_data.contains_key(emoji_name) {
            push_unique(&mut prop_final, emoji_name);
        }
    }
    defs.families.insert(FontFamily::Proportional, prop_final);

    let mut mono_final = Vec::new();
    for builtin_mono in ["Hack", "Ubuntu-Light"] {
        if defs.font_data.contains_key(builtin_mono) {
            push_unique(&mut mono_final, builtin_mono);
        }
    }
    for custom_key in &custom_keys_in_prop_order {
        push_unique(&mut mono_final, custom_key);
    }
    for emoji_name in ["NotoEmoji-Regular", "emoji-icon-font"] {
        if defs.font_data.contains_key(emoji_name) {
            push_unique(&mut mono_final, emoji_name);
        }
    }
    defs.families.insert(FontFamily::Monospace, mono_final);

    defs
}
