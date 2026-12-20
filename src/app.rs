use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use chrono::Utc;
use eframe::egui::text::LayoutJob;
use eframe::egui::{
    self, Align, Color32, CursorIcon, FontData, FontDefinitions, FontFamily, FontId, Id, Key,
    Layout, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, TextFormat, TextStyle, Ui, UiBuilder,
    Vec2, Visuals,
};

use crate::alignment::{SentenceCard, build_sentence_cards, extract_word_at_char};
use crate::azure::{AzureAuth, AzureClient, DictionaryExample, DictionaryLookupItem};
use crate::capture::{CaptureController, CaptureOutcomeEvent, read_clipboard_image_rgba};
use crate::config::{
    AppConfig, ConfigStore, FONT_CANDIDATES, FONT_SIZE_MAX, FONT_SIZE_MIN, HotkeyBinding,
    OCR_DELAY_SECS_MAX, OCR_DELAY_SECS_MIN, SPLIT_RATIO_MAX, SPLIT_RATIO_MIN, SplitOrientation,
};
use crate::credentials::CredentialStore;
use crate::history::{
    DeletedHistoryEntry, DictionarySummaryGroup, HistoryEntry, HistoryEntryId, HistoryEntryKind,
    HistoryLog, extract_entry_redo_input_text, format_entry_ghost_preview_text,
    format_entry_primary_text,
};
use crate::icons::{
    InputPaneIcon, ToolbarIcon, clear_output_icon_button, copy_all_badge_button,
    copy_bulk_badge_button, copy_icon_button, example_toggle_badge_button,
    history_banner_dismiss_button, history_delete_icon_button, history_drag_grip_handle,
    history_redo_icon_button, history_undo_action_button, input_pane_icon_button,
    paint_static_grip_dots, ratio_reset_badge_button, retranslate_sentence_badge_button,
    toggle_pill_button, toolbar_icon_button,
};
use crate::ocr::{
    InstalledOcrModel, ModelsManifest, OcrModelCatalogEntry, OcrWorkerCommand, OcrWorkerEvent,
    delete_installed_model_dir, is_newer_version, list_ready_installed_models,
    load_effective_manifest, open_models_root_directory, resolve_models_dir,
    spawn_ocr_model_download, spawn_ocr_worker, spawn_remote_manifest_check,
};
use crate::quota::{
    MONTHLY_F0_LIMIT_CHARS, QuotaOutcome, QuotaStore, QuotaUsage, cost_dictionary_examples,
    cost_dictionary_lookup, cost_translate, format_chars_with_commas, format_rfc3339_utc,
    format_utc_ym,
};
use crate::routing::{
    ExecutionPlan, InitialRoute, LanguageDirection, QueryMode, normalize_input_lines, plan_request,
    resolve_after_cjk_detect,
};
use crate::tray::{HotkeyRegStatus, OcrTriggerSource, TrayEvent, TrayHandle};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;

const SPLITTER_THICKNESS: f32 = 10.0;
const INPUT_TEXT_EDIT_ID: &str = "primary_source_input_text_edit";
const COPY_FEEDBACK_DURATION: Duration = Duration::from_millis(1200);
const SETTINGS_LABEL_COL_WIDTH: f32 = 144.0;
const SETTINGS_GRID_COL_GAP: f32 = 12.0;
const SETTINGS_GRID_ROW_GAP: f32 = 10.0;
const SETTINGS_API_TOGGLE_BTN_WIDTH: f32 = 54.0;
const INPUT_HEADER_OCR_COMBO_WIDTH: f32 = 88.0;

