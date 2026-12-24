use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use eframe::egui::{self, Id, Key};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;

use crate::capture::{CaptureOutcomeEvent, read_clipboard_image_rgba};
use crate::config::HotkeyBinding;
use crate::history::HistoryEntryKind;
use crate::ocr::{
    InstalledOcrModel, OcrModelCatalogEntry, OcrWorkerCommand, OcrWorkerEvent,
    delete_installed_model_dir, list_ready_installed_models, load_effective_manifest,
    resolve_models_dir, spawn_ocr_model_download, spawn_remote_manifest_check,
};
use crate::quota::format_chars_with_commas;
use crate::routing::normalize_input_lines;
use crate::tray::{HotkeyRegStatus, OcrTriggerSource, TrayEvent, TrayHandle};

use super::{
    ActiveOcrDownloadState, HotkeySlot, INPUT_TEXT_EDIT_ID, ResultView, SettingsTab, TranslatorApp,
};

pub(super) fn egui_key_to_win32_vk(key: egui::Key) -> Option<u32> {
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

impl TranslatorApp {
    pub(super) fn sync_tray_state(&self) {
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

    pub(super) fn refresh_fallback_hotkey_statuses(&mut self) {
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

    pub(super) fn is_exit_requested(&self) -> bool {
        self.exit_requested
            || self
                .tray_handle
                .as_ref()
                .is_some_and(TrayHandle::is_exit_requested)
    }

    pub(super) fn emit_wake_and_focus_viewport_cmds(&mut self, ctx: &egui::Context) {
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

    pub(super) fn hide_window_to_tray(&mut self, ctx: &egui::Context) {
        self.flush_settings_text_drafts();
        self.cleanup_settings_transient_substates();
        self.reset_unlocked_pair_to_defaults();
        self.copy_feedback = None;
        self.window_hidden.store(true, Ordering::SeqCst);
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
    }

    pub(super) fn handle_tray_event(&mut self, ctx: &egui::Context, evt: TrayEvent) {
        match evt {
            TrayEvent::ShowAndFocusWindow => {
                self.emit_wake_and_focus_viewport_cmds(ctx);
            }
            TrayEvent::HideWindowToTray => {
                self.hide_window_to_tray(ctx);
            }
            TrayEvent::OpenSettings => {
                self.emit_wake_and_focus_viewport_cmds(ctx);
                self.open_settings_modal(None);
            }
            TrayEvent::OpenOcrSettings => {
                self.emit_wake_and_focus_viewport_cmds(ctx);
                self.open_settings_modal(Some(SettingsTab::Ocr));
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

    pub(super) fn poll_tray_events(&mut self, ctx: &egui::Context) {
        let mut drained = Vec::new();
        if let Some(tray) = &self.tray_handle {
            while let Some(evt) = tray.try_recv() {
                drained.push(evt);
            }
        }

        for evt in drained {
            self.handle_tray_event(ctx, evt);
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

    pub(super) fn refresh_ocr_model_status(&mut self) {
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

    pub(super) fn prompt_missing_ocr_models(&mut self) {
        self.open_settings_modal(Some(SettingsTab::Ocr));
        self.set_status(
            "OCRモデルが未導入です。設定画面の「OCRモデル」からダウンロードしてください。",
            true,
        );
    }

    pub(super) fn start_ocr_model_download(&mut self, ctx: &egui::Context, entry: OcrModelCatalogEntry) {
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

    pub(super) fn cancel_active_ocr_model_download(&mut self) {
        if let Some(dl) = &self.active_ocr_download {
            dl.cancel_flag.store(true, Ordering::SeqCst);
            self.set_status(
                format!("「{}」のダウンロード中止を要求しました...", dl.display_name),
                false,
            );
        }
    }

    pub(super) fn delete_ocr_model_by_id(&mut self, model_id: &str) {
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

    pub(super) fn trigger_ocr_manifest_update_check(&mut self, ctx: &egui::Context) {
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

    pub(super) fn handle_ocr_capture_request(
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

    pub(super) fn poll_capture_events(&mut self, ctx: &egui::Context) {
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

    pub(super) fn poll_ocr_events(&mut self, ctx: &egui::Context) {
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

    pub(super) fn poll_clipboard_image_paste(&mut self, ctx: &egui::Context) {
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
}
