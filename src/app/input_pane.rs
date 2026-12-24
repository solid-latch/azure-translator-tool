#[cfg(test)]
use eframe::egui::Rect;
use eframe::egui::{
    self, Align, Color32, FontId, Id, Key, Layout, RichText, ScrollArea, TextStyle, Ui,
};

use crate::icons::{InputPaneIcon, input_pane_icon_button, toggle_pill_button};
use crate::quota::format_chars_with_commas;
use crate::routing::normalize_input_lines;
use crate::tray::OcrTriggerSource;

use super::{
    INPUT_HEADER_OCR_COMBO_WIDTH, INPUT_TEXT_EDIT_ID, SettingsTab, TranslatorApp, reading_palette,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SubmitTrigger {
    None,
    BareEnter,
    CtrlEnter,
}

#[cfg(test)]
pub(super) fn evaluate_ime_safe_submit(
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

pub(super) fn filter_input_ime_and_enter_events(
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

#[cfg(test)]
#[derive(Clone, Copy, Debug)]
pub(super) struct TestInputPaneMetrics {
    pub(super) input_label_rect: Rect,
    pub(super) char_count_rect: Rect,
    pub(super) ocr_only_pill_rect: Rect,
    pub(super) play_btn_rect: Rect,
    pub(super) enter_toggle_rect: Rect,
    pub(super) ocr_model_combo_rect: Rect,
    pub(super) ocr_model_manager_btn_rect: Rect,
    pub(super) ocr_viewfinder_rect: Rect,
    pub(super) trash_clear_rect: Rect,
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
            ocr_model_manager_btn_rect: Rect::NOTHING,
            ocr_viewfinder_rect: Rect::NOTHING,
            trash_clear_rect: Rect::NOTHING,
        }
    }
}

impl TranslatorApp {
    pub(super) fn render_input_pane(&mut self, ctx: &egui::Context, ui: &mut Ui) {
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
                                let btn_resp = ui.button("モデルを入手 (設定を開く)...");
                                #[cfg(test)]
                                {
                                    input_metrics.ocr_model_manager_btn_rect = btn_resp.rect;
                                }
                                if btn_resp.clicked() {
                                    open_model_manager_modal = true;
                                }
                            } else {
                                for (id, display_name, is_active) in &installed_options {
                                    if ui.selectable_label(*is_active, display_name).clicked() {
                                        switch_model_target = Some(id.clone());
                                    }
                                }
                                ui.separator();
                                let btn_resp = ui.button("モデル追加・管理...");
                                #[cfg(test)]
                                {
                                    input_metrics.ocr_model_manager_btn_rect = btn_resp.rect;
                                }
                                if btn_resp.clicked() {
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
            self.open_settings_modal(Some(SettingsTab::Ocr));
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
}