const CJK_FALLBACK_FONT_GROUPS: &[(&str, &[&str])] = &[
    ("fallback_zh_cn", &["msyh.ttc", "simsun.ttc"]),
    ("fallback_zh_tw", &["msjh.ttc", "mingliu.ttc"]),
    ("fallback_ko_kr", &["malgun.ttf"]),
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
pub enum SubmitTrigger {
    None,
    BareEnter,
    CtrlEnter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeySlot {
    ToggleWindow,
    OcrCapture,
}

pub fn egui_key_to_win32_vk(key: egui::Key) -> Option<u32> {
    match key {
        Key::A => Some(0x41),
        Key::B => Some(0x42),
        Key::C => Some(0x43),
        Key::D => Some(0x44),
        Key::E => Some(0x45),
        Key::F => Some(0x46),
        Key::G => Some(0x47),
        Key::H => Some(0x48),
        Key::I => Some(0x49),
        Key::J => Some(0x4A),
        Key::K => Some(0x4B),
        Key::L => Some(0x4C),
        Key::M => Some(0x4D),
        Key::N => Some(0x4E),
        Key::O => Some(0x4F),
        Key::P => Some(0x50),
        Key::Q => Some(0x51),
        Key::R => Some(0x52),
        Key::S => Some(0x53),
        Key::T => Some(0x54),
        Key::U => Some(0x55),
        Key::V => Some(0x56),
        Key::W => Some(0x57),
        Key::X => Some(0x58),
        Key::Y => Some(0x59),
        Key::Z => Some(0x5A),
        Key::Num0 => Some(0x30),
        Key::Num1 => Some(0x31),
        Key::Num2 => Some(0x32),
        Key::Num3 => Some(0x33),
        Key::Num4 => Some(0x34),
        Key::Num5 => Some(0x35),
        Key::Num6 => Some(0x36),
        Key::Num7 => Some(0x37),
        Key::Num8 => Some(0x38),
        Key::Num9 => Some(0x39),
        Key::F1 => Some(0x70),
        Key::F2 => Some(0x71),
        Key::F3 => Some(0x72),
        Key::F4 => Some(0x73),
        Key::F5 => Some(0x74),
        Key::F6 => Some(0x75),
        Key::F7 => Some(0x76),
        Key::F8 => Some(0x77),
        Key::F9 => Some(0x78),
        Key::F10 => Some(0x79),
        Key::F11 => Some(0x7A),
        Key::F12 => Some(0x7B),
        Key::Space => Some(0x20),
        Key::Insert => Some(0x2D),
        Key::Home => Some(0x24),
        Key::End => Some(0x23),
        Key::PageUp => Some(0x21),
        Key::PageDown => Some(0x22),
        Key::Minus => Some(0xBD),
        Key::Plus | Key::Equals => Some(0xBB),
        Key::OpenBracket => Some(0xDB),
        Key::CloseBracket => Some(0xDD),
        Key::Slash => Some(0xBF),
        Key::Period => Some(0xBE),
        Key::Comma => Some(0xBC),
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum HotkeyRecordOutcome {
    NoChange,
    Cancelled,
    Cleared,
    Rejected(String),
    Recorded(HotkeyBinding),
}

fn evaluate_hotkey_recording_events(
    events: &mut Vec<egui::Event>,
    other_slot_binding: &HotkeyBinding,
) -> HotkeyRecordOutcome {
    let mut outcome = HotkeyRecordOutcome::NoChange;

    for ev in events.iter() {
        if let egui::Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } = ev
        {
            if *key == Key::Escape {
                outcome = HotkeyRecordOutcome::Cancelled;
                break;
            }
            if matches!(key, Key::Backspace | Key::Delete)
                && !modifiers.ctrl
                && !modifiers.alt
                && !modifiers.shift
            {
                outcome = HotkeyRecordOutcome::Cleared;
                break;
            }
            if let Some(vk) = egui_key_to_win32_vk(*key) {
                let ctrl = modifiers.ctrl;
                let alt = modifiers.alt;
                let shift = modifiers.shift;
                if !(ctrl || alt || shift) {
                    outcome = HotkeyRecordOutcome::Rejected(
                        "Ctrl / Alt / Shift のいずれかと組み合わせて押してください (Escでキャンセル)"
                            .to_string(),
                    );
                } else {
                    let candidate = HotkeyBinding {
                        enabled: true,
                        ctrl,
                        alt,
                        shift,
                        win: false,
                        vk: Some(vk),
                    };
                    if candidate.same_combo(other_slot_binding) {
                        outcome = HotkeyRecordOutcome::Rejected(
                            "もう一方のホットキーと同じ組み合わせは設定できません".to_string(),
                        );
                    } else {
                        outcome = HotkeyRecordOutcome::Recorded(candidate);
                    }
                }
                break;
            }
        }
    }

    // Consume keyboard/text events while actively recording a hotkey so no TextEdit or Window Escape handles them.
    events.retain(|ev| !matches!(ev, egui::Event::Key { .. } | egui::Event::Text(_)));

    outcome
}

#[cfg(test)]
pub fn evaluate_ime_safe_submit(
    events: &[egui::Event],
    enter_to_submit: bool,
    input_has_focus: bool,
    ime_preedit_was_active: bool,
) -> SubmitTrigger {
    let mut has_ime_event = false;
    let mut saw_ctrl_enter = false;
    let mut saw_bare_enter = false;

    for ev in events {
        match ev {
            egui::Event::Ime(_) => {
                has_ime_event = true;
            }
            egui::Event::Key {
                key: Key::Enter,
                pressed: true,
                modifiers,
                ..
            } => {
                if modifiers.ctrl || modifiers.command {
                    saw_ctrl_enter = true;
                } else if !modifiers.shift && !modifiers.alt {
                    saw_bare_enter = true;
                }
            }
            _ => {}
        }
    }

    if saw_ctrl_enter {
        return SubmitTrigger::CtrlEnter;
    }

    if enter_to_submit
        && input_has_focus
        && saw_bare_enter
        && !has_ime_event
        && !ime_preedit_was_active
    {
        return SubmitTrigger::BareEnter;
    }

    SubmitTrigger::None
}

pub fn filter_input_ime_and_enter_events(
    events: &mut Vec<egui::Event>,
    enter_to_submit: bool,
    input_has_focus: bool,
    ime_preedit_active: &mut bool,
    suppress_ime_enter_until_release: &mut bool,
) -> SubmitTrigger {
    if !input_has_focus {
        *ime_preedit_active = false;
        *suppress_ime_enter_until_release = false;
        return SubmitTrigger::None;
    }

    let was_composing = *ime_preedit_active;
    let mut has_ime_composition_event = false;

    for ev in events.iter() {
        if let egui::Event::Ime(ime) = ev {
            match ime {
                egui::ImeEvent::Preedit(s) => {
                    has_ime_composition_event = true;
                    *ime_preedit_active = !s.is_empty();
                }
                egui::ImeEvent::Commit(_) | egui::ImeEvent::Disabled => {
                    has_ime_composition_event = true;
                    *ime_preedit_active = false;
                }
                // CRITICAL: Standalone ImeEvent::Enabled is emitted on Windows whenever
                // TextEdit::multiline gains focus (set_ime_allowed(true)) even during pure
                // English/ASCII typing; never treat it as active composition.
                egui::ImeEvent::Enabled => {}
            }
        }
    }

    // Branch 1 — Active or Completing IME Composition:
    // Strip IME-confirmation Key::Enter presses so TextEdit::multiline never inserts '\n'
    // after committing Japanese text, regardless of enter_to_submit.
    if was_composing || has_ime_composition_event {
        events.retain(|ev| match ev {
            egui::Event::Key {
                key: Key::Enter,
                pressed: true,
                modifiers,
                ..
            } if !modifiers.ctrl && !modifiers.command => {
                *suppress_ime_enter_until_release = true;
                false
            }
            egui::Event::Key {
                key: Key::Enter,
                pressed: false,
                ..
            } => {
                *suppress_ime_enter_until_release = false;
                true
            }
            _ => true,
        });
        return SubmitTrigger::None;
    }

    // Branch 2 — Post-Confirmation Held-Key Repeat Guard:
    // Drop auto-repeat Enter presses until the physical Enter key from IME confirmation is released.
    if *suppress_ime_enter_until_release {
        events.retain(|ev| match ev {
            egui::Event::Key {
                key: Key::Enter,
                pressed: true,
                repeat: true,
                modifiers,
                ..
            } if !modifiers.ctrl && !modifiers.command => !*suppress_ime_enter_until_release,
            egui::Event::Key {
                key: Key::Enter,
                pressed: false,
                ..
            } => {
                *suppress_ime_enter_until_release = false;
                true
            }
            egui::Event::Key {
                key: Key::Enter,
                pressed: true,
                repeat: false,
                ..
            } => {
                // Self-heal if OS dropped WM_KEYUP across window focus transitions.
                *suppress_ime_enter_until_release = false;
                true
            }
            _ => true,
        });
    }

    // Branch 3 — Normal Non-IME Enter Evaluation:
    let has_ctrl_enter = events.iter().any(|ev| {
        matches!(
            ev,
            egui::Event::Key {
                key: Key::Enter,
                pressed: true,
                modifiers,
                ..
            } if modifiers.ctrl || modifiers.command
        )
    });
    if has_ctrl_enter {
        events.retain(|ev| {
            !matches!(
                ev,
                egui::Event::Key {
                    key: Key::Enter,
                    pressed: true,
                    modifiers,
                    ..
                } if modifiers.ctrl || modifiers.command
            )
        });
        return SubmitTrigger::CtrlEnter;
    }

    if enter_to_submit {
        let mut stripped_bare_enter = false;
        events.retain(|ev| match ev {
            egui::Event::Key {
                key: Key::Enter,
                pressed: true,
                modifiers,
                ..
            } if !modifiers.shift && !modifiers.alt && !modifiers.ctrl && !modifiers.command => {
                stripped_bare_enter = true;
                false
            }
            _ => true,
        });
        if stripped_bare_enter {
            return SubmitTrigger::BareEnter;
        }
    }

    SubmitTrigger::None
}

enum WorkerCommand {
    ConnectionTest {
        request_id: u64,
        auth: AzureAuth,
        ctx: egui::Context,
    },
    ExecuteQuery {
        request_id: u64,
        auth: AzureAuth,
        input_text: String,
        direction: LanguageDirection,
        mode: QueryMode,
        force_sentence: bool,
        used_chars_snapshot: u64,
        monthly_limit_chars: u64,
        hard_guard_enabled: bool,
        ctx: egui::Context,
    },
    FetchExamples {
        auth: AzureAuth,
        from: String,
        to: String,
        normalized_source: String,
        normalized_target: String,
        ctx: egui::Context,
    },
}

enum WorkerEvent {
    ConnectionTestDone {
        request_id: u64,
        result: Result<String, String>,
        outcomes: Vec<QuotaOutcome>,
    },
    TranslationDone {
        request_id: u64,
        source_lang_badge: String,
        target_lang: String,
        cards: Vec<SentenceCard>,
        fallback_from_dictionary: bool,
        outcomes: Vec<QuotaOutcome>,
    },
    DictionaryDone {
        request_id: u64,
        raw_input: String,
        from_lang: String,
        to_lang: String,
        lookup: DictionaryLookupItem,
        outcomes: Vec<QuotaOutcome>,
    },
    ExamplesDone {
        normalized_source: String,
        normalized_target: String,
        result: Result<Vec<DictionaryExample>, String>,
        outcomes: Vec<QuotaOutcome>,
    },
    QueryFailed {
        request_id: u64,
        error_message: String,
        outcomes: Vec<QuotaOutcome>,
    },
}

fn spawn_azure_worker(
    window_hidden: Arc<AtomicBool>,
) -> (Sender<WorkerCommand>, Receiver<WorkerEvent>) {
    let (cmd_tx, cmd_rx) = mpsc::channel::<WorkerCommand>();
    let (evt_tx, evt_rx) = mpsc::channel::<WorkerEvent>();

    thread::spawn(move || {
        let client_init = AzureClient::new();

        while let Ok(cmd) = cmd_rx.recv() {
            match cmd {
                WorkerCommand::ConnectionTest {
                    request_id,
                    auth,
                    ctx,
                } => {
                    let evt = match &client_init {
                        Ok(client) => {
                            let (res, outcome) = client.test_connection(&auth);
                            match res {
                                Ok(det) => WorkerEvent::ConnectionTestDone {
                                    request_id,
                                    result: Ok(format!(
                                        "接続テスト成功 (HTTP 200 / detect=\"{}\", score={:.2}, 消費 0 文字)",
                                        det.language, det.score
                                    )),
                                    outcomes: vec![outcome],
                                },
                                Err(err) => WorkerEvent::ConnectionTestDone {
                                    request_id,
                                    result: Err(err.user_message),
                                    outcomes: vec![outcome],
                                },
                            }
                        }
                        Err(init_err) => WorkerEvent::ConnectionTestDone {
                            request_id,
                            result: Err(init_err.clone()),
                            outcomes: vec![],
                        },
                    };
                    let _ = evt_tx.send(evt);
                    if !window_hidden.load(Ordering::SeqCst) {
                        ctx.request_repaint();
                    }
                }

                WorkerCommand::ExecuteQuery {
                    request_id,
                    auth,
                    input_text,
                    direction,
                    mode,
                    force_sentence,
                    used_chars_snapshot,
                    monthly_limit_chars,
                    hard_guard_enabled,
                    ctx,
                } => {
                    let evt = match &client_init {
                        Ok(client) => execute_query_on_worker(
                            client,
                            request_id,
                            &auth,
                            &input_text,
                            direction,
                            if force_sentence {
                                QueryMode::SentenceOnly
                            } else {
                                mode
                            },
                            used_chars_snapshot,
                            monthly_limit_chars,
                            hard_guard_enabled,
                        ),
                        Err(init_err) => WorkerEvent::QueryFailed {
                            request_id,
                            error_message: init_err.clone(),
                            outcomes: vec![],
                        },
                    };
                    let _ = evt_tx.send(evt);
                    if !window_hidden.load(Ordering::SeqCst) {
                        ctx.request_repaint();
                    }
                }

                WorkerCommand::FetchExamples {
                    auth,
                    from,
                    to,
                    normalized_source,
                    normalized_target,
                    ctx,
                } => {
                    let evt = match &client_init {
                        Ok(client) => {
                            let (res, outcome) = client.dictionary_examples(
                                &auth,
                                &normalized_source,
                                &normalized_target,
                                &from,
                                &to,
                            );
                            match res {
                                Ok(item) => WorkerEvent::ExamplesDone {
                                    normalized_source,
                                    normalized_target,
                                    result: Ok(item.examples),
                                    outcomes: vec![outcome],
                                },
                                Err(err) => WorkerEvent::ExamplesDone {
                                    normalized_source,
                                    normalized_target,
                                    result: Err(err.user_message),
                                    outcomes: vec![outcome],
                                },
                            }
                        }
                        Err(init_err) => WorkerEvent::ExamplesDone {
                            normalized_source,
                            normalized_target,
                            result: Err(init_err.clone()),
                            outcomes: vec![],
                        },
                    };
                    let _ = evt_tx.send(evt);
                    if !window_hidden.load(Ordering::SeqCst) {
                        ctx.request_repaint();
                    }
                }
            }
        }
    });

    (cmd_tx, evt_rx)
}

#[allow(clippy::too_many_arguments)]
fn execute_query_on_worker(
    client: &AzureClient,
    request_id: u64,
    auth: &AzureAuth,
    input_text: &str,
    direction: LanguageDirection,
    effective_mode: QueryMode,
    used_chars_snapshot: u64,
    monthly_limit_chars: u64,
    hard_guard_enabled: bool,
) -> WorkerEvent {
    let mut outcomes = Vec::new();
    let normalized_owned = normalize_input_lines(input_text);
    let effective_input = normalized_owned.as_str();
    let trimmed = effective_input.trim();

    let plan = match plan_request(effective_input, direction, effective_mode) {
        InitialRoute::Empty => {
            return WorkerEvent::QueryFailed {
                request_id,
                error_message: "入力テキストが空です。".to_string(),
                outcomes,
            };
        }
        InitialRoute::ValidationError(msg) => {
            return WorkerEvent::QueryFailed {
                request_id,
                error_message: msg,
                outcomes,
            };
        }
        InitialRoute::Ready(p) => p,
        InitialRoute::NeedsCjkDetect => {
            let (det_res, det_outcome) = client.detect(auth, trimmed);
            outcomes.push(det_outcome);
            match det_res {
                Ok(det) => match resolve_after_cjk_detect(effective_input, effective_mode, &det) {
                    Ok(p) => p,
                    Err(msg) => {
                        return WorkerEvent::QueryFailed {
                            request_id,
                            error_message: msg,
                            outcomes,
                        };
                    }
                },
                Err(err) => {
                    return WorkerEvent::QueryFailed {
                        request_id,
                        error_message: err.user_message,
                        outcomes,
                    };
                }
            }
        }
    };

    let limit = if monthly_limit_chars == 0 {
        MONTHLY_F0_LIMIT_CHARS
    } else {
        monthly_limit_chars
    };

    match plan {
        ExecutionPlan::Translate { from, to } => {
            let cost = cost_translate(effective_input);
            if hard_guard_enabled && used_chars_snapshot.saturating_add(cost) > limit {
                return WorkerEvent::QueryFailed {
                    request_id,
                    error_message: format!(
                        "ローカルクォータ保護により送信をブロックしました（月間上限 {} 文字を超過します）。",
                        format_chars_with_commas(limit)
                    ),
                    outcomes,
                };
            }

            let (res, outcome) = client.translate(auth, effective_input, from, to);
            outcomes.push(outcome);
            match res {
                Ok(item) => {
                    let tr = &item.translations[0];
                    let cards =
                        build_sentence_cards(effective_input, &tr.text, tr.sent_len.as_ref());
                    let src_badge = from
                        .map(str::to_string)
                        .or_else(|| item.detected_language.as_ref().map(|d| d.language.clone()))
                        .unwrap_or_else(|| "auto".to_string());
                    WorkerEvent::TranslationDone {
                        request_id,
                        source_lang_badge: src_badge,
                        target_lang: to.to_string(),
                        cards,
                        fallback_from_dictionary: false,
                        outcomes,
                    }
                }
                Err(err) => WorkerEvent::QueryFailed {
                    request_id,
                    error_message: err.user_message,
                    outcomes,
                },
            }
        }

        ExecutionPlan::DictionaryOnly { from, to } => {
            let cost = cost_dictionary_lookup(trimmed);
            if hard_guard_enabled && used_chars_snapshot.saturating_add(cost) > limit {
                return WorkerEvent::QueryFailed {
                    request_id,
                    error_message: format!(
                        "ローカルクォータ保護により送信をブロックしました（月間上限 {} 文字を超過します）。",
                        format_chars_with_commas(limit)
                    ),
                    outcomes,
                };
            }

            let (res, outcome) = client.dictionary_lookup(auth, trimmed, from, to);
            outcomes.push(outcome);
            match res {
                Ok(lookup) => WorkerEvent::DictionaryDone {
                    request_id,
                    raw_input: effective_input.to_string(),
                    from_lang: from.to_string(),
                    to_lang: to.to_string(),
                    lookup,
                    outcomes,
                },
                Err(err) => WorkerEvent::QueryFailed {
                    request_id,
                    error_message: err.user_message,
                    outcomes,
                },
            }
        }

        ExecutionPlan::DictionaryWithFallback {
            dict_from,
            dict_to,
            fallback_from,
            fallback_to,
        } => {
            let dict_cost = cost_dictionary_lookup(trimmed);
            if hard_guard_enabled && used_chars_snapshot.saturating_add(dict_cost) > limit {
                return WorkerEvent::QueryFailed {
                    request_id,
                    error_message: format!(
                        "ローカルクォータ保護により送信をブロックしました（月間上限 {} 文字を超過します）。",
                        format_chars_with_commas(limit)
                    ),
                    outcomes,
                };
            }

            let (dict_res, dict_outcome) =
                client.dictionary_lookup(auth, trimmed, dict_from, dict_to);
            outcomes.push(dict_outcome);

            match dict_res {
                Ok(lookup) if !lookup.translations.is_empty() => WorkerEvent::DictionaryDone {
                    request_id,
                    raw_input: effective_input.to_string(),
                    from_lang: dict_from.to_string(),
                    to_lang: dict_to.to_string(),
                    lookup,
                    outcomes,
                },
                Ok(_) => {
                    // Empty dictionary entries in Auto mode -> automatic fallback to /translate
                    let running_used = used_chars_snapshot.saturating_add(dict_cost);
                    let trans_cost = cost_translate(effective_input);
                    if hard_guard_enabled && running_used.saturating_add(trans_cost) > limit {
                        return WorkerEvent::QueryFailed {
                            request_id,
                            error_message: format!(
                                "辞書該当なし後の対訳フォールバックがローカルクォータ上限（{} 文字）を超えるため停止しました。",
                                format_chars_with_commas(limit)
                            ),
                            outcomes,
                        };
                    }

                    let (tr_res, tr_outcome) =
                        client.translate(auth, effective_input, fallback_from, fallback_to);
                    outcomes.push(tr_outcome);
                    match tr_res {
                        Ok(item) => {
                            let tr = &item.translations[0];
                            let cards = build_sentence_cards(
                                effective_input,
                                &tr.text,
                                tr.sent_len.as_ref(),
                            );
                            let src_badge = fallback_from
                                .map(str::to_string)
                                .or_else(|| {
                                    item.detected_language.as_ref().map(|d| d.language.clone())
                                })
                                .unwrap_or_else(|| dict_from.to_string());
                            WorkerEvent::TranslationDone {
                                request_id,
                                source_lang_badge: src_badge,
                                target_lang: fallback_to.to_string(),
                                cards,
                                fallback_from_dictionary: true,
                                outcomes,
                            }
                        }
                        Err(err) => WorkerEvent::QueryFailed {
                            request_id,
                            error_message: err.user_message,
                            outcomes,
                        },
                    }
                }
                Err(err) => WorkerEvent::QueryFailed {
                    request_id,
                    error_message: err.user_message,
                    outcomes,
                },
            }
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
        source_label: String,
    },
    Dictionary(Box<DictionaryViewState>),
}

fn dictionary_view_to_summary_kind(dict_state: &DictionaryViewState) -> HistoryEntryKind {
    let headword = if !dict_state.lookup.display_source.trim().is_empty() {
        dict_state.lookup.display_source.trim().to_string()
    } else if !dict_state.lookup.normalized_source.trim().is_empty() {
        dict_state.lookup.normalized_source.trim().to_string()
    } else {
        dict_state.raw_input.trim().to_string()
    };

    let mut groups: Vec<DictionarySummaryGroup> = Vec::new();
    for item in &dict_state.lookup.translations {
        let pos = item.pos_tag.trim();
        let term = if item.prefix_word.trim().is_empty() {
            item.display_target.trim().to_string()
        } else {
            format!("{} {}", item.prefix_word.trim(), item.display_target.trim())
        };
        if term.is_empty() {
            continue;
        }
        if let Some(existing) = groups.iter_mut().find(|g| g.pos_label == pos) {
            if existing.terms.len() < 4 && !existing.terms.contains(&term) {
                existing.terms.push(term);
            }
        } else if groups.len() < 4 {
            groups.push(DictionarySummaryGroup {
                pos_label: pos.to_string(),
                terms: vec![term],
            });
        }
    }

    HistoryEntryKind::DictionarySummary {
        source_lang_badge: dict_state.from_lang.to_ascii_uppercase(),
        target_lang: dict_state.to_lang.to_ascii_uppercase(),
        headword,
        groups,
    }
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DraggedHistoryRow(HistoryEntryId);

#[cfg(test)]
#[derive(Clone, Copy, Debug)]
struct TestEditableRowRects {
    entry_id: HistoryEntryId,
    outer_rect: Rect,
    grip_rect: Rect,
    redo_rect: Rect,
    delete_rect: Rect,
}

#[cfg(test)]
#[derive(Clone, Debug)]
struct TestResultPaneMetrics {
    retain_pill_rect: Rect,
    hide_source_pill_rect: Rect,
    edit_pill_rect: Option<Rect>,
    copy_all_rect: Rect,
    clear_all_rect: Rect,
    undo_bar_rect: Option<Rect>,
    undo_restore_btn_rect: Option<Rect>,
    undo_dismiss_btn_rect: Option<Rect>,
    drag_ghost_rect: Option<Rect>,
    editable_rows: Vec<TestEditableRowRects>,
}

#[cfg(test)]
impl Default for TestResultPaneMetrics {
    fn default() -> Self {
        Self {
            retain_pill_rect: Rect::NOTHING,
            hide_source_pill_rect: Rect::NOTHING,
            edit_pill_rect: None,
            copy_all_rect: Rect::NOTHING,
            clear_all_rect: Rect::NOTHING,
            undo_bar_rect: None,
            undo_restore_btn_rect: None,
            undo_dismiss_btn_rect: None,
            drag_ghost_rect: None,
            editable_rows: Vec::new(),
        }
    }
}

#[cfg(test)]
#[derive(Clone, Copy, Debug)]
struct TestInputPaneMetrics {
    input_label_rect: Rect,
    char_count_rect: Rect,
    ocr_only_pill_rect: Rect,
    play_btn_rect: Rect,
    enter_toggle_rect: Rect,
    ocr_model_combo_rect: Rect,
    ocr_viewfinder_rect: Rect,
    trash_clear_rect: Rect,
}

#[cfg(test)]
impl Default for TestInputPaneMetrics {
    fn default() -> Self {
        Self {
            input_label_rect: Rect::NOTHING,
            char_count_rect: Rect::NOTHING,
            ocr_only_pill_rect: Rect::NOTHING,
            play_btn_rect: Rect::NOTHING,
            enter_toggle_rect: Rect::NOTHING,
            ocr_model_combo_rect: Rect::NOTHING,
            ocr_viewfinder_rect: Rect::NOTHING,
            trash_clear_rect: Rect::NOTHING,
        }
    }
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
    fn progress_bar_and_label(&self) -> (f32, String) {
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
            (0.0, "ダウンロードを準備中...".to_string())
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
    applied_font_key: Option<(String, bool)>,
    applied_theme_key: Option<(bool, i32)>,

    direction: LanguageDirection,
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
        config: AppConfig,
        config_store: Option<ConfigStore>,
        quota_store: Option<QuotaStore>,
        cred_store: Arc<dyn CredentialStore>,
        startup_warning: Option<String>,
        tray_handle: Option<TrayHandle>,
    ) -> Self {
        let loaded_system_fonts = load_windows_candidate_fonts();
        let loaded_cjk_fallback_fonts = load_windows_cjk_fallback_fonts();
        let window_hidden = Arc::new(AtomicBool::new(false));
        let (worker_tx, worker_rx) = spawn_azure_worker(Arc::clone(&window_hidden));
        let (ocr_tx, ocr_evt_tx, ocr_rx) = spawn_ocr_worker(Arc::clone(&window_hidden));

        let sanitized_config = config.sanitized();
        let app_dir_override = config_store.as_ref().map(|s| s.dir().to_path_buf());
        let ocr_models_dir = resolve_models_dir(app_dir_override.as_deref())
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

        let has_saved_api_key = cred_store.get_api_key().ok().flatten().is_some();

        let initial_direction = sanitized_config.language_direction;
        let endpoint_draft = sanitized_config.azure_endpoint.clone();
        let region_draft = sanitized_config.azure_region.clone();
        let ocr_manifest_url_draft = sanitized_config.ocr_manifest_url.clone();
        let initial_used = quota_store
            .as_ref()
            .map(|q| q.usage().used_chars)
            .unwrap_or(0);

        let (status_message, status_is_error) = if let Some(warn) = startup_warning {
            (warn, true)
        } else if sanitized_config.ocr_only_mode {
            (
                "OCRのみモード（ローカル抽出・API消費なし）".to_string(),
                false,
            )
        } else if has_saved_api_key {
            (
                "準備完了（Azure Translator v3.0 / Windows資格情報マネージャー連携済み）"
                    .to_string(),
                false,
            )
        } else {
            (
                "APIキー未設定（設定から登録、または「OCRのみ」で利用可能）".to_string(),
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
            direction: initial_direction,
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

    fn alloc_request_id(&mut self) -> u64 {
        let id = self.next_request_id;
        self.next_request_id = self.next_request_id.wrapping_add(1);
        id
    }

    fn set_status(&mut self, msg: impl Into<String>, is_error: bool) {
        self.status_message = msg.into();
        self.status_is_error = is_error;
    }

    pub(crate) fn settings_gear_needs_attention(&self) -> bool {
        !self.has_saved_api_key && !self.config.ocr_only_mode
    }

    pub(crate) fn set_history_retain_mode(&mut self, retain: bool) {
        if self.config.history_retain_mode == retain {
            return;
        }
        self.config.history_retain_mode = retain;
        if !retain {
            self.list_edit_mode = false;
            self.pending_replace_entry_id = None;
            self.in_flight_replace_entry_id = None;
            self.last_deleted_entry = None;
            self.drag_ghost_anchor = None;
        } else if self.history_log.is_empty() {
            match &self.result_view {
                ResultView::Translation {
                    source_lang_badge,
                    target_lang,
                    cards,
                    fallback_from_dictionary,
                } if !cards.is_empty() => {
                    self.history_log.push(HistoryEntryKind::Translation {
                        source_lang_badge: source_lang_badge.clone(),
                        target_lang: target_lang.clone(),
                        cards: cards.clone(),
                        fallback_from_dictionary: *fallback_from_dictionary,
                    });
                }
                ResultView::OcrOnly {
                    extracted_text,
                    source_label,
                } if !extracted_text.trim().is_empty() => {
                    self.history_log.push(HistoryEntryKind::OcrOnly {
                        extracted_text: extracted_text.clone(),
                        source_label: source_label.clone(),
                    });
                }
                ResultView::Dictionary(dict_state) => {
                    self.history_log
                        .push(dictionary_view_to_summary_kind(dict_state));
                }
                ResultView::Empty
                | ResultView::Translation { .. }
                | ResultView::OcrOnly { .. } => {}
            }
        }
        self.save_config();
    }

    pub(crate) fn set_list_edit_mode(&mut self, enabled: bool) {
        if self.list_edit_mode == enabled {
            return;
        }
        if enabled {
            self.list_edit_mode = true;
            self.set_status(
                "リスト編集モード：ロウの並び替え・やり直し・削除が可能です。",
                false,
            );
        } else {
            self.list_edit_mode = false;
            self.pending_replace_entry_id = None;
            self.in_flight_replace_entry_id = None;
            self.last_deleted_entry = None;
            self.drag_ghost_anchor = None;
            self.set_status("リスト編集モードを終了しました。", false);
        }
    }

    pub(crate) fn delete_history_entry(&mut self, entry_id: HistoryEntryId) {
        let Some(deleted) = self.history_log.remove_by_id_with_undo(entry_id) else {
            return;
        };
        self.latched_context_words
            .retain(|&(scope_id, _), _| scope_id != Some(entry_id));
        if self.pending_replace_entry_id == Some(entry_id) {
            self.pending_replace_entry_id = None;
        }
        if self.in_flight_replace_entry_id == Some(entry_id) {
            self.in_flight_replace_entry_id = None;
        }
        if self.history_log.is_empty() {
            self.result_view = ResultView::Empty;
        }
        self.last_deleted_entry = Some(deleted);
        self.set_status(
            "履歴ロウを削除しました（「元に戻す」または Ctrl+Z で復元可能）。",
            false,
        );
    }

    pub(crate) fn restore_last_deleted_history_entry(&mut self) -> bool {
        let Some(deleted) = self.last_deleted_entry.take() else {
            return false;
        };
        let entry_kind = deleted.entry.kind.clone();
        if self.history_log.restore_deleted_entry(deleted).is_some() {
            if matches!(self.result_view, ResultView::Empty) {
                match entry_kind {
                    HistoryEntryKind::Translation {
                        source_lang_badge,
                        target_lang,
                        cards,
                        fallback_from_dictionary,
                    } => {
                        self.result_view = ResultView::Translation {
                            source_lang_badge,
                            target_lang,
                            cards,
                            fallback_from_dictionary,
                        };
                    }
                    HistoryEntryKind::OcrOnly {
                        extracted_text,
                        source_label,
                    } => {
                        self.result_view = ResultView::OcrOnly {
                            extracted_text,
                            source_label,
                        };
                    }
                    HistoryEntryKind::DictionarySummary { .. } => {}
                }
            }
            self.set_status("削除した履歴ロウを元の位置に復元しました。", false);
            true
        } else {
            false
        }
    }

    pub(crate) fn toggle_redo_history_entry(
        &mut self,
        ctx: &egui::Context,
        entry_id: HistoryEntryId,
    ) {
        if self.pending_replace_entry_id == Some(entry_id) {
            self.pending_replace_entry_id = None;
            self.set_status("ロウの差し替え待機を解除しました。", false);
            return;
        }
        let Some(entry) = self.history_log.get(entry_id) else {
            self.pending_replace_entry_id = None;
            return;
        };
        let redo_text = extract_entry_redo_input_text(entry);
        self.pending_replace_entry_id = Some(entry_id);
        self.input_text = redo_text;
        ctx.memory_mut(|m| m.request_focus(Id::new(INPUT_TEXT_EDIT_ID)));
        if self.config.ocr_only_mode {
            self.set_status(
                "差し替え待機中：入力欄を編集して実行（▶ / Ctrl+Enter）するか、再OCRで上書きします。",
                false,
            );
        } else {
            self.set_status(
                "差し替え待機中：入力欄を編集して翻訳するか、再OCRで元のロウを上書きします。",
                false,
            );
        }
    }

    pub(crate) fn commit_ocr_only_pending_replacement(&mut self) {
        let Some(target_id) = self.pending_replace_entry_id else {
            return;
        };
        if !self.config.history_retain_mode || !self.history_log.contains_id(target_id) {
            self.pending_replace_entry_id = None;
            return;
        }
        if self.input_text.trim().is_empty() {
            self.set_status("入力テキストが空のため上書きできません。", false);
            return;
        }

        let source_label = match self.history_log.get(target_id).map(|e| &e.kind) {
            Some(HistoryEntryKind::OcrOnly { source_label, .. }) => source_label.clone(),
            _ => "手動編集".to_string(),
        };
        let updated_text = self.input_text.clone();
        self.latched_context_words
            .retain(|&(scope_id, _), _| scope_id != Some(target_id) && scope_id.is_some());
        self.copy_feedback = None;
        self.history_log.replace_kind_in_place(
            target_id,
            HistoryEntryKind::OcrOnly {
                extracted_text: updated_text.clone(),
                source_label: source_label.clone(),
            },
        );
        self.result_view = ResultView::OcrOnly {
            extracted_text: updated_text,
            source_label,
        };
        self.pending_replace_entry_id = None;
        self.set_status("選択中の履歴ロウを上書き更新しました。", false);
    }

    pub(crate) fn clear_all_outputs(&mut self) {
        self.history_log.clear();
        self.result_view = ResultView::Empty;
        self.list_edit_mode = false;
        self.pending_replace_entry_id = None;
        self.in_flight_replace_entry_id = None;
        self.last_deleted_entry = None;
        self.drag_ghost_anchor = None;
        self.latched_context_words.clear();
        self.copy_feedback = None;
        self.scroll_history_to_bottom = false;
        self.set_status("出力履歴をクリアしました。", false);
    }

    fn active_copy_target(&self) -> Option<CopyTargetId> {
        self.copy_feedback
            .and_then(|(id, started)| (started.elapsed() < COPY_FEEDBACK_DURATION).then_some(id))
    }

    fn trigger_copy_feedback(&mut self, ctx: &egui::Context, target: CopyTargetId) {
        self.copy_feedback = Some((target, Instant::now()));
        ctx.request_repaint_after(COPY_FEEDBACK_DURATION);
    }

    fn expire_copy_feedback(&mut self) {
        if let Some((_, started)) = self.copy_feedback
            && started.elapsed() >= COPY_FEEDBACK_DURATION
        {
            self.copy_feedback = None;
        }
    }

    fn save_config(&mut self) {
        self.config.sanitize();
        self.refresh_fallback_hotkey_statuses();
        self.sync_tray_state();
        if let Some(store) = &self.config_store
            && let Err(err) = store.save(&self.config)
        {
            self.set_status(err, true);
        }
    }

    fn sync_tray_state(&self) {
        {
            let mut active_guard = self
                .active_ocr_model_id_shared
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            *active_guard = self.config.active_ocr_model_id.clone();
        }
        if let Some(tray) = &self.tray_handle {
            let installed_pairs: Vec<(String, String)> = self
                .installed_ocr_models
                .iter()
                .map(|m| (m.config.id.clone(), m.config.display_name.clone()))
                .collect();
            tray.sync_state(&self.config, installed_pairs);
        }
    }

    fn refresh_fallback_hotkey_statuses(&mut self) {
        if self.tray_handle.is_none() {
            self.toggle_hotkey_status = if self.config.toggle_window_hotkey.enabled
                && self.config.toggle_window_hotkey.is_valid_combo()
            {
                HotkeyRegStatus::Registered
            } else {
                HotkeyRegStatus::Disabled
            };
            self.ocr_hotkey_status = if self.config.ocr_capture_hotkey.enabled
                && self.config.ocr_capture_hotkey.is_valid_combo()
            {
                HotkeyRegStatus::Registered
            } else {
                HotkeyRegStatus::Disabled
            };
        }
    }

    fn is_exit_requested(&self) -> bool {
        self.exit_requested
            || self
                .tray_handle
                .as_ref()
                .is_some_and(TrayHandle::is_exit_requested)
    }

    fn emit_wake_and_focus_viewport_cmds(&mut self, ctx: &egui::Context) {
        self.window_hidden.store(false, Ordering::SeqCst);
        let level = if self.config.always_on_top {
            egui::WindowLevel::AlwaysOnTop
        } else {
            egui::WindowLevel::Normal
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    }

    fn hide_window_to_tray(&mut self, ctx: &egui::Context) {
        self.recording_hotkey = None;
        self.hotkey_record_hint = None;
        self.copy_feedback = None;
        self.window_hidden.store(true, Ordering::SeqCst);
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
    }

    fn poll_tray_events(&mut self, ctx: &egui::Context) {
        let mut drained = Vec::new();
        if let Some(tray) = &self.tray_handle {
            while let Some(evt) = tray.try_recv() {
                drained.push(evt);
            }
        }

        for evt in drained {
            match evt {
                TrayEvent::ShowAndFocusWindow => {
                    self.emit_wake_and_focus_viewport_cmds(ctx);
                }
                TrayEvent::HideWindowToTray => {
                    self.hide_window_to_tray(ctx);
                }
                TrayEvent::OpenSettings => {
                    self.emit_wake_and_focus_viewport_cmds(ctx);
                    self.refresh_ocr_model_status();
                    self.show_settings_modal = true;
                }
                TrayEvent::SetAlwaysOnTop(val) => {
                    self.config.always_on_top = val;
                    self.save_config();
                    let level = if val {
                        egui::WindowLevel::AlwaysOnTop
                    } else {
                        egui::WindowLevel::Normal
                    };
                    ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));
                }
                TrayEvent::SelectOcrModel(selected_id) => {
                    self.reload_installed_ocr_models_from_disk();
                    let _ = self.select_active_ocr_model(&selected_id);
                }
                TrayEvent::HotkeyStatusUpdated {
                    toggle_status,
                    ocr_status,
                } => {
                    self.toggle_hotkey_status = toggle_status;
                    self.ocr_hotkey_status = ocr_status;
                }
                TrayEvent::ExitRequested => {
                    self.exit_requested = true;
                    self.window_hidden.store(false, Ordering::SeqCst);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }

    pub(crate) fn handle_hotkey_recording_input(&mut self, events: &mut Vec<egui::Event>) {
        let Some(slot) = self.recording_hotkey else {
            return;
        };
        let other = match slot {
            HotkeySlot::ToggleWindow => self.config.ocr_capture_hotkey.clone(),
            HotkeySlot::OcrCapture => self.config.toggle_window_hotkey.clone(),
        };

        match evaluate_hotkey_recording_events(events, &other) {
            HotkeyRecordOutcome::NoChange => {}
            HotkeyRecordOutcome::Cancelled => {
                self.recording_hotkey = None;
                self.hotkey_record_hint = None;
            }
            HotkeyRecordOutcome::Cleared => {
                match slot {
                    HotkeySlot::ToggleWindow => {
                        self.config.toggle_window_hotkey = HotkeyBinding::default();
                    }
                    HotkeySlot::OcrCapture => {
                        self.config.ocr_capture_hotkey = HotkeyBinding::default();
                    }
                }
                self.recording_hotkey = None;
                self.hotkey_record_hint = None;
                self.save_config();
            }
            HotkeyRecordOutcome::Rejected(msg) => {
                self.hotkey_record_hint = Some((slot, msg));
            }
            HotkeyRecordOutcome::Recorded(binding) => {
                match slot {
                    HotkeySlot::ToggleWindow => {
                        self.config.toggle_window_hotkey = binding;
                    }
                    HotkeySlot::OcrCapture => {
                        self.config.ocr_capture_hotkey = binding;
                    }
                }
                self.recording_hotkey = None;
                self.hotkey_record_hint = None;
                self.save_config();
            }
        }
    }

    fn app_dir_override(&self) -> Option<PathBuf> {
        self.config_store.as_ref().map(|s| s.dir().to_path_buf())
    }

    fn reload_installed_ocr_models_from_disk(&mut self) {
        let dir_override = self.app_dir_override();
        let models_dir = resolve_models_dir(dir_override.as_deref())
            .unwrap_or_else(|_| PathBuf::from("models"));
        let manifest = load_effective_manifest(&models_dir);
        let installed = list_ready_installed_models(&models_dir, &manifest);
        self.ocr_models_dir = models_dir;
        self.ocr_manifest = manifest;
        self.installed_ocr_models = installed;
    }

    fn refresh_ocr_model_status(&mut self) {
        self.reload_installed_ocr_models_from_disk();

        let active_is_ready = self
            .installed_ocr_models
            .iter()
            .any(|m| m.config.id == self.config.active_ocr_model_id);

        if !active_is_ready
            && let Some(first_installed) = self.installed_ocr_models.first()
        {
            self.config.active_ocr_model_id = first_installed.config.id.clone();
            if let Some(store) = &self.config_store {
                let _ = store.save(&self.config);
            }
        }

        self.sync_tray_state();
    }

    pub(crate) fn active_installed_ocr_model(&self) -> Option<&InstalledOcrModel> {
        self.installed_ocr_models
            .iter()
            .find(|m| m.config.id == self.config.active_ocr_model_id)
    }

    pub(crate) fn select_active_ocr_model(&mut self, model_id: &str) -> bool {
        let Some(display_name) = self
            .installed_ocr_models
            .iter()
            .find(|m| m.config.id == model_id)
            .map(|m| m.config.display_name.clone())
        else {
            return false;
        };

        if self.config.active_ocr_model_id != model_id {
            let prev_id = self.config.active_ocr_model_id.clone();
            self.config.active_ocr_model_id = model_id.to_string();
            let _ = self.ocr_tx.send(OcrWorkerCommand::InvalidateModel {
                model_id: Some(prev_id),
            });
            self.save_config();
        } else {
            self.sync_tray_state();
        }

        self.set_status(format!("OCRモデルを「{display_name}」に切り替えました。"), false);
        true
    }

    fn prompt_missing_ocr_models(&mut self) {
        self.show_settings_modal = true;
        self.set_status(
            "OCRモデルが未導入です。設定画面の「OCRモデル」からダウンロードしてください。",
            true,
        );
    }

    fn start_ocr_model_download(&mut self, ctx: &egui::Context, entry: OcrModelCatalogEntry) {
        if self.active_ocr_download.is_some() {
            return;
        }
        if !entry.is_supported_and_compatible() {
            self.set_status(
                format!("「{}」は現在のアプリバージョンでは非対応です。", entry.display_name),
                true,
            );
            return;
        }

        // Release any resident session for this model before updating its files.
        let _ = self.ocr_tx.send(OcrWorkerCommand::InvalidateModel {
            model_id: Some(entry.id.clone()),
        });

        let cancel_flag = Arc::new(AtomicBool::new(false));
        let file_count = entry.files.len().max(1);
        let display_name = entry.display_name.clone();
        self.active_ocr_download = Some(ActiveOcrDownloadState {
            model_id: entry.id.clone(),
            display_name: display_name.clone(),
            file_index: 1,
            file_count,
            filename: String::new(),
            downloaded_bytes: 0,
            total_bytes: None,
            cancel_flag: Arc::clone(&cancel_flag),
        });
        self.set_status(
            format!("OCRモデル「{display_name}」のダウンロードを開始しました..."),
            false,
        );

        spawn_ocr_model_download(
            entry,
            self.ocr_models_dir.clone(),
            cancel_flag,
            Arc::clone(&self.window_hidden),
            ctx.clone(),
            self.ocr_evt_tx.clone(),
        );
    }

    fn cancel_active_ocr_model_download(&mut self) {
        if let Some(dl) = &self.active_ocr_download {
            dl.cancel_flag.store(true, Ordering::SeqCst);
            self.set_status(
                format!("「{}」のダウンロード中止を要求しました...", dl.display_name),
                false,
            );
        }
    }

    fn delete_ocr_model_by_id(&mut self, model_id: &str) {
        let display_name = self
            .ocr_manifest
            .models
            .iter()
            .find(|m| m.id == model_id)
            .map(|m| m.display_name.clone())
            .unwrap_or_else(|| model_id.to_string());

        let _ = self.ocr_tx.send(OcrWorkerCommand::InvalidateModel {
            model_id: Some(model_id.to_string()),
        });

        match delete_installed_model_dir(&self.ocr_models_dir, model_id) {
            Ok(()) => {
                self.refresh_ocr_model_status();
                self.set_status(
                    format!("OCRモデル「{display_name}」を削除しました。"),
                    false,
                );
            }
            Err(err) => {
                self.refresh_ocr_model_status();
                self.set_status(err, true);
            }
        }
    }

    fn trigger_ocr_manifest_update_check(&mut self, ctx: &egui::Context) {
        if self.ocr_manifest_fetch_in_flight {
            return;
        }
        self.config.ocr_manifest_url = self.ocr_manifest_url_draft.trim().to_string();
        self.save_config();
        self.ocr_manifest_url_draft = self.config.ocr_manifest_url.clone();

        if self.config.ocr_manifest_url.is_empty() {
            self.refresh_ocr_model_status();
            self.set_status(
                "内蔵OCRカタログと導入済みモデルの状態を更新しました。",
                false,
            );
            return;
        }

        self.ocr_manifest_fetch_in_flight = true;
        self.set_status("外部OCRカタログの更新を確認中...", false);
        spawn_remote_manifest_check(
            self.config.ocr_manifest_url.clone(),
            self.ocr_models_dir.clone(),
            Arc::clone(&self.window_hidden),
            ctx.clone(),
            self.ocr_evt_tx.clone(),
        );
    }

    fn dispatch_rgba_to_ocr_worker(
        &mut self,
        ctx: &egui::Context,
        width: u32,
        height: u32,
        rgba: Vec<u8>,
        source_label: &'static str,
    ) {
        self.refresh_ocr_model_status();
        let Some((model_id, model_dir, short_label)) = self
            .active_installed_ocr_model()
            .map(|m| (m.config.id.clone(), m.model_dir.clone(), m.config.short_label.clone()))
        else {
            self.prompt_missing_ocr_models();
            return;
        };

        self.ocr_in_flight = true;
        let progress_msg = if source_label == "クリップボード画像" {
            format!("クリップボード画像のOCRを実行中 ({short_label})...")
        } else {
            format!("[{source_label}] OCR認識を実行中 ({short_label}, {width}×{height} px)...")
        };
        self.set_status(progress_msg, false);
        if self
            .ocr_tx
            .send(OcrWorkerCommand::RunInference {
                model_id,
                model_dir,
                width,
                height,
                rgba,
                source_label,
                ctx: ctx.clone(),
            })
            .is_err()
        {
            self.ocr_in_flight = false;
            self.set_status("OCRワーカーへの画像送信に失敗しました。", true);
        }
    }

    fn handle_ocr_capture_request(
        &mut self,
        _ctx: &egui::Context,
        delay_secs: u32,
        source: OcrTriggerSource,
    ) {
        if self.ocr_in_flight {
            self.set_status(
                "OCRの認識処理を実行中です。完了までお待ちください。",
                false,
            );
            return;
        }
        self.refresh_ocr_model_status();
        if self.active_installed_ocr_model().is_none() {
            self.prompt_missing_ocr_models();
            return;
        }
        if let Some(ctrl) = self.capture_ctrl.clone() {
            if delay_secs > 0 {
                self.set_status(
                    format!(
                        "[{}] {}秒後に範囲切り取りを開始します（トレイアイコンに残り秒数を表示 / Escで中止）。",
                        source.label(),
                        delay_secs
                    ),
                    false,
                );
            }
            ctrl.trigger_capture(delay_secs, source);
        } else {
            self.set_status("画面キャプチャコントローラが利用できません。", true);
        }
    }

    fn poll_capture_events(&mut self, ctx: &egui::Context) {
        while let Ok(evt) = self.capture_rx.try_recv() {
            match evt {
                CaptureOutcomeEvent::MissingModels => {
                    self.emit_wake_and_focus_viewport_cmds(ctx);
                    self.refresh_ocr_model_status();
                    self.prompt_missing_ocr_models();
                }
                CaptureOutcomeEvent::Captured {
                    width,
                    height,
                    rgba,
                    source,
                } => {
                    self.emit_wake_and_focus_viewport_cmds(ctx);
                    self.dispatch_rgba_to_ocr_worker(ctx, width, height, rgba, source.label());
                }
                CaptureOutcomeEvent::Canceled {
                    source,
                    restore_window,
                } => {
                    if restore_window {
                        self.emit_wake_and_focus_viewport_cmds(ctx);
                        self.set_status(
                            format!("[{}] 範囲切り取りをキャンセルしました。", source.label()),
                            false,
                        );
                    }
                }
                CaptureOutcomeEvent::Failed { source, error } => {
                    self.emit_wake_and_focus_viewport_cmds(ctx);
                    self.set_status(format!("[{}] {error}", source.label()), true);
                }
            }
        }
    }

    pub(crate) fn apply_ocr_inference_result(
        &mut self,
        ctx: &egui::Context,
        source_label: &str,
        result: Result<String, String>,
    ) {
        self.emit_wake_and_focus_viewport_cmds(ctx);
        match result {
            Ok(text) => {
                if text.trim().is_empty() {
                    self.set_status("画像内にテキストが検出されませんでした。", false);
                } else {
                    // Replace existing input text with the newly recognized OCR text for visual verification/editing.
                    self.input_text = text.clone();
                    if self.config.ocr_auto_copy {
                        ctx.copy_text(text.clone());
                    }

                    let char_count = normalize_input_lines(&self.input_text).chars().count();
                    let char_count_fmt = format_chars_with_commas(char_count as u64);
                    let prefix = if source_label.is_empty() {
                        String::new()
                    } else {
                        format!("[{source_label}] ")
                    };

                    if let Some(target_id) = self.pending_replace_entry_id {
                        if self.config.history_retain_mode && self.history_log.contains_id(target_id)
                        {
                            if self.config.ocr_only_mode {
                                self.latched_context_words.retain(|&(scope_id, _), _| {
                                    scope_id != Some(target_id) && scope_id.is_some()
                                });
                                self.copy_feedback = None;
                                self.history_log.replace_kind_in_place(
                                    target_id,
                                    HistoryEntryKind::OcrOnly {
                                        extracted_text: text.clone(),
                                        source_label: source_label.to_string(),
                                    },
                                );
                                self.result_view = ResultView::OcrOnly {
                                    extracted_text: text,
                                    source_label: source_label.to_string(),
                                };
                                self.pending_replace_entry_id = None;
                                ctx.memory_mut(|m| m.request_focus(Id::new(INPUT_TEXT_EDIT_ID)));
                                let copy_suffix = if self.config.ocr_auto_copy {
                                    "・クリップボードへコピー済"
                                } else {
                                    ""
                                };
                                self.set_status(
                                    format!(
                                        "{prefix}選択中の履歴ロウを再OCRで上書きしました ({char_count_fmt} 文字{copy_suffix})"
                                    ),
                                    false,
                                );
                                return;
                            }

                            let has_key = self.has_saved_api_key
                                || self.cred_store.get_api_key().ok().flatten().is_some();
                            if has_key {
                                self.has_saved_api_key = true;
                            }
                            if self.config.ocr_auto_translate && has_key {
                                self.start_query(ctx, false);
                            } else {
                                ctx.memory_mut(|m| m.request_focus(Id::new(INPUT_TEXT_EDIT_ID)));
                                let copy_suffix = if self.config.ocr_auto_copy {
                                    "・コピー済"
                                } else {
                                    ""
                                };
                                self.set_status(
                                    format!(
                                        "{prefix}再OCRテキストを入力欄に反映しました（翻訳実行で選択ロウを上書きします）{copy_suffix}"
                                    ),
                                    false,
                                );
                            }
                            return;
                        }
                        self.pending_replace_entry_id = None;
                    }

                    if self.config.ocr_only_mode {
                        self.latched_context_words.clear();
                        self.copy_feedback = None;
                        self.result_view = ResultView::OcrOnly {
                            extracted_text: text.clone(),
                            source_label: source_label.to_string(),
                        };
                        if self.config.history_retain_mode {
                            self.history_log.push(HistoryEntryKind::OcrOnly {
                                extracted_text: text,
                                source_label: source_label.to_string(),
                            });
                            self.scroll_history_to_bottom = true;
                        }
                        ctx.memory_mut(|m| m.request_focus(Id::new(INPUT_TEXT_EDIT_ID)));
                        let copy_suffix = if self.config.ocr_auto_copy {
                            "・クリップボードへコピー済"
                        } else {
                            ""
                        };
                        self.set_status(
                            format!("{prefix}OCR抽出完了 ({char_count_fmt} 文字{copy_suffix})"),
                            false,
                        );
                    } else if self.config.ocr_auto_translate {
                        let has_key = self.has_saved_api_key
                            || self.cred_store.get_api_key().ok().flatten().is_some();
                        if has_key {
                            self.has_saved_api_key = true;
                            self.start_query(ctx, false);
                        } else {
                            ctx.memory_mut(|m| m.request_focus(Id::new(INPUT_TEXT_EDIT_ID)));
                            let copy_suffix = if self.config.ocr_auto_copy {
                                "・コピー済"
                            } else {
                                ""
                            };
                            self.set_status(
                                format!(
                                    "OCR抽出完了（APIキー未設定のため自動翻訳をスキップしました）{copy_suffix}"
                                ),
                                false,
                            );
                        }
                    } else {
                        // Stop at input population (0 F0 chars billed) and focus editor.
                        ctx.memory_mut(|m| m.request_focus(Id::new(INPUT_TEXT_EDIT_ID)));
                        let copy_suffix = if self.config.ocr_auto_copy {
                            "・クリップボードへコピー済"
                        } else {
                            ""
                        };
                        self.set_status(
                            format!(
                                "{prefix}OCR完了 ({char_count_fmt} 文字を入力欄に反映しました{copy_suffix} — Enter または ▶ で翻訳)"
                            ),
                            false,
                        );
                    }
                }
            }
            Err(err) => {
                self.set_status(err, true);
            }
        }
    }

    fn poll_ocr_events(&mut self, ctx: &egui::Context) {
        while let Ok(evt) = self.ocr_rx.try_recv() {
            match evt {
                OcrWorkerEvent::ModelDownloadProgress {
                    model_id,
                    file_index,
                    file_count,
                    filename,
                    downloaded_bytes,
                    total_bytes,
                } => {
                    if let Some(dl) = &mut self.active_ocr_download
                        && dl.model_id == model_id
                    {
                        dl.file_index = file_index;
                        dl.file_count = file_count;
                        dl.filename = filename;
                        dl.downloaded_bytes = downloaded_bytes;
                        dl.total_bytes = total_bytes;
                    }
                }
                OcrWorkerEvent::ModelDownloadCanceled { model_id } => {
                    let label = self
                        .active_ocr_download
                        .take()
                        .filter(|d| d.model_id == model_id)
                        .map(|d| d.display_name)
                        .unwrap_or(model_id);
                    self.refresh_ocr_model_status();
                    self.set_status(format!("「{label}」のダウンロードを中止しました。"), false);
                }
                OcrWorkerEvent::ModelDownloadFinished { model_id, result } => {
                    let had_zero_installed = self.installed_ocr_models.is_empty();
                    let label = self
                        .active_ocr_download
                        .take()
                        .filter(|d| d.model_id == model_id)
                        .map(|d| d.display_name)
                        .or_else(|| {
                            self.ocr_manifest
                                .models
                                .iter()
                                .find(|m| m.id == model_id)
                                .map(|m| m.display_name.clone())
                        })
                        .unwrap_or_else(|| model_id.clone());

                    let _ = self.ocr_tx.send(OcrWorkerCommand::InvalidateModel {
                        model_id: Some(model_id.clone()),
                    });

                    match result {
                        Ok(()) => {
                            if had_zero_installed {
                                self.config.active_ocr_model_id = model_id;
                                self.save_config();
                            }
                            self.refresh_ocr_model_status();
                            self.set_status(
                                format!("OCRモデル「{label}」のダウンロードと検証が完了しました。"),
                                false,
                            );
                        }
                        Err(err) => {
                            self.refresh_ocr_model_status();
                            self.set_status(err, true);
                        }
                    }
                }
                OcrWorkerEvent::ManifestUpdateFinished(res) => {
                    self.ocr_manifest_fetch_in_flight = false;
                    match res {
                        Ok(updated_manifest) => {
                            let count = updated_manifest.models.len();
                            self.refresh_ocr_model_status();
                            self.set_status(
                                format!("OCRモデルカタログを更新しました ({count} 件のモデル定義)。"),
                                false,
                            );
                        }
                        Err(err) => {
                            self.set_status(err, true);
                        }
                    }
                }
                OcrWorkerEvent::InferenceFinished {
                    source_label,
                    result,
                } => {
                    self.ocr_in_flight = false;
                    self.apply_ocr_inference_result(ctx, source_label, result);
                }
            }
        }
    }

    fn detect_image_paste_shortcut(&mut self, ctx: &egui::Context) -> bool {
        let (focused, pure_ctrl, saw_text_paste, saw_synthetic_ctrl_v) = ctx.input(|i| {
            let pure_ctrl =
                (i.modifiers.ctrl || i.modifiers.command) && !i.modifiers.alt && !i.modifiers.shift;
            let saw_text_paste = i
                .events
                .iter()
                .any(|ev| matches!(ev, egui::Event::Paste(_)));
            let saw_synthetic_ctrl_v = i.events.iter().any(|ev| {
                matches!(
                    ev,
                    egui::Event::Key {
                        key: Key::V,
                        pressed: true,
                        repeat: false,
                        modifiers,
                        ..
                    } if (modifiers.ctrl || modifiers.command) && !modifiers.alt && !modifiers.shift
                )
            });
            (i.focused, pure_ctrl, saw_text_paste, saw_synthetic_ctrl_v)
        });

        // `egui-winit 0.31.1` swallows `Event::Key { key: Key::V, pressed: true }` when `Ctrl+V` is
        // pressed with an image-only clipboard (`arboard.get_text() == Err`). Poll Win32 physical
        // `V` key state on a rising-edge latch while preserving normal `Event::Paste` text handling.
        let win32_v_down =
            focused && pure_ctrl && (unsafe { GetAsyncKeyState(0x56) } as u16 & 0x8000) != 0;
        let win32_rising_edge = win32_v_down && !self.ctrl_v_down_latched;
        self.ctrl_v_down_latched = win32_v_down;

        if self.show_settings_modal
            || self.recording_hotkey.is_some()
            || self.ocr_in_flight
            || saw_text_paste
        {
            return false;
        }

        win32_rising_edge || (saw_synthetic_ctrl_v && !win32_v_down)
    }

    fn poll_clipboard_image_paste(&mut self, ctx: &egui::Context) {
        if !self.detect_image_paste_shortcut(ctx) {
            return;
        }
        match read_clipboard_image_rgba() {
            Ok(Some((w, h, rgba))) => {
                self.refresh_ocr_model_status();
                if self.active_installed_ocr_model().is_none() {
                    self.prompt_missing_ocr_models();
                } else {
                    self.dispatch_rgba_to_ocr_worker(ctx, w, h, rgba, "クリップボード画像");
                }
            }
            Ok(None) => {}
            Err(err) => {
                self.set_status(err, true);
            }
        }
    }

    fn current_quota_usage(&self) -> &QuotaUsage {
        match &self.quota_store {
            Some(qs) => qs.usage(),
            None => &self.fallback_quota,
        }
    }

    fn sync_quota_period_now(&mut self) {
        let now = Utc::now();
        if let Some(qs) = &mut self.quota_store {
            if let Err(err) = qs.sync_utc_now(now) {
                self.set_status(err, true);
            }
        } else {
            self.fallback_quota
                .ensure_period(&format_utc_ym(now), &format_rfc3339_utc(now));
        }
    }

    fn record_quota_outcomes(&mut self, outcomes: &[QuotaOutcome]) {
        if outcomes.is_empty() {
            return;
        }
        let now = Utc::now();
        let ym = format_utc_ym(now);
        let ts = format_rfc3339_utc(now);
        if let Some(qs) = &mut self.quota_store {
            if let Err(err) = qs.record_outcomes_at(&ym, &ts, outcomes) {
                self.set_status(err, true);
            }
        } else {
            for outcome in outcomes {
                self.fallback_quota.apply_outcome(&ym, &ts, *outcome);
            }
        }
        self.manual_quota_draft = self.current_quota_usage().used_chars.to_string();
    }

    fn resolve_auth_for_request(&mut self, allow_unsaved_draft: bool) -> Option<AzureAuth> {
        self.config.azure_endpoint = self.endpoint_draft.clone();
        self.config.azure_region = self.region_draft.clone();
        self.config.sanitize();
        self.endpoint_draft = self.config.azure_endpoint.clone();
        self.region_draft = self.config.azure_region.clone();

        if allow_unsaved_draft && !self.api_key_draft.trim().is_empty() {
            return Some(AzureAuth::new(
                self.config.azure_endpoint.clone(),
                self.config.azure_region.clone(),
                self.api_key_draft.trim().to_string(),
            ));
        }

        match self.cred_store.get_api_key() {
            Ok(Some(saved_key)) => {
                self.has_saved_api_key = true;
                Some(AzureAuth::new(
                    self.config.azure_endpoint.clone(),
                    self.config.azure_region.clone(),
                    saved_key,
                ))
            }
            Ok(None) => {
                self.has_saved_api_key = false;
                self.show_settings_modal = true;
                self.set_status(
                    "APIキーが設定されていません。「⚙ 設定」からキーを保存してください。",
                    true,
                );
                None
            }
            Err(err) => {
                self.set_status(err, true);
                None
            }
        }
    }

    fn start_query(&mut self, ctx: &egui::Context, force_sentence: bool) {
        let override_mode = force_sentence.then_some(QueryMode::SentenceOnly);
        self.start_query_with_overrides(ctx, None, override_mode, !force_sentence);
    }

    fn start_query_with_overrides(
        &mut self,
        ctx: &egui::Context,
        override_direction: Option<LanguageDirection>,
        override_mode: Option<QueryMode>,
        consume_pending_replace: bool,
    ) {
        if consume_pending_replace
            && let Some(target_id) = self.pending_replace_entry_id
            && (!self.config.history_retain_mode || !self.history_log.contains_id(target_id))
        {
            self.pending_replace_entry_id = None;
        }

        if self.config.ocr_only_mode {
            self.set_status(
                "OCRのみモード有効中です。翻訳・辞書引きを実行するには「OCRのみ」をオフにしてください。",
                false,
            );
            return;
        }
        if self.active_query_id.is_some() {
            return;
        }

        let effective_input = normalize_input_lines(&self.input_text);
        if effective_input.is_empty() {
            self.set_status("翻訳・辞書引きするテキストを入力してください。", false);
            return;
        }

        self.sync_quota_period_now();

        let trimmed = effective_input.trim();
        let effective_direction = override_direction.unwrap_or(self.direction);
        let effective_mode = override_mode.unwrap_or(self.query_mode);

        let estimated_min_cost =
            match plan_request(&effective_input, effective_direction, effective_mode) {
                InitialRoute::Empty => return,
                InitialRoute::ValidationError(msg) => {
                    self.set_status(msg, true);
                    return;
                }
                InitialRoute::NeedsCjkDetect => cost_dictionary_lookup(trimmed),
                InitialRoute::Ready(ExecutionPlan::Translate { .. }) => {
                    cost_translate(&effective_input)
                }
                InitialRoute::Ready(ExecutionPlan::DictionaryOnly { .. })
                | InitialRoute::Ready(ExecutionPlan::DictionaryWithFallback { .. }) => {
                    cost_dictionary_lookup(trimmed)
                }
            };

        if self
            .current_quota_usage()
            .would_exceed_hard_guard(estimated_min_cost, self.config.local_quota_hard_guard)
        {
            self.set_status(
                format!(
                    "ローカルクォータ保護により送信をブロックしました（予想消費 +{} 文字で上限 2,000,000 文字を超過します）。",
                    format_chars_with_commas(estimated_min_cost)
                ),
                true,
            );
            return;
        }

        let Some(auth) = self.resolve_auth_for_request(false) else {
            return;
        };

        let latched_replace_id = if consume_pending_replace {
            self.pending_replace_entry_id.take()
        } else {
            None
        };

        let req_id = self.alloc_request_id();
        self.active_query_id = Some(req_id);
        self.in_flight_replace_entry_id = latched_replace_id;
        let usage = self.current_quota_usage().clone();

        self.set_status("Azure Translator v3.0 へ問い合わせ中...", false);

        if self
            .worker_tx
            .send(WorkerCommand::ExecuteQuery {
                request_id: req_id,
                auth,
                input_text: effective_input,
                direction: effective_direction,
                mode: effective_mode,
                force_sentence: false,
                used_chars_snapshot: usage.used_chars,
                monthly_limit_chars: usage.monthly_limit_chars,
                hard_guard_enabled: self.config.local_quota_hard_guard,
                ctx: ctx.clone(),
            })
            .is_err()
        {
            self.active_query_id = None;
            if let Some(target_id) = self.in_flight_replace_entry_id.take()
                && self.pending_replace_entry_id.is_none()
            {
                self.pending_replace_entry_id = Some(target_id);
            }
            self.set_status("バックグラウンド通信スレッドへの送信に失敗しました。", true);
        }
    }

    fn start_connection_test(&mut self, ctx: &egui::Context) {
        if self.active_conn_test_id.is_some() {
            return;
        }
        self.sync_quota_period_now();
        let Some(auth) = self.resolve_auth_for_request(true) else {
            return;
        };
        self.save_config();

        let req_id = self.alloc_request_id();
        self.active_conn_test_id = Some(req_id);
        self.set_status(
            "接続テスト実行中 (/detect?api-version=3.0, 0文字消費)...",
            false,
        );

        if self
            .worker_tx
            .send(WorkerCommand::ConnectionTest {
                request_id: req_id,
                auth,
                ctx: ctx.clone(),
            })
            .is_err()
        {
            self.active_conn_test_id = None;
            self.set_status("バックグラウンド通信スレッドへの送信に失敗しました。", true);
        }
    }

    fn handle_toggle_example(
        &mut self,
        ctx: &egui::Context,
        normalized_source: String,
        normalized_target: String,
        from_lang: String,
        to_lang: String,
    ) {
        let mut need_network_fetch = false;
        if let ResultView::Dictionary(state) = &mut self.result_view {
            if state.expanded_targets.contains(&normalized_target) {
                state.expanded_targets.remove(&normalized_target);
                return;
            }
            state.expanded_targets.insert(normalized_target.clone());
            if !state.examples_cache.contains_key(&normalized_target)
                && !state.loading_examples_for.contains(&normalized_target)
            {
                need_network_fetch = true;
            }
        }

        if !need_network_fetch {
            return;
        }

        self.sync_quota_period_now();
        let ex_cost = cost_dictionary_examples(&normalized_source, &normalized_target);
        if self
            .current_quota_usage()
            .would_exceed_hard_guard(ex_cost, self.config.local_quota_hard_guard)
        {
            if let ResultView::Dictionary(state) = &mut self.result_view {
                state.expanded_targets.remove(&normalized_target);
            }
            self.set_status(
                format!(
                    "ローカルクォータ保護により例文取得をブロックしました（予想消費 +{} 文字）。",
                    format_chars_with_commas(ex_cost)
                ),
                true,
            );
            return;
        }

        let Some(auth) = self.resolve_auth_for_request(false) else {
            if let ResultView::Dictionary(state) = &mut self.result_view {
                state.expanded_targets.remove(&normalized_target);
            }
            return;
        };

        if let ResultView::Dictionary(state) = &mut self.result_view {
            state.loading_examples_for.insert(normalized_target.clone());
        }

        if self
            .worker_tx
            .send(WorkerCommand::FetchExamples {
                auth,
                from: from_lang,
                to: to_lang,
                normalized_source,
                normalized_target: normalized_target.clone(),
                ctx: ctx.clone(),
            })
            .is_err()
        {
            if let ResultView::Dictionary(state) = &mut self.result_view {
                state.loading_examples_for.remove(&normalized_target);
            }
            self.set_status("例文取得リクエストの送信に失敗しました。", true);
        }
    }

    fn poll_worker_events(&mut self) {
        while let Ok(evt) = self.worker_rx.try_recv() {
            match evt {
                WorkerEvent::ConnectionTestDone {
                    request_id,
                    result,
                    outcomes,
                } => {
                    self.record_quota_outcomes(&outcomes);
                    if self.active_conn_test_id == Some(request_id) {
                        self.active_conn_test_id = None;
                    }
                    match result {
                        Ok(msg) => self.set_status(msg, false),
                        Err(err) => self.set_status(err, true),
                    }
                }

                WorkerEvent::TranslationDone {
                    request_id,
                    source_lang_badge,
                    target_lang,
                    cards,
                    fallback_from_dictionary,
                    outcomes,
                } => {
                    self.record_quota_outcomes(&outcomes);
                    if self.active_query_id != Some(request_id) {
                        continue;
                    }
                    self.active_query_id = None;
                    let card_count = cards.len();
                    self.copy_feedback = None;
                    let replace_target = self.in_flight_replace_entry_id.take();
                    let mut replaced_in_place = false;

                    if let Some(target_id) = replace_target {
                        if self.config.history_retain_mode && !cards.is_empty() {
                            let new_kind = HistoryEntryKind::Translation {
                                source_lang_badge: source_lang_badge.clone(),
                                target_lang: target_lang.clone(),
                                cards: cards.clone(),
                                fallback_from_dictionary,
                            };
                            if self.history_log.replace_kind_in_place(target_id, new_kind) {
                                self.latched_context_words.retain(|&(scope_id, _), _| {
                                    scope_id != Some(target_id) && scope_id.is_some()
                                });
                                replaced_in_place = true;
                            } else {
                                self.latched_context_words.clear();
                                self.history_log.push(HistoryEntryKind::Translation {
                                    source_lang_badge: source_lang_badge.clone(),
                                    target_lang: target_lang.clone(),
                                    cards: cards.clone(),
                                    fallback_from_dictionary,
                                });
                                self.scroll_history_to_bottom = true;
                            }
                        } else {
                            self.latched_context_words.clear();
                        }
                    } else {
                        self.latched_context_words.clear();
                        if self.config.history_retain_mode && !cards.is_empty() {
                            self.history_log.push(HistoryEntryKind::Translation {
                                source_lang_badge: source_lang_badge.clone(),
                                target_lang: target_lang.clone(),
                                cards: cards.clone(),
                                fallback_from_dictionary,
                            });
                            self.scroll_history_to_bottom = true;
                        }
                    }

                    self.result_view = ResultView::Translation {
                        source_lang_badge: source_lang_badge.clone(),
                        target_lang: target_lang.clone(),
                        cards,
                        fallback_from_dictionary,
                    };
                    if replaced_in_place {
                        self.set_status("選択中の履歴ロウを再翻訳して上書きしました。", false);
                    } else if fallback_from_dictionary {
                        self.set_status(
                            format!(
                                "辞書該当なしのため対訳翻訳へ自動フォールバックしました（{source_lang_badge} → {target_lang}, {card_count}文）。"
                            ),
                            false,
                        );
                    } else {
                        self.set_status(
                            format!(
                                "対訳翻訳完了（{source_lang_badge} → {target_lang}, {card_count}文）"
                            ),
                            false,
                        );
                    }
                }

                WorkerEvent::DictionaryDone {
                    request_id,
                    raw_input,
                    from_lang,
                    to_lang,
                    lookup,
                    outcomes,
                } => {
                    self.record_quota_outcomes(&outcomes);
                    if self.active_query_id != Some(request_id) {
                        continue;
                    }
                    self.active_query_id = None;
                    let count = lookup.translations.len();
                    self.copy_feedback = None;
                    let dict_state = Box::new(DictionaryViewState {
                        raw_input,
                        from_lang: from_lang.clone(),
                        to_lang: to_lang.clone(),
                        lookup,
                        expanded_targets: HashSet::new(),
                        examples_cache: HashMap::new(),
                        loading_examples_for: HashSet::new(),
                    });
                    let replace_target = self.in_flight_replace_entry_id.take();
                    let mut replaced_in_place = false;

                    if let Some(target_id) = replace_target {
                        if self.config.history_retain_mode {
                            let summary_kind = dictionary_view_to_summary_kind(&dict_state);
                            if self.history_log.replace_kind_in_place(target_id, summary_kind) {
                                self.latched_context_words.retain(|&(scope_id, _), _| {
                                    scope_id != Some(target_id) && scope_id.is_some()
                                });
                                replaced_in_place = true;
                            } else {
                                self.latched_context_words.clear();
                                self.history_log
                                    .push(dictionary_view_to_summary_kind(&dict_state));
                                self.scroll_history_to_bottom = true;
                            }
                        } else {
                            self.latched_context_words.clear();
                        }
                    } else {
                        self.latched_context_words.clear();
                        if self.config.history_retain_mode {
                            self.history_log
                                .push(dictionary_view_to_summary_kind(&dict_state));
                            self.scroll_history_to_bottom = true;
                        }
                    }

                    self.result_view = ResultView::Dictionary(dict_state);
                    if replaced_in_place {
                        self.set_status("選択中の履歴ロウを辞書引き結果で上書きしました。", false);
                    } else if count == 0 {
                        self.set_status(
                            format!("辞書に登録がありません（{from_lang} → {to_lang}）。"),
                            false,
                        );
                    } else {
                        self.set_status(
                            format!("辞書引き完了（{from_lang} → {to_lang}, {count}件の訳語候補）"),
                            false,
                        );
                    }
                }

                WorkerEvent::ExamplesDone {
                    normalized_source,
                    normalized_target,
                    result,
                    outcomes,
                    ..
                } => {
                    self.record_quota_outcomes(&outcomes);
                    if let ResultView::Dictionary(state) = &mut self.result_view
                        && state.lookup.normalized_source == normalized_source
                    {
                        state.loading_examples_for.remove(&normalized_target);
                        match result {
                            Ok(examples) => {
                                let n = examples.len();
                                state
                                    .examples_cache
                                    .insert(normalized_target.clone(), examples);
                                self.set_status(
                                    format!(
                                        "「{normalized_target}」の例文を {n} 件取得しました（メモリキャッシュ済み）。"
                                    ),
                                    false,
                                );
                            }
                            Err(err) => {
                                state.expanded_targets.remove(&normalized_target);
                                self.set_status(err, true);
                            }
                        }
                    }
                }

                WorkerEvent::QueryFailed {
                    request_id,
                    error_message,
                    outcomes,
                } => {
                    self.record_quota_outcomes(&outcomes);
                    if self.active_query_id == Some(request_id) {
                        self.active_query_id = None;
                        if let Some(target_id) = self.in_flight_replace_entry_id.take()
                            && self.config.history_retain_mode
                            && self.history_log.contains_id(target_id)
                            && self.pending_replace_entry_id.is_none()
                        {
                            self.pending_replace_entry_id = Some(target_id);
                        }
                    }
                    self.set_status(error_message, true);
                }
            }
        }
    }

    fn sync_fonts_and_visuals(&mut self, ctx: &egui::Context) {
        let desired_font_key = (
            self.config.font_family.clone(),
            self.config.unify_latin_font,
        );
        if self.applied_font_key.as_ref() != Some(&desired_font_key) {
            let mut defs = FontDefinitions::default();
            if let Some(font_data) = self
                .loaded_system_fonts
                .get(&self.config.font_family)
                .or_else(|| self.loaded_system_fonts.values().next())
            {
                let font_key_name = "selected_jp_font".to_string();
                defs.font_data
                    .insert(font_key_name.clone(), Arc::clone(font_data));

                if let Some(prop_list) = defs.families.get_mut(&FontFamily::Proportional) {
                    if self.config.unify_latin_font {
                        prop_list.insert(0, font_key_name.clone());
                    } else {
                        let insert_pos = usize::from(!prop_list.is_empty());
                        prop_list.insert(insert_pos, font_key_name.clone());
                    }
                }
                if let Some(mono_list) = defs.families.get_mut(&FontFamily::Monospace) {
                    mono_list.push(font_key_name);
                }
            }

            // Append optional Windows CJK fallback fonts (Simplified Chinese, Traditional Chinese, Korean)
            // strictly AFTER `"selected_jp_font"` so primary UI typography metrics never shift.
            for (fallback_key, fallback_data) in &self.loaded_cjk_fallback_fonts {
                defs.font_data
                    .insert(fallback_key.clone(), Arc::clone(fallback_data));
                if let Some(prop_list) = defs.families.get_mut(&FontFamily::Proportional) {
                    prop_list.push(fallback_key.clone());
                }
                if let Some(mono_list) = defs.families.get_mut(&FontFamily::Monospace) {
                    mono_list.push(fallback_key.clone());
                }
            }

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
            if w >= 420.0 && h >= 360.0 {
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

    fn render_top_toolbar(&mut self, ctx: &egui::Context, ui: &mut Ui) {
        ui.scope(|ui| {
            // Fix toolbar metrics and font height so body font-size slider (up to 22 px) never wraps or breaks the 1-row bar.
            {
                let style = ui.style_mut();
                style.spacing.item_spacing = egui::vec2(4.0, 4.0);
                style.spacing.button_padding = egui::vec2(6.0, 4.0);
                style.spacing.interact_size.y = 28.0;
                style
                    .text_styles
                    .insert(TextStyle::Body, FontId::proportional(13.0));
                style
                    .text_styles
                    .insert(TextStyle::Button, FontId::proportional(13.0));
            }

            ui.horizontal(|ui| {
                // Left Cluster: [SplitLeftRight] [SplitTopBottom] [50:50] [AutoResizeWindow] | [Direction ComboBox] [Mode ComboBox]
                let is_lr = self.config.split_orientation == SplitOrientation::LeftRight;
                let dark = self.config.dark_mode;

                if toolbar_icon_button(ui, ToolbarIcon::SplitLeftRight, dark, is_lr)
                    .on_hover_text("左右分割 (ワイド) — 長文の入力・対訳比較向け")
                    .clicked()
                {
                    self.switch_orientation(ctx, SplitOrientation::LeftRight);
                }

                if toolbar_icon_button(ui, ToolbarIcon::SplitTopBottom, dark, !is_lr)
                    .on_hover_text("上下分割 (コンパクト) — 単語・短文の辞書引き向け")
                    .clicked()
                {
                    self.switch_orientation(ctx, SplitOrientation::TopBottom);
                }

                let active_ratio = self.config.active_split_ratio();
                let first_pct = (active_ratio * 100.0).round() as i32;
                let second_pct = 100 - first_pct;
                if ratio_reset_badge_button(ui, dark, active_ratio)
                    .on_hover_text(format!(
                        "現在の分割比率 {first_pct}:{second_pct} — クリックで 50:50 にリセット"
                    ))
                    .clicked()
                {
                    self.config.set_active_split_ratio(0.50);
                    self.save_config();
                }

                let auto_resize_state = if self.config.auto_resize_window {
                    "ON"
                } else {
                    "OFF"
                };
                if toolbar_icon_button(
                    ui,
                    ToolbarIcon::AutoResizeWindow,
                    dark,
                    self.config.auto_resize_window,
                )
                .on_hover_text(format!("切替時に窓幅も連動: {auto_resize_state}"))
                .clicked()
                {
                    self.config.auto_resize_window = !self.config.auto_resize_window;
                    self.save_config();
                }

                ui.separator();

                let dir_combo = egui::ComboBox::from_id_salt("toolbar_lang_direction")
                    .width(132.0)
                    .selected_text(self.direction.label())
                    .show_ui(ui, |ui| {
                        for candidate in LanguageDirection::ALL {
                            let resp = ui
                                .selectable_value(&mut self.direction, candidate, candidate.label())
                                .on_hover_text(candidate.tooltip());
                            if resp.changed() {
                                self.config.language_direction = self.direction;
                                self.save_config();
                            }
                        }
                    });
                dir_combo.response.on_hover_text(self.direction.tooltip());

                let mode_combo = egui::ComboBox::from_id_salt("toolbar_query_mode")
                    .width(96.0)
                    .selected_text(self.query_mode.compact_label())
                    .show_ui(ui, |ui| {
                        for mode_opt in QueryMode::ALL {
                            ui.selectable_value(&mut self.query_mode, mode_opt, mode_opt.label())
                                .on_hover_text(mode_opt.tooltip());
                        }
                    });
                mode_combo.response.on_hover_text("翻訳・辞書モード切替");

                // Right Cluster (visual left-to-right order: [ThemeToggle] [AlwaysOnTopPin] [SettingsGear])
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let gear_needs_attention = self.settings_gear_needs_attention();
                    let gear_tooltip = if self.has_saved_api_key {
                        "設定 (外観・常駐・ホットキー・OCR・Azure APIキー・月次クォータ)"
                    } else if self.config.ocr_only_mode {
                        "設定 (外観・常駐・ホットキー・OCR・Azure APIキー・月次クォータ) — OCRのみモード中"
                    } else {
                        "設定 (外観・常駐・ホットキー・OCR・Azure APIキー・月次クォータ) — APIキー未設定"
                    };
                    if toolbar_icon_button(
                        ui,
                        ToolbarIcon::SettingsGear {
                            needs_attention: gear_needs_attention,
                        },
                        dark,
                        self.show_settings_modal,
                    )
                    .on_hover_text(gear_tooltip)
                    .clicked()
                    {
                        self.show_settings_modal = !self.show_settings_modal;
                        if self.show_settings_modal {
                            self.refresh_ocr_model_status();
                        } else {
                            self.confirm_quota_reset = false;
                            self.recording_hotkey = None;
                            self.hotkey_record_hint = None;
                        }
                    }

                    let pin_state = if self.config.always_on_top {
                        "ON"
                    } else {
                        "OFF"
                    };
                    if toolbar_icon_button(
                        ui,
                        ToolbarIcon::AlwaysOnTopPin,
                        dark,
                        self.config.always_on_top,
                    )
                    .on_hover_text(format!("最前面固定: {pin_state}"))
                    .clicked()
                    {
                        self.config.always_on_top = !self.config.always_on_top;
                        let level = if self.config.always_on_top {
                            egui::WindowLevel::AlwaysOnTop
                        } else {
                            egui::WindowLevel::Normal
                        };
                        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));
                        self.save_config();
                    }

                    let theme_tooltip = if dark {
                        "テーマ切替: 現在 Dark (クリックで Light)"
                    } else {
                        "テーマ切替: 現在 Light (クリックで Dark)"
                    };
                    if toolbar_icon_button(
                        ui,
                        ToolbarIcon::ThemeToggle { dark_mode: dark },
                        dark,
                        false,
                    )
                    .on_hover_text(theme_tooltip)
                    .clicked()
                    {
                        self.config.dark_mode = !self.config.dark_mode;
                        self.save_config();
                    }
                });
            });
        });
    }

    fn render_input_pane(&mut self, ctx: &egui::Context, ui: &mut Ui) {
        let in_flight = self.active_query_id.is_some();
        let normalized_input = normalize_input_lines(&self.input_text);
        let char_count = normalized_input.chars().count();
        let dark = self.config.dark_mode;
        let (editor_fg, _, _) = reading_palette(dark);
        #[cfg(test)]
        let mut input_metrics = TestInputPaneMetrics::default();
        let mut switch_model_target: Option<String> = None;
        let mut open_model_manager_modal = false;

        ui.scope(|ui| {
            {
                let style = ui.style_mut();
                style.spacing.item_spacing = egui::vec2(4.0, 4.0);
                style.spacing.button_padding = egui::vec2(6.0, 4.0);
                style.spacing.interact_size.y = crate::icons::ICON_BTN_SIZE.y;
                style
                    .text_styles
                    .insert(TextStyle::Body, FontId::proportional(12.5));
                style
                    .text_styles
                    .insert(TextStyle::Button, FontId::proportional(12.0));
            }
            ui.horizontal(|ui| {
                let lbl_resp = ui.label(RichText::new("入力").size(13.0).strong());
                #[cfg(test)]
                {
                    input_metrics.input_label_rect = lbl_resp.rect;
                }
                let _ = lbl_resp;
                ui.add_space(2.0);
                let count_color = if char_count > 50_000 {
                    Color32::from_rgb(239, 68, 68)
                } else {
                    ui.visuals().weak_text_color()
                };
                let cnt_resp = ui.label(
                    RichText::new(format!(
                        "{} 文字",
                        format_chars_with_commas(char_count as u64)
                    ))
                    .size(11.5)
                    .color(count_color),
                );
                #[cfg(test)]
                {
                    input_metrics.char_count_rect = cnt_resp.rect;
                }
                let _ = cnt_resp;

                // Right cluster (visual left-to-right on screen:
                // [OCRのみ] [PlayExecute] [EnterKeyToggle] [OcrModelCombo] [OcrViewfinder] [TrashClear])
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let trash_resp = input_pane_icon_button(
                        ui,
                        InputPaneIcon::TrashClear,
                        dark,
                        false,
                        !self.input_text.is_empty(),
                        "入力をクリア",
                    );
                    #[cfg(test)]
                    {
                        input_metrics.trash_clear_rect = trash_resp.rect;
                    }
                    if trash_resp.clicked() {
                        self.input_text.clear();
                    }

                    let ocr_tooltip = if self.ocr_in_flight {
                        "OCR認識を実行中...".to_string()
                    } else if self.config.ocr_capture_hotkey.enabled
                        && self.config.ocr_capture_hotkey.is_valid_combo()
                    {
                        format!(
                            "範囲OCR取込 ({}) — 左クリック: 切り取り / 右クリック: ディレイ切り取り / Ctrl+V: 画像貼付OCR",
                            self.config.ocr_capture_hotkey.format_display()
                        )
                    } else {
                        "範囲OCR取込 (左クリック: 切り取り / 右クリック: ディレイ切り取り / Ctrl+V: 画像貼付OCR)"
                            .to_string()
                    };
                    let ocr_resp = input_pane_icon_button(
                        ui,
                        InputPaneIcon::OcrViewfinder,
                        dark,
                        self.ocr_in_flight,
                        !self.ocr_in_flight,
                        &ocr_tooltip,
                    );
                    #[cfg(test)]
                    {
                        input_metrics.ocr_viewfinder_rect = ocr_resp.rect;
                    }
                    if ocr_resp.clicked() {
                        self.handle_ocr_capture_request(ctx, 0, OcrTriggerSource::InputPaneButton);
                    }
                    let delay_secs = self.config.ocr_delay_secs;
                    ocr_resp.context_menu(|ui| {
                        ui.set_min_width(152.0);
                        if ui.button("切り取り (即時)").clicked() {
                            ui.close_menu();
                            self.handle_ocr_capture_request(
                                ctx,
                                0,
                                OcrTriggerSource::InputPaneButton,
                            );
                        }
                        if ui.button(format!("{delay_secs}秒後切り取り")).clicked() {
                            ui.close_menu();
                            self.handle_ocr_capture_request(
                                ctx,
                                delay_secs,
                                OcrTriggerSource::InputPaneButton,
                            );
                        }
                    });

                    let active_short_label = self
                        .active_installed_ocr_model()
                        .map(|m| m.config.short_label.clone())
                        .unwrap_or_else(|| "OCR未導入".to_string());
                    let active_full_tooltip = self
                        .active_installed_ocr_model()
                        .map(|m| format!("使用中のOCRモデル: {}", m.config.display_name))
                        .unwrap_or_else(|| {
                            "OCRモデル未導入 — クリックして設定からモデルを入手".to_string()
                        });
                    let installed_options: Vec<(String, String, bool)> = self
                        .installed_ocr_models
                        .iter()
                        .map(|m| {
                            (
                                m.config.id.clone(),
                                m.config.display_name.clone(),
                                m.config.id == self.config.active_ocr_model_id,
                            )
                        })
                        .collect();

                    let ocr_combo = egui::ComboBox::from_id_salt("input_header_ocr_model")
                        .width(INPUT_HEADER_OCR_COMBO_WIDTH)
                        .truncate()
                        .selected_text(active_short_label)
                        .show_ui(ui, |ui| {
                            ui.set_min_width(210.0);
                            if installed_options.is_empty() {
                                if ui.button("モデルを入手 (設定を開く)...").clicked() {
                                    open_model_manager_modal = true;
                                }
                            } else {
                                for (id, display_name, is_active) in &installed_options {
                                    if ui.selectable_label(*is_active, display_name).clicked() {
                                        switch_model_target = Some(id.clone());
                                    }
                                }
                                ui.separator();
                                if ui.button("モデル追加・管理...").clicked() {
                                    open_model_manager_modal = true;
                                }
                            }
                        });
                    #[cfg(test)]
                    {
                        input_metrics.ocr_model_combo_rect = ocr_combo.response.rect;
                    }
                    ocr_combo.response.on_hover_text(active_full_tooltip);

                    let enter_tooltip = if self.config.enter_to_submit {
                        "Enterで実行 (Shift+Enterで改行): ON (クリックでOFF)"
                    } else {
                        "Enterで実行: OFF — Ctrl+Enterのみで実行 (クリックでON)"
                    };
                    let enter_resp = input_pane_icon_button(
                        ui,
                        InputPaneIcon::EnterKeyToggle,
                        dark,
                        self.config.enter_to_submit,
                        true,
                        enter_tooltip,
                    );
                    #[cfg(test)]
                    {
                        input_metrics.enter_toggle_rect = enter_resp.rect;
                    }
                    if enter_resp.clicked() {
                        self.config.enter_to_submit = !self.config.enter_to_submit;
                        self.save_config();
                    }

                    if let Some(target_id) = self.pending_replace_entry_id
                        && (!self.config.history_retain_mode
                            || !self.history_log.contains_id(target_id))
                    {
                        self.pending_replace_entry_id = None;
                    }
                    let ocr_only_replace_armed =
                        self.config.ocr_only_mode && self.pending_replace_entry_id.is_some();
                    let play_enabled = if ocr_only_replace_armed {
                        !in_flight
                    } else {
                        !self.config.ocr_only_mode && !in_flight && !normalized_input.is_empty()
                    };
                    let play_tooltip = if ocr_only_replace_armed {
                        "編集したテキストで選択中の履歴ロウを上書き確定（Ctrl+Enter）"
                    } else if self.config.ocr_only_mode {
                        "OCRのみモード有効中（翻訳を実行するには「OCRのみ」をオフにしてください）"
                    } else if in_flight {
                        "API通信中..."
                    } else {
                        "翻訳 / 辞書引き実行 (Ctrl+Enter)"
                    };
                    let play_resp = input_pane_icon_button(
                        ui,
                        InputPaneIcon::PlayExecute { in_flight },
                        dark,
                        play_enabled,
                        play_enabled,
                        play_tooltip,
                    );
                    #[cfg(test)]
                    {
                        input_metrics.play_btn_rect = play_resp.rect;
                    }
                    if play_resp.clicked() {
                        if ocr_only_replace_armed {
                            self.commit_ocr_only_pending_replacement();
                        } else {
                            self.start_query(ctx, false);
                        }
                    }

                    let ocr_only_resp = toggle_pill_button(
                        ui,
                        "OCRのみ",
                        crate::icons::ICON_BTN_SIZE.y,
                        dark,
                        self.config.ocr_only_mode,
                        true,
                        "翻訳オフ（OCR抽出テキストのみを出力・履歴へ記録します。APIキー不要・文字数消費なし）",
                    );
                    #[cfg(test)]
                    {
                        input_metrics.ocr_only_pill_rect = ocr_only_resp.rect;
                    }
                    if ocr_only_resp.clicked() {
                        self.config.ocr_only_mode = !self.config.ocr_only_mode;
                        self.save_config();
                        if self.config.ocr_only_mode {
                            self.set_status("OCRのみモードを有効にしました（翻訳オフ）", false);
                        } else {
                            self.set_status("OCRのみモードを解除しました", false);
                        }
                    }
                });
            });
        });

        #[cfg(test)]
        ctx.data_mut(|d| {
            d.insert_temp(Id::new("test_input_pane_metrics"), input_metrics);
        });

        if let Some(target_id) = switch_model_target {
            let _ = self.select_active_ocr_model(&target_id);
        }
        if open_model_manager_modal {
            self.refresh_ocr_model_status();
            self.show_settings_modal = true;
        }

        ui.add_space(4.0);

        let input_id = Id::new(INPUT_TEXT_EDIT_ID);
        let input_has_focus = ctx.memory(|m| m.has_focus(input_id));

        // Filter raw frame events before TextEdit::multiline runs so Windows IME confirmation Enter
        // (VK_PROCESSKEY -> Key::Enter) neither inserts an unwanted '\n' nor fires an accidental query.
        // While `ocr_only_mode` is active, disable bare-Enter stripping so Enter inserts a normal newline
        // and ignore all submit triggers.
        let enter_to_submit = self.config.enter_to_submit && !self.config.ocr_only_mode;
        let trigger = ctx.input_mut(|i| {
            filter_input_ime_and_enter_events(
                &mut i.events,
                enter_to_submit,
                input_has_focus,
                &mut self.ime_preedit_active,
                &mut self.suppress_ime_enter_until_release,
            )
        });

        if !self.config.ocr_only_mode {
            match trigger {
                SubmitTrigger::CtrlEnter | SubmitTrigger::BareEnter => {
                    self.start_query(ctx, false);
                }
                SubmitTrigger::None => {}
            }
        } else if self.pending_replace_entry_id.is_some() && trigger == SubmitTrigger::CtrlEnter {
            self.commit_ocr_only_pending_replacement();
        }

        let avail = ui.available_size();
        ScrollArea::vertical()
            .id_salt("input_pane_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_sized(
                    [avail.x, (avail.y - 4.0).max(100.0)],
                    egui::TextEdit::multiline(&mut self.input_text)
                        .id(input_id)
                        .text_color(editor_fg)
                        .hint_text(
                            "翻訳または辞書引きしたいテキストを入力...\n・単語/熟語 (1〜3語 or 短語): 自動で二言語辞書引き（該当なしなら対訳へ自動フォールバック）\n・文章 / 複数文: 文単位カード対訳表示（部分範囲選択・右クリック単語辞書引き対応）",
                        )
                        .desired_width(f32::INFINITY),
                );
            });
    }

    fn render_result_pane(&mut self, ctx: &egui::Context, ui: &mut Ui) {
        let mut deferred_action: Option<DeferredUiAction> = None;
        let mut copy_status: Option<String> = None;
        let mut new_copy_feedback: Option<CopyTargetId> = None;
        let mut toggle_retain_target: Option<bool> = None;
        let mut toggle_list_edit_target: Option<bool> = None;
        let mut clear_all_clicked = false;
        #[cfg(test)]
        let mut test_metrics = TestResultPaneMetrics::default();

        if let Some(armed_id) = self.pending_replace_entry_id
            && (!self.config.history_retain_mode || !self.history_log.contains_id(armed_id))
        {
            self.pending_replace_entry_id = None;
        }

        let (hl_bg, hl_fg) = self.highlight_palette();
        let dark = self.config.dark_mode;
        let (_, primary_reading_fg, secondary_reading_fg) = reading_palette(dark);
        let active_copy_target = self.active_copy_target();
        let all_copied = active_copy_target == Some(CopyTargetId::AllTranslations);

        ui.scope(|ui| {
            ui.style_mut().spacing.item_spacing = egui::vec2(4.0, 4.0);
            ui.horizontal(|ui| {
                let retain_active = self.config.history_retain_mode;
                let retain_label = if retain_active && !self.history_log.is_empty() {
                    format!("履歴保持 ({})", self.history_log.len())
                } else {
                    "履歴保持".to_string()
                };
                let retain_resp = toggle_pill_button(
                    ui,
                    &retain_label,
                    26.0,
                    dark,
                    retain_active,
                    true,
                    "出力を上書きせず、古い順（上から下）に履歴として積み重ねます",
                );
                #[cfg(test)]
                {
                    test_metrics.retain_pill_rect = retain_resp.rect;
                }
                if retain_resp.clicked() {
                    toggle_retain_target = Some(!retain_active);
                }

                let hide_src_resp = toggle_pill_button(
                    ui,
                    "原文非表示",
                    26.0,
                    dark,
                    self.hide_source_text,
                    true,
                    "翻訳結果の原文を隠して訳文のみを読みやすく表示します",
                );
                #[cfg(test)]
                {
                    test_metrics.hide_source_pill_rect = hide_src_resp.rect;
                }
                if hide_src_resp.clicked() {
                    self.hide_source_text = !self.hide_source_text;
                }

                if retain_active {
                    let edit_resp = toggle_pill_button(
                        ui,
                        "編集",
                        26.0,
                        dark,
                        self.list_edit_mode,
                        true,
                        "履歴ロウの並び替え・やり直し・削除を行う編集モードを切り替えます",
                    );
                    #[cfg(test)]
                    {
                        test_metrics.edit_pill_rect = Some(edit_resp.rect);
                    }
                    if edit_resp.clicked() {
                        toggle_list_edit_target = Some(!self.list_edit_mode);
                    }
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let can_clear = !self.history_log.is_empty()
                        || !matches!(self.result_view, ResultView::Empty);
                    let clear_resp =
                        clear_output_icon_button(ui, dark, can_clear, "出力と履歴を一括クリア");
                    #[cfg(test)]
                    {
                        test_metrics.clear_all_rect = clear_resp.rect;
                    }
                    if clear_resp.clicked() {
                        clear_all_clicked = true;
                    }

                    if self.config.history_retain_mode {
                        let can_copy_all = !self.history_log.is_empty();
                        let copy_resp = copy_bulk_badge_button(
                            ui,
                            dark,
                            all_copied,
                            can_copy_all,
                            "履歴内の全出力テキストを時系列でまとめてコピー",
                        );
                        #[cfg(test)]
                        {
                            test_metrics.copy_all_rect = copy_resp.rect;
                        }
                        if copy_resp.clicked() {
                            let joined = self.history_log.format_all_for_copy(false);
                            ctx.copy_text(joined);
                            new_copy_feedback = Some(CopyTargetId::AllTranslations);
                            copy_status = Some(format!(
                                "履歴 {} 件をクリップボードにコピーしました。",
                                self.history_log.len()
                            ));
                        }
                    } else {
                        match &self.result_view {
                            ResultView::Translation { cards, .. } => {
                                let copy_resp =
                                    copy_all_badge_button(ui, dark, all_copied, !cards.is_empty());
                                #[cfg(test)]
                                {
                                    test_metrics.copy_all_rect = copy_resp.rect;
                                }
                                if copy_resp.clicked() {
                                    let joined = cards
                                        .iter()
                                        .map(|c| c.translated_text.as_str())
                                        .collect::<Vec<_>>()
                                        .join("\n");
                                    ctx.copy_text(joined);
                                    new_copy_feedback = Some(CopyTargetId::AllTranslations);
                                    copy_status = Some(format!(
                                        "全訳文（{}文）をクリップボードにコピーしました。",
                                        cards.len()
                                    ));
                                }
                            }
                            ResultView::OcrOnly { extracted_text, .. } => {
                                let can_copy = !extracted_text.trim().is_empty();
                                let copy_resp = copy_bulk_badge_button(
                                    ui,
                                    dark,
                                    all_copied,
                                    can_copy,
                                    "OCR抽出テキストをまとめてコピー",
                                );
                                #[cfg(test)]
                                {
                                    test_metrics.copy_all_rect = copy_resp.rect;
                                }
                                if copy_resp.clicked() {
                                    ctx.copy_text(extracted_text.clone());
                                    new_copy_feedback = Some(CopyTargetId::AllTranslations);
                                    copy_status = Some(
                                        "OCR抽出テキストをクリップボードにコピーしました。"
                                            .to_string(),
                                    );
                                }
                            }
                            ResultView::Dictionary(dict_state) => {
                                let copy_resp = copy_bulk_badge_button(
                                    ui,
                                    dark,
                                    all_copied,
                                    true,
                                    "辞書引き結果の要約をコピー",
                                );
                                #[cfg(test)]
                                {
                                    test_metrics.copy_all_rect = copy_resp.rect;
                                }
                                if copy_resp.clicked() {
                                    let summary_entry = HistoryEntry {
                                        id: 0,
                                        kind: dictionary_view_to_summary_kind(dict_state),
                                    };
                                    ctx.copy_text(format_entry_primary_text(&summary_entry));
                                    new_copy_feedback = Some(CopyTargetId::AllTranslations);
                                    copy_status = Some(format!(
                                        "「{}」の辞書要約をクリップボードにコピーしました。",
                                        dict_state.lookup.display_source
                                    ));
                                }
                            }
                            ResultView::Empty => {
                                let copy_resp = copy_bulk_badge_button(
                                    ui,
                                    dark,
                                    false,
                                    false,
                                    "コピー可能な出力がありません",
                                );
                                #[cfg(test)]
                                {
                                    test_metrics.copy_all_rect = copy_resp.rect;
                                }
                                let _ = copy_resp;
                            }
                        }
                    }
                });
            });
        });

        ui.separator();

        if clear_all_clicked {
            #[cfg(test)]
            ctx.data_mut(|d| {
                d.insert_temp(Id::new("test_result_pane_metrics"), test_metrics);
            });
            self.clear_all_outputs();
            return;
        }

        if let Some(next_retain) = toggle_retain_target {
            self.set_history_retain_mode(next_retain);
        }

        if let Some(next_edit) = toggle_list_edit_target {
            self.set_list_edit_mode(next_edit);
        }

        let pointer_pos =
            ctx.input(|i| i.pointer.interact_pos().or_else(|| i.pointer.hover_pos()));

        if self.config.history_retain_mode {
            if self.list_edit_mode && self.last_deleted_entry.is_some() {
                let mut restore_clicked = false;
                let mut dismiss_clicked = false;
                let (bar_fill, bar_stroke) = if dark {
                    (
                        Color32::from_rgba_unmultiplied(30, 58, 138, 56),
                        Stroke::new(1.0_f32, Color32::from_rgb(59, 130, 246)),
                    )
                } else {
                    (
                        Color32::from_rgb(239, 246, 255),
                        Stroke::new(1.0_f32, Color32::from_rgb(147, 197, 253)),
                    )
                };

                let bar_frame = egui::Frame::new()
                    .fill(bar_fill)
                    .stroke(bar_stroke)
                    .corner_radius(6.0)
                    .inner_margin(egui::Margin::symmetric(8, 4))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.style_mut().spacing.item_spacing.x = 6.0;
                            ui.add(
                                egui::Label::new(
                                    RichText::new("履歴ロウを削除しました")
                                        .size(12.0)
                                        .color(primary_reading_fg),
                                )
                                .selectable(false),
                            );

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.style_mut().spacing.item_spacing.x = 4.0;
                                let dismiss_resp =
                                    history_banner_dismiss_button(ui, dark, "閉じる");
                                #[cfg(test)]
                                {
                                    test_metrics.undo_dismiss_btn_rect = Some(dismiss_resp.rect);
                                }
                                if dismiss_resp.clicked() {
                                    dismiss_clicked = true;
                                }

                                let undo_resp = history_undo_action_button(
                                    ui,
                                    dark,
                                    "直前に削除したロウを元の位置に復元 (Ctrl+Z)",
                                );
                                #[cfg(test)]
                                {
                                    test_metrics.undo_restore_btn_rect = Some(undo_resp.rect);
                                }
                                if undo_resp.clicked() {
                                    restore_clicked = true;
                                }
                            });
                        });
                    });
                #[cfg(test)]
                {
                    test_metrics.undo_bar_rect = Some(bar_frame.response.rect);
                }
                let _ = bar_frame;
                ui.add_space(6.0);

                if restore_clicked {
                    let _ = self.restore_last_deleted_history_entry();
                } else if dismiss_clicked {
                    self.last_deleted_entry = None;
                }
            }

            if self.history_log.is_empty() {
                self.drag_ghost_anchor = None;
                ui.vertical_centered(|ui| {
                    ui.add_space((ui.available_height() * 0.28).max(24.0));
                    ui.label(
                        RichText::new(
                            "履歴保持モード有効：翻訳またはOCR切り取りを行うと、ここに時系列で結果が積み重なります。",
                        )
                        .color(ui.visuals().weak_text_color()),
                    );
                    ui.add_space(6.0);
                    ui.small("古い結果が上、新しい結果が下に自動追加されます。「原文非表示」で訳文のみの読書表示に切り替えられます。");
                });
            } else {
                let hide_source_text = self.hide_source_text;
                let list_edit_mode = self.list_edit_mode;
                let pending_replace_id = self.pending_replace_entry_id;
                let font_size = self.config.font_size;
                let active_dragged_id =
                    egui::DragAndDrop::payload::<DraggedHistoryRow>(ctx).map(|p| p.0);
                let mut row_rects: Vec<(usize, HistoryEntryId, Rect)> =
                    Vec::with_capacity(self.history_log.len());
                let mut delete_entry_target: Option<HistoryEntryId> = None;
                let mut redo_entry_target: Option<HistoryEntryId> = None;
                let mut reorder_target: Option<(HistoryEntryId, usize)> = None;

                ScrollArea::vertical()
                    .id_salt("chronological_history_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for (row_idx, entry) in self.history_log.entries().iter().enumerate() {
                            ui.push_id(("history_entry", entry.id), |ui| {
                                if list_edit_mode {
                                    let row_info = render_editable_history_entry_row(
                                        ui,
                                        ctx,
                                        entry,
                                        hide_source_text,
                                        dark,
                                        font_size,
                                        pending_replace_id == Some(entry.id),
                                        active_dragged_id == Some(entry.id),
                                        &mut redo_entry_target,
                                        &mut delete_entry_target,
                                    );
                                    row_rects.push((row_idx, entry.id, row_info.outer_rect));
                                    #[cfg(test)]
                                    test_metrics.editable_rows.push(TestEditableRowRects {
                                        entry_id: entry.id,
                                        outer_rect: row_info.outer_rect,
                                        grip_rect: row_info.grip_rect,
                                        redo_rect: row_info.redo_rect,
                                        delete_rect: row_info.delete_rect,
                                    });
                                } else {
                                    match &entry.kind {
                                        HistoryEntryKind::Translation {
                                            source_lang_badge,
                                            target_lang,
                                            cards,
                                            fallback_from_dictionary,
                                        } => {
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    RichText::new(format!(
                                                        "対訳 [{} → {} / {}文]",
                                                        source_lang_badge.to_ascii_uppercase(),
                                                        target_lang.to_ascii_uppercase(),
                                                        cards.len()
                                                    ))
                                                    .size(11.5)
                                                    .monospace()
                                                    .color(ui.visuals().weak_text_color()),
                                                );
                                                if *fallback_from_dictionary {
                                                    ui.label(
                                                        RichText::new("(辞書該当なし→対訳)")
                                                            .size(11.0)
                                                            .color(ui.visuals().weak_text_color()),
                                                    );
                                                }
                                            });
                                            ui.add_space(2.0);

                                            for card in cards {
                                                let card_copied = active_copy_target
                                                    == Some(CopyTargetId::HistorySentenceCard(
                                                        entry.id, card.index,
                                                    ));
                                                let _ = render_sentence_card(
                                                    ui,
                                                    ctx,
                                                    card,
                                                    Some(entry.id),
                                                    hide_source_text,
                                                    dark,
                                                    card_copied,
                                                    font_size,
                                                    pointer_pos,
                                                    &mut self.latched_context_words,
                                                    &mut new_copy_feedback,
                                                    &mut deferred_action,
                                                    &mut copy_status,
                                                );
                                            }
                                        }

                                        HistoryEntryKind::OcrOnly {
                                            extracted_text,
                                            source_label,
                                        } => {
                                            let entry_copied = active_copy_target
                                                == Some(CopyTargetId::HistoryEntry(entry.id));
                                            let _ = render_ocr_only_card(
                                                ui,
                                                ctx,
                                                extracted_text,
                                                source_label,
                                                Some(entry.id),
                                                dark,
                                                entry_copied,
                                                font_size,
                                                &mut new_copy_feedback,
                                                &mut deferred_action,
                                                &mut copy_status,
                                            );
                                        }

                                        HistoryEntryKind::DictionarySummary {
                                            source_lang_badge,
                                            target_lang,
                                            headword,
                                            groups,
                                        } => {
                                            let entry_copied = active_copy_target
                                                == Some(CopyTargetId::HistoryEntry(entry.id));
                                            let _ = render_dictionary_summary_card(
                                                ui,
                                                ctx,
                                                entry,
                                                source_lang_badge,
                                                target_lang,
                                                headword,
                                                groups,
                                                dark,
                                                entry_copied,
                                                font_size,
                                                &mut new_copy_feedback,
                                                &mut copy_status,
                                            );
                                        }
                                    }
                                }
                            });
                        }

                        if let Some(payload) = egui::DragAndDrop::payload::<DraggedHistoryRow>(ctx)
                        {
                            let dragged_id = payload.0;
                            if !list_edit_mode || !self.history_log.contains_id(dragged_id) {
                                egui::DragAndDrop::clear_payload(ctx);
                                self.drag_ghost_anchor = None;
                            } else {
                                let source_outer_rect = row_rects
                                    .iter()
                                    .find(|(_, id, _)| *id == dragged_id)
                                    .map(|(_, _, rect)| *rect);
                                let latest_ptr = ctx.input(|i| i.pointer.latest_pos());

                                if self.drag_ghost_anchor.map(|a| a.0) != Some(dragged_id) {
                                    if let Some(src_rect) = source_outer_rect {
                                        let offset = if let Some(p) = latest_ptr {
                                            egui::vec2(
                                                (p.x - src_rect.min.x)
                                                    .clamp(0.0, src_rect.width().max(1.0)),
                                                (p.y - src_rect.min.y)
                                                    .clamp(0.0, src_rect.height().max(1.0)),
                                            )
                                        } else {
                                            egui::vec2(14.0, 18.0)
                                        };
                                        self.drag_ghost_anchor =
                                            Some((dragged_id, offset, src_rect.width()));
                                    }
                                } else if let (Some((_, offset, _)), Some(src_rect)) =
                                    (self.drag_ghost_anchor, source_outer_rect)
                                {
                                    self.drag_ghost_anchor =
                                        Some((dragged_id, offset, src_rect.width()));
                                }

                                if let Some(ptr_pos) = latest_ptr {
                                    let target_slot = row_rects
                                        .iter()
                                        .position(|(_, _, rect)| ptr_pos.y < rect.center().y)
                                        .unwrap_or(row_rects.len());

                                    if let Some(source_idx) =
                                        row_rects.iter().position(|(_, id, _)| *id == dragged_id)
                                        && target_slot != source_idx
                                        && target_slot != source_idx + 1
                                        && !row_rects.is_empty()
                                    {
                                        let indicator_y = if target_slot == 0 {
                                            row_rects[0].2.top() - 4.0
                                        } else if target_slot >= row_rects.len() {
                                            row_rects[row_rects.len() - 1].2.bottom() + 4.0
                                        } else {
                                            0.5 * (row_rects[target_slot - 1].2.bottom()
                                                + row_rects[target_slot].2.top())
                                        };
                                        let x_left = row_rects[0].2.left() + 3.5;
                                        let x_right = (row_rects[0].2.right() - 3.5).max(x_left);
                                        let accent = if dark {
                                            Color32::from_rgb(96, 165, 250)
                                        } else {
                                            Color32::from_rgb(37, 99, 235)
                                        };
                                        let painter = ui.painter();
                                        painter.line_segment(
                                            [
                                                Pos2::new(x_left, indicator_y),
                                                Pos2::new(x_right, indicator_y),
                                            ],
                                            Stroke::new(2.0_f32, accent),
                                        );
                                        painter.circle_filled(
                                            Pos2::new(x_left, indicator_y),
                                            3.5_f32,
                                            accent,
                                        );
                                        painter.circle_filled(
                                            Pos2::new(x_right, indicator_y),
                                            3.5_f32,
                                            accent,
                                        );
                                    }

                                    let clip_rect = ui.clip_rect();
                                    if ctx.input(|i| i.pointer.primary_down()) {
                                        let edge_zone = 24.0_f32;
                                        if ptr_pos.y >= clip_rect.top() - edge_zone
                                            && ptr_pos.y < clip_rect.top() + edge_zone
                                        {
                                            let strength = ((clip_rect.top() + edge_zone
                                                - ptr_pos.y)
                                                / edge_zone)
                                                .clamp(0.15, 1.0);
                                            ui.scroll_with_delta(egui::vec2(0.0, 10.0 * strength));
                                        } else if ptr_pos.y > clip_rect.bottom() - edge_zone
                                            && ptr_pos.y <= clip_rect.bottom() + edge_zone
                                        {
                                            let strength = ((ptr_pos.y
                                                - (clip_rect.bottom() - edge_zone))
                                                / edge_zone)
                                                .clamp(0.15, 1.0);
                                            ui.scroll_with_delta(egui::vec2(
                                                0.0,
                                                -10.0 * strength,
                                            ));
                                        }
                                    }

                                    if ctx
                                        .input(|i| i.pointer.any_released() || !i.pointer.any_down())
                                    {
                                        let _ = egui::DragAndDrop::take_payload::<DraggedHistoryRow>(
                                            ctx,
                                        );
                                        self.drag_ghost_anchor = None;
                                        reorder_target = Some((dragged_id, target_slot));
                                    }
                                } else if ctx
                                    .input(|i| i.pointer.any_released() || !i.pointer.any_down())
                                {
                                    egui::DragAndDrop::clear_payload(ctx);
                                    self.drag_ghost_anchor = None;
                                }
                            }
                        } else {
                            self.drag_ghost_anchor = None;
                        }

                        let (_, bottom_anchor) =
                            ui.allocate_exact_size(egui::vec2(1.0, 0.0), Sense::hover());
                        if self.scroll_history_to_bottom {
                            bottom_anchor.scroll_to_me(Some(Align::BOTTOM));
                            self.scroll_history_to_bottom = false;
                        }
                    });

                if let Some(del_id) = delete_entry_target {
                    self.delete_history_entry(del_id);
                } else if let Some(redo_id) = redo_entry_target {
                    self.toggle_redo_history_entry(ctx, redo_id);
                } else if let Some((dragged_id, target_slot)) = reorder_target
                    && self.history_log.move_entry_to_slot(dragged_id, target_slot)
                {
                    self.set_status("履歴ロウの順番を入れ替えました。", false);
                }

                if self.list_edit_mode
                    && let Some(payload) = egui::DragAndDrop::payload::<DraggedHistoryRow>(ctx)
                    && ctx.input(|i| i.pointer.primary_down())
                    && let Some(ptr_pos) = ctx.input(|i| i.pointer.latest_pos())
                    && let Some(entry) = self.history_log.get(payload.0)
                {
                    let ghost_rect = render_floating_drag_ghost_card(
                        ctx,
                        entry,
                        self.drag_ghost_anchor,
                        ptr_pos,
                        dark,
                        font_size,
                    );
                    #[cfg(test)]
                    {
                        test_metrics.drag_ghost_rect = Some(ghost_rect);
                    }
                    let _ = ghost_rect;
                }
            }
        } else {
            self.drag_ghost_anchor = None;
            match &self.result_view {
                ResultView::Empty => {
                    ui.vertical_centered(|ui| {
                        ui.add_space((ui.available_height() * 0.28).max(24.0));
                        let empty_title = if self.config.ocr_only_mode {
                            "OCR抽出テキストがここに表示されます"
                        } else {
                            "翻訳結果または二言語辞書がここに表示されます"
                        };
                        ui.label(RichText::new(empty_title).color(ui.visuals().weak_text_color()));
                        ui.add_space(6.0);
                        ui.small("結果テキストはマウスドラッグによる部分範囲選択（Ctrl+C）や右クリックからの単語コピー・辞書引きに対応しています。");
                    });
                }

                ResultView::Translation {
                    source_lang_badge,
                    target_lang,
                    cards,
                    fallback_from_dictionary,
                } => {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("対訳結果").size(13.0).strong());
                        ui.label(
                            RichText::new(format!(
                                "[{} → {} / {}文]",
                                source_lang_badge.to_ascii_uppercase(),
                                target_lang.to_ascii_uppercase(),
                                cards.len()
                            ))
                            .size(12.0)
                            .monospace()
                            .color(ui.visuals().weak_text_color()),
                        );
                        if *fallback_from_dictionary {
                            ui.label(
                                RichText::new("(辞書該当なし→対訳)")
                                    .size(11.0)
                                    .color(ui.visuals().weak_text_color()),
                            );
                        }
                    });
                    ui.add_space(4.0);

                    let hide_source_text = self.hide_source_text;
                    let font_size = self.config.font_size;
                    ScrollArea::vertical()
                        .id_salt("translation_cards_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            for card in cards {
                                let card_copied = active_copy_target
                                    == Some(CopyTargetId::SentenceCard(card.index));
                                let _ = render_sentence_card(
                                    ui,
                                    ctx,
                                    card,
                                    None,
                                    hide_source_text,
                                    dark,
                                    card_copied,
                                    font_size,
                                    pointer_pos,
                                    &mut self.latched_context_words,
                                    &mut new_copy_feedback,
                                    &mut deferred_action,
                                    &mut copy_status,
                                );
                            }
                        });
                }

                ResultView::OcrOnly {
                    extracted_text,
                    source_label,
                } => {
                    let card_copied = active_copy_target == Some(CopyTargetId::OcrOnlyCard);
                    let font_size = self.config.font_size;
                    ScrollArea::vertical()
                        .id_salt("ocr_only_result_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let _ = render_ocr_only_card(
                                ui,
                                ctx,
                                extracted_text,
                                source_label,
                                None,
                                dark,
                                card_copied,
                                font_size,
                                &mut new_copy_feedback,
                                &mut deferred_action,
                                &mut copy_status,
                            );
                        });
                }

                ResultView::Dictionary(dict_state) => {
                    ui.horizontal(|ui| {
                        ui.heading(
                            RichText::new(&dict_state.lookup.display_source)
                                .strong()
                                .color(primary_reading_fg),
                        );
                        ui.label(
                            RichText::new(format!(
                                "[{} → {}]",
                                dict_state.from_lang.to_ascii_uppercase(),
                                dict_state.to_lang.to_ascii_uppercase()
                            ))
                            .size(12.0)
                            .monospace()
                            .color(ui.visuals().weak_text_color()),
                        );

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if retranslate_sentence_badge_button(
                                ui,
                                dark,
                                self.active_query_id.is_none() && !self.config.ocr_only_mode,
                            )
                            .clicked()
                            {
                                deferred_action = Some(DeferredUiAction::RetranslateSentence(
                                    dict_state.raw_input.clone(),
                                ));
                            }
                        });
                    });

                    ui.add_space(4.0);

                    if dict_state.lookup.translations.is_empty() {
                        ui.add_space(16.0);
                        ui.label(RichText::new("辞書に登録がありません").strong());
                        ui.small("右上の「文章訳」ボタンで通常の対訳翻訳を実行できます。");
                    } else {
                        ScrollArea::vertical()
                            .id_salt("dictionary_candidates_scroll")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                for (cand_idx, item) in
                                    dict_state.lookup.translations.iter().enumerate()
                                {
                                    ui.push_id(("dict_candidate", cand_idx), |ui| {
                                        let cand_copied = active_copy_target
                                            == Some(CopyTargetId::DictionaryCandidate(cand_idx));
                                        let is_expanded = dict_state
                                            .expanded_targets
                                            .contains(&item.normalized_target);
                                        let is_loading = dict_state
                                            .loading_examples_for
                                            .contains(&item.normalized_target);

                                        let card_stroke = Stroke::new(
                                            1.0_f32,
                                            ui.visuals().widgets.noninteractive.bg_stroke.color,
                                        );
                                        let card_fill = if dark {
                                            Color32::from_rgb(24, 28, 36)
                                        } else {
                                            Color32::from_rgb(248, 250, 252)
                                        };

                                        egui::Frame::new()
                                            .fill(card_fill)
                                            .stroke(card_stroke)
                                            .corner_radius(6.0)
                                            .inner_margin(10.0)
                                            .show(ui, |ui| {
                                                ui.set_width(ui.available_width());
                                                ui.horizontal(|ui| {
                                                    if !item.pos_tag.is_empty() {
                                                        ui.label(
                                                            RichText::new(format!(
                                                                "[{}]",
                                                                item.pos_tag
                                                            ))
                                                            .size(12.0)
                                                            .monospace()
                                                            .color(ui.visuals().weak_text_color()),
                                                        );
                                                    }
                                                    let full_target = if item.prefix_word.is_empty()
                                                    {
                                                        item.display_target.clone()
                                                    } else {
                                                        format!(
                                                            "{} {}",
                                                            item.prefix_word, item.display_target
                                                        )
                                                    };
                                                    ui.add(
                                                        egui::Label::new(
                                                            RichText::new(&full_target)
                                                                .strong()
                                                                .size(self.config.font_size + 1.5),
                                                        )
                                                        .selectable(true),
                                                    );
                                                    ui.small(format!(
                                                        "(確信度 {:.2})",
                                                        item.confidence
                                                    ));

                                                    // Right cluster (visual left-to-right: [CopyIcon] [例文 ∨/∧])
                                                    ui.with_layout(
                                                        Layout::right_to_left(Align::Center),
                                                        |ui| {
                                                            ui.style_mut().spacing.item_spacing.x =
                                                                4.0;
                                                            if example_toggle_badge_button(
                                                                ui,
                                                                dark,
                                                                is_expanded,
                                                                is_loading,
                                                                item.has_examples(),
                                                            )
                                                            .clicked()
                                                            {
                                                                deferred_action = Some(
                                                                    DeferredUiAction::ToggleExample {
                                                                        normalized_source:
                                                                            dict_state
                                                                                .lookup
                                                                                .normalized_source
                                                                                .clone(),
                                                                        normalized_target: item
                                                                            .normalized_target
                                                                            .clone(),
                                                                        from_lang: dict_state
                                                                            .from_lang
                                                                            .clone(),
                                                                        to_lang: dict_state
                                                                            .to_lang
                                                                            .clone(),
                                                                    },
                                                                );
                                                            }

                                                            let copy_tip = if cand_copied {
                                                                "コピーしました"
                                                            } else {
                                                                "この訳語をコピー"
                                                            };
                                                            if copy_icon_button(
                                                                ui,
                                                                dark,
                                                                cand_copied,
                                                                copy_tip,
                                                            )
                                                            .clicked()
                                                            {
                                                                ctx.copy_text(
                                                                    item.display_target.clone(),
                                                                );
                                                                new_copy_feedback = Some(
                                                                    CopyTargetId::DictionaryCandidate(
                                                                        cand_idx,
                                                                    ),
                                                                );
                                                                copy_status = Some(format!(
                                                                    "「{}」をコピーしました。",
                                                                    item.display_target
                                                                ));
                                                            }
                                                        },
                                                    );
                                                });

                                                if !item.back_translations.is_empty() {
                                                    ui.add_space(4.0);
                                                    ui.horizontal_wrapped(|ui| {
                                                        ui.small("逆翻訳:");
                                                        for bt in &item.back_translations {
                                                            ui.label(
                                                                RichText::new(format!(
                                                                    " {} ",
                                                                    bt.display_text
                                                                ))
                                                                .monospace()
                                                                .color(primary_reading_fg)
                                                                .background_color(
                                                                    ui.visuals().faint_bg_color,
                                                                ),
                                                            );
                                                        }
                                                    });
                                                }

                                                if is_expanded {
                                                    ui.add_space(6.0);
                                                    paint_subtle_card_divider(ui, dark);
                                                    if is_loading {
                                                        ui.add_space(6.0);
                                                        ui.small("例文を取得中...");
                                                    } else if let Some(examples) = dict_state
                                                        .examples_cache
                                                        .get(&item.normalized_target)
                                                    {
                                                        if examples.is_empty() {
                                                            ui.add_space(6.0);
                                                            ui.small(
                                                                "該当する例文がありませんでした。",
                                                            );
                                                        } else {
                                                            ui.add_space(8.0);
                                                            let _ = render_dictionary_examples_list(
                                                                ui,
                                                                cand_idx,
                                                                examples,
                                                                dark,
                                                                self.config.font_size - 0.5,
                                                                primary_reading_fg,
                                                                secondary_reading_fg,
                                                                hl_bg,
                                                                hl_fg,
                                                            );
                                                        }
                                                    }
                                                }
                                            });
                                        ui.add_space(8.0);
                                    });
                                }
                            });
                    }
                }
            }
        }

        #[cfg(test)]
        ctx.data_mut(|d| {
            d.insert_temp(Id::new("test_result_pane_metrics"), test_metrics);
        });

        if let Some(target) = new_copy_feedback {
            self.trigger_copy_feedback(ctx, target);
        }

        if let Some(msg) = copy_status {
            self.set_status(msg, false);
        }

        if let Some(action) = deferred_action {
            match action {
                DeferredUiAction::RetranslateSentence(raw) => {
                    if normalize_input_lines(&self.input_text) != raw {
                        self.input_text = raw;
                    }
                    self.start_query(ctx, true);
                }
                DeferredUiAction::LookupWordInDictionary(word) => {
                    self.input_text = word;
                    self.start_query_with_overrides(
                        ctx,
                        Some(LanguageDirection::AutoJaEn),
                        Some(QueryMode::Auto),
                        false,
                    );
                }
                DeferredUiAction::SetInputText(text) => {
                    self.input_text = text;
                    self.set_status("原文を入力欄へセットしました。", false);
                }
                DeferredUiAction::ToggleExample {
                    normalized_source,
                    normalized_target,
                    from_lang,
                    to_lang,
                } => {
                    self.handle_toggle_example(
                        ctx,
                        normalized_source,
                        normalized_target,
                        from_lang,
                        to_lang,
                    );
                }
            }
        }
    }

    fn render_settings_modal(&mut self, ctx: &egui::Context) {
        if !self.show_settings_modal {
            return;
        }

        let dark = self.config.dark_mode;
        let modal_backdrop = if dark {
            Color32::from_rgb(17, 20, 27)
        } else {
            Color32::from_rgb(241, 245, 249)
        };
        let window_frame = egui::Frame::window(&ctx.style())
            .fill(modal_backdrop)
            .inner_margin(egui::Margin::symmetric(14, 12));

        let mut open = self.show_settings_modal;
        egui::Window::new("設定 (外観 / 常駐・ホットキー・OCR / Azure API / F0 クォータ)")
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(580.0)
            .min_width(520.0)
            .frame(window_frame)
            .show(ctx, |ui| {
                let _ = self.render_settings_modal_contents(ctx, ui);
            });

        if !open {
            self.confirm_quota_reset = false;
            self.recording_hotkey = None;
            self.hotkey_record_hint = None;
        }
        self.show_settings_modal = open;
    }

    fn render_hotkey_setting_row(
        &mut self,
        ui: &mut Ui,
        slot: HotkeySlot,
        secondary_reading_fg: Color32,
    ) {
        let is_recording = self.recording_hotkey == Some(slot);
        let (binding, status) = match slot {
            HotkeySlot::ToggleWindow => (
                self.config.toggle_window_hotkey.clone(),
                self.toggle_hotkey_status.clone(),
            ),
            HotkeySlot::OcrCapture => (
                self.config.ocr_capture_hotkey.clone(),
                self.ocr_hotkey_status.clone(),
            ),
        };
        let valid_combo = binding.is_valid_combo();
        let mut enabled = binding.enabled && valid_combo;

        ui.vertical(|ui| {
            ui.style_mut().spacing.item_spacing.y = 4.0;
            ui.horizontal_wrapped(|ui| {
                ui.style_mut().spacing.item_spacing.x = 6.0;

                if ui
                    .add_enabled(valid_combo, egui::Checkbox::new(&mut enabled, "有効"))
                    .changed()
                {
                    match slot {
                        HotkeySlot::ToggleWindow => {
                            self.config.toggle_window_hotkey.enabled = enabled;
                        }
                        HotkeySlot::OcrCapture => {
                            self.config.ocr_capture_hotkey.enabled = enabled;
                        }
                    }
                    self.save_config();
                }

                let btn_label = if is_recording {
                    "キーを入力... (Esc中止)".to_string()
                } else {
                    binding.format_display()
                };
                if ui
                    .add_sized(
                        [148.0, 26.0],
                        egui::Button::new(btn_label).selected(is_recording),
                    )
                    .clicked()
                {
                    if is_recording {
                        self.recording_hotkey = None;
                        self.hotkey_record_hint = None;
                    } else {
                        self.recording_hotkey = Some(slot);
                        self.hotkey_record_hint = None;
                    }
                }

                if ui
                    .add_enabled(valid_combo || is_recording, egui::Button::new("解除"))
                    .clicked()
                {
                    match slot {
                        HotkeySlot::ToggleWindow => {
                            self.config.toggle_window_hotkey = HotkeyBinding::default();
                        }
                        HotkeySlot::OcrCapture => {
                            self.config.ocr_capture_hotkey = HotkeyBinding::default();
                        }
                    }
                    if is_recording {
                        self.recording_hotkey = None;
                    }
                    self.hotkey_record_hint = None;
                    self.save_config();
                }

                match &status {
                    HotkeyRegStatus::Disabled => {
                        ui.label(RichText::new("無効").size(11.5).color(secondary_reading_fg));
                    }
                    HotkeyRegStatus::Registered => {
                        ui.label(
                            RichText::new("● 登録済み")
                                .size(11.5)
                                .color(Color32::from_rgb(34, 197, 94))
                                .strong(),
                        );
                    }
                    HotkeyRegStatus::Failed(reason) => {
                        ui.label(
                            RichText::new(format!("▲ {reason}"))
                                .size(11.5)
                                .color(Color32::from_rgb(239, 68, 68))
                                .strong(),
                        );
                    }
                }
            });

            if let Some((hint_slot, hint_msg)) = &self.hotkey_record_hint
                && *hint_slot == slot
            {
                ui.label(
                    RichText::new(hint_msg)
                        .size(11.5)
                        .color(Color32::from_rgb(245, 158, 11)),
                );
            }
        });
    }

    fn render_settings_modal_contents(
        &mut self,
        ctx: &egui::Context,
        ui: &mut Ui,
    ) -> SettingsModalLayoutMetrics {
        let dark = self.config.dark_mode;
        let (_, primary_reading_fg, secondary_reading_fg) = reading_palette(dark);
        let mut metrics = SettingsModalLayoutMetrics::default();

        ui.scope(|ui| {
            // Pin Settings modal internal typography and spacing so dragging the main body font_size
            // slider (12..=22 px) live-updates the Input/Result panes without shifting the slider track.
            {
                let style = ui.style_mut();
                style
                    .text_styles
                    .insert(TextStyle::Body, FontId::proportional(13.0));
                style
                    .text_styles
                    .insert(TextStyle::Button, FontId::proportional(12.5));
                style
                    .text_styles
                    .insert(TextStyle::Monospace, FontId::monospace(12.5));
                style
                    .text_styles
                    .insert(TextStyle::Small, FontId::proportional(11.5));
                style.spacing.button_padding = egui::vec2(10.0, 5.0);
                style.spacing.item_spacing = egui::vec2(8.0, 8.0);
                style.spacing.interact_size.y = 26.0;
            }

            ScrollArea::vertical()
                .id_salt("settings_modal_scroll")
                .max_height(560.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.scope(|ui| {
                        ui.style_mut().spacing.item_spacing.y = 0.0;

                        // Card 1: Appearance & Typography settings
                        let card1_rect = render_settings_section_card(
                            ui,
                            dark,
                            primary_reading_fg,
                            secondary_reading_fg,
                            "外観・フォント設定",
                            None,
                            |ui| {
                                ui.style_mut().spacing.item_spacing = egui::vec2(8.0, 8.0);
                                egui::Grid::new("settings_appearance_grid")
                                    .num_columns(2)
                                    .spacing([SETTINGS_GRID_COL_GAP, SETTINGS_GRID_ROW_GAP])
                                    .show(ui, |ui| {
                                        render_settings_grid_label(
                                            ui,
                                            "日本語フォント",
                                            secondary_reading_fg,
                                        );
                                        let row1 = ui.horizontal(|ui| {
                                            egui::ComboBox::from_id_salt("settings_font_family")
                                                .width(165.0)
                                                .selected_text(&self.config.font_family)
                                                .show_ui(ui, |ui| {
                                                    for (label, _) in FONT_CANDIDATES {
                                                        if ui
                                                            .selectable_value(
                                                                &mut self.config.font_family,
                                                                (*label).to_string(),
                                                                *label,
                                                            )
                                                            .changed()
                                                        {
                                                            self.save_config();
                                                        }
                                                    }
                                                });
                                            if ui
                                                .checkbox(
                                                    &mut self.config.unify_latin_font,
                                                    "英数字も同フォントで統一",
                                                )
                                                .changed()
                                            {
                                                self.save_config();
                                            }
                                        });
                                        metrics.col2_left_x[0] = row1.response.rect.min.x;
                                        ui.end_row();

                                        render_settings_grid_label(
                                            ui,
                                            "文字サイズ",
                                            secondary_reading_fg,
                                        );
                                        ui.horizontal(|ui| {
                                            let slider_resp = ui.add(
                                                egui::Slider::new(
                                                    &mut self.config.font_size,
                                                    FONT_SIZE_MIN..=FONT_SIZE_MAX,
                                                )
                                                .step_by(0.5)
                                                .suffix(" px"),
                                            );
                                            metrics.font_slider_rect = slider_resp.rect;
                                            if slider_resp.changed() {
                                                self.save_config();
                                            }
                                            let is_non_default_size = (self.config.font_size
                                                - 15.0)
                                                .abs()
                                                > f32::EPSILON;
                                            if ui
                                                .add_enabled(
                                                    is_non_default_size,
                                                    egui::Button::new("標準 (15px) に戻す"),
                                                )
                                                .clicked()
                                            {
                                                self.config.font_size = 15.0;
                                                self.save_config();
                                            }
                                        });
                                        ui.end_row();

                                        render_settings_grid_label(
                                            ui,
                                            "カラーテーマ",
                                            secondary_reading_fg,
                                        );
                                        ui.horizontal(|ui| {
                                            ui.style_mut().spacing.item_spacing.x = 8.0;
                                            if ui
                                                .selectable_value(
                                                    &mut self.config.dark_mode,
                                                    true,
                                                    "  Dark  ",
                                                )
                                                .changed()
                                                || ui
                                                    .selectable_value(
                                                        &mut self.config.dark_mode,
                                                        false,
                                                        "  Light  ",
                                                    )
                                                    .changed()
                                            {
                                                self.save_config();
                                            }
                                        });
                                        ui.end_row();

                                        render_settings_grid_label(
                                            ui,
                                            "ウィンドウ動作",
                                            secondary_reading_fg,
                                        );
                                        ui.horizontal_wrapped(|ui| {
                                            ui.style_mut().spacing.item_spacing.x = 12.0;
                                            if ui
                                                .checkbox(
                                                    &mut self.config.auto_resize_window,
                                                    "切替時に窓幅も連動",
                                                )
                                                .changed()
                                            {
                                                self.save_config();
                                            }
                                            if ui
                                                .checkbox(
                                                    &mut self.config.always_on_top,
                                                    "最前面固定",
                                                )
                                                .changed()
                                            {
                                                let level = if self.config.always_on_top {
                                                    egui::WindowLevel::AlwaysOnTop
                                                } else {
                                                    egui::WindowLevel::Normal
                                                };
                                                ctx.send_viewport_cmd(
                                                    egui::ViewportCommand::WindowLevel(level),
                                                );
                                                self.save_config();
                                            }
                                        });
                                        ui.end_row();
                                    });
                            },
                        );
                        metrics.card_rects.push(card1_rect);

                        ui.add_space(12.0);

                        // Card 2: System Tray Residency, Global Hotkeys & OCR Settings
                        let card_tray_rect = render_settings_section_card(
                            ui,
                            dark,
                            primary_reading_fg,
                            secondary_reading_fg,
                            "常駐・ホットキー・OCR設定",
                            Some("タスクトレイ格納時の動作、グローバルホットキー (初期値OFF)、範囲OCRのディレイ秒数を設定します。"),
                            |ui| {
                                ui.style_mut().spacing.item_spacing = egui::vec2(8.0, 8.0);
                                let card_avail_w = ui.available_width();
                                let col2_w = (card_avail_w
                                    - SETTINGS_LABEL_COL_WIDTH
                                    - SETTINGS_GRID_COL_GAP)
                                    .max(220.0);
                                egui::Grid::new("settings_tray_hotkey_ocr_grid")
                                    .num_columns(2)
                                    .spacing([SETTINGS_GRID_COL_GAP, SETTINGS_GRID_ROW_GAP])
                                    .show(ui, |ui| {
                                        render_settings_grid_label(
                                            ui,
                                            "閉じるボタン (×)",
                                            secondary_reading_fg,
                                        );
                                        let tray_row1 = ui.horizontal_wrapped(|ui| {
                                            if ui
                                                .checkbox(
                                                    &mut self.config.close_to_tray,
                                                    "タスクトレイに格納する (完全終了はトレイ右クリック「終了」から)",
                                                )
                                                .changed()
                                            {
                                                self.save_config();
                                            }
                                        });
                                        metrics.col2_left_x[1] = tray_row1.response.rect.min.x;
                                        ui.end_row();

                                        render_settings_grid_label(
                                            ui,
                                            "表示切替ホットキー",
                                            secondary_reading_fg,
                                        );
                                        self.render_hotkey_setting_row(
                                            ui,
                                            HotkeySlot::ToggleWindow,
                                            secondary_reading_fg,
                                        );
                                        ui.end_row();

                                        render_settings_grid_label(
                                            ui,
                                            "範囲OCRホットキー",
                                            secondary_reading_fg,
                                        );
                                        self.render_hotkey_setting_row(
                                            ui,
                                            HotkeySlot::OcrCapture,
                                            secondary_reading_fg,
                                        );
                                        ui.end_row();

                                        render_settings_grid_label(
                                            ui,
                                            "ディレイ切り取り",
                                            secondary_reading_fg,
                                        );
                                        ui.horizontal_wrapped(|ui| {
                                            if ui
                                                .add(
                                                    egui::Slider::new(
                                                        &mut self.config.ocr_delay_secs,
                                                        OCR_DELAY_SECS_MIN..=OCR_DELAY_SECS_MAX,
                                                    )
                                                    .suffix(" 秒"),
                                                )
                                                .changed()
                                            {
                                                self.save_config();
                                            }
                                            ui.label(
                                                RichText::new(format!(
                                                    "(トレイ / OCRボタン右クリック: 「{}秒後切り取り」)",
                                                    self.config.ocr_delay_secs
                                                ))
                                                .size(11.5)
                                                .color(secondary_reading_fg),
                                            );
                                        });
                                        ui.end_row();

                                        render_settings_grid_label(
                                            ui,
                                            "OCR読取後の動作",
                                            secondary_reading_fg,
                                        );
                                        ui.vertical(|ui| {
                                            ui.style_mut().spacing.item_spacing.y = 3.0;
                                            if ui
                                                .checkbox(
                                                    &mut self.config.ocr_auto_translate,
                                                    "読み取り完了後に自動で翻訳 / 辞書引きを実行する",
                                                )
                                                .changed()
                                            {
                                                self.save_config();
                                            }
                                            ui.label(
                                                RichText::new(
                                                    "※ OFF時は入力欄へのテキスト反映のみで停止 (F0枠節約)",
                                                )
                                                .size(11.5)
                                                .color(secondary_reading_fg),
                                            );
                                        });
                                        ui.end_row();

                                        render_settings_grid_label(
                                            ui,
                                            "抽出時自動コピー",
                                            secondary_reading_fg,
                                        );
                                        if ui
                                            .checkbox(
                                                &mut self.config.ocr_auto_copy,
                                                "OCR抽出テキストを自動でクリップボードにコピーする",
                                            )
                                            .changed()
                                        {
                                            self.save_config();
                                        }
                                        ui.end_row();

                                        render_settings_grid_label(
                                            ui,
                                            "OCRカタログ",
                                            secondary_reading_fg,
                                        );
                                        ui.horizontal(|ui| {
                                            let check_btn_w = 78.0_f32;
                                            let gap = 6.0_f32;
                                            ui.style_mut().spacing.item_spacing.x = gap;
                                            let url_resp = ui.add(
                                                egui::TextEdit::singleline(
                                                    &mut self.ocr_manifest_url_draft,
                                                )
                                                .margin(egui::Margin::symmetric(8, 6))
                                                .hint_text(
                                                    "外部カタログURL (任意・https://.../models_manifest.json)",
                                                )
                                                .desired_width(
                                                    (col2_w - check_btn_w - gap - 16.0).max(110.0),
                                                ),
                                            );
                                            if url_resp.lost_focus() {
                                                self.config.ocr_manifest_url =
                                                    self.ocr_manifest_url_draft.clone();
                                                self.save_config();
                                                self.ocr_manifest_url_draft =
                                                    self.config.ocr_manifest_url.clone();
                                            }
                                            let check_label = if self.ocr_manifest_fetch_in_flight {
                                                "確認中..."
                                            } else {
                                                "更新確認"
                                            };
                                            let btn_h = url_resp
                                                .rect
                                                .expand2(egui::vec2(8.0, 6.0))
                                                .height()
                                                .max(26.0);
                                            let check_resp = ui.add_enabled(
                                                !self.ocr_manifest_fetch_in_flight,
                                                egui::Button::new(check_label)
                                                    .min_size(egui::vec2(check_btn_w, btn_h)),
                                            );
                                            if check_resp.clicked() {
                                                self.trigger_ocr_manifest_update_check(ctx);
                                            }
                                        });
                                        ui.end_row();

                                        render_settings_grid_label(
                                            ui,
                                            "OCRモデル",
                                            secondary_reading_fg,
                                        );
                                        ui.vertical(|ui| {
                                            ui.set_max_width(col2_w);
                                            ui.style_mut().spacing.item_spacing.y = 6.0;

                                            let catalog_entries = self.ocr_manifest.models.clone();
                                            let any_download_active =
                                                self.active_ocr_download.is_some();
                                            let mut start_dl_entry: Option<OcrModelCatalogEntry> =
                                                None;
                                            let mut cancel_dl_clicked = false;
                                            let mut switch_to_id: Option<String> = None;
                                            let mut delete_id: Option<String> = None;

                                            let subcard_fill = if dark {
                                                Color32::from_rgb(20, 25, 34)
                                            } else {
                                                Color32::from_rgb(248, 250, 252)
                                            };
                                            let subcard_stroke = Stroke::new(
                                                1.0_f32,
                                                if dark {
                                                    Color32::from_rgb(44, 52, 68)
                                                } else {
                                                    Color32::from_rgb(215, 223, 234)
                                                },
                                            );

                                            for entry in catalog_entries {
                                                let installed_opt = self
                                                    .installed_ocr_models
                                                    .iter()
                                                    .find(|m| m.config.id == entry.id)
                                                    .cloned();
                                                let is_compatible =
                                                    entry.is_supported_and_compatible();
                                                let is_active = installed_opt.is_some()
                                                    && entry.id == self.config.active_ocr_model_id;
                                                let has_update = installed_opt
                                                    .as_ref()
                                                    .is_some_and(|inst| {
                                                        is_compatible
                                                            && is_newer_version(
                                                                &entry.version,
                                                                &inst.config.version,
                                                            )
                                                    });

                                                let size_bytes = installed_opt
                                                    .as_ref()
                                                    .map(|inst| inst.total_bytes)
                                                    .unwrap_or_else(|| entry.total_approx_bytes());
                                                let size_mb =
                                                    size_bytes as f64 / (1024.0 * 1024.0);

                                                let (badge_text, badge_color) = if !is_compatible {
                                                    (
                                                        "非対応".to_string(),
                                                        Color32::from_rgb(148, 163, 184),
                                                    )
                                                } else if has_update {
                                                    (
                                                        format!("更新あり v{}", entry.version),
                                                        Color32::from_rgb(59, 130, 246),
                                                    )
                                                } else if is_active {
                                                    (
                                                        "使用中".to_string(),
                                                        Color32::from_rgb(34, 197, 94),
                                                    )
                                                } else if installed_opt.is_some() {
                                                    (
                                                        "導入済".to_string(),
                                                        Color32::from_rgb(16, 185, 129),
                                                    )
                                                } else {
                                                    (
                                                        "未導入".to_string(),
                                                        Color32::from_rgb(245, 158, 11),
                                                    )
                                                };

                                                let version_label =
                                                    if let Some(inst) = &installed_opt {
                                                        format!("v{}", inst.config.version)
                                                    } else {
                                                        format!("v{}", entry.version)
                                                    };

                                                ui.push_id(("ocr_catalog_row", &entry.id), |ui| {
                                                    egui::Frame::new()
                                                        .fill(subcard_fill)
                                                        .stroke(subcard_stroke)
                                                        .corner_radius(6.0)
                                                        .inner_margin(egui::Margin::symmetric(
                                                            10, 8,
                                                        ))
                                                        .show(ui, |ui| {
                                                            ui.set_width(
                                                                ui.available_width().max(120.0),
                                                            );
                                                            ui.style_mut().spacing.item_spacing.y =
                                                                4.0;

                                                            ui.horizontal_wrapped(|ui| {
                                                                ui.style_mut()
                                                                    .spacing
                                                                    .item_spacing
                                                                    .x = 6.0;
                                                                ui.label(
                                                                    RichText::new(
                                                                        &entry.display_name,
                                                                    )
                                                                    .size(12.5)
                                                                    .strong()
                                                                    .color(primary_reading_fg),
                                                                );
                                                                ui.label(
                                                                    RichText::new(format!(
                                                                        "{version_label} ({size_mb:.1} MB)"
                                                                    ))
                                                                    .size(11.5)
                                                                    .color(secondary_reading_fg),
                                                                );
                                                                ui.label(
                                                                    RichText::new(format!(
                                                                        "● {badge_text}"
                                                                    ))
                                                                    .size(11.5)
                                                                    .strong()
                                                                    .color(badge_color),
                                                                );
                                                            });

                                                            if !entry.description.is_empty() {
                                                                ui.label(
                                                                    RichText::new(
                                                                        &entry.description,
                                                                    )
                                                                    .size(11.0)
                                                                    .color(secondary_reading_fg),
                                                                );
                                                            }

                                                            let active_dl_info = self
                                                                .active_ocr_download
                                                                .as_ref()
                                                                .filter(|d| {
                                                                    d.model_id == entry.id
                                                                })
                                                                .map(
                                                                    ActiveOcrDownloadState::progress_bar_and_label,
                                                                );

                                                            if let Some((frac, prog_label)) =
                                                                active_dl_info
                                                            {
                                                                ui.add(
                                                                    egui::ProgressBar::new(frac)
                                                                        .desired_height(12.0)
                                                                        .corner_radius(4.0),
                                                                );
                                                                ui.horizontal_wrapped(|ui| {
                                                                    ui.style_mut()
                                                                        .spacing
                                                                        .item_spacing
                                                                        .x = 6.0;
                                                                    ui.spinner();
                                                                    ui.label(
                                                                        RichText::new(prog_label)
                                                                            .size(11.5)
                                                                            .monospace()
                                                                            .color(
                                                                                secondary_reading_fg,
                                                                            ),
                                                                    );
                                                                    if ui.button("中止").clicked()
                                                                    {
                                                                        cancel_dl_clicked = true;
                                                                    }
                                                                });
                                                            } else {
                                                                ui.horizontal_wrapped(|ui| {
                                                                    ui.style_mut()
                                                                        .spacing
                                                                        .item_spacing
                                                                        .x = 6.0;

                                                                    if installed_opt.is_none()
                                                                        && is_compatible
                                                                        && !entry.files.is_empty()
                                                                        && !entry.files[0]
                                                                            .url
                                                                            .is_empty()
                                                                        && ui
                                                                            .add_enabled(
                                                                                !any_download_active,
                                                                                egui::Button::new(
                                                                                    "ダウンロード",
                                                                                ),
                                                                            )
                                                                            .clicked()
                                                                    {
                                                                        start_dl_entry =
                                                                            Some(entry.clone());
                                                                    }

                                                                    if has_update
                                                                        && !entry.files.is_empty()
                                                                        && !entry.files[0]
                                                                            .url
                                                                            .is_empty()
                                                                        && ui
                                                                            .add_enabled(
                                                                                !any_download_active,
                                                                                egui::Button::new(
                                                                                    "更新",
                                                                                ),
                                                                            )
                                                                            .clicked()
                                                                    {
                                                                        start_dl_entry =
                                                                            Some(entry.clone());
                                                                    }

                                                                    if installed_opt.is_some()
                                                                        && is_compatible
                                                                        && !is_active
                                                                        && ui
                                                                            .button("切替")
                                                                            .clicked()
                                                                    {
                                                                        switch_to_id =
                                                                            Some(entry.id.clone());
                                                                    }

                                                                    if installed_opt.is_some() {
                                                                        let can_delete =
                                                                            !any_download_active
                                                                                && !(self
                                                                                    .ocr_in_flight
                                                                                    && is_active);
                                                                        if ui
                                                                            .add_enabled(
                                                                                can_delete,
                                                                                egui::Button::new(
                                                                                    "削除",
                                                                                ),
                                                                            )
                                                                            .clicked()
                                                                        {
                                                                            delete_id = Some(
                                                                                entry.id.clone(),
                                                                            );
                                                                        }
                                                                    }
                                                                });
                                                            }
                                                        });
                                                });
                                            }

                                            if let Some(entry) = start_dl_entry {
                                                self.start_ocr_model_download(ctx, entry);
                                            }
                                            if cancel_dl_clicked {
                                                self.cancel_active_ocr_model_download();
                                            }
                                            if let Some(id) = switch_to_id {
                                                let _ = self.select_active_ocr_model(&id);
                                            }
                                            if let Some(id) = delete_id {
                                                self.delete_ocr_model_by_id(&id);
                                            }

                                            ui.horizontal_wrapped(|ui| {
                                                if ui.button("配置先フォルダを開く").clicked() {
                                                    self.refresh_ocr_model_status();
                                                    match open_models_root_directory(
                                                        &self.ocr_models_dir,
                                                    ) {
                                                        Ok(dir) => {
                                                            self.set_status(
                                                                format!(
                                                                    "モデル配置先フォルダを開きました: {}",
                                                                    dir.display()
                                                                ),
                                                                false,
                                                            );
                                                        }
                                                        Err(err) => {
                                                            self.set_status(err, true);
                                                        }
                                                    }
                                                }
                                            });
                                        });
                                        ui.end_row();
                                    });
                            },
                        );
                        metrics.card_rects.push(card_tray_rect);

                        ui.add_space(12.0);

                        // Card 3: Azure API Credentials
                        let card2_rect = render_settings_section_card(
                            ui,
                            dark,
                            primary_reading_fg,
                            secondary_reading_fg,
                            "Azure API 認証設定 (Translator v3.0)",
                            Some("APIキーは config.json には一切書き込まれず、Windows資格情報マネージャー (DPAPI暗号化) にのみ保存されます。"),
                            |ui| {
                                ui.style_mut().spacing.item_spacing = egui::vec2(8.0, 8.0);
                                let card_avail_w = ui.available_width();
                                let col2_w = (card_avail_w
                                    - SETTINGS_LABEL_COL_WIDTH
                                    - SETTINGS_GRID_COL_GAP)
                                    .max(240.0);
                                let input_margin = egui::Margin::symmetric(8, 6);
                                let h_margin_sum = 16.0_f32;

                                egui::Grid::new("settings_azure_auth_grid")
                                    .num_columns(2)
                                    .spacing([SETTINGS_GRID_COL_GAP, SETTINGS_GRID_ROW_GAP])
                                    .show(ui, |ui| {
                                        render_settings_grid_label(
                                            ui,
                                            "エンドポイントURL",
                                            secondary_reading_fg,
                                        );
                                        let ep_resp = ui.add(
                                            egui::TextEdit::singleline(&mut self.endpoint_draft)
                                                .margin(input_margin)
                                                .desired_width((col2_w - h_margin_sum).max(120.0)),
                                        );
                                        let ep_outer_rect =
                                            ep_resp.rect.expand2(egui::vec2(8.0, 6.0));
                                        metrics.col2_left_x[2] = ep_outer_rect.min.x;
                                        metrics.endpoint_rect = ep_outer_rect;
                                        if ep_resp.lost_focus() {
                                            self.config.azure_endpoint =
                                                self.endpoint_draft.clone();
                                            self.save_config();
                                            self.endpoint_draft =
                                                self.config.azure_endpoint.clone();
                                        }
                                        ui.end_row();

                                        render_settings_grid_label(
                                            ui,
                                            "リージョン (Region)",
                                            secondary_reading_fg,
                                        );
                                        ui.vertical(|ui| {
                                            ui.style_mut().spacing.item_spacing.y = 4.0;
                                            let reg_resp = ui.add(
                                                egui::TextEdit::singleline(&mut self.region_draft)
                                                    .margin(input_margin)
                                                    .hint_text(
                                                        "例: japaneast (グローバルリソースは空欄可)",
                                                    )
                                                    .desired_width(
                                                        (col2_w - h_margin_sum).max(120.0),
                                                    ),
                                            );
                                            metrics.region_rect =
                                                reg_resp.rect.expand2(egui::vec2(8.0, 6.0));
                                            if reg_resp.lost_focus() {
                                                self.config.azure_region =
                                                    self.region_draft.clone();
                                                self.save_config();
                                                self.region_draft =
                                                    self.config.azure_region.clone();
                                            }
                                            ui.label(
                                                RichText::new(
                                                    "※ リージョン指定リソースでは必須、Global リソースでは省略可",
                                                )
                                                .size(11.5)
                                                .color(secondary_reading_fg),
                                            );
                                        });
                                        ui.end_row();

                                        render_settings_grid_label(
                                            ui,
                                            "保存状態",
                                            secondary_reading_fg,
                                        );
                                        if self.has_saved_api_key {
                                            ui.label(
                                                RichText::new(
                                                    "● Windows資格情報マネージャーに保存済み",
                                                )
                                                .color(Color32::from_rgb(34, 197, 94))
                                                .strong(),
                                            );
                                        } else {
                                            ui.label(
                                                RichText::new("▲ 未設定")
                                                    .color(Color32::from_rgb(245, 158, 11))
                                                    .strong(),
                                            );
                                        }
                                        ui.end_row();

                                        render_settings_grid_label(
                                            ui,
                                            "API キー",
                                            secondary_reading_fg,
                                        );
                                        ui.horizontal(|ui| {
                                            let row_gap = 8.0_f32;
                                            ui.style_mut().spacing.item_spacing.x = row_gap;
                                            let hint = if self.has_saved_api_key {
                                                "保存済み（更新する場合のみ新しいキーを入力）"
                                            } else {
                                                "Azure Translator サブスクリプションキーを入力"
                                            };
                                            let api_outer_w = (col2_w
                                                - SETTINGS_API_TOGGLE_BTN_WIDTH
                                                - row_gap)
                                                .max(160.0);
                                            let key_resp = ui.add(
                                                egui::TextEdit::singleline(
                                                    &mut self.api_key_draft,
                                                )
                                                .password(!self.show_api_key)
                                                .margin(input_margin)
                                                .hint_text(hint)
                                                .desired_width(
                                                    (api_outer_w - h_margin_sum).max(120.0),
                                                ),
                                            );
                                            let key_outer_h = key_resp
                                                .rect
                                                .expand2(egui::vec2(8.0, 6.0))
                                                .height();
                                            let toggle_txt = if self.show_api_key {
                                                "隠す"
                                            } else {
                                                "表示"
                                            };
                                            let toggle_resp = ui.add_sized(
                                                [
                                                    SETTINGS_API_TOGGLE_BTN_WIDTH,
                                                    key_outer_h.max(26.0),
                                                ],
                                                egui::Button::new(toggle_txt),
                                            );
                                            metrics.api_toggle_btn_rect = toggle_resp.rect;
                                            if toggle_resp.clicked() {
                                                self.show_api_key = !self.show_api_key;
                                            }
                                        });
                                        ui.end_row();
                                    });

                                ui.add_space(12.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.style_mut().spacing.item_spacing.x = 8.0;
                                    if ui
                                        .add_enabled(
                                            !self.api_key_draft.trim().is_empty(),
                                            egui::Button::new("キーを保存"),
                                        )
                                        .clicked()
                                    {
                                        self.config.azure_endpoint = self.endpoint_draft.clone();
                                        self.config.azure_region = self.region_draft.clone();
                                        self.save_config();
                                        self.endpoint_draft = self.config.azure_endpoint.clone();
                                        self.region_draft = self.config.azure_region.clone();

                                        match self.cred_store.set_api_key(&self.api_key_draft) {
                                            Ok(()) => {
                                                self.api_key_draft.clear();
                                                self.show_api_key = false;
                                                self.has_saved_api_key = true;
                                                self.set_status(
                                                    "APIキーをWindows資格情報マネージャーに保存しました。",
                                                    false,
                                                );
                                            }
                                            Err(err) => {
                                                self.set_status(err, true);
                                            }
                                        }
                                    }

                                    let testing = self.active_conn_test_id.is_some();
                                    let can_test = !testing
                                        && (self.has_saved_api_key
                                            || !self.api_key_draft.trim().is_empty());
                                    if ui
                                        .add_enabled(
                                            can_test,
                                            egui::Button::new("接続テスト (0文字消費)"),
                                        )
                                        .clicked()
                                    {
                                        self.start_connection_test(ctx);
                                    }
                                    if testing {
                                        ui.spinner();
                                    }

                                    if ui
                                        .add_enabled(
                                            self.has_saved_api_key,
                                            egui::Button::new("保存済みキーを削除"),
                                        )
                                        .clicked()
                                    {
                                        match self.cred_store.delete_api_key() {
                                            Ok(()) => {
                                                self.has_saved_api_key = false;
                                                self.api_key_draft.clear();
                                                self.set_status(
                                                    "Windows資格情報マネージャーから保存済みキーを削除しました。",
                                                    false,
                                                );
                                            }
                                            Err(err) => {
                                                self.set_status(err, true);
                                            }
                                        }
                                    }
                                });
                            },
                        );
                        metrics.card_rects.push(card2_rect);

                        ui.add_space(12.0);

                        // Card 3: Monthly F0 Quota Management
                        let card3_rect = render_settings_section_card(
                            ui,
                            dark,
                            primary_reading_fg,
                            secondary_reading_fg,
                            "月間 F0 無料枠クォータ管理 (UTC月次自動リセット)",
                            None,
                            |ui| {
                                ui.style_mut().spacing.item_spacing = egui::vec2(8.0, 9.0);
                                let usage = self.current_quota_usage().clone();
                                let pct = usage.usage_percentage();

                                ui.horizontal_wrapped(|ui| {
                                    ui.style_mut().spacing.item_spacing.x = 6.0;
                                    ui.label(
                                        RichText::new("対象期間:")
                                            .size(12.0)
                                            .color(secondary_reading_fg),
                                    );
                                    ui.label(
                                        RichText::new(format!("{} (UTC)", usage.period_utc_ym))
                                            .size(12.5)
                                            .strong()
                                            .color(primary_reading_fg),
                                    );
                                    ui.label(
                                        RichText::new("  |  累積文字数:")
                                            .size(12.0)
                                            .color(secondary_reading_fg),
                                    );
                                    ui.label(
                                        RichText::new(format!(
                                            "{} / {} 文字 ({:.2}%)",
                                            format_chars_with_commas(usage.used_chars),
                                            format_chars_with_commas(usage.monthly_limit_chars),
                                            pct
                                        ))
                                        .size(12.5)
                                        .strong()
                                        .color(primary_reading_fg),
                                    );
                                    ui.label(
                                        RichText::new("  |  課金対象リクエスト数:")
                                            .size(12.0)
                                            .color(secondary_reading_fg),
                                    );
                                    ui.label(
                                        RichText::new(format!(
                                            "{} 回",
                                            format_chars_with_commas(usage.request_count)
                                        ))
                                        .size(12.5)
                                        .strong()
                                        .color(primary_reading_fg),
                                    );
                                });

                                ui.add_space(2.0);
                                ui.add(
                                    egui::ProgressBar::new((pct as f32 / 100.0).clamp(0.0, 1.0))
                                        .desired_height(18.0)
                                        .corner_radius(5.0)
                                        .show_percentage(),
                                );
                                ui.add_space(2.0);

                                if ui
                                    .checkbox(
                                        &mut self.config.local_quota_hard_guard,
                                        "ローカル集計が200万文字に達したら送信をブロック",
                                    )
                                    .changed()
                                {
                                    self.save_config();
                                }

                                ui.add_space(2.0);
                                egui::Grid::new("settings_quota_override_grid")
                                    .num_columns(2)
                                    .spacing([SETTINGS_GRID_COL_GAP, SETTINGS_GRID_ROW_GAP])
                                    .show(ui, |ui| {
                                        render_settings_grid_label(
                                            ui,
                                            "Portal実績値で手動補正",
                                            secondary_reading_fg,
                                        );
                                        let override_row = ui.horizontal_wrapped(|ui| {
                                            ui.style_mut().spacing.item_spacing.x = 8.0;
                                            ui.add(
                                                egui::TextEdit::singleline(
                                                    &mut self.manual_quota_draft,
                                                )
                                                .margin(egui::Margin::symmetric(8, 6))
                                                .desired_width(110.0 - 16.0)
                                                .hint_text("例: 45000"),
                                            );
                                            if ui.button("現在値を補正").clicked() {
                                                let cleaned =
                                                    self.manual_quota_draft.trim().replace(',', "");
                                                match cleaned.parse::<u64>() {
                                                    Ok(chars) => {
                                                        let now = Utc::now();
                                                        if let Some(qs) = &mut self.quota_store {
                                                            if let Err(err) =
                                                                qs.set_manual_usage(chars, now)
                                                            {
                                                                self.set_status(err, true);
                                                            } else {
                                                                self.set_status(
                                                                    format!(
                                                                        "今月の使用文字数を {} 文字に補正しました。",
                                                                        format_chars_with_commas(
                                                                            chars
                                                                        )
                                                                    ),
                                                                    false,
                                                                );
                                                            }
                                                        } else {
                                                            self.fallback_quota
                                                                .set_manual_usage(chars, now);
                                                            self.set_status(
                                                                format!(
                                                                    "今月の使用文字数を {} 文字に補正しました。",
                                                                    format_chars_with_commas(chars)
                                                                ),
                                                                false,
                                                            );
                                                        }
                                                        self.manual_quota_draft =
                                                            chars.to_string();
                                                    }
                                                    Err(_) => {
                                                        self.set_status(
                                                            "手動補正値には0以上の整数を入力してください。",
                                                            true,
                                                        );
                                                    }
                                                }
                                            }

                                            if !self.confirm_quota_reset {
                                                if ui.button("0にリセット").clicked() {
                                                    self.confirm_quota_reset = true;
                                                }
                                            } else {
                                                if ui
                                                    .button(
                                                        RichText::new("本当に0にリセットする")
                                                            .color(Color32::from_rgb(239, 68, 68))
                                                            .strong(),
                                                    )
                                                    .clicked()
                                                {
                                                    let now = Utc::now();
                                                    if let Some(qs) = &mut self.quota_store {
                                                        if let Err(err) = qs.reset_usage(now) {
                                                            self.set_status(err, true);
                                                        } else {
                                                            self.set_status(
                                                                "今月のローカル消費文字数を 0 文字にリセットしました。",
                                                                false,
                                                            );
                                                        }
                                                    } else {
                                                        self.fallback_quota.reset_usage(now);
                                                        self.set_status(
                                                            "今月のローカル消費文字数を 0 文字にリセットしました。",
                                                            false,
                                                        );
                                                    }
                                                    self.manual_quota_draft = "0".to_string();
                                                    self.confirm_quota_reset = false;
                                                }
                                                if ui.button("キャンセル").clicked() {
                                                    self.confirm_quota_reset = false;
                                                }
                                            }
                                        });
                                        metrics.col2_left_x[3] = override_row.response.rect.min.x;
                                        ui.end_row();
                                    });
                            },
                        );
                        metrics.card_rects.push(card3_rect);
                    });
                });
        });

        metrics
    }
}

#[derive(Debug, Clone)]
struct SettingsModalLayoutMetrics {
    card_rects: Vec<Rect>,
    col2_left_x: [f32; 4],
    endpoint_rect: Rect,
    region_rect: Rect,
    api_toggle_btn_rect: Rect,
    font_slider_rect: Rect,
}

impl Default for SettingsModalLayoutMetrics {
    fn default() -> Self {
        Self {
            card_rects: Vec::new(),
            col2_left_x: [0.0; 4],
            endpoint_rect: Rect::NOTHING,
            region_rect: Rect::NOTHING,
            api_toggle_btn_rect: Rect::NOTHING,
            font_slider_rect: Rect::NOTHING,
        }
    }
}

fn render_settings_section_card(
    ui: &mut Ui,
    dark: bool,
    primary_reading_fg: Color32,
    secondary_reading_fg: Color32,
    title: &str,
    subtitle: Option<&str>,
    add_body: impl FnOnce(&mut Ui),
) -> Rect {
    let (card_fill, card_stroke) = if dark {
        (
            Color32::from_rgb(26, 31, 41),
            Stroke::new(1.0_f32, Color32::from_rgb(48, 56, 72)),
        )
    } else {
        (
            Color32::from_rgb(255, 255, 255),
            Stroke::new(1.0_f32, Color32::from_rgb(203, 213, 225)),
        )
    };

    let resp = egui::Frame::new()
        .fill(card_fill)
        .stroke(card_stroke)
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(16, 14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.scope(|ui| {
                ui.style_mut().spacing.item_spacing.y = 0.0;
                ui.label(
                    RichText::new(title)
                        .size(14.0)
                        .strong()
                        .color(primary_reading_fg),
                );
                if let Some(desc) = subtitle {
                    ui.add_space(3.0);
                    ui.label(RichText::new(desc).size(11.5).color(secondary_reading_fg));
                }
                ui.add_space(6.0);
                paint_subtle_card_divider(ui, dark);
                ui.add_space(10.0);
            });
            add_body(ui);
        });

    resp.response.rect
}

fn render_settings_grid_label(ui: &mut Ui, label: &str, secondary_reading_fg: Color32) {
    ui.allocate_ui_with_layout(
        egui::vec2(SETTINGS_LABEL_COL_WIDTH, 26.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.set_min_width(SETTINGS_LABEL_COL_WIDTH);
            ui.set_max_width(SETTINGS_LABEL_COL_WIDTH);
            ui.label(RichText::new(label).size(12.5).color(secondary_reading_fg));
        },
    );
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

        if self.recording_hotkey.is_some() {
            ctx.input_mut(|i| {
                self.handle_hotkey_recording_input(&mut i.events);
            });
        } else if !self.show_settings_modal && !egui::DragAndDrop::has_any_payload(ctx) {
            if self.pending_replace_entry_id.is_some()
                && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape))
            {
                self.pending_replace_entry_id = None;
                self.set_status("ロウの差し替え待機を解除しました。", false);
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
                    RichText::new(format!(
                        "F0 月次消費 ({} UTC): {} / 2,000,000 文字 ({:.2}%)",
                        usage.period_utc_ym,
                        format_chars_with_commas(usage.used_chars),
                        pct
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

#[allow(clippy::too_many_arguments)]
fn render_sentence_card(
    ui: &mut Ui,
    ctx: &egui::Context,
    card: &SentenceCard,
    scope_entry_id: Option<HistoryEntryId>,
    hide_source_text: bool,
    dark: bool,
    card_copied: bool,
    font_size: f32,
    pointer_pos: Option<Pos2>,
    latched_context_words: &mut HashMap<(Option<HistoryEntryId>, usize), String>,
    new_copy_feedback: &mut Option<CopyTargetId>,
    deferred_action: &mut Option<DeferredUiAction>,
    copy_status: &mut Option<String>,
) -> egui::Response {
    let card_key = (scope_entry_id, card.index);
    let card_id_salt = match scope_entry_id {
        Some(entry_id) => ("history_sentence_card", entry_id, card.index),
        None => ("sentence_card", 0_u64, card.index),
    };

    ui.push_id(card_id_salt, |ui| {
        let card_stroke = Stroke::new(1.0_f32, ui.visuals().widgets.noninteractive.bg_stroke.color);
        let card_fill = if dark {
            Color32::from_rgb(24, 28, 36)
        } else {
            Color32::from_rgb(248, 250, 252)
        };

        // Keep the outer Frame strictly non-clickable (Sense::hover()) so its post-children
        // WidgetRect never occludes copy_icon_button or steals clicks from selectable labels.
        let inner = egui::Frame::new()
            .fill(card_fill)
            .stroke(card_stroke)
            .corner_radius(6.0)
            .inner_margin(10.0)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());

                let copy_resp = ui
                    .horizontal(|ui| {
                        let idx_resp = ui.label(
                            RichText::new(format!("#{}", card.index + 1))
                                .size(11.5)
                                .color(ui.visuals().weak_text_color()),
                        );

                        let (copy_btn_resp, header_gap_resp) = ui
                            .with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let tip = if card_copied {
                                    "コピーしました"
                                } else {
                                    "この文の訳文をコピー"
                                };
                                let btn_resp = copy_icon_button(ui, dark, card_copied, tip);
                                if btn_resp.clicked() {
                                    ctx.copy_text(card.translated_text.clone());
                                    *new_copy_feedback = Some(match scope_entry_id {
                                        Some(entry_id) => {
                                            CopyTargetId::HistorySentenceCard(entry_id, card.index)
                                        }
                                        None => CopyTargetId::SentenceCard(card.index),
                                    });
                                    *copy_status = Some(format!(
                                        "#{} の訳文をコピーしました。",
                                        card.index + 1
                                    ));
                                }

                                let rem_w = ui.available_width();
                                let gap_resp = if rem_w > 1.0 {
                                    Some(
                                        ui.allocate_exact_size(
                                            egui::vec2(rem_w, crate::icons::COPY_ICON_BTN_SIZE.y),
                                            Sense::hover(),
                                        )
                                        .1,
                                    )
                                } else {
                                    None
                                };
                                (btn_resp, gap_resp)
                            })
                            .inner;

                        for header_part in [Some(idx_resp), header_gap_resp].into_iter().flatten() {
                            let header_hit = header_part.interact(Sense::click());
                            if header_hit.secondary_clicked() {
                                latched_context_words.remove(&card_key);
                            }
                            header_hit.context_menu(|ui| {
                                render_card_context_menu(
                                    ui,
                                    ctx,
                                    card,
                                    None,
                                    deferred_action,
                                    copy_status,
                                );
                            });
                        }

                        copy_btn_resp
                    })
                    .inner;

                ui.add_space(2.0);

                let (_, primary_reading_fg, secondary_reading_fg) = reading_palette(dark);
                let mut src_resp_and_galley = None;
                if !hide_source_text {
                    src_resp_and_galley = Some(render_selectable_sentence_label(
                        ui,
                        &card.source_text,
                        secondary_reading_fg,
                        font_size,
                    ));
                    ui.add_space(4.0);
                }

                let (trans_resp, trans_galley) = render_selectable_sentence_label(
                    ui,
                    &card.translated_text,
                    primary_reading_fg,
                    font_size + 0.5,
                );

                if let Some((ref src_resp, ref src_galley)) = src_resp_and_galley
                    && src_resp.secondary_clicked()
                {
                    if let Some(word) = char_index_at_pointer(
                        &card.source_text,
                        src_galley,
                        src_resp.rect,
                        pointer_pos,
                    )
                    .and_then(|ch_idx| extract_word_at_char(&card.source_text, ch_idx))
                    {
                        latched_context_words.insert(card_key, word);
                    } else {
                        latched_context_words.remove(&card_key);
                    }
                } else if trans_resp.secondary_clicked() {
                    if let Some(word) = char_index_at_pointer(
                        &card.translated_text,
                        &trans_galley,
                        trans_resp.rect,
                        pointer_pos,
                    )
                    .and_then(|ch_idx| extract_word_at_char(&card.translated_text, ch_idx))
                    {
                        latched_context_words.insert(card_key, word);
                    } else {
                        latched_context_words.remove(&card_key);
                    }
                }

                let latched_word = latched_context_words.get(&card_key).cloned();

                if let Some((src_resp, _)) = src_resp_and_galley {
                    src_resp.context_menu(|ui| {
                        render_card_context_menu(
                            ui,
                            ctx,
                            card,
                            latched_word.as_deref(),
                            deferred_action,
                            copy_status,
                        );
                    });
                }
                trans_resp.context_menu(|ui| {
                    render_card_context_menu(
                        ui,
                        ctx,
                        card,
                        latched_word.as_deref(),
                        deferred_action,
                        copy_status,
                    );
                });

                copy_resp
            });

        ui.add_space(8.0);
        inner.inner
    })
    .inner
}

#[allow(clippy::too_many_arguments)]
fn render_ocr_only_card(
    ui: &mut Ui,
    ctx: &egui::Context,
    extracted_text: &str,
    source_label: &str,
    scope_entry_id: Option<HistoryEntryId>,
    dark: bool,
    card_copied: bool,
    font_size: f32,
    new_copy_feedback: &mut Option<CopyTargetId>,
    deferred_action: &mut Option<DeferredUiAction>,
    copy_status: &mut Option<String>,
) -> egui::Response {
    let id_salt = ("ocr_only_card", scope_entry_id.unwrap_or(0));
    ui.push_id(id_salt, |ui| {
        let card_stroke = Stroke::new(1.0_f32, ui.visuals().widgets.noninteractive.bg_stroke.color);
        let card_fill = if dark {
            Color32::from_rgb(24, 28, 36)
        } else {
            Color32::from_rgb(248, 250, 252)
        };
        let (_, primary_reading_fg, secondary_reading_fg) = reading_palette(dark);

        let inner = egui::Frame::new()
            .fill(card_fill)
            .stroke(card_stroke)
            .corner_radius(6.0)
            .inner_margin(10.0)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let copy_resp = ui
                    .horizontal(|ui| {
                        ui.label(
                            RichText::new("OCR抽出")
                                .size(11.5)
                                .strong()
                                .color(secondary_reading_fg),
                        );
                        if !source_label.is_empty() {
                            ui.label(
                                RichText::new(format!("[{source_label}]"))
                                    .size(11.0)
                                    .color(ui.visuals().weak_text_color()),
                            );
                        }

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let tip = if card_copied {
                                "コピーしました"
                            } else {
                                "このOCR抽出テキストをコピー"
                            };
                            let btn_resp = copy_icon_button(ui, dark, card_copied, tip);
                            if btn_resp.clicked() {
                                ctx.copy_text(extracted_text.to_string());
                                *new_copy_feedback = Some(match scope_entry_id {
                                    Some(entry_id) => CopyTargetId::HistoryEntry(entry_id),
                                    None => CopyTargetId::OcrOnlyCard,
                                });
                                *copy_status =
                                    Some("OCR抽出テキストをコピーしました。".to_string());
                            }
                            btn_resp
                        })
                        .inner
                    })
                    .inner;

                ui.add_space(4.0);
                let (text_resp, _) = render_selectable_sentence_label(
                    ui,
                    extracted_text,
                    primary_reading_fg,
                    font_size + 0.5,
                );
                text_resp.context_menu(|ui| {
                    if ui.button("抽出テキストをコピー").clicked() {
                        ctx.copy_text(extracted_text.to_string());
                        *copy_status = Some("OCR抽出テキストをコピーしました。".to_string());
                        ui.close_menu();
                    }
                    if ui.button("このテキストを入力欄へセット").clicked() {
                        *deferred_action =
                            Some(DeferredUiAction::SetInputText(extracted_text.to_string()));
                        ui.close_menu();
                    }
                });

                copy_resp
            });

        ui.add_space(8.0);
        inner.inner
    })
    .inner
}

#[allow(clippy::too_many_arguments)]
fn render_dictionary_summary_card(
    ui: &mut Ui,
    ctx: &egui::Context,
    entry: &HistoryEntry,
    source_lang_badge: &str,
    target_lang: &str,
    headword: &str,
    groups: &[DictionarySummaryGroup],
    dark: bool,
    card_copied: bool,
    font_size: f32,
    new_copy_feedback: &mut Option<CopyTargetId>,
    copy_status: &mut Option<String>,
) -> egui::Response {
    ui.push_id(("dict_summary_card", entry.id), |ui| {
        let card_stroke = Stroke::new(1.0_f32, ui.visuals().widgets.noninteractive.bg_stroke.color);
        let card_fill = if dark {
            Color32::from_rgb(24, 28, 36)
        } else {
            Color32::from_rgb(248, 250, 252)
        };
        let (_, primary_reading_fg, secondary_reading_fg) = reading_palette(dark);

        let inner = egui::Frame::new()
            .fill(card_fill)
            .stroke(card_stroke)
            .corner_radius(6.0)
            .inner_margin(10.0)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let copy_resp = ui
                    .horizontal(|ui| {
                        ui.label(
                            RichText::new("辞書")
                                .size(11.5)
                                .strong()
                                .color(secondary_reading_fg),
                        );
                        ui.label(
                            RichText::new(format!(
                                "[{} → {}]",
                                source_lang_badge.to_ascii_uppercase(),
                                target_lang.to_ascii_uppercase()
                            ))
                            .size(11.0)
                            .monospace()
                            .color(ui.visuals().weak_text_color()),
                        );
                        ui.add(
                            egui::Label::new(
                                RichText::new(headword)
                                    .strong()
                                    .size(font_size + 1.0)
                                    .color(primary_reading_fg),
                            )
                            .selectable(true),
                        );

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let tip = if card_copied {
                                "コピーしました"
                            } else {
                                "この辞書要約をコピー"
                            };
                            let btn_resp = copy_icon_button(ui, dark, card_copied, tip);
                            if btn_resp.clicked() {
                                ctx.copy_text(format_entry_primary_text(entry));
                                *new_copy_feedback = Some(CopyTargetId::HistoryEntry(entry.id));
                                *copy_status =
                                    Some(format!("「{headword}」の辞書要約をコピーしました。"));
                            }
                            btn_resp
                        })
                        .inner
                    })
                    .inner;

                ui.add_space(4.0);
                if groups.is_empty() {
                    ui.small("辞書に登録がありません");
                } else {
                    for (g_idx, group) in groups.iter().enumerate() {
                        ui.horizontal_wrapped(|ui| {
                            if !group.pos_label.is_empty() {
                                ui.label(
                                    RichText::new(format!("[{}]", group.pos_label))
                                        .size(11.5)
                                        .monospace()
                                        .color(ui.visuals().weak_text_color()),
                                );
                            }
                            ui.add(
                                egui::Label::new(
                                    RichText::new(group.terms.join(", "))
                                        .size(font_size)
                                        .color(primary_reading_fg),
                                )
                                .selectable(true),
                            );
                        });
                        if g_idx + 1 < groups.len() {
                            ui.add_space(2.0);
                        }
                    }
                }

                copy_resp
            });

        ui.add_space(8.0);
        inner.inner
    })
    .inner
}

struct EditableHistoryRowInfo {
    outer_rect: Rect,
    #[cfg(test)]
    grip_rect: Rect,
    #[cfg(test)]
    redo_rect: Rect,
    #[cfg(test)]
    delete_rect: Rect,
}

#[allow(clippy::too_many_arguments)]
fn render_editable_history_entry_row(
    ui: &mut Ui,
    ctx: &egui::Context,
    entry: &HistoryEntry,
    hide_source_text: bool,
    dark: bool,
    font_size: f32,
    is_armed: bool,
    is_dragged: bool,
    redo_entry_target: &mut Option<HistoryEntryId>,
    delete_entry_target: &mut Option<HistoryEntryId>,
) -> EditableHistoryRowInfo {
    let (_, primary_reading_fg, secondary_reading_fg) = reading_palette(dark);
    let (card_fill, card_stroke) = if is_armed {
        if dark {
            (
                Color32::from_rgb(38, 33, 22),
                Stroke::new(1.8_f32, Color32::from_rgb(245, 158, 11)),
            )
        } else {
            (
                Color32::from_rgb(255, 251, 235),
                Stroke::new(1.8_f32, Color32::from_rgb(217, 119, 6)),
            )
        }
    } else if is_dragged {
        if dark {
            (
                Color32::from_rgba_unmultiplied(18, 22, 30, 64),
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(96, 165, 250, 58)),
            )
        } else {
            (
                Color32::from_rgba_unmultiplied(226, 232, 240, 76),
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(37, 99, 235, 58)),
            )
        }
    } else {
        let base_fill = if dark {
            Color32::from_rgb(24, 28, 36)
        } else {
            Color32::from_rgb(248, 250, 252)
        };
        (
            base_fill,
            Stroke::new(1.0_f32, ui.visuals().widgets.noninteractive.bg_stroke.color),
        )
    };

    #[cfg(test)]
    let mut grip_rect = Rect::NOTHING;
    #[cfg(test)]
    let mut redo_rect = Rect::NOTHING;
    #[cfg(test)]
    let mut delete_rect = Rect::NOTHING;

    let frame_resp = ui
        .scope(|ui| {
            if is_dragged {
                ui.multiply_opacity(0.32);
            }
            egui::Frame::new()
                .fill(card_fill)
                .stroke(card_stroke)
                .corner_radius(8.0)
                .inner_margin(8.0)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.style_mut().spacing.item_spacing.x = 5.0;
                        let grip_resp =
                            history_drag_grip_handle(ui, dark, "ドラッグして順番を入れ替え");
                        #[cfg(test)]
                        {
                            grip_rect = grip_resp.rect;
                        }
                        if grip_resp.drag_started()
                            || (grip_resp.dragged() && ctx.input(|i| i.pointer.primary_down()))
                        {
                            egui::DragAndDrop::set_payload(ctx, DraggedHistoryRow(entry.id));
                        }

                        match &entry.kind {
                            HistoryEntryKind::Translation {
                                source_lang_badge,
                                target_lang,
                                cards,
                                fallback_from_dictionary,
                            } => {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(format!(
                                            "対訳 [{} → {} / {}文]",
                                            source_lang_badge.to_ascii_uppercase(),
                                            target_lang.to_ascii_uppercase(),
                                            cards.len()
                                        ))
                                        .size(11.5)
                                        .monospace()
                                        .color(secondary_reading_fg),
                                    )
                                    .selectable(false),
                                );
                                if *fallback_from_dictionary && !is_armed {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new("(辞書→対訳)")
                                                .size(10.5)
                                                .color(ui.visuals().weak_text_color()),
                                        )
                                        .selectable(false),
                                    );
                                }
                            }
                            HistoryEntryKind::OcrOnly { source_label, .. } => {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new("OCR抽出")
                                            .size(11.5)
                                            .strong()
                                            .color(secondary_reading_fg),
                                    )
                                    .selectable(false),
                                );
                                if !source_label.is_empty() && !is_armed {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(format!("[{source_label}]"))
                                                .size(10.5)
                                                .color(ui.visuals().weak_text_color()),
                                        )
                                        .selectable(false),
                                    );
                                }
                            }
                            HistoryEntryKind::DictionarySummary {
                                source_lang_badge,
                                target_lang,
                                ..
                            } => {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(format!(
                                            "辞書 [{} → {}]",
                                            source_lang_badge.to_ascii_uppercase(),
                                            target_lang.to_ascii_uppercase()
                                        ))
                                        .size(11.5)
                                        .monospace()
                                        .color(secondary_reading_fg),
                                    )
                                    .selectable(false),
                                );
                            }
                        }

                        if is_armed {
                            let badge_fg = if dark {
                                Color32::from_rgb(253, 224, 71)
                            } else {
                                Color32::from_rgb(180, 83, 9)
                            };
                            let badge_bg = if dark {
                                Color32::from_rgba_unmultiplied(245, 158, 11, 44)
                            } else {
                                Color32::from_rgba_unmultiplied(245, 158, 11, 28)
                            };
                            egui::Frame::new()
                                .fill(badge_bg)
                                .corner_radius(4.0)
                                .inner_margin(egui::Margin::symmetric(5, 2))
                                .show(ui, |ui| {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new("差し替え待機中")
                                                .size(10.5)
                                                .strong()
                                                .color(badge_fg),
                                        )
                                        .selectable(false),
                                    );
                                });
                        }

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.style_mut().spacing.item_spacing.x = 4.0;
                            let del_resp =
                                history_delete_icon_button(ui, dark, "このロウを削除");
                            #[cfg(test)]
                            {
                                delete_rect = del_resp.rect;
                            }
                            if del_resp.clicked() {
                                *delete_entry_target = Some(entry.id);
                            }

                            let redo_resp = history_redo_icon_button(
                                ui,
                                dark,
                                is_armed,
                                "やり直し（原文を入力欄へ戻す／再OCRで上書き）",
                            );
                            #[cfg(test)]
                            {
                                redo_rect = redo_resp.rect;
                            }
                            if redo_resp.clicked() {
                                *redo_entry_target = Some(entry.id);
                            }
                        });
                    });

                    ui.add_space(4.0);
                    paint_subtle_card_divider(ui, dark);
                    ui.add_space(5.0);

                    match &entry.kind {
                        HistoryEntryKind::Translation { cards, .. } => {
                            for (c_idx, card) in cards.iter().enumerate() {
                                if cards.len() > 1 {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(format!("#{}", card.index + 1))
                                                .size(11.0)
                                                .color(ui.visuals().weak_text_color()),
                                        )
                                        .selectable(false),
                                    );
                                    ui.add_space(1.5);
                                }
                                if !hide_source_text {
                                    let _ = render_sentence_label(
                                        ui,
                                        &card.source_text,
                                        secondary_reading_fg,
                                        font_size,
                                        false,
                                    );
                                    ui.add_space(3.0);
                                }
                                let _ = render_sentence_label(
                                    ui,
                                    &card.translated_text,
                                    primary_reading_fg,
                                    font_size + 0.5,
                                    false,
                                );
                                if c_idx + 1 < cards.len() {
                                    ui.add_space(5.0);
                                    paint_subtle_card_divider(ui, dark);
                                    ui.add_space(5.0);
                                }
                            }
                        }

                        HistoryEntryKind::OcrOnly { extracted_text, .. } => {
                            let _ = render_sentence_label(
                                ui,
                                extracted_text,
                                primary_reading_fg,
                                font_size + 0.5,
                                false,
                            );
                        }

                        HistoryEntryKind::DictionarySummary {
                            headword, groups, ..
                        } => {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(headword)
                                        .strong()
                                        .size(font_size + 1.0)
                                        .color(primary_reading_fg),
                                )
                                .selectable(false),
                            );
                            ui.add_space(3.0);
                            if groups.is_empty() {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new("辞書に登録がありません")
                                            .size(11.5)
                                            .color(ui.visuals().weak_text_color()),
                                    )
                                    .selectable(false),
                                );
                            } else {
                                for (g_idx, group) in groups.iter().enumerate() {
                                    ui.horizontal_wrapped(|ui| {
                                        if !group.pos_label.is_empty() {
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(format!("[{}]", group.pos_label))
                                                        .size(11.5)
                                                        .monospace()
                                                        .color(ui.visuals().weak_text_color()),
                                                )
                                                .selectable(false),
                                            );
                                        }
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(group.terms.join(", "))
                                                    .size(font_size)
                                                    .color(primary_reading_fg),
                                            )
                                            .selectable(false),
                                        );
                                    });
                                    if g_idx + 1 < groups.len() {
                                        ui.add_space(2.0);
                                    }
                                }
                            }
                        }
                    }
                })
                .response
                .rect
        })
        .inner;

    if is_dragged && ui.is_rect_visible(frame_resp) {
        let dash_color = if dark {
            Color32::from_rgba_unmultiplied(148, 163, 184, 96)
        } else {
            Color32::from_rgba_unmultiplied(100, 116, 139, 96)
        };
        paint_dashed_placeholder_outline(ui.painter(), frame_resp.shrink(0.5), dash_color);
    }

    ui.add_space(8.0);

    EditableHistoryRowInfo {
        outer_rect: frame_resp,
        #[cfg(test)]
        grip_rect,
        #[cfg(test)]
        redo_rect,
        #[cfg(test)]
        delete_rect,
    }
}

fn paint_dashed_placeholder_outline(painter: &egui::Painter, rect: Rect, color: Color32) {
    let inset = 6.0_f32;
    let dash = 5.0_f32;
    let gap = 4.0_f32;
    let stroke = Stroke::new(1.1_f32, color);

    let mut x = rect.min.x + inset;
    let x_end = (rect.max.x - inset).max(x);
    while x < x_end {
        let x2 = (x + dash).min(x_end);
        painter.line_segment([Pos2::new(x, rect.min.y), Pos2::new(x2, rect.min.y)], stroke);
        painter.line_segment([Pos2::new(x, rect.max.y), Pos2::new(x2, rect.max.y)], stroke);
        x += dash + gap;
    }

    let mut y = rect.min.y + inset;
    let y_end = (rect.max.y - inset).max(y);
    while y < y_end {
        let y2 = (y + dash).min(y_end);
        painter.line_segment([Pos2::new(rect.min.x, y), Pos2::new(rect.min.x, y2)], stroke);
        painter.line_segment([Pos2::new(rect.max.x, y), Pos2::new(rect.max.x, y2)], stroke);
        y += dash + gap;
    }
}

fn render_floating_drag_ghost_card(
    ctx: &egui::Context,
    entry: &HistoryEntry,
    anchor: Option<(HistoryEntryId, Vec2, f32)>,
    pointer_pos: Pos2,
    dark: bool,
    font_size: f32,
) -> Rect {
    let (grab_offset, raw_width) = match anchor {
        Some((id, offset, width)) if id == entry.id => (offset, width),
        _ => (egui::vec2(14.0, 18.0), 320.0),
    };
    let ghost_width = raw_width.max(160.0);
    let screen = ctx.screen_rect();
    let max_x = (screen.max.x - ghost_width - 4.0).max(screen.min.x + 4.0);
    let ghost_pos = Pos2::new(
        (pointer_pos.x - grab_offset.x).clamp(screen.min.x + 4.0, max_x),
        pointer_pos.y - grab_offset.y,
    );

    let (_, primary_reading_fg, secondary_reading_fg) = reading_palette(dark);
    let (ghost_fill, ghost_stroke) = if dark {
        (
            Color32::from_rgba_unmultiplied(34, 39, 49, 206),
            Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(96, 165, 250, 215)),
        )
    } else {
        (
            Color32::from_rgba_unmultiplied(255, 255, 255, 212),
            Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(37, 99, 235, 215)),
        )
    };
    let ghost_shadow = egui::Shadow {
        offset: [0, 6],
        blur: 16,
        spread: 0,
        color: Color32::from_black_alpha(72),
    };

    let badge_label = match &entry.kind {
        HistoryEntryKind::Translation {
            source_lang_badge,
            target_lang,
            cards,
            ..
        } => format!(
            "対訳 [{} → {} / {}文]",
            source_lang_badge.to_ascii_uppercase(),
            target_lang.to_ascii_uppercase(),
            cards.len()
        ),
        HistoryEntryKind::OcrOnly { source_label, .. } => {
            if source_label.is_empty() {
                "OCR抽出".to_string()
            } else {
                format!("OCR抽出 [{source_label}]")
            }
        }
        HistoryEntryKind::DictionarySummary {
            source_lang_badge,
            target_lang,
            ..
        } => format!(
            "辞書 [{} → {}]",
            source_lang_badge.to_ascii_uppercase(),
            target_lang.to_ascii_uppercase()
        ),
    };

    let ghost_frame = egui::Frame::new()
        .fill(ghost_fill)
        .stroke(ghost_stroke)
        .corner_radius(8.0)
        .inner_margin(egui::Margin::symmetric(10, 8))
        .shadow(ghost_shadow);
    let inner_width = (ghost_width - ghost_frame.total_margin().sum().x).max(120.0);
    let preview_text = format_entry_ghost_preview_text(entry);

    egui::Area::new(Id::new("history_dnd_floating_ghost_card"))
        .order(egui::Order::Tooltip)
        .interactable(false)
        .fixed_pos(ghost_pos)
        .show(ctx, |ui| {
            ghost_frame.show(ui, |ui| {
                    ui.set_min_width(inner_width);
                    ui.set_max_width(inner_width);

                    ui.horizontal(|ui| {
                        ui.style_mut().spacing.item_spacing.x = 5.0;
                        let (dots_rect, _) =
                            ui.allocate_exact_size(egui::vec2(14.0, 16.0), Sense::hover());
                        paint_static_grip_dots(
                            ui.painter(),
                            dots_rect.center(),
                            secondary_reading_fg.gamma_multiply(0.85),
                        );
                        ui.add(
                            egui::Label::new(
                                RichText::new(badge_label)
                                    .size(11.5)
                                    .monospace()
                                    .color(secondary_reading_fg.gamma_multiply(0.85)),
                            )
                            .selectable(false),
                        );
                    });

                    ui.add_space(3.0);

                    let mut job = LayoutJob {
                        wrap: egui::text::TextWrapping {
                            max_width: inner_width,
                            max_rows: 3,
                            break_anywhere: false,
                            overflow_character: Some('…'),
                        },
                        ..Default::default()
                    };
                    job.append(
                        &preview_text,
                        0.0,
                        TextFormat {
                            font_id: FontId::proportional(font_size),
                            color: primary_reading_fg.gamma_multiply(0.90),
                            ..Default::default()
                        },
                    );
                    ui.add(egui::Label::new(job).selectable(false));
                });
        })
        .response
        .rect
}

fn render_selectable_sentence_label(
    ui: &mut Ui,
    text: &str,
    fg_color: Color32,
    font_size: f32,
) -> (egui::Response, Arc<egui::Galley>) {
    render_sentence_label(ui, text, fg_color, font_size, true)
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

fn char_index_at_pointer(
    text: &str,
    galley: &egui::Galley,
    label_rect: Rect,
    pointer_pos: Option<Pos2>,
) -> Option<usize> {
    let p_pos = pointer_pos?;
    if !label_rect.expand(2.0).contains(p_pos) {
        return None;
    }
    let rel_pos = p_pos - label_rect.min;
    let cursor = galley.cursor_from_pos(rel_pos);
    let row = galley.rows.get(cursor.rcursor.row)?;
    let row_rect = row.rect;
    if rel_pos.y < row_rect.min.y - 2.0
        || rel_pos.y > row_rect.max.y + 2.0
        || rel_pos.x < row_rect.min.x - 2.0
        || rel_pos.x > row_rect.max.x + 4.0
    {
        return None;
    }

    let total_chars = text.chars().count();
    if total_chars == 0 {
        return None;
    }
    let caret_rect = galley.pos_from_cursor(&cursor);
    let raw_idx = cursor.ccursor.index;
    let adjusted_idx = if rel_pos.x < caret_rect.min.x && raw_idx > 0 {
        raw_idx - 1
    } else {
        raw_idx
    };
    Some(adjusted_idx.min(total_chars - 1))
}

fn render_card_context_menu(
    ui: &mut Ui,
    ctx: &egui::Context,
    card: &SentenceCard,
    hovered_word: Option<&str>,
    deferred_action: &mut Option<DeferredUiAction>,
    copy_status: &mut Option<String>,
) {
    if let Some(word) = hovered_word
        && !word.trim().is_empty()
    {
        let clean = word.trim();
        if ui.button(format!("「{clean}」をコピー")).clicked() {
            ctx.copy_text(clean.to_string());
            *copy_status = Some(format!("「{clean}」をコピーしました。"));
            ui.close_menu();
        }
        if ui.button(format!("「{clean}」を辞書引き")).clicked() {
            *deferred_action = Some(DeferredUiAction::LookupWordInDictionary(clean.to_string()));
            ui.close_menu();
        }
        ui.separator();
    }

    if ui.button("訳文をコピー").clicked() {
        ctx.copy_text(card.translated_text.clone());
        *copy_status = Some(format!("#{} の訳文をコピーしました。", card.index + 1));
        ui.close_menu();
    }
    if ui.button("原文をコピー").clicked() {
        ctx.copy_text(card.source_text.clone());
        *copy_status = Some(format!("#{} の原文をコピーしました。", card.index + 1));
        ui.close_menu();
    }
    if ui.button("原文＋訳文をペアでコピー").clicked() {
        let pair = format!("{}\n{}", card.source_text, card.translated_text);
        ctx.copy_text(pair);
        *copy_status = Some(format!(
            "#{} の原文＋訳文ペアをコピーしました。",
            card.index + 1
        ));
        ui.close_menu();
    }
    if ui.button("この原文を入力欄へセット").clicked() {
        *deferred_action = Some(DeferredUiAction::SetInputText(card.source_text.clone()));
        ui.close_menu();
    }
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

#[allow(clippy::too_many_arguments)]
fn render_dictionary_examples_list(
    ui: &mut Ui,
    cand_idx: usize,
    examples: &[DictionaryExample],
    dark: bool,
    font_size: f32,
    primary_reading_fg: Color32,
    secondary_reading_fg: Color32,
    hl_bg: Color32,
    hl_fg: Color32,
) -> Vec<Rect> {
    let bar_color = if dark {
        Color32::from_rgba_unmultiplied(59, 130, 246, 195)
    } else {
        Color32::from_rgba_unmultiplied(37, 99, 235, 175)
    };
    let mut pair_rects = Vec::with_capacity(examples.len());

    ui.scope(|ui| {
        ui.style_mut().spacing.item_spacing.y = 0.0;
        for (ex_idx, ex) in examples.iter().enumerate() {
            ui.push_id(("dict_example", cand_idx, ex_idx), |ui| {
                // Keep outer example Frame strictly non-clickable (Sense::hover()) so the painted
                // accent bar never intercepts clicks or partial drag-selection on example sentences.
                let pair_frame = egui::Frame::new()
                    .inner_margin(egui::Margin {
                        left: 13,
                        right: 2,
                        top: 1,
                        bottom: 1,
                    })
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.style_mut().spacing.item_spacing.y = 2.5;
                        render_highlighted_example(
                            ui,
                            ex,
                            font_size,
                            primary_reading_fg,
                            secondary_reading_fg,
                            hl_bg,
                            hl_fg,
                        );
                    });

                let pair_rect = pair_frame.response.rect;
                let bar_max_y = (pair_rect.max.y - 1.5).max(pair_rect.min.y + 4.0);
                let bar_rect = Rect::from_min_max(
                    Pos2::new(pair_rect.min.x + 1.0, pair_rect.min.y + 1.5),
                    Pos2::new(pair_rect.min.x + 4.0, bar_max_y),
                );
                ui.painter()
                    .rect_filled(bar_rect, egui::CornerRadius::same(2), bar_color);
                pair_rects.push(pair_rect);
            });

            if ex_idx + 1 < examples.len() {
                ui.add_space(11.0);
            }
        }
    });

    pair_rects
}

fn render_highlighted_example(
    ui: &mut Ui,
    ex: &DictionaryExample,
    font_size: f32,
    primary_reading_fg: Color32,
    secondary_reading_fg: Color32,
    hl_bg: Color32,
    hl_fg: Color32,
) {
    let font_id = FontId::proportional(font_size);
    let src_normal = TextFormat {
        font_id: font_id.clone(),
        color: secondary_reading_fg,
        ..Default::default()
    };
    let tgt_normal = TextFormat {
        font_id: font_id.clone(),
        color: primary_reading_fg,
        ..Default::default()
    };
    let hl_fmt = TextFormat {
        font_id,
        color: hl_fg,
        background: hl_bg,
        ..Default::default()
    };

    let mut src_job = LayoutJob::default();
    src_job.wrap.max_width = ui.available_width().max(40.0);
    src_job.append(&ex.source_prefix, 0.0, src_normal.clone());
    src_job.append(&ex.source_term, 0.0, hl_fmt.clone());
    src_job.append(&ex.source_suffix, 0.0, src_normal);
    ui.add(egui::Label::new(src_job).selectable(true));

    let mut tgt_job = LayoutJob::default();
    tgt_job.wrap.max_width = ui.available_width().max(40.0);
    tgt_job.append(&ex.target_prefix, 0.0, tgt_normal.clone());
    tgt_job.append(&ex.target_term, 0.0, hl_fmt);
    tgt_job.append(&ex.target_suffix, 0.0, tgt_normal);
    ui.add(egui::Label::new(tgt_job).selectable(true));
}

fn load_windows_candidate_fonts() -> HashMap<String, Arc<FontData>> {
    let fonts_dir = std::env::var_os("WINDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
        .join("Fonts");

    let mut loaded = HashMap::new();
    for (family_label, filename) in FONT_CANDIDATES {
        let full_path = fonts_dir.join(filename);
        if let Ok(bytes) = fs::read(&full_path) {
            loaded.insert(
                (*family_label).to_string(),
                Arc::new(FontData::from_owned(bytes)),
            );
        }
    }
    loaded
}

fn load_windows_cjk_fallback_fonts() -> Vec<(String, Arc<FontData>)> {
    let fonts_dir = std::env::var_os("WINDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
        .join("Fonts");

    let mut loaded = Vec::with_capacity(CJK_FALLBACK_FONT_GROUPS.len());
    for (key, candidates) in CJK_FALLBACK_FONT_GROUPS {
        for filename in *candidates {
            let full_path = fonts_dir.join(filename);
            if let Ok(bytes) = fs::read(&full_path) {
                loaded.push(((*key).to_string(), Arc::new(FontData::from_owned(bytes))));
                break;
            }
        }
    }
    loaded
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Modifiers;

    fn enter_key_event(modifiers: Modifiers) -> egui::Event {
        egui::Event::Key {
            key: Key::Enter,
            physical_key: Some(Key::Enter),
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    #[test]
    fn japanese_ime_enter_guard_blocks_submission_during_ime_events() {
        // Bare Enter with focus and zero IME events -> BareEnter submission
        let normal_events = vec![enter_key_event(Modifiers::NONE)];
        assert_eq!(
            evaluate_ime_safe_submit(&normal_events, true, true, false),
            SubmitTrigger::BareEnter
        );

        // Bare Enter when an Ime(Commit) or Ime(Preedit) event exists in frame -> BLOCKED
        let ime_commit_frame = vec![
            egui::Event::Ime(egui::ImeEvent::Commit("変換確定".to_string())),
            enter_key_event(Modifiers::NONE),
        ];
        assert_eq!(
            evaluate_ime_safe_submit(&ime_commit_frame, true, true, false),
            SubmitTrigger::None
        );

        // Bare Enter while preedit was active -> BLOCKED
        assert_eq!(
            evaluate_ime_safe_submit(&normal_events, true, true, true),
            SubmitTrigger::None
        );

        // Shift+Enter -> inserts newline (SubmitTrigger::None)
        let shift_enter = vec![enter_key_event(Modifiers::SHIFT)];
        assert_eq!(
            evaluate_ime_safe_submit(&shift_enter, true, true, false),
            SubmitTrigger::None
        );

        // Ctrl+Enter -> ALWAYS submits regardless of enter_to_submit checkbox
        let ctrl_enter = vec![enter_key_event(Modifiers::CTRL)];
        assert_eq!(
            evaluate_ime_safe_submit(&ctrl_enter, false, false, false),
            SubmitTrigger::CtrlEnter
        );
    }

    #[test]
    fn sentence_card_copy_icon_button_receives_hover_and_primary_click_with_context_menus() {
        let cards = build_sentence_cards("Cats sleep.", "猫は眠る。", None);
        assert_eq!(cards.len(), 1);
        let card = &cards[0];

        let ctx = egui::Context::default();
        let screen_rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(640.0, 360.0));
        let mut latched_words = HashMap::new();

        let mut run_card_frame = |events: Vec<egui::Event>| {
            let raw_input = egui::RawInput {
                screen_rect: Some(screen_rect),
                events,
                ..Default::default()
            };
            let mut copy_rect = Rect::NOTHING;
            let mut copy_hovered = false;
            let mut copy_clicked = false;
            let mut copy_feedback = None;
            let mut deferred = None;
            let mut status = None;

            let _ = ctx.run(raw_input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let pointer_pos =
                        ctx.input(|i| i.pointer.interact_pos().or_else(|| i.pointer.hover_pos()));
                    let resp = render_sentence_card(
                        ui,
                        ctx,
                        card,
                        None,
                        false,
                        true,
                        false,
                        15.0,
                        pointer_pos,
                        &mut latched_words,
                        &mut copy_feedback,
                        &mut deferred,
                        &mut status,
                    );
                    copy_rect = resp.rect;
                    copy_hovered = resp.hovered();
                    copy_clicked = resp.clicked();
                });
            });

            (copy_rect, copy_hovered, copy_clicked, copy_feedback, status)
        };

        // Pass 1: Initial layout pass establishes widget rects in egui memory.
        let (copy_rect, _, _, _, _) = run_card_frame(Vec::new());
        assert!(
            (copy_rect.width() - 30.0).abs() < 1e-3 && (copy_rect.height() - 26.0).abs() < 1e-3,
            "Unexpected copy button rect: {copy_rect:?}"
        );
        let target_pos = copy_rect.center();

        // Pass 2: Move pointer over copy_icon_button and press Primary mouse button.
        let (_, hovered_on_press, clicked_on_press, _, _) = run_card_frame(vec![
            egui::Event::PointerMoved(target_pos),
            egui::Event::PointerButton {
                pos: target_pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
        ]);
        assert!(
            hovered_on_press,
            "Expected copy_icon_button to be hovered (unoccluded by outer Frame)"
        );
        assert!(!clicked_on_press);

        // Pass 3: Release Primary mouse button over copy_icon_button -> must fire clicked()!
        let (_, hovered_on_release, clicked_on_release, copy_feedback, status) =
            run_card_frame(vec![
                egui::Event::PointerMoved(target_pos),
                egui::Event::PointerButton {
                    pos: target_pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                },
            ]);
        assert!(hovered_on_release);
        assert!(
            clicked_on_release,
            "Expected primary click on Sentence Card copy_icon_button to succeed"
        );
        assert_eq!(copy_feedback, Some(CopyTargetId::SentenceCard(0)));
        assert_eq!(status.as_deref(), Some("#1 の訳文をコピーしました。"));
    }

    #[test]
    fn dark_and_light_reading_palettes_maintain_high_contrast() {
        let (dark_editor, dark_primary, dark_secondary) = reading_palette(true);
        assert_eq!(dark_editor, Color32::from_rgb(243, 246, 252));
        assert_eq!(dark_primary, Color32::from_rgb(243, 246, 252));
        assert_eq!(dark_secondary, Color32::from_rgb(186, 198, 216));
        assert!(dark_editor.r() >= 235 && dark_editor.g() >= 235 && dark_editor.b() >= 235);
        assert!(dark_primary.r() >= 235 && dark_primary.g() >= 235 && dark_primary.b() >= 235);
        assert!(
            dark_secondary.r() >= 175 && dark_secondary.g() >= 175 && dark_secondary.b() >= 175
        );

        let (light_editor, light_primary, light_secondary) = reading_palette(false);
        assert_eq!(light_editor, Color32::from_rgb(15, 23, 42));
        assert_eq!(light_primary, Color32::from_rgb(15, 23, 42));
        assert_eq!(light_secondary, Color32::from_rgb(71, 85, 105));
        assert!(light_primary.r() <= 30 && light_primary.g() <= 30 && light_primary.b() <= 50);
        assert!(light_secondary.r() <= 90 && light_secondary.g() <= 95);
    }

    #[test]
    fn ime_confirmation_enter_never_inserts_newline_in_multiline_text_edit() {
        fn key_enter(pressed: bool, repeat: bool, modifiers: Modifiers) -> egui::Event {
            egui::Event::Key {
                key: Key::Enter,
                physical_key: Some(Key::Enter),
                pressed,
                repeat,
                modifiers,
            }
        }

        let screen_rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(640.0, 360.0));
        let input_id = Id::new(INPUT_TEXT_EDIT_ID);

        for enter_to_submit in [true, false] {
            let ctx = egui::Context::default();
            let mut text = String::new();
            let mut ime_preedit_active = false;
            let mut suppress_ime_enter_until_release = false;

            let run_editor_frame = |ctx: &egui::Context,
                                    text: &mut String,
                                    enter_to_submit: bool,
                                    ime_preedit_active: &mut bool,
                                    suppress_until_release: &mut bool,
                                    events: Vec<egui::Event>| {
                let mut trigger = SubmitTrigger::None;
                let raw_input = egui::RawInput {
                    screen_rect: Some(screen_rect),
                    events,
                    ..Default::default()
                };
                let _ = ctx.run(raw_input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let has_focus = ctx.memory(|m| m.has_focus(input_id));
                        trigger = ctx.input_mut(|i| {
                            filter_input_ime_and_enter_events(
                                &mut i.events,
                                enter_to_submit,
                                has_focus,
                                ime_preedit_active,
                                suppress_until_release,
                            )
                        });
                        ui.add(
                            egui::TextEdit::multiline(text)
                                .id(input_id)
                                .desired_width(f32::INFINITY),
                        );
                    });
                });
                trigger
            };

            // Initial layout + focus acquisition on TextEdit::multiline
            let _ = run_editor_frame(
                &ctx,
                &mut text,
                enter_to_submit,
                &mut ime_preedit_active,
                &mut suppress_ime_enter_until_release,
                Vec::new(),
            );
            ctx.memory_mut(|m| m.request_focus(input_id));

            // Case A: Windows sends standalone Ime(Enabled) on focus, then Preedit("じっき"),
            // then same-frame [Key(Enter, pressed: true), Ime(Disabled), Ime(Commit("実機")), Ime(Disabled), Key(Enter, pressed: false)].
            let trig_enabled = run_editor_frame(
                &ctx,
                &mut text,
                enter_to_submit,
                &mut ime_preedit_active,
                &mut suppress_ime_enter_until_release,
                vec![egui::Event::Ime(egui::ImeEvent::Enabled)],
            );
            assert_eq!(trig_enabled, SubmitTrigger::None);
            assert!(!ime_preedit_active);

            let trig_preedit_a = run_editor_frame(
                &ctx,
                &mut text,
                enter_to_submit,
                &mut ime_preedit_active,
                &mut suppress_ime_enter_until_release,
                vec![egui::Event::Ime(egui::ImeEvent::Preedit(
                    "じっき".to_string(),
                ))],
            );
            assert_eq!(trig_preedit_a, SubmitTrigger::None);
            assert!(ime_preedit_active);

            let trig_commit_a = run_editor_frame(
                &ctx,
                &mut text,
                enter_to_submit,
                &mut ime_preedit_active,
                &mut suppress_ime_enter_until_release,
                vec![
                    key_enter(true, false, Modifiers::NONE),
                    egui::Event::Ime(egui::ImeEvent::Disabled),
                    egui::Event::Ime(egui::ImeEvent::Commit("実機".to_string())),
                    egui::Event::Ime(egui::ImeEvent::Disabled),
                    key_enter(false, false, Modifiers::NONE),
                ],
            );
            assert_eq!(trig_commit_a, SubmitTrigger::None);
            assert_eq!(
                text, "実機",
                "Same-frame IME confirmation Enter inserted newline when enter_to_submit={enter_to_submit}"
            );
            assert!(!ime_preedit_active);
            assert!(!suppress_ime_enter_until_release);

            // Case B: Split-frame IME confirmation + held auto-repeat Enter across frames
            let _ = run_editor_frame(
                &ctx,
                &mut text,
                enter_to_submit,
                &mut ime_preedit_active,
                &mut suppress_ime_enter_until_release,
                vec![egui::Event::Ime(egui::ImeEvent::Preedit(
                    "かくにん".to_string(),
                ))],
            );
            assert!(ime_preedit_active);

            // Frame 2: VK_PROCESSKEY Key(Enter, pressed: true) arrives one frame BEFORE Ime(Commit)
            let trig_split_press = run_editor_frame(
                &ctx,
                &mut text,
                enter_to_submit,
                &mut ime_preedit_active,
                &mut suppress_ime_enter_until_release,
                vec![key_enter(true, false, Modifiers::NONE)],
            );
            assert_eq!(trig_split_press, SubmitTrigger::None);
            assert!(suppress_ime_enter_until_release);

            // Frame 3: Ime(Commit("確認")) + Ime(Disabled) (key still held down -> suppress_ime_enter_until_release stays true)
            let trig_split_commit = run_editor_frame(
                &ctx,
                &mut text,
                enter_to_submit,
                &mut ime_preedit_active,
                &mut suppress_ime_enter_until_release,
                vec![
                    egui::Event::Ime(egui::ImeEvent::Commit("確認".to_string())),
                    egui::Event::Ime(egui::ImeEvent::Disabled),
                ],
            );
            assert_eq!(trig_split_commit, SubmitTrigger::None);
            assert_eq!(text, "実機確認");
            assert!(suppress_ime_enter_until_release);

            // Frame 4: Held auto-repeat Key(Enter, repeat: true) followed by Key(Enter, pressed: false)
            let trig_repeat_release = run_editor_frame(
                &ctx,
                &mut text,
                enter_to_submit,
                &mut ime_preedit_active,
                &mut suppress_ime_enter_until_release,
                vec![
                    key_enter(true, true, Modifiers::NONE),
                    key_enter(false, false, Modifiers::NONE),
                ],
            );
            assert_eq!(trig_repeat_release, SubmitTrigger::None);
            assert_eq!(
                text, "実機確認",
                "Split-frame/repeat IME Enter inserted newline when enter_to_submit={enter_to_submit}"
            );
            assert!(!suppress_ime_enter_until_release);

            // Case C: Normal English/post-commit bare Enter after standalone Ime(Enabled)
            let _ = run_editor_frame(
                &ctx,
                &mut text,
                enter_to_submit,
                &mut ime_preedit_active,
                &mut suppress_ime_enter_until_release,
                vec![egui::Event::Ime(egui::ImeEvent::Enabled)],
            );
            let trig_normal_enter = run_editor_frame(
                &ctx,
                &mut text,
                enter_to_submit,
                &mut ime_preedit_active,
                &mut suppress_ime_enter_until_release,
                vec![
                    key_enter(true, false, Modifiers::NONE),
                    key_enter(false, false, Modifiers::NONE),
                ],
            );
            if enter_to_submit {
                assert_eq!(trig_normal_enter, SubmitTrigger::BareEnter);
                assert_eq!(text, "実機確認");
            } else {
                assert_eq!(trig_normal_enter, SubmitTrigger::None);
                assert_eq!(text, "実機確認\n");
            }

            // Case D: Shift+Enter ALWAYS inserts '\n' without submitting
            let expected_after_shift = format!("{text}\n");
            let trig_shift_enter = run_editor_frame(
                &ctx,
                &mut text,
                enter_to_submit,
                &mut ime_preedit_active,
                &mut suppress_ime_enter_until_release,
                vec![
                    key_enter(true, false, Modifiers::SHIFT),
                    key_enter(false, false, Modifiers::SHIFT),
                ],
            );
            assert_eq!(trig_shift_enter, SubmitTrigger::None);
            assert_eq!(text, expected_after_shift);
        }
    }

    #[test]
    fn dictionary_examples_accent_bar_renders_multi_pair_layout_without_id_collisions() {
        let examples = vec![
            DictionaryExample {
                source_prefix: "You can ".to_string(),
                source_term: "override".to_string(),
                source_suffix: " the default setting.".to_string(),
                target_prefix: "既定の設定を".to_string(),
                target_term: "上書き".to_string(),
                target_suffix: "できます。".to_string(),
            },
            DictionaryExample {
                source_prefix: "Manual ".to_string(),
                source_term: "override".to_string(),
                source_suffix: " is available during emergencies.".to_string(),
                target_prefix: "緊急時には手動での".to_string(),
                target_term: "上書き".to_string(),
                target_suffix: "操作が可能です。".to_string(),
            },
            DictionaryExample {
                source_prefix: "When multiple configuration layers exist, local policies "
                    .to_string(),
                source_term: "override".to_string(),
                source_suffix:
                    " inherited global defaults across every active workspace environment."
                        .to_string(),
                target_prefix: "複数の設定レイヤーが存在する場合、ローカルポリシーは全体の既定値を"
                    .to_string(),
                target_term: "上書き".to_string(),
                target_suffix: "してすべてのアクティブな環境に適用されます。".to_string(),
            },
        ];

        let screen_rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(380.0, 480.0));

        for dark in [true, false] {
            let ctx = egui::Context::default();
            let (_, primary_fg, secondary_fg) = reading_palette(dark);
            let (hl_bg, hl_fg) = if dark {
                (
                    Color32::from_rgb(217, 119, 6),
                    Color32::from_rgb(255, 251, 235),
                )
            } else {
                (
                    Color32::from_rgb(254, 240, 138),
                    Color32::from_rgb(15, 23, 42),
                )
            };

            let mut last_rects = Vec::new();
            for _pass in 0..2 {
                let raw_input = egui::RawInput {
                    screen_rect: Some(screen_rect),
                    ..Default::default()
                };
                let _ = ctx.run(raw_input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        paint_subtle_card_divider(ui, dark);
                        ui.add_space(8.0);
                        last_rects = render_dictionary_examples_list(
                            ui,
                            0,
                            &examples,
                            dark,
                            14.5,
                            primary_fg,
                            secondary_fg,
                            hl_bg,
                            hl_fg,
                        );
                    });
                });
            }

            assert_eq!(last_rects.len(), 3);
            for (idx, r) in last_rects.iter().enumerate() {
                assert!(
                    r.width() > 100.0 && r.height() > 20.0,
                    "Invalid example pair #{idx} rect in dark={dark}: {r:?}"
                );
            }
            // Verify exact 11.0 px inter-pair spacing rhythm and multi-line expansion on pair #3
            assert!(((last_rects[1].min.y - last_rects[0].max.y) - 11.0).abs() < 0.5);
            assert!(((last_rects[2].min.y - last_rects[1].max.y) - 11.0).abs() < 0.5);
            assert!(
                last_rects[2].height() >= last_rects[0].height(),
                "Multi-line wrapped example pair must expand vertically"
            );
        }
    }

    #[test]
    fn settings_modal_four_section_cards_align_columns_cleanly() {
        assert!((SETTINGS_LABEL_COL_WIDTH - 144.0).abs() < f32::EPSILON);

        let screen_rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(960.0, 1280.0));

        for dark in [true, false] {
            let ctx = egui::Context::default();
            let (cmd_tx, _cmd_rx) = mpsc::channel();
            let (_evt_tx, evt_rx) = mpsc::channel();
            let (_capture_tx, capture_rx) = mpsc::channel();
            let (ocr_tx, _ocr_cmd_rx) = mpsc::channel();
            let (ocr_evt_tx, ocr_rx) = mpsc::channel();
            let cred_store: Arc<dyn CredentialStore> =
                Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));

            let mut cfg = AppConfig {
                dark_mode: dark,
                font_size: 15.0,
                ..AppConfig::default()
            };
            cfg.sanitize();

            let mut app = TranslatorApp {
                endpoint_draft: cfg.azure_endpoint.clone(),
                region_draft: cfg.azure_region.clone(),
                config: cfg,
                config_store: None,
                quota_store: None,
                fallback_quota: QuotaUsage::default(),
                cred_store,
                loaded_system_fonts: HashMap::new(),
                loaded_cjk_fallback_fonts: Vec::new(),
                applied_font_key: Some(("Yu Gothic UI".to_string(), false)),
                applied_theme_key: None,
                direction: LanguageDirection::AutoJaEn,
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
                worker_tx: cmd_tx,
                worker_rx: evt_rx,
                next_request_id: 1,
                active_query_id: None,
                active_conn_test_id: None,
                show_settings_modal: true,
                api_key_draft: String::new(),
                show_api_key: false,
                has_saved_api_key: true,
                manual_quota_draft: "12500".to_string(),
                confirm_quota_reset: false,
                status_message: String::new(),
                status_is_error: false,
                pending_programmatic_resize_frames: 0,
                tray_handle: None,
                window_hidden: Arc::new(AtomicBool::new(false)),
                exit_requested: false,
                recording_hotkey: None,
                hotkey_record_hint: None,
                toggle_hotkey_status: HotkeyRegStatus::Disabled,
                ocr_hotkey_status: HotkeyRegStatus::Disabled,
                capture_ctrl: None,
                capture_rx,
                ocr_tx,
                ocr_evt_tx,
                ocr_rx,
                ocr_in_flight: false,
                ocr_models_dir: PathBuf::from("models"),
                ocr_manifest: crate::ocr::manifest::builtin_models_manifest(),
                installed_ocr_models: Vec::new(),
                active_ocr_model_id_shared: Arc::new(Mutex::new("en-ocrs".to_string())),
                ocr_manifest_url_draft: String::new(),
                ocr_manifest_fetch_in_flight: false,
                active_ocr_download: None,
                ctrl_v_down_latched: false,
            };

            let mut run_modal_pass = |font_size: f32| {
                app.config.font_size = font_size;
                app.sync_fonts_and_visuals(&ctx);
                let mut metrics = SettingsModalLayoutMetrics::default();
                let raw_input = egui::RawInput {
                    screen_rect: Some(screen_rect),
                    ..Default::default()
                };
                let _ = ctx.run(raw_input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        ui.set_width(532.0);
                        metrics = app.render_settings_modal_contents(ctx, ui);
                    });
                });
                metrics
            };

            // Warm-up + measure at default 15.0 px and max 22.0 px body font size
            let _ = run_modal_pass(15.0);
            let m15 = run_modal_pass(15.0);
            let m22 = run_modal_pass(22.0);

            assert_eq!(m15.card_rects.len(), 4);
            assert_eq!(m22.card_rects.len(), 4);

            // Verify 12.0 px inter-card spacing between all 4 elevated section cards
            assert!(((m15.card_rects[1].min.y - m15.card_rects[0].max.y) - 12.0).abs() < 0.5);
            assert!(((m15.card_rects[2].min.y - m15.card_rects[1].max.y) - 12.0).abs() < 0.5);
            assert!(((m15.card_rects[3].min.y - m15.card_rects[2].max.y) - 12.0).abs() < 0.5);

            // Verify unified Column-2 left X alignment across all 4 section cards
            assert!(
                (m15.col2_left_x[0] - m15.col2_left_x[1]).abs() < 1.0
                    && (m15.col2_left_x[1] - m15.col2_left_x[2]).abs() < 1.0
                    && (m15.col2_left_x[2] - m15.col2_left_x[3]).abs() < 1.0,
                "Column 2 left edges misaligned across 4 cards: {:?}",
                m15.col2_left_x
            );

            // Verify Endpoint input, Region input, and API key [表示]/[隠す] button align flush on right edge
            assert!(
                (m15.endpoint_rect.max.x - m15.region_rect.max.x).abs() < 1.0,
                "Endpoint and Region right edges differ: {:?} vs {:?}",
                m15.endpoint_rect,
                m15.region_rect
            );
            assert!(
                (m15.endpoint_rect.max.x - m15.api_toggle_btn_rect.max.x).abs() < 1.0,
                "Endpoint right edge and API toggle button right edge differ: {:?} vs {:?}",
                m15.endpoint_rect,
                m15.api_toggle_btn_rect
            );

            // Verify pinned modal font metrics keep the font-size slider stationary when font_size changes 15 -> 22 px
            assert!(
                (m15.font_slider_rect.min.y - m22.font_slider_rect.min.y).abs() < 1.0
                    && (m15.font_slider_rect.height() - m22.font_slider_rect.height()).abs() < 1.0,
                "Font-size slider shifted when body font_size changed 15->22: {:?} vs {:?}",
                m15.font_slider_rect,
                m22.font_slider_rect
            );
        }
    }

    #[test]
    fn hotkey_recording_captures_modified_keys_rejects_bare_keys_and_clears() {
        let ctx = egui::Context::default();
        let cred_store: Arc<dyn CredentialStore> =
            Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));
        let mut app = TranslatorApp::new(
            &ctx,
            AppConfig::default(),
            None,
            None,
            cred_store,
            None,
            None,
        );

        let key_press = |key: Key, modifiers: egui::Modifiers| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        };

        // 1. Bare Key::S without modifiers is rejected with guidance message; stays in recording mode.
        app.recording_hotkey = Some(HotkeySlot::ToggleWindow);
        let mut events = vec![key_press(Key::S, egui::Modifiers::NONE)];
        app.handle_hotkey_recording_input(&mut events);
        assert!(events.is_empty());
        assert_eq!(app.recording_hotkey, Some(HotkeySlot::ToggleWindow));
        assert_eq!(app.config.toggle_window_hotkey, HotkeyBinding::default());
        assert!(
            app.hotkey_record_hint
                .as_ref()
                .is_some_and(|(slot, msg)| *slot == HotkeySlot::ToggleWindow
                    && msg.contains("Ctrl / Alt / Shift"))
        );

        // 2. Alt + Shift + Key::S records HotkeyBinding { enabled: true, alt: true, shift: true, vk: Some(0x53), .. }.
        let alt_shift = egui::Modifiers {
            alt: true,
            shift: true,
            ..egui::Modifiers::NONE
        };
        let mut events = vec![key_press(Key::S, alt_shift)];
        app.handle_hotkey_recording_input(&mut events);
        assert_eq!(app.recording_hotkey, None);
        assert!(app.hotkey_record_hint.is_none());
        assert_eq!(
            app.config.toggle_window_hotkey,
            HotkeyBinding {
                enabled: true,
                ctrl: false,
                alt: true,
                shift: true,
                win: false,
                vk: Some(0x53),
            }
        );
        assert_eq!(
            app.config.toggle_window_hotkey.format_display(),
            "Alt + Shift + S"
        );

        // 3. Duplicate combo against the other slot is rejected and stays in recording mode.
        app.recording_hotkey = Some(HotkeySlot::OcrCapture);
        let mut events = vec![key_press(Key::S, alt_shift)];
        app.handle_hotkey_recording_input(&mut events);
        assert_eq!(app.recording_hotkey, Some(HotkeySlot::OcrCapture));
        assert_eq!(app.config.ocr_capture_hotkey, HotkeyBinding::default());
        assert!(
            app.hotkey_record_hint
                .as_ref()
                .is_some_and(|(slot, msg)| *slot == HotkeySlot::OcrCapture && msg.contains("同じ"))
        );

        // 4. Key::Escape cancels recording without mutating existing binding.
        app.recording_hotkey = Some(HotkeySlot::ToggleWindow);
        let mut events = vec![key_press(Key::Escape, egui::Modifiers::NONE)];
        app.handle_hotkey_recording_input(&mut events);
        assert_eq!(app.recording_hotkey, None);
        assert_eq!(
            app.config.toggle_window_hotkey.format_display(),
            "Alt + Shift + S"
        );

        // 5. Key::Backspace without modifiers clears assigned binding back to 未設定.
        app.recording_hotkey = Some(HotkeySlot::ToggleWindow);
        let mut events = vec![key_press(Key::Backspace, egui::Modifiers::NONE)];
        app.handle_hotkey_recording_input(&mut events);
        assert_eq!(app.recording_hotkey, None);
        assert_eq!(app.config.toggle_window_hotkey, HotkeyBinding::default());
        assert_eq!(app.config.toggle_window_hotkey.format_display(), "未設定");
    }

    #[test]
    fn close_to_tray_intercepts_window_close_and_wake_resyncs_visibility() {
        let ctx = egui::Context::default();
        let cred_store: Arc<dyn CredentialStore> =
            Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));
        let mut app = TranslatorApp::new(
            &ctx,
            AppConfig::default(),
            None,
            None,
            cred_store,
            None,
            None,
        );
        assert!(app.config.close_to_tray);

        let mut frame = eframe::Frame::_new_kittest();

        // Simulate user clicking window 'X' (`ViewportEvent::Close`) while `close_to_tray == true`
        let mut close_input = egui::RawInput::default();
        close_input
            .viewports
            .entry(egui::ViewportId::ROOT)
            .or_default()
            .events
            .push(egui::ViewportEvent::Close);

        let close_output = ctx.run(close_input, |ctx| {
            eframe::App::update(&mut app, ctx, &mut frame);
        });
        let root_cmds = &close_output.viewport_output[&egui::ViewportId::ROOT].commands;
        assert!(root_cmds.contains(&egui::ViewportCommand::CancelClose));
        assert!(root_cmds.contains(&egui::ViewportCommand::Visible(false)));
        assert!(app.window_hidden.load(Ordering::SeqCst));

        // Simulate waking window from tray/hotkey: must re-sync Visible(true), Minimized(false), and Focus
        let wake_output = ctx.run(egui::RawInput::default(), |ctx| {
            app.emit_wake_and_focus_viewport_cmds(ctx);
        });
        let wake_cmds = &wake_output.viewport_output[&egui::ViewportId::ROOT].commands;
        assert!(wake_cmds.contains(&egui::ViewportCommand::Visible(true)));
        assert!(wake_cmds.contains(&egui::ViewportCommand::Minimized(false)));
        assert!(wake_cmds.contains(&egui::ViewportCommand::Focus));
        assert!(!app.window_hidden.load(Ordering::SeqCst));

        // When `close_to_tray == false`, clicking 'X' must NOT emit `CancelClose`
        app.config.close_to_tray = false;
        let mut direct_exit_input = egui::RawInput::default();
        direct_exit_input
            .viewports
            .entry(egui::ViewportId::ROOT)
            .or_default()
            .events
            .push(egui::ViewportEvent::Close);
        let exit_output = ctx.run(direct_exit_input, |ctx| {
            eframe::App::update(&mut app, ctx, &mut frame);
        });
        let exit_cmds = &exit_output.viewport_output[&egui::ViewportId::ROOT].commands;
        assert!(!exit_cmds.contains(&egui::ViewportCommand::CancelClose));
    }

    #[test]
    fn ocr_result_replaces_input_text_and_respects_ocr_auto_translate_flag() {
        let ctx = egui::Context::default();
        let (worker_tx, worker_cmd_rx) = mpsc::channel();
        let (_worker_evt_tx, worker_rx) = mpsc::channel();
        let (_capture_tx, capture_rx) = mpsc::channel();
        let (ocr_tx, _ocr_cmd_rx) = mpsc::channel();
        let (ocr_evt_tx, ocr_rx) = mpsc::channel();
        let cred_store: Arc<dyn CredentialStore> =
            Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));

        let cfg = AppConfig::default();
        assert!(!cfg.ocr_auto_translate);

        let mut app = TranslatorApp {
            endpoint_draft: cfg.azure_endpoint.clone(),
            region_draft: cfg.azure_region.clone(),
            config: cfg,
            config_store: None,
            quota_store: None,
            fallback_quota: QuotaUsage::default(),
            cred_store,
            loaded_system_fonts: HashMap::new(),
            loaded_cjk_fallback_fonts: Vec::new(),
            applied_font_key: Some(("Yu Gothic UI".to_string(), false)),
            applied_theme_key: None,
            direction: LanguageDirection::AutoJaEn,
            query_mode: QueryMode::Auto,
            input_text: "Previous text that must be overwritten".to_string(),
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
            api_key_draft: String::new(),
            show_api_key: false,
            has_saved_api_key: true,
            manual_quota_draft: "0".to_string(),
            confirm_quota_reset: false,
            status_message: String::new(),
            status_is_error: false,
            pending_programmatic_resize_frames: 0,
            tray_handle: None,
            window_hidden: Arc::new(AtomicBool::new(true)),
            exit_requested: false,
            recording_hotkey: None,
            hotkey_record_hint: None,
            toggle_hotkey_status: HotkeyRegStatus::Disabled,
            ocr_hotkey_status: HotkeyRegStatus::Disabled,
            capture_ctrl: None,
            capture_rx,
            ocr_tx,
            ocr_evt_tx,
            ocr_rx,
            ocr_in_flight: false,
            ocr_models_dir: PathBuf::from("models"),
            ocr_manifest: crate::ocr::manifest::builtin_models_manifest(),
            installed_ocr_models: Vec::new(),
            active_ocr_model_id_shared: Arc::new(Mutex::new("en-ocrs".to_string())),
            ocr_manifest_url_draft: String::new(),
            ocr_manifest_fetch_in_flight: false,
            active_ocr_download: None,
            ctrl_v_down_latched: false,
        };

        // 1. Non-empty OCR text replaces existing `input_text` (3-A), wakes viewport, and stops
        // without dispatching any Azure API worker command when `ocr_auto_translate == false` (5-B).
        let out1 = ctx.run(egui::RawInput::default(), |ctx| {
            app.apply_ocr_inference_result(
                ctx,
                "トレイメニュー",
                Ok("Recognized English paragraph from screen.".to_string()),
            );
        });
        assert_eq!(app.input_text, "Recognized English paragraph from screen.");
        assert!(!app.window_hidden.load(Ordering::SeqCst));
        let root_cmds = &out1.viewport_output[&egui::ViewportId::ROOT].commands;
        assert!(root_cmds.contains(&egui::ViewportCommand::Visible(true)));
        assert!(root_cmds.contains(&egui::ViewportCommand::Focus));
        assert!(
            worker_cmd_rx.try_recv().is_err(),
            "ocr_auto_translate == false must dispatch zero Azure API requests (0 F0 chars)"
        );
        assert!(!app.status_is_error);
        assert!(app.status_message.contains("OCR完了"));

        // 2. Empty/whitespace OCR result leaves existing `input_text` untouched and consumes 0 F0 quota.
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            app.apply_ocr_inference_result(ctx, "トレイメニュー", Ok("   \n\t  ".to_string()));
        });
        assert_eq!(app.input_text, "Recognized English paragraph from screen.");
        assert!(worker_cmd_rx.try_recv().is_err());
        assert!(!app.status_is_error);
        assert_eq!(
            app.status_message,
            "画像内にテキストが検出されませんでした。"
        );

        // 3. When `ocr_auto_translate == true`, non-empty OCR text overwrites `input_text` and dispatches query.
        app.config.ocr_auto_translate = true;
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            app.apply_ocr_inference_result(
                ctx,
                "ホットキー",
                Ok("Auto translate this sentence.".to_string()),
            );
        });
        assert_eq!(app.input_text, "Auto translate this sentence.");
        match worker_cmd_rx.try_recv() {
            Ok(WorkerCommand::ExecuteQuery { input_text, .. }) => {
                assert_eq!(input_text, "Auto translate this sentence.");
            }
            other => panic!(
                "Expected ExecuteQuery worker command, got {}",
                other.is_ok()
            ),
        }
    }

    #[test]
    fn startup_without_api_key_does_not_force_settings_modal_and_ocr_only_clears_gear_attention() {
        let ctx = egui::Context::default();

        // 1. No saved API key + default config (`ocr_only_mode == false`):
        // Settings modal stays closed (`false`), status guides user, and gear shows attention badge.
        let empty_store_1: Arc<dyn CredentialStore> =
            Arc::new(crate::credentials::InMemoryCredStore::new());
        let mut app_default = TranslatorApp::new(
            &ctx,
            AppConfig::default(),
            None,
            None,
            empty_store_1,
            None,
            None,
        );
        assert!(!app_default.has_saved_api_key);
        assert!(!app_default.show_settings_modal);
        assert_eq!(
            app_default.status_message,
            "APIキー未設定（設定から登録、または「OCRのみ」で利用可能）"
        );
        assert!(app_default.settings_gear_needs_attention());

        // Enabling `ocr_only_mode` dynamically suppresses the Settings gear warning badge.
        app_default.config.ocr_only_mode = true;
        assert!(!app_default.settings_gear_needs_attention());

        // 2. No saved API key + `ocr_only_mode == true` at startup:
        let empty_store_2: Arc<dyn CredentialStore> =
            Arc::new(crate::credentials::InMemoryCredStore::new());
        let app_ocr_only = TranslatorApp::new(
            &ctx,
            AppConfig {
                ocr_only_mode: true,
                ..AppConfig::default()
            },
            None,
            None,
            empty_store_2,
            None,
            None,
        );
        assert!(!app_ocr_only.show_settings_modal);
        assert!(!app_ocr_only.settings_gear_needs_attention());
        assert_eq!(
            app_ocr_only.status_message,
            "OCRのみモード（ローカル抽出・API消費なし）"
        );

        // 3. No saved API key + `ocr_only_mode == false` + `ocr_auto_translate == true` + `ocr_auto_copy == true`:
        // OCR completion must NOT force `show_settings_modal = true`, still copies text, and skips auto-translate cleanly.
        app_default.config.ocr_only_mode = false;
        app_default.config.ocr_auto_translate = true;
        app_default.config.ocr_auto_copy = true;
        let out = ctx.run(egui::RawInput::default(), |ctx| {
            app_default.apply_ocr_inference_result(
                ctx,
                "ホットキー",
                Ok("No-key extracted sentence.".to_string()),
            );
        });
        assert!(!app_default.show_settings_modal);
        assert_eq!(app_default.input_text, "No-key extracted sentence.");
        assert!(
            out.platform_output
                .commands
                .contains(&egui::OutputCommand::CopyText(
                    "No-key extracted sentence.".to_string()
                ))
        );
        assert_eq!(
            app_default.status_message,
            "OCR抽出完了（APIキー未設定のため自動翻訳をスキップしました）・コピー済"
        );
    }

    #[test]
    fn ocr_auto_copy_and_ocr_only_mode_populate_clipboard_and_history_without_azure_calls() {
        let ctx = egui::Context::default();
        let (worker_tx, worker_cmd_rx) = mpsc::channel();
        let (_worker_evt_tx, worker_rx) = mpsc::channel();
        let (_capture_tx, capture_rx) = mpsc::channel();
        let (ocr_tx, _ocr_cmd_rx) = mpsc::channel();
        let (ocr_evt_tx, ocr_rx) = mpsc::channel();
        let cred_store: Arc<dyn CredentialStore> =
            Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));

        let cfg = AppConfig {
            ocr_auto_copy: true,
            ocr_only_mode: true,
            ocr_auto_translate: true,
            history_retain_mode: true,
            ..AppConfig::default()
        };

        let mut app = TranslatorApp {
            endpoint_draft: cfg.azure_endpoint.clone(),
            region_draft: cfg.azure_region.clone(),
            config: cfg,
            config_store: None,
            quota_store: None,
            fallback_quota: QuotaUsage::default(),
            cred_store,
            loaded_system_fonts: HashMap::new(),
            loaded_cjk_fallback_fonts: Vec::new(),
            applied_font_key: Some(("Yu Gothic UI".to_string(), false)),
            applied_theme_key: None,
            direction: LanguageDirection::AutoJaEn,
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
            api_key_draft: String::new(),
            show_api_key: false,
            has_saved_api_key: true,
            manual_quota_draft: "0".to_string(),
            confirm_quota_reset: false,
            status_message: String::new(),
            status_is_error: false,
            pending_programmatic_resize_frames: 0,
            tray_handle: None,
            window_hidden: Arc::new(AtomicBool::new(false)),
            exit_requested: false,
            recording_hotkey: None,
            hotkey_record_hint: None,
            toggle_hotkey_status: HotkeyRegStatus::Disabled,
            ocr_hotkey_status: HotkeyRegStatus::Disabled,
            capture_ctrl: None,
            capture_rx,
            ocr_tx,
            ocr_evt_tx,
            ocr_rx,
            ocr_in_flight: false,
            ocr_models_dir: PathBuf::from("models"),
            ocr_manifest: crate::ocr::manifest::builtin_models_manifest(),
            installed_ocr_models: Vec::new(),
            active_ocr_model_id_shared: Arc::new(Mutex::new("en-ocrs".to_string())),
            ocr_manifest_url_draft: String::new(),
            ocr_manifest_fetch_in_flight: false,
            active_ocr_download: None,
            ctrl_v_down_latched: false,
        };

        let out1 = ctx.run(egui::RawInput::default(), |ctx| {
            app.apply_ocr_inference_result(
                ctx,
                "トレイメニュー",
                Ok("First OCR paragraph.".to_string()),
            );
        });
        assert_eq!(app.input_text, "First OCR paragraph.");
        assert!(
            out1.platform_output
                .commands
                .contains(&egui::OutputCommand::CopyText(
                    "First OCR paragraph.".to_string()
                ))
        );
        assert!(!app.show_settings_modal);
        assert!(worker_cmd_rx.try_recv().is_err());
        assert_eq!(app.history_log.len(), 1);
        assert!(app.scroll_history_to_bottom);
        assert!(matches!(
            &app.result_view,
            ResultView::OcrOnly { extracted_text, source_label }
                if extracted_text == "First OCR paragraph." && source_label == "トレイメニュー"
        ));

        let out2 = ctx.run(egui::RawInput::default(), |ctx| {
            app.apply_ocr_inference_result(
                ctx,
                "ホットキー",
                Ok("Second OCR paragraph.".to_string()),
            );
        });
        assert_eq!(app.input_text, "Second OCR paragraph.");
        assert!(
            out2.platform_output
                .commands
                .contains(&egui::OutputCommand::CopyText(
                    "Second OCR paragraph.".to_string()
                ))
        );
        assert!(worker_cmd_rx.try_recv().is_err());
        assert_eq!(app.history_log.len(), 2);
        assert_eq!(
            app.history_log.format_all_for_copy(false),
            "First OCR paragraph.\n\nSecond OCR paragraph."
        );

        // Direct query invocation is also suppressed while `ocr_only_mode == true`.
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            app.start_query(ctx, false);
        });
        assert!(worker_cmd_rx.try_recv().is_err());
    }

    #[test]
    fn history_retain_mode_renders_multiple_entries_with_hide_source_and_zero_id_collisions() {
        let ctx = egui::Context::default();
        ctx.options_mut(|o| o.warn_on_id_clash = true);

        let cred_store: Arc<dyn CredentialStore> =
            Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));
        let mut app = TranslatorApp::new(
            &ctx,
            AppConfig {
                split_orientation: SplitOrientation::TopBottom,
                ..AppConfig::default()
            },
            None,
            None,
            cred_store,
            None,
            None,
        );

        // Seed active One-Shot Translation into empty `history_log` on `false -> true` retain toggle.
        app.result_view = ResultView::Translation {
            source_lang_badge: "EN".to_string(),
            target_lang: "JA".to_string(),
            cards: vec![SentenceCard {
                index: 0,
                source_text: "First source sentence.".to_string(),
                translated_text: "1番目の訳文。".to_string(),
            }],
            fallback_from_dictionary: false,
        };
        app.set_history_retain_mode(true);
        assert!(app.config.history_retain_mode);
        assert_eq!(app.history_log.len(), 1);
        let id1 = app.history_log.entries()[0].id;

        // Append a second Translation entry (also having `card.index == 0`), an OcrOnly entry, and a DictionarySummary entry.
        let id2 = app.history_log.push(HistoryEntryKind::Translation {
            source_lang_badge: "EN".to_string(),
            target_lang: "JA".to_string(),
            cards: vec![SentenceCard {
                index: 0,
                source_text: "Second source sentence.".to_string(),
                translated_text: "2番目の訳文。".to_string(),
            }],
            fallback_from_dictionary: false,
        });
        let id3 = app.history_log.push(HistoryEntryKind::OcrOnly {
            extracted_text: "Raw OCR line stays visible.".to_string(),
            source_label: "ホットキー".to_string(),
        });
        let id4 = app.history_log.push(HistoryEntryKind::DictionarySummary {
            source_lang_badge: "EN".to_string(),
            target_lang: "JA".to_string(),
            headword: "override".to_string(),
            groups: vec![DictionarySummaryGroup {
                pos_label: "NOUN".to_string(),
                terms: vec!["上書き".to_string()],
            }],
        });
        assert_eq!([id1, id2, id3, id4], [1, 2, 3, 4]);
        app.scroll_history_to_bottom = true;

        // Verify compact minimum viewport width (420.0 x 360.0 in TopBottom orientation) renders full App cleanly.
        let mut frame = eframe::Frame::_new_kittest();
        let min_viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(420.0, 360.0));
        for hide_src in [false, true] {
            app.hide_source_text = hide_src;
            for _ in 0..2 {
                let raw = egui::RawInput {
                    screen_rect: Some(min_viewport),
                    ..Default::default()
                };
                let _ = ctx.run(raw, |ctx| {
                    eframe::App::update(&mut app, ctx, &mut frame);
                });
            }
        }
        assert!(!app.scroll_history_to_bottom);

        // Render all 4 entries directly to measure heights across `hide_source_text = false` vs `true`
        // and verify primary clicks hit Entry #2's copy button (`card.index == 0`) with zero ID collision against Entry #1 (`card.index == 0`).
        let test_rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(420.0, 720.0));
        let mut latched = HashMap::new();

        let mut run_entries_pass = |hide_source: bool, events: Vec<egui::Event>| {
            let mut trans1_h = 0.0_f32;
            let mut trans2_copy_rect = Rect::NOTHING;
            let mut ocr_h = 0.0_f32;
            let mut dict_h = 0.0_f32;
            let mut copy_feedback = None;
            let mut deferred = None;
            let mut status = None;

            let out = ctx.run(
                egui::RawInput {
                    screen_rect: Some(test_rect),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let ptr = ctx
                            .input(|i| i.pointer.interact_pos().or_else(|| i.pointer.hover_pos()));
                        for entry in app.history_log.entries() {
                            let row_resp = ui.push_id(("history_entry", entry.id), |ui| {
                                match &entry.kind {
                                    HistoryEntryKind::Translation { cards, .. } => {
                                        let r = render_sentence_card(
                                            ui,
                                            ctx,
                                            &cards[0],
                                            Some(entry.id),
                                            hide_source,
                                            true,
                                            false,
                                            15.0,
                                            ptr,
                                            &mut latched,
                                            &mut copy_feedback,
                                            &mut deferred,
                                            &mut status,
                                        );
                                        if entry.id == id2 {
                                            trans2_copy_rect = r.rect;
                                        }
                                    }
                                    HistoryEntryKind::OcrOnly {
                                        extracted_text,
                                        source_label,
                                    } => {
                                        let _ = render_ocr_only_card(
                                            ui,
                                            ctx,
                                            extracted_text,
                                            source_label,
                                            Some(entry.id),
                                            true,
                                            false,
                                            15.0,
                                            &mut copy_feedback,
                                            &mut deferred,
                                            &mut status,
                                        );
                                    }
                                    HistoryEntryKind::DictionarySummary {
                                        source_lang_badge,
                                        target_lang,
                                        headword,
                                        groups,
                                    } => {
                                        let _ = render_dictionary_summary_card(
                                            ui,
                                            ctx,
                                            entry,
                                            source_lang_badge,
                                            target_lang,
                                            headword,
                                            groups,
                                            true,
                                            false,
                                            15.0,
                                            &mut copy_feedback,
                                            &mut status,
                                        );
                                    }
                                }
                            });
                            if entry.id == id1 {
                                trans1_h = row_resp.response.rect.height();
                            } else if entry.id == id3 {
                                ocr_h = row_resp.response.rect.height();
                            } else if entry.id == id4 {
                                dict_h = row_resp.response.rect.height();
                            }
                        }
                    });
                },
            );
            (
                trans1_h,
                trans2_copy_rect,
                ocr_h,
                dict_h,
                copy_feedback,
                out,
            )
        };

        let (t1_full_h, _, ocr_full_h, dict_full_h, _, _) =
            run_entries_pass(false, Vec::new());
        let (t1_hidden_h, _, ocr_hidden_h, dict_hidden_h, _, _) =
            run_entries_pass(true, Vec::new());

        assert!(
            t1_hidden_h < t1_full_h - 8.0,
            "Translation card should shrink when hide_source_text=true ({t1_hidden_h} vs {t1_full_h})"
        );
        assert!(
            (ocr_hidden_h - ocr_full_h).abs() < 0.5,
            "OcrOnly card must remain visible when hide_source_text=true"
        );
        assert!(
            (dict_hidden_h - dict_full_h).abs() < 0.5,
            "DictionarySummary card must remain visible when hide_source_text=true"
        );

        // Re-establish `hide_source = false` widget rects in egui memory, then click Entry #2's
        // SentenceCard(index=0) copy button -> must copy Entry #2 (NOT Entry #1).
        let (_, copy2_rect, _, _, _, _) = run_entries_pass(false, Vec::new());
        let target = copy2_rect.center();
        let _ = run_entries_pass(
            false,
            vec![
                egui::Event::PointerMoved(target),
                egui::Event::PointerButton {
                    pos: target,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
        let (_, _, _, _, feedback, release_out) = run_entries_pass(
            false,
            vec![
                egui::Event::PointerMoved(target),
                egui::Event::PointerButton {
                    pos: target,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
        assert_eq!(feedback, Some(CopyTargetId::HistorySentenceCard(id2, 0)));
        assert!(
            release_out
                .platform_output
                .commands
                .contains(&egui::OutputCommand::CopyText("2番目の訳文。".to_string()))
        );

        // Clear-All empties `history_log` and resets `result_view` to `Empty`.
        app.clear_all_outputs();
        assert!(app.history_log.is_empty());
        assert!(matches!(app.result_view, ResultView::Empty));
        assert_eq!(app.status_message, "出力履歴をクリアしました。");
    }

    fn read_test_result_pane_metrics(ctx: &egui::Context) -> TestResultPaneMetrics {
        ctx.data(|d| {
            d.get_temp::<TestResultPaneMetrics>(Id::new("test_result_pane_metrics"))
                .unwrap_or_default()
        })
    }

    #[test]
    fn list_edit_mode_toggle_visibility_and_auto_reset_lifecycle() {
        let ctx = egui::Context::default();
        ctx.options_mut(|o| o.warn_on_id_clash = true);

        let cred_store: Arc<dyn CredentialStore> =
            Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));
        let mut app = TranslatorApp::new(
            &ctx,
            AppConfig {
                split_orientation: SplitOrientation::TopBottom,
                history_retain_mode: false,
                ..AppConfig::default()
            },
            None,
            None,
            cred_store,
            None,
            None,
        );

        let mut frame = eframe::Frame::_new_kittest();
        let min_viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(420.0, 360.0));
        let mut run_app_pass = |app: &mut TranslatorApp, events: Vec<egui::Event>| {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(min_viewport),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    eframe::App::update(app, ctx, &mut frame);
                },
            );
            read_test_result_pane_metrics(&ctx)
        };

        // 1. When `history_retain_mode == false`, `"編集"` pill is completely absent.
        let _ = run_app_pass(&mut app, Vec::new());
        let m_no_retain = run_app_pass(&mut app, Vec::new());
        assert!(
            m_no_retain.edit_pill_rect.is_none(),
            "Edit pill must be hidden when history_retain_mode == false"
        );

        // 2. Enable `history_retain_mode = true` and populate entries: `"編集"` pill appears and
        // fits cleanly on a single row within the 420.0 px minimum viewport width without overlap.
        app.set_history_retain_mode(true);
        let id1 = app.history_log.push(HistoryEntryKind::OcrOnly {
            extracted_text: "Sample row 1".to_string(),
            source_label: "ホットキー".to_string(),
        });
        let _ = run_app_pass(&mut app, Vec::new());
        let m_retain = run_app_pass(&mut app, Vec::new());
        let edit_rect = m_retain
            .edit_pill_rect
            .expect("Edit pill must appear when history_retain_mode == true");

        assert!(m_retain.retain_pill_rect.min.x >= 0.0);
        assert!(m_retain.retain_pill_rect.max.x <= m_retain.hide_source_pill_rect.min.x + 0.5);
        assert!(m_retain.hide_source_pill_rect.max.x <= edit_rect.min.x + 0.5);
        assert!(
            edit_rect.max.x < m_retain.copy_all_rect.min.x,
            "Edit pill ({edit_rect:?}) overlapped Copy-All ({:?}) at 420px width",
            m_retain.copy_all_rect
        );
        assert!(m_retain.copy_all_rect.max.x <= m_retain.clear_all_rect.min.x + 0.5);
        assert!(
            m_retain.clear_all_rect.max.x <= 420.0,
            "Clear-All overflowed 420px viewport: {:?}",
            m_retain.clear_all_rect
        );
        assert!((edit_rect.center().y - m_retain.retain_pill_rect.center().y).abs() < 0.5);
        assert!((edit_rect.center().y - m_retain.clear_all_rect.center().y).abs() < 0.5);

        // 3. Click `"編集"` pill on -> verify session-only (zero persistence in serialized AppConfig).
        let edit_center = edit_rect.center();
        let _ = run_app_pass(
            &mut app,
            vec![
                egui::Event::PointerMoved(edit_center),
                egui::Event::PointerButton {
                    pos: edit_center,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
        let _ = run_app_pass(
            &mut app,
            vec![
                egui::Event::PointerMoved(edit_center),
                egui::Event::PointerButton {
                    pos: edit_center,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
        assert!(app.list_edit_mode);
        app.toggle_redo_history_entry(&ctx, id1);
        assert_eq!(app.pending_replace_entry_id, Some(id1));

        let serialized_cfg =
            serde_json::to_string(&app.config).expect("AppConfig serialization must succeed");
        assert!(!serialized_cfg.contains("list_edit_mode"));
        assert!(!serialized_cfg.contains("pending_replace"));

        // 4. Escape key cancels `pending_replace_entry_id` without exiting `list_edit_mode`.
        let _ = run_app_pass(
            &mut app,
            vec![egui::Event::Key {
                key: Key::Escape,
                physical_key: Some(Key::Escape),
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
        );
        assert!(app.list_edit_mode);
        assert_eq!(app.pending_replace_entry_id, None);
        assert_eq!(app.status_message, "ロウの差し替え待機を解除しました。");

        // 5. Toggling `"編集"` off resets `list_edit_mode` and `pending_replace_entry_id`.
        app.toggle_redo_history_entry(&ctx, id1);
        assert_eq!(app.pending_replace_entry_id, Some(id1));
        app.set_list_edit_mode(false);
        assert!(!app.list_edit_mode);
        assert_eq!(app.pending_replace_entry_id, None);

        // 6. Toggling `"履歴保持"` off resets `list_edit_mode` and `pending_replace_entry_id`.
        app.set_list_edit_mode(true);
        app.toggle_redo_history_entry(&ctx, id1);
        assert!(app.list_edit_mode);
        assert_eq!(app.pending_replace_entry_id, Some(id1));
        app.set_history_retain_mode(false);
        assert!(!app.list_edit_mode);
        assert_eq!(app.pending_replace_entry_id, None);

        // 7. Clicking Clear-All (`clear_all_outputs`) resets `list_edit_mode` and `pending_replace_entry_id`.
        app.set_history_retain_mode(true);
        app.set_list_edit_mode(true);
        app.toggle_redo_history_entry(&ctx, id1);
        app.clear_all_outputs();
        assert!(!app.list_edit_mode);
        assert_eq!(app.pending_replace_entry_id, None);
        assert!(app.history_log.is_empty());
    }

    #[test]
    fn list_edit_mode_delete_and_in_place_redo_via_ocr_only_and_re_ocr() {
        let ctx = egui::Context::default();
        ctx.options_mut(|o| o.warn_on_id_clash = true);

        let (worker_tx, worker_cmd_rx) = mpsc::channel();
        let (_worker_evt_tx, worker_rx) = mpsc::channel();
        let (_capture_tx, capture_rx) = mpsc::channel();
        let (ocr_tx, _ocr_cmd_rx) = mpsc::channel();
        let (ocr_evt_tx, ocr_rx) = mpsc::channel();
        let cred_store: Arc<dyn CredentialStore> =
            Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));

        let cfg = AppConfig {
            split_orientation: SplitOrientation::TopBottom,
            ocr_only_mode: true,
            history_retain_mode: true,
            ..AppConfig::default()
        };

        let mut app = TranslatorApp {
            endpoint_draft: cfg.azure_endpoint.clone(),
            region_draft: cfg.azure_region.clone(),
            config: cfg,
            config_store: None,
            quota_store: None,
            fallback_quota: QuotaUsage::default(),
            cred_store,
            loaded_system_fonts: HashMap::new(),
            loaded_cjk_fallback_fonts: Vec::new(),
            applied_font_key: Some(("Yu Gothic UI".to_string(), false)),
            applied_theme_key: None,
            direction: LanguageDirection::AutoJaEn,
            query_mode: QueryMode::Auto,
            input_text: String::new(),
            ime_preedit_active: false,
            suppress_ime_enter_until_release: false,
            result_view: ResultView::Empty,
            history_log: HistoryLog::new(),
            hide_source_text: false,
            list_edit_mode: true,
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
            api_key_draft: String::new(),
            show_api_key: false,
            has_saved_api_key: true,
            manual_quota_draft: "0".to_string(),
            confirm_quota_reset: false,
            status_message: String::new(),
            status_is_error: false,
            pending_programmatic_resize_frames: 0,
            tray_handle: None,
            window_hidden: Arc::new(AtomicBool::new(false)),
            exit_requested: false,
            recording_hotkey: None,
            hotkey_record_hint: None,
            toggle_hotkey_status: HotkeyRegStatus::Disabled,
            ocr_hotkey_status: HotkeyRegStatus::Disabled,
            capture_ctrl: None,
            capture_rx,
            ocr_tx,
            ocr_evt_tx,
            ocr_rx,
            ocr_in_flight: false,
            ocr_models_dir: PathBuf::from("models"),
            ocr_manifest: crate::ocr::manifest::builtin_models_manifest(),
            installed_ocr_models: Vec::new(),
            active_ocr_model_id_shared: Arc::new(Mutex::new("en-ocrs".to_string())),
            ocr_manifest_url_draft: String::new(),
            ocr_manifest_fetch_in_flight: false,
            active_ocr_download: None,
            ctrl_v_down_latched: false,
        };

        let id1 = app.history_log.push(HistoryEntryKind::OcrOnly {
            extracted_text: "Row 1 text".to_string(),
            source_label: "ホットキー".to_string(),
        });
        let id2 = app.history_log.push(HistoryEntryKind::OcrOnly {
            extracted_text: "Row 2 typo".to_string(),
            source_label: "ホットキー".to_string(),
        });
        let id3 = app.history_log.push(HistoryEntryKind::OcrOnly {
            extracted_text: "Row 3 text".to_string(),
            source_label: "ホットキー".to_string(),
        });

        let mut frame = eframe::Frame::_new_kittest();
        let viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(480.0, 640.0));
        let mut run_pass = |app: &mut TranslatorApp, events: Vec<egui::Event>| {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(viewport),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    eframe::App::update(app, ctx, &mut frame);
                },
            );
            read_test_result_pane_metrics(&ctx)
        };

        // 1. Click Redo button on `row2` -> loads `row2` text into `input_text` and arms `id2`.
        let metrics = run_pass(&mut app, Vec::new());
        assert_eq!(metrics.editable_rows.len(), 3);
        let redo2_center = metrics.editable_rows[1].redo_rect.center();
        let _ = run_pass(
            &mut app,
            vec![
                egui::Event::PointerMoved(redo2_center),
                egui::Event::PointerButton {
                    pos: redo2_center,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
        let _ = run_pass(
            &mut app,
            vec![
                egui::Event::PointerMoved(redo2_center),
                egui::Event::PointerButton {
                    pos: redo2_center,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
        assert_eq!(app.pending_replace_entry_id, Some(id2));
        assert_eq!(app.input_text, "Row 2 typo");

        // 2. Edit text and commit via `Ctrl+Enter` in `OCRのみ` mode -> zero Azure API calls,
        // preserves `[id1, id2, id3]` order and `id2`, and does not scroll to bottom.
        app.input_text = "Row 2 fixed locally".to_string();
        let _ = run_pass(&mut app, Vec::new());
        let _ = run_pass(
            &mut app,
            vec![enter_key_event(Modifiers::CTRL)],
        );
        assert_eq!(app.pending_replace_entry_id, None);
        assert!(!app.scroll_history_to_bottom);
        assert!(
            worker_cmd_rx.try_recv().is_err(),
            "OCR-only in-place text commit must dispatch zero Azure worker commands"
        );
        assert_eq!(
            app.history_log
                .entries()
                .iter()
                .map(|e| (e.id, extract_entry_redo_input_text(e)))
                .collect::<Vec<_>>(),
            vec![
                (id1, "Row 1 text".to_string()),
                (id2, "Row 2 fixed locally".to_string()),
                (id3, "Row 3 text".to_string()),
            ]
        );

        // 3. Re-arm Redo on `row2` and apply a re-OCR capture result -> overwrites `row2` in place
        // without growing `history_log` to 4 entries.
        app.toggle_redo_history_entry(&ctx, id2);
        assert_eq!(app.pending_replace_entry_id, Some(id2));
        assert_eq!(app.input_text, "Row 2 fixed locally");

        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            app.apply_ocr_inference_result(
                ctx,
                "再キャプチャ",
                Ok("Row 2 re-captured OCR".to_string()),
            );
        });
        assert_eq!(app.pending_replace_entry_id, None);
        assert!(!app.scroll_history_to_bottom);
        assert!(worker_cmd_rx.try_recv().is_err());
        assert_eq!(app.history_log.len(), 3);
        assert_eq!(
            app.history_log
                .entries()
                .iter()
                .map(|e| (e.id, extract_entry_redo_input_text(e)))
                .collect::<Vec<_>>(),
            vec![
                (id1, "Row 1 text".to_string()),
                (id2, "Row 2 re-captured OCR".to_string()),
                (id3, "Row 3 text".to_string()),
            ]
        );

        // 4. Delete `row1` via clicking its `×` delete button -> leaves `[id2, id3]`.
        let metrics_before_del = run_pass(&mut app, Vec::new());
        let del1_center = metrics_before_del.editable_rows[0].delete_rect.center();
        let _ = run_pass(
            &mut app,
            vec![
                egui::Event::PointerMoved(del1_center),
                egui::Event::PointerButton {
                    pos: del1_center,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
        let _ = run_pass(
            &mut app,
            vec![
                egui::Event::PointerMoved(del1_center),
                egui::Event::PointerButton {
                    pos: del1_center,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
        assert_eq!(
            app.history_log
                .entries()
                .iter()
                .map(|e| (e.id, extract_entry_redo_input_text(e)))
                .collect::<Vec<_>>(),
            vec![
                (id2, "Row 2 re-captured OCR".to_string()),
                (id3, "Row 3 text".to_string()),
            ]
        );
    }

    #[test]
    fn list_edit_mode_in_place_redo_via_azure_translation_and_error_recovery() {
        let ctx = egui::Context::default();
        let (worker_tx, worker_cmd_rx) = mpsc::channel();
        let (worker_evt_tx, worker_rx) = mpsc::channel();
        let (_capture_tx, capture_rx) = mpsc::channel();
        let (ocr_tx, _ocr_cmd_rx) = mpsc::channel();
        let (ocr_evt_tx, ocr_rx) = mpsc::channel();
        let cred_store: Arc<dyn CredentialStore> =
            Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));

        let cfg = AppConfig {
            ocr_only_mode: false,
            history_retain_mode: true,
            ..AppConfig::default()
        };

        let mut app = TranslatorApp {
            endpoint_draft: cfg.azure_endpoint.clone(),
            region_draft: cfg.azure_region.clone(),
            config: cfg,
            config_store: None,
            quota_store: None,
            fallback_quota: QuotaUsage::default(),
            cred_store,
            loaded_system_fonts: HashMap::new(),
            loaded_cjk_fallback_fonts: Vec::new(),
            applied_font_key: Some(("Yu Gothic UI".to_string(), false)),
            applied_theme_key: None,
            direction: LanguageDirection::AutoJaEn,
            query_mode: QueryMode::Auto,
            input_text: String::new(),
            ime_preedit_active: false,
            suppress_ime_enter_until_release: false,
            result_view: ResultView::Empty,
            history_log: HistoryLog::new(),
            hide_source_text: false,
            list_edit_mode: true,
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
            api_key_draft: String::new(),
            show_api_key: false,
            has_saved_api_key: true,
            manual_quota_draft: "0".to_string(),
            confirm_quota_reset: false,
            status_message: String::new(),
            status_is_error: false,
            pending_programmatic_resize_frames: 0,
            tray_handle: None,
            window_hidden: Arc::new(AtomicBool::new(false)),
            exit_requested: false,
            recording_hotkey: None,
            hotkey_record_hint: None,
            toggle_hotkey_status: HotkeyRegStatus::Disabled,
            ocr_hotkey_status: HotkeyRegStatus::Disabled,
            capture_ctrl: None,
            capture_rx,
            ocr_tx,
            ocr_evt_tx,
            ocr_rx,
            ocr_in_flight: false,
            ocr_models_dir: PathBuf::from("models"),
            ocr_manifest: crate::ocr::manifest::builtin_models_manifest(),
            installed_ocr_models: Vec::new(),
            active_ocr_model_id_shared: Arc::new(Mutex::new("en-ocrs".to_string())),
            ocr_manifest_url_draft: String::new(),
            ocr_manifest_fetch_in_flight: false,
            active_ocr_download: None,
            ctrl_v_down_latched: false,
        };

        let make_trans = |src: &str, tgt: &str| HistoryEntryKind::Translation {
            source_lang_badge: "EN".to_string(),
            target_lang: "JA".to_string(),
            cards: vec![SentenceCard {
                index: 0,
                source_text: src.to_string(),
                translated_text: tgt.to_string(),
            }],
            fallback_from_dictionary: false,
        };

        let id1 = app.history_log.push(make_trans("First sentence.", "1文目。"));
        let id2 = app
            .history_log
            .push(make_trans("Mispelled second sentence.", "誤字の2文目。"));
        let id3 = app.history_log.push(make_trans("Third sentence.", "3文目。"));

        // 1. Arm Redo on middle row `id2` and dispatch primary Azure query.
        app.toggle_redo_history_entry(&ctx, id2);
        assert_eq!(app.pending_replace_entry_id, Some(id2));
        assert_eq!(app.input_text, "Mispelled second sentence.");

        app.input_text = "Corrected second sentence with fixed spelling.".to_string();
        app.start_query(&ctx, false);
        assert_eq!(app.pending_replace_entry_id, None);
        assert_eq!(app.in_flight_replace_entry_id, Some(id2));

        let req1 = match worker_cmd_rx.try_recv() {
            Ok(WorkerCommand::ExecuteQuery {
                request_id,
                input_text,
                ..
            }) => {
                assert_eq!(input_text, "Corrected second sentence with fixed spelling.");
                request_id
            }
            other => panic!("Expected first ExecuteQuery, got {}", other.is_ok()),
        };

        // 2. Simulate transient `QueryFailed` -> `pending_replace_entry_id` must be restored to `Some(id2)`!
        worker_evt_tx
            .send(WorkerEvent::QueryFailed {
                request_id: req1,
                error_message: "Simulated transient timeout".to_string(),
                outcomes: Vec::new(),
            })
            .expect("send QueryFailed");
        app.poll_worker_events();
        assert_eq!(app.active_query_id, None);
        assert_eq!(app.in_flight_replace_entry_id, None);
        assert_eq!(
            app.pending_replace_entry_id,
            Some(id2),
            "Armed replacement slot must be restored on QueryFailed"
        );
        assert_eq!(app.history_log.len(), 3);

        // 3. Retry primary query and simulate `TranslationDone` -> overwrites `id2` at index `1`
        // without appending to index `3` or scrolling to bottom.
        app.start_query(&ctx, false);
        let req2 = match worker_cmd_rx.try_recv() {
            Ok(WorkerCommand::ExecuteQuery { request_id, .. }) => request_id,
            other => panic!("Expected retry ExecuteQuery, got {}", other.is_ok()),
        };
        assert_eq!(app.pending_replace_entry_id, None);
        assert_eq!(app.in_flight_replace_entry_id, Some(id2));

        worker_evt_tx
            .send(WorkerEvent::TranslationDone {
                request_id: req2,
                source_lang_badge: "EN".to_string(),
                target_lang: "JA".to_string(),
                cards: vec![SentenceCard {
                    index: 0,
                    source_text: "Corrected second sentence with fixed spelling.".to_string(),
                    translated_text: "修正された2文目。".to_string(),
                }],
                fallback_from_dictionary: false,
                outcomes: Vec::new(),
            })
            .expect("send TranslationDone");
        app.poll_worker_events();

        assert_eq!(app.pending_replace_entry_id, None);
        assert_eq!(app.in_flight_replace_entry_id, None);
        assert!(!app.scroll_history_to_bottom);
        assert_eq!(app.history_log.len(), 3);
        assert_eq!(
            app.history_log
                .entries()
                .iter()
                .map(|e| (e.id, format_entry_primary_text(e)))
                .collect::<Vec<_>>(),
            vec![
                (id1, "1文目。".to_string()),
                (id2, "修正された2文目。".to_string()),
                (id3, "3文目。".to_string()),
            ]
        );
        assert_eq!(
            app.status_message,
            "選択中の履歴ロウを再翻訳して上書きしました。"
        );
    }

    #[test]
    fn list_edit_mode_drag_grip_reorders_rows_via_egui_dnd() {
        let ctx = egui::Context::default();
        ctx.options_mut(|o| o.warn_on_id_clash = true);

        let cred_store: Arc<dyn CredentialStore> =
            Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));
        let mut app = TranslatorApp::new(
            &ctx,
            AppConfig {
                split_orientation: SplitOrientation::TopBottom,
                history_retain_mode: true,
                ..AppConfig::default()
            },
            None,
            None,
            cred_store,
            None,
            None,
        );
        app.set_list_edit_mode(true);

        let id1 = app.history_log.push(HistoryEntryKind::OcrOnly {
            extracted_text: "First bubble".to_string(),
            source_label: "ホットキー".to_string(),
        });
        let id2 = app.history_log.push(HistoryEntryKind::OcrOnly {
            extracted_text: "Second bubble".to_string(),
            source_label: "ホットキー".to_string(),
        });
        let id3 = app.history_log.push(HistoryEntryKind::OcrOnly {
            extracted_text: "Third bubble".to_string(),
            source_label: "ホットキー".to_string(),
        });
        assert_eq!([id1, id2, id3], [1, 2, 3]);

        let mut frame = eframe::Frame::_new_kittest();
        let viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(480.0, 640.0));
        let mut run_pass = |app: &mut TranslatorApp, events: Vec<egui::Event>| {
            let mut active_payload = None;
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(viewport),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    eframe::App::update(app, ctx, &mut frame);
                    active_payload =
                        egui::DragAndDrop::payload::<DraggedHistoryRow>(ctx).map(|p| *p);
                },
            );
            (read_test_result_pane_metrics(&ctx), active_payload)
        };

        // Pass 1: Establish initial widget rects for all 3 editable rows.
        let _ = run_pass(&mut app, Vec::new());
        let (initial_metrics, _) = run_pass(&mut app, Vec::new());
        assert_eq!(initial_metrics.editable_rows.len(), 3);
        assert_eq!(
            initial_metrics
                .editable_rows
                .iter()
                .map(|r| r.entry_id)
                .collect::<Vec<_>>(),
            vec![id1, id2, id3]
        );

        let grip0 = initial_metrics.editable_rows[0].grip_rect.center();
        let below_row2 = Pos2::new(
            grip0.x,
            initial_metrics.editable_rows[2].outer_rect.center().y + 16.0,
        );

        // Pass 2: Move pointer onto row 0's drag grip handle and press Primary button.
        let _ = run_pass(
            &mut app,
            vec![
                egui::Event::PointerMoved(grip0),
                egui::Event::PointerButton {
                    pos: grip0,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
            ],
        );

        // Pass 3: Drag pointer below row 2's midpoint -> `DraggedHistoryRow(id1)` payload is active.
        let (_, mid_drag_payload) =
            run_pass(&mut app, vec![egui::Event::PointerMoved(below_row2)]);
        assert_eq!(mid_drag_payload, Some(DraggedHistoryRow(id1)));

        // Pass 4: Release Primary button below row 2 -> row 0 moves to bottom (`[id2, id3, id1]`).
        let _ = run_pass(
            &mut app,
            vec![
                egui::Event::PointerMoved(below_row2),
                egui::Event::PointerButton {
                    pos: below_row2,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                },
            ],
        );

        assert_eq!(
            app.history_log
                .entries()
                .iter()
                .map(|e| e.id)
                .collect::<Vec<_>>(),
            vec![id2, id3, id1]
        );
        assert_eq!(app.status_message, "履歴ロウの順番を入れ替えました。");
    }

    #[test]
    fn list_edit_mode_delete_undo_bar_restores_middle_and_last_row_and_clears_on_scope_exit() {
        let ctx = egui::Context::default();
        ctx.options_mut(|o| o.warn_on_id_clash = true);

        let cred_store: Arc<dyn CredentialStore> =
            Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));
        let mut app = TranslatorApp::new(
            &ctx,
            AppConfig {
                split_orientation: SplitOrientation::TopBottom,
                history_retain_mode: true,
                ..AppConfig::default()
            },
            None,
            None,
            cred_store,
            None,
            None,
        );
        app.set_list_edit_mode(true);

        let id1 = app.history_log.push(HistoryEntryKind::OcrOnly {
            extracted_text: "Row 1".to_string(),
            source_label: "ホットキー".to_string(),
        });
        let id2 = app.history_log.push(HistoryEntryKind::OcrOnly {
            extracted_text: "Row 2".to_string(),
            source_label: "ホットキー".to_string(),
        });
        let id3 = app.history_log.push(HistoryEntryKind::OcrOnly {
            extracted_text: "Row 3".to_string(),
            source_label: "ホットキー".to_string(),
        });

        let mut frame = eframe::Frame::_new_kittest();
        let min_viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(420.0, 360.0));
        let mut run_pass = |app: &mut TranslatorApp, events: Vec<egui::Event>| {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(min_viewport),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    eframe::App::update(app, ctx, &mut frame);
                },
            );
            read_test_result_pane_metrics(&ctx)
        };

        // 1. Delete middle row `id2` -> Undo bar renders cleanly on 1 horizontal line inside 420.0 px width.
        app.delete_history_entry(id2);
        assert!(app.last_deleted_entry.is_some());
        assert_eq!(
            app.history_log.entries().iter().map(|e| e.id).collect::<Vec<_>>(),
            vec![id1, id3]
        );

        let _ = run_pass(&mut app, Vec::new());
        let bar_metrics = run_pass(&mut app, Vec::new());
        let bar_rect = bar_metrics
            .undo_bar_rect
            .expect("Undo bar must render after single-row deletion");
        let restore_rect = bar_metrics
            .undo_restore_btn_rect
            .expect("Restore button must render in Undo bar");
        let dismiss_rect = bar_metrics
            .undo_dismiss_btn_rect
            .expect("Dismiss button must render in Undo bar");

        assert!(bar_rect.min.x >= 0.0 && bar_rect.max.x <= 420.0);
        assert!(
            bar_rect.height() <= 38.0,
            "Undo bar wrapped onto multiple lines at 420px width: {bar_rect:?}"
        );
        assert!(restore_rect.max.x < dismiss_rect.min.x);
        assert!(dismiss_rect.max.x <= bar_rect.max.x);
        assert!((restore_rect.center().y - dismiss_rect.center().y).abs() < 0.5);

        let serialized_cfg =
            serde_json::to_string(&app.config).expect("AppConfig serialization must succeed");
        assert!(!serialized_cfg.contains("last_deleted"));

        // Click `"元に戻す"` -> restores `id2` back to index `1` with its original `HistoryEntryId`.
        let restore_center = restore_rect.center();
        let _ = run_pass(
            &mut app,
            vec![
                egui::Event::PointerMoved(restore_center),
                egui::Event::PointerButton {
                    pos: restore_center,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
        let _ = run_pass(
            &mut app,
            vec![
                egui::Event::PointerMoved(restore_center),
                egui::Event::PointerButton {
                    pos: restore_center,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
        assert!(app.last_deleted_entry.is_none());
        assert!(!app.scroll_history_to_bottom);
        assert_eq!(
            app.history_log.entries().iter().map(|e| e.id).collect::<Vec<_>>(),
            vec![id1, id2, id3]
        );

        // 2. Deleting the sole remaining row in a 1-entry list still renders the Undo bar while
        // `history_log.is_empty()`, and clicking `"元に戻す"` restores that sole row.
        assert!(app.history_log.remove_by_id(id2));
        assert!(app.history_log.remove_by_id(id3));
        assert_eq!(app.history_log.len(), 1);

        app.delete_history_entry(id1);
        assert!(app.history_log.is_empty());
        assert!(matches!(app.result_view, ResultView::Empty));

        let _ = run_pass(&mut app, Vec::new());
        let empty_metrics = run_pass(&mut app, Vec::new());
        let sole_restore_center = empty_metrics
            .undo_restore_btn_rect
            .expect("Undo bar must remain visible after deleting sole row")
            .center();
        let _ = run_pass(
            &mut app,
            vec![
                egui::Event::PointerMoved(sole_restore_center),
                egui::Event::PointerButton {
                    pos: sole_restore_center,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
        let _ = run_pass(
            &mut app,
            vec![
                egui::Event::PointerMoved(sole_restore_center),
                egui::Event::PointerButton {
                    pos: sole_restore_center,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
        assert_eq!(app.history_log.len(), 1);
        assert_eq!(app.history_log.entries()[0].id, id1);
        assert!(!matches!(app.result_view, ResultView::Empty));

        // 3. Dismiss `×` button clears `last_deleted_entry` while staying in `list_edit_mode`.
        app.delete_history_entry(id1);
        assert!(app.last_deleted_entry.is_some());
        let _ = run_pass(&mut app, Vec::new());
        let dismiss_center = run_pass(&mut app, Vec::new())
            .undo_dismiss_btn_rect
            .expect("Dismiss button present")
            .center();
        let _ = run_pass(
            &mut app,
            vec![
                egui::Event::PointerMoved(dismiss_center),
                egui::Event::PointerButton {
                    pos: dismiss_center,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
        let _ = run_pass(
            &mut app,
            vec![
                egui::Event::PointerMoved(dismiss_center),
                egui::Event::PointerButton {
                    pos: dismiss_center,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
        assert!(app.list_edit_mode);
        assert!(app.last_deleted_entry.is_none());

        // 4. Automatic discard hooks on `set_list_edit_mode(false)`, `set_history_retain_mode(false)`, and `clear_all_outputs()`.
        let id_a = app.history_log.push(HistoryEntryKind::OcrOnly {
            extracted_text: "Temp A".to_string(),
            source_label: String::new(),
        });
        app.delete_history_entry(id_a);
        assert!(app.last_deleted_entry.is_some());
        app.set_list_edit_mode(false);
        assert!(app.last_deleted_entry.is_none());

        app.set_list_edit_mode(true);
        let id_b = app.history_log.push(HistoryEntryKind::OcrOnly {
            extracted_text: "Temp B".to_string(),
            source_label: String::new(),
        });
        app.delete_history_entry(id_b);
        assert!(app.last_deleted_entry.is_some());
        app.set_history_retain_mode(false);
        assert!(app.last_deleted_entry.is_none());

        app.set_history_retain_mode(true);
        app.set_list_edit_mode(true);
        let id_c = app.history_log.push(HistoryEntryKind::OcrOnly {
            extracted_text: "Temp C".to_string(),
            source_label: String::new(),
        });
        app.delete_history_entry(id_c);
        assert!(app.last_deleted_entry.is_some());
        app.clear_all_outputs();
        assert!(app.last_deleted_entry.is_none());
    }

    #[test]
    fn list_edit_mode_ctrl_z_restores_deleted_row_only_when_text_input_unfocused() {
        let ctx = egui::Context::default();
        let cred_store: Arc<dyn CredentialStore> =
            Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));
        let mut app = TranslatorApp::new(
            &ctx,
            AppConfig {
                split_orientation: SplitOrientation::TopBottom,
                history_retain_mode: true,
                ..AppConfig::default()
            },
            None,
            None,
            cred_store,
            None,
            None,
        );
        app.set_list_edit_mode(true);

        let id1 = app.history_log.push(HistoryEntryKind::OcrOnly {
            extracted_text: "First row".to_string(),
            source_label: "ホットキー".to_string(),
        });
        let id2 = app.history_log.push(HistoryEntryKind::OcrOnly {
            extracted_text: "Second row".to_string(),
            source_label: "ホットキー".to_string(),
        });
        app.delete_history_entry(id1);
        assert!(app.last_deleted_entry.is_some());
        assert_eq!(app.history_log.len(), 1);

        let mut frame = eframe::Frame::_new_kittest();
        let viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(480.0, 480.0));
        let ctrl_z_press = || egui::Event::Key {
            key: Key::Z,
            physical_key: Some(Key::Z),
            pressed: true,
            repeat: false,
            modifiers: Modifiers::CTRL,
        };
        let mut run_pass = |app: &mut TranslatorApp, events: Vec<egui::Event>| {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(viewport),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    eframe::App::update(app, ctx, &mut frame);
                },
            );
        };

        // 1. Focus `INPUT_TEXT_EDIT_ID` -> `Ctrl+Z` must NOT hijack text undo or trigger row restoration.
        let input_id = Id::new(INPUT_TEXT_EDIT_ID);
        run_pass(&mut app, Vec::new());
        ctx.memory_mut(|m| m.request_focus(input_id));
        run_pass(&mut app, Vec::new());
        assert!(ctx.memory(|m| m.has_focus(input_id)));
        assert!(ctx.wants_keyboard_input());

        run_pass(&mut app, vec![ctrl_z_press()]);
        assert!(
            app.last_deleted_entry.is_some(),
            "Ctrl+Z while TextEdit is focused must not consume deleted row undo"
        );
        assert_eq!(
            app.history_log.entries().iter().map(|e| e.id).collect::<Vec<_>>(),
            vec![id2]
        );

        // 2. Unfocus `INPUT_TEXT_EDIT_ID` -> `Ctrl+Z` restores `id1` back to index `0`.
        ctx.memory_mut(|m| m.surrender_focus(input_id));
        run_pass(&mut app, Vec::new());
        assert!(!ctx.memory(|m| m.has_focus(input_id)));
        assert!(!ctx.wants_keyboard_input());

        run_pass(&mut app, vec![ctrl_z_press()]);
        assert!(app.last_deleted_entry.is_none());
        assert_eq!(
            app.history_log.entries().iter().map(|e| e.id).collect::<Vec<_>>(),
            vec![id1, id2]
        );
        assert_eq!(
            app.status_message,
            "削除した履歴ロウを元の位置に復元しました。"
        );
    }

    #[test]
    fn list_edit_mode_active_drag_renders_non_interactable_translucent_ghost_with_clamped_preview()
    {
        let ctx = egui::Context::default();
        ctx.options_mut(|o| o.warn_on_id_clash = true);

        let cred_store: Arc<dyn CredentialStore> =
            Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));
        let mut app = TranslatorApp::new(
            &ctx,
            AppConfig {
                split_orientation: SplitOrientation::TopBottom,
                history_retain_mode: true,
                ..AppConfig::default()
            },
            None,
            None,
            cred_store,
            None,
            None,
        );
        app.set_list_edit_mode(true);

        let nine_lines = (1..=9)
            .map(|n| format!("Paragraph line #{n} inside tall speech bubble capture."))
            .collect::<Vec<_>>()
            .join("\n");
        let id1 = app.history_log.push(HistoryEntryKind::OcrOnly {
            extracted_text: nine_lines,
            source_label: "ホットキー".to_string(),
        });
        let id2 = app.history_log.push(HistoryEntryKind::OcrOnly {
            extracted_text: "Short row 2".to_string(),
            source_label: "ホットキー".to_string(),
        });
        let id3 = app.history_log.push(HistoryEntryKind::OcrOnly {
            extracted_text: "Short row 3".to_string(),
            source_label: "ホットキー".to_string(),
        });

        let mut frame = eframe::Frame::_new_kittest();
        let viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(480.0, 760.0));
        let mut run_pass = |app: &mut TranslatorApp, events: Vec<egui::Event>| {
            let mut hit_layer_at_ptr = None;
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(viewport),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    eframe::App::update(app, ctx, &mut frame);
                    if let Some(pos) = ctx.input(|i| i.pointer.latest_pos()) {
                        hit_layer_at_ptr = ctx.layer_id_at(pos);
                    }
                },
            );
            (read_test_result_pane_metrics(&ctx), hit_layer_at_ptr)
        };

        // Pass 1: Establish initial layout and measure tall un-clamped 9-line row 0.
        let _ = run_pass(&mut app, Vec::new());
        let (initial_metrics, _) = run_pass(&mut app, Vec::new());
        assert!(initial_metrics.drag_ghost_rect.is_none());
        let row0_outer = initial_metrics.editable_rows[0].outer_rect;
        assert!(
            row0_outer.height() > 150.0,
            "Expected tall 9-line source row, got {row0_outer:?}"
        );

        let grip0 = initial_metrics.editable_rows[0].grip_rect.center();
        let below_row2 = Pos2::new(
            grip0.x,
            initial_metrics.editable_rows[2].outer_rect.center().y + 18.0,
        );

        // Pass 2: Press Primary button on row 0's grip handle.
        let _ = run_pass(
            &mut app,
            vec![
                egui::Event::PointerMoved(grip0),
                egui::Event::PointerButton {
                    pos: grip0,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
            ],
        );

        // Pass 3: Drag below row 2 while `primary_down` is true -> floating ghost card renders
        // with matching width, 3-line clamped compact height, and `.interactable(false)` hit-testing.
        let (drag_metrics, hit_layer) =
            run_pass(&mut app, vec![egui::Event::PointerMoved(below_row2)]);
        let ghost_rect = drag_metrics
            .drag_ghost_rect
            .expect("Floating drag ghost card must render during active drag");

        assert!(
            (ghost_rect.width() - row0_outer.width()).abs() < 2.0,
            "Ghost width ({}) must match source row width ({})",
            ghost_rect.width(),
            row0_outer.width()
        );
        assert!(
            ghost_rect.height() < 115.0 && ghost_rect.height() < row0_outer.height() * 0.65,
            "Ghost height ({}) must be clamped to 3-line preview vs tall row ({})",
            ghost_rect.height(),
            row0_outer.height()
        );
        assert_ne!(
            hit_layer.map(|l| l.id),
            Some(Id::new("history_dnd_floating_ghost_card")),
            "Non-interactable floating ghost must never intercept pointer hit-testing"
        );

        // Pass 4: Release Primary button -> ghost disappears and drop reordering completes cleanly.
        let (post_drop_metrics, _) = run_pass(
            &mut app,
            vec![
                egui::Event::PointerMoved(below_row2),
                egui::Event::PointerButton {
                    pos: below_row2,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
        assert!(post_drop_metrics.drag_ghost_rect.is_none());
        assert!(app.drag_ghost_anchor.is_none());
        assert_eq!(
            app.history_log.entries().iter().map(|e| e.id).collect::<Vec<_>>(),
            vec![id2, id3, id1]
        );
    }

    #[test]
    fn input_header_ocr_model_selector_fits_420px_and_switches_installed_models() {
        use crate::ocr::manifest::{
            MANIFEST_CACHE_FILENAME, ModelFileRole, ModelFileSpec, OcrEngineType,
        };
        use crate::ocr::storage::{
            InstalledFileRecord, InstalledModelConfig, MODEL_CONFIG_FILENAME,
        };
        use std::sync::atomic::AtomicU64;

        static APP_OCR_UI_COUNTER: AtomicU64 = AtomicU64::new(0);
        let test_id = APP_OCR_UI_COUNTER.fetch_add(1, Ordering::Relaxed);
        let temp_root = std::env::temp_dir().join(format!(
            "azure_translator_tool_app_ocr_selector_{}_{}",
            std::process::id(),
            test_id
        ));
        let _ = fs::remove_dir_all(&temp_root);
        fs::create_dir_all(&temp_root).unwrap();

        struct CleanupDir(PathBuf);
        impl Drop for CleanupDir {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        let _cleanup = CleanupDir(temp_root.clone());

        let models_dir = temp_root.join("models");
        fs::create_dir_all(&models_dir).unwrap();

        // Seed cached remote manifest with a 2nd compatible `ocrs` profile + 1 unsupported `paddle_ctc` profile.
        let cached_manifest = ModelsManifest {
            schema_version: 1,
            models: vec![
                OcrModelCatalogEntry {
                    id: "en-fast-ocrs".to_string(),
                    display_name: "英語OCR (軽量プロファイル)".to_string(),
                    short_label: "英語(軽量)".to_string(),
                    description: "テスト用第2プロファイル".to_string(),
                    version: "1.0.0".to_string(),
                    min_app_version: "0.1.0".to_string(),
                    engine_type: OcrEngineType::Ocrs,
                    files: vec![
                        ModelFileSpec {
                            role: ModelFileRole::DetectionOnnx,
                            filename: "det.onnx".to_string(),
                            url: "https://example.com/det.onnx".to_string(),
                            min_bytes: 16,
                            approx_bytes: 32,
                            sha256: None,
                        },
                        ModelFileSpec {
                            role: ModelFileRole::RecognitionOnnx,
                            filename: "rec.onnx".to_string(),
                            url: "https://example.com/rec.onnx".to_string(),
                            min_bytes: 16,
                            approx_bytes: 32,
                            sha256: None,
                        },
                    ],
                    ..OcrModelCatalogEntry::default()
                },
                OcrModelCatalogEntry {
                    id: "ja-uninstalled-paddle".to_string(),
                    display_name: "日本語・英語 (未導入・Phase4)".to_string(),
                    short_label: "日英(標準)".to_string(),
                    description: "Phase 4 placeholder".to_string(),
                    version: "1.0.0".to_string(),
                    min_app_version: "0.2.0".to_string(),
                    engine_type: OcrEngineType::PaddleCtc,
                    files: vec![ModelFileSpec {
                        role: ModelFileRole::RecognitionOnnx,
                        filename: "rec.onnx".to_string(),
                        url: "https://example.com/ja_rec.onnx".to_string(),
                        min_bytes: 16,
                        approx_bytes: 32,
                        sha256: None,
                    }],
                    ..OcrModelCatalogEntry::default()
                },
            ],
        };
        fs::write(
            models_dir.join(MANIFEST_CACHE_FILENAME),
            serde_json::to_string_pretty(&cached_manifest).unwrap(),
        )
        .unwrap();

        // Install both `"en-ocrs"` and `"en-fast-ocrs"` on disk (leaving `"ja-uninstalled-paddle"` uninstalled).
        let en_dir = models_dir.join("en-ocrs");
        fs::create_dir_all(&en_dir).unwrap();
        let det_path_1 = en_dir.join("text-detection.onnx");
        let rec_path_1 = en_dir.join("text-recognition.onnx");
        fs::File::create(&det_path_1)
            .unwrap()
            .set_len(1_000_064)
            .unwrap();
        fs::File::create(&rec_path_1)
            .unwrap()
            .set_len(5_000_064)
            .unwrap();
        let en_cfg = InstalledModelConfig::from_catalog_entry(
            &crate::ocr::manifest::builtin_en_ocrs_entry(),
            vec![
                InstalledFileRecord {
                    role: ModelFileRole::DetectionOnnx,
                    filename: "text-detection.onnx".to_string(),
                    bytes: 1_000_064,
                    sha256: None,
                },
                InstalledFileRecord {
                    role: ModelFileRole::RecognitionOnnx,
                    filename: "text-recognition.onnx".to_string(),
                    bytes: 5_000_064,
                    sha256: None,
                },
            ],
        );
        fs::write(
            en_dir.join(MODEL_CONFIG_FILENAME),
            serde_json::to_string_pretty(&en_cfg).unwrap(),
        )
        .unwrap();

        let fast_dir = models_dir.join("en-fast-ocrs");
        fs::create_dir_all(&fast_dir).unwrap();
        fs::write(fast_dir.join("det.onnx"), [0xAA_u8; 64]).unwrap();
        fs::write(fast_dir.join("rec.onnx"), [0xBB_u8; 64]).unwrap();
        let fast_cfg = InstalledModelConfig::from_catalog_entry(
            &cached_manifest.models[0],
            vec![
                InstalledFileRecord {
                    role: ModelFileRole::DetectionOnnx,
                    filename: "det.onnx".to_string(),
                    bytes: 64,
                    sha256: None,
                },
                InstalledFileRecord {
                    role: ModelFileRole::RecognitionOnnx,
                    filename: "rec.onnx".to_string(),
                    bytes: 64,
                    sha256: None,
                },
            ],
        );
        fs::write(
            fast_dir.join(MODEL_CONFIG_FILENAME),
            serde_json::to_string_pretty(&fast_cfg).unwrap(),
        )
        .unwrap();

        let store = ConfigStore::with_dir(temp_root.clone()).unwrap();
        let ctx = egui::Context::default();
        ctx.options_mut(|o| o.warn_on_id_clash = true);
        let cred_store: Arc<dyn CredentialStore> =
            Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));

        let mut app = TranslatorApp::new(
            &ctx,
            AppConfig {
                split_orientation: SplitOrientation::TopBottom,
                font_size: 22.0, // Test even at maximum 22.0 px user body font size!
                ..AppConfig::default()
            },
            Some(store.clone()),
            None,
            cred_store,
            None,
            None,
        );

        // Only the 2 installed compatible models appear in `installed_ocr_models` (dropdown & tray source).
        let installed_ids: Vec<&str> = app
            .installed_ocr_models
            .iter()
            .map(|m| m.config.id.as_str())
            .collect();
        assert_eq!(installed_ids, vec!["en-ocrs", "en-fast-ocrs"]);
        assert_eq!(app.config.active_ocr_model_id, "en-ocrs");

        let mut frame = eframe::Frame::_new_kittest();
        let min_viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(420.0, 360.0));
        let mut run_pass = |app: &mut TranslatorApp, events: Vec<egui::Event>| {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(min_viewport),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    eframe::App::update(app, ctx, &mut frame);
                },
            );
            ctx.data(|d| {
                d.get_temp::<TestInputPaneMetrics>(Id::new("test_input_pane_metrics"))
                    .unwrap_or_default()
            })
        };

        let _ = run_pass(&mut app, Vec::new());
        let m = run_pass(&mut app, Vec::new());

        let ordered_rects = [
            ("input_label", m.input_label_rect),
            ("char_count", m.char_count_rect),
            ("ocr_only_pill", m.ocr_only_pill_rect),
            ("play_btn", m.play_btn_rect),
            ("enter_toggle", m.enter_toggle_rect),
            ("ocr_model_combo", m.ocr_model_combo_rect),
            ("ocr_viewfinder", m.ocr_viewfinder_rect),
            ("trash_clear", m.trash_clear_rect),
        ];

        let ref_center_y = m.ocr_viewfinder_rect.center().y;
        for (name, r) in ordered_rects {
            assert!(
                r.width() > 8.0 && r.height() > 10.0,
                "Expected valid Input-pane header rect for {name}, got {r:?}"
            );
            assert!(
                r.min.x >= 0.0 && r.max.x <= 420.0,
                "Input-pane header widget {name} ({r:?}) overflowed [0.0, 420.0] viewport"
            );
            assert!(
                (r.center().y - ref_center_y).abs() < 1.5,
                "Input-pane header widget {name} ({r:?}) wrapped off single row (ref_y={ref_center_y})"
            );
        }

        for pair in ordered_rects.windows(2) {
            let (left_name, left_r) = pair[0];
            let (right_name, right_r) = pair[1];
            assert!(
                left_r.max.x <= right_r.min.x + 0.5,
                "Input-pane header widgets {left_name} ({left_r:?}) and {right_name} ({right_r:?}) overlapped at 420px width"
            );
        }

        // Open the OCR model ComboBox via pointer click and confirm clean rendering without ID clashes.
        let combo_center = m.ocr_model_combo_rect.center();
        let _ = run_pass(
            &mut app,
            vec![
                egui::Event::PointerMoved(combo_center),
                egui::Event::PointerButton {
                    pos: combo_center,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
        let _ = run_pass(
            &mut app,
            vec![
                egui::Event::PointerMoved(combo_center),
                egui::Event::PointerButton {
                    pos: combo_center,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
        let _ = run_pass(&mut app, Vec::new());

        // Switch active installed model -> updates config, persisted config.json, and shared active-model state.
        assert!(app.select_active_ocr_model("en-fast-ocrs"));
        assert_eq!(app.config.active_ocr_model_id, "en-fast-ocrs");
        assert_eq!(
            *app.active_ocr_model_id_shared.lock().unwrap(),
            "en-fast-ocrs"
        );
        assert_eq!(store.load().unwrap().active_ocr_model_id, "en-fast-ocrs");

        // Attempting to select an uninstalled/unsupported model ID is safely rejected.
        assert!(!app.select_active_ocr_model("ja-uninstalled-paddle"));
        assert_eq!(app.config.active_ocr_model_id, "en-fast-ocrs");

        // Verify tray snapshot builder reflects switched model and installed list.
        let mut snap = crate::tray::TraySharedSnapshot::from_config(&app.config);
        snap.installed_ocr_models = app
            .installed_ocr_models
            .iter()
            .map(|m| (m.config.id.clone(), m.config.display_name.clone()))
            .collect();
        assert_eq!(snap.active_ocr_model_id, "en-fast-ocrs");
        assert_eq!(snap.installed_ocr_models.len(), 2);
    }
}
