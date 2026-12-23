use chrono::Utc;
use eframe::egui::{
    self, Align, Color32, FontId, Layout, Rect, RichText, ScrollArea, Stroke, TextStyle, Ui,
};

use crate::config::{
    FONT_CANDIDATES, FONT_SIZE_MAX, FONT_SIZE_MIN, HotkeyBinding, OCR_DELAY_SECS_MAX,
    OCR_DELAY_SECS_MIN,
};
use crate::languages::{
    LanguageInfo, NONE_LANG_CODE, build_source_dropdown_groups, build_target_dropdown_groups,
    language_display_name, matches_language_search,
};
use crate::ocr::{OcrModelCatalogEntry, is_newer_version, open_models_root_directory};
use crate::quota::format_chars_with_commas;
use crate::tray::HotkeyRegStatus;

use super::{
    ActiveOcrDownloadState, HotkeySlot, SETTINGS_API_TOGGLE_BTN_WIDTH, SETTINGS_GRID_COL_GAP,
    SETTINGS_GRID_ROW_GAP, SETTINGS_LABEL_COL_WIDTH, TranslatorApp, paint_subtle_card_divider,
    reading_palette,
};

impl TranslatorApp {
    pub(super) fn render_settings_modal(&mut self, ctx: &egui::Context) {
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
        egui::Window::new(
            "設定 (外観 / 翻訳・言語 / 常駐・ホットキー・OCR / Azure API / F0 クォータ)",
        )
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

    pub(super) fn render_settings_modal_contents(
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

                        // Card 2: Translation & Language Management
                        let card_lang_rect = render_settings_section_card(
                            ui,
                            dark,
                            primary_reading_fg,
                            secondary_reading_fg,
                            "翻訳・言語設定",
                            None,
                            |ui| {
                                ui.style_mut().spacing.item_spacing = egui::vec2(8.0, 8.0);
                                let ui_lang = self.config.ui_language.clone();

                                egui::Grid::new("settings_translation_lang_grid")
                                    .num_columns(2)
                                    .spacing([SETTINGS_GRID_COL_GAP, SETTINGS_GRID_ROW_GAP])
                                    .show(ui, |ui| {
                                        render_settings_grid_label(
                                            ui,
                                            "母国語入力時の翻訳先",
                                            secondary_reading_fg,
                                        );
                                        let fb_row = ui.horizontal(|ui| {
                                            let (_, fb_priority_group, fb_remaining_group) =
                                                build_target_dropdown_groups(
                                                    &ui_lang,
                                                    &self.config.priority_languages,
                                                );
                                            let mut next_fallback =
                                                self.config.fallback_target_lang.clone();
                                            let combo_resp = egui::ComboBox::from_id_salt(
                                                "settings_fallback_target_lang",
                                            )
                                            .width(185.0)
                                            .truncate()
                                            .height(320.0)
                                            .selected_text(language_display_name(
                                                &next_fallback,
                                                &ui_lang,
                                            ))
                                            .show_ui(ui, |ui| {
                                                ui.set_min_width(230.0);
                                                ui.selectable_value(
                                                    &mut next_fallback,
                                                    NONE_LANG_CODE.to_string(),
                                                    language_display_name(NONE_LANG_CODE, &ui_lang),
                                                );
                                                if !fb_priority_group.is_empty() {
                                                    ui.separator();
                                                    for info in &fb_priority_group {
                                                        ui.selectable_value(
                                                            &mut next_fallback,
                                                            info.code.to_string(),
                                                            language_display_name(
                                                                info.code, &ui_lang,
                                                            ),
                                                        );
                                                    }
                                                }
                                                if !fb_remaining_group.is_empty() {
                                                    ui.separator();
                                                    for info in &fb_remaining_group {
                                                        ui.selectable_value(
                                                            &mut next_fallback,
                                                            info.code.to_string(),
                                                            language_display_name(
                                                                info.code, &ui_lang,
                                                            ),
                                                        );
                                                    }
                                                }
                                            })
                                            .response;
                                            #[cfg(test)]
                                            {
                                                metrics.fallback_combo_rect = combo_resp.rect;
                                            }
                                            if next_fallback != self.config.fallback_target_lang {
                                                self.config.fallback_target_lang = next_fallback;
                                                self.save_config();
                                            }
                                            combo_resp.on_hover_text(
                                                "「自動 → アプリ設定言語」の基本状態で母国語を入力した際、自動的に折り返して翻訳する第2言語を設定します。",
                                            );
                                        });
                                        metrics.col2_left_x[1] = fb_row.response.rect.min.x;
                                        ui.end_row();
                                    });

                                ui.label(
                                    RichText::new(
                                        "※「翻訳元: 自動 → 翻訳先: アプリ設定言語」の基本状態で母国語が検出された時のみ適用されます。",
                                    )
                                    .small()
                                    .color(ui.visuals().weak_text_color()),
                                );

                                ui.add_space(6.0);
                                ui.separator();
                                ui.add_space(4.0);

                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("プルダウン上位表示言語")
                                            .strong()
                                            .color(primary_reading_fg),
                                    );
                                    ui.label(
                                        RichText::new(format!(
                                            "({}件)",
                                            self.config.priority_languages.len()
                                        ))
                                        .small()
                                        .color(ui.visuals().weak_text_color()),
                                    );
                                    ui.with_layout(
                                        Layout::right_to_left(Align::Center),
                                        |ui| {
                                            let can_restore =
                                                !self.is_default_priority_languages();
                                            let restore_tooltip =
                                                "上位表示言語リストを初期設定の主要10言語に戻します。";
                                            let restore_resp = ui
                                                .add_enabled(
                                                    can_restore,
                                                    egui::Button::new("初期値に戻す")
                                                        .min_size(egui::vec2(104.0, 26.0)),
                                                )
                                                .on_hover_text(restore_tooltip)
                                                .on_disabled_hover_text(restore_tooltip);
                                            #[cfg(test)]
                                            {
                                                metrics.restore_defaults_btn_rect =
                                                    restore_resp.rect;
                                            }
                                            if restore_resp.clicked() {
                                                let _ = self
                                                    .settings_restore_default_priority_languages();
                                            }
                                        },
                                    );
                                });

                                let (priority_group, remaining_group) =
                                    build_source_dropdown_groups(
                                        &self.config.priority_languages,
                                        &ui_lang,
                                    );
                                let filtered_available: Vec<&'static LanguageInfo> =
                                    remaining_group
                                        .into_iter()
                                        .filter(|info| {
                                            matches_language_search(
                                                info,
                                                &self.settings_lang_search_query,
                                            )
                                        })
                                        .collect();

                                if let Some(sel_prio) =
                                    self.settings_selected_priority_lang.as_deref()
                                    && !priority_group
                                        .iter()
                                        .any(|info| info.code.eq_ignore_ascii_case(sel_prio))
                                {
                                    self.settings_selected_priority_lang = None;
                                }
                                if let Some(sel_avail) =
                                    self.settings_selected_available_lang.as_deref()
                                    && priority_group
                                        .iter()
                                        .any(|info| info.code.eq_ignore_ascii_case(sel_avail))
                                {
                                    self.settings_selected_available_lang = None;
                                }

                                let selected_priority_idx = self
                                    .settings_selected_priority_lang
                                    .as_deref()
                                    .and_then(|sel| {
                                        priority_group.iter().position(|info| {
                                            info.code.eq_ignore_ascii_case(sel)
                                        })
                                    });
                                let selected_available_code = self
                                    .settings_selected_available_lang
                                    .as_deref()
                                    .and_then(|sel| {
                                        filtered_available
                                            .iter()
                                            .find(|info| info.code.eq_ignore_ascii_case(sel))
                                            .map(|info| info.code)
                                    });

                                let total_w = ui.available_width();
                                let center_col_w = 86.0_f32;
                                let col_gap = 8.0_f32;
                                let pane_w = ((total_w - center_col_w - col_gap * 2.0) * 0.5)
                                    .floor()
                                    .max(150.0);
                                let top_strip_h = 28.0_f32;
                                let strip_gap_y = 6.0_f32;
                                let list_h = 188.0_f32;
                                let list_margin_xy = 6_i8;
                                let list_frame_pad = (f32::from(list_margin_xy) + 1.0) * 2.0;
                                let inner_scroll_w = (pane_w - list_frame_pad).max(80.0);
                                let list_outer_h = list_h + list_frame_pad;
                                let col_total_h = top_strip_h + strip_gap_y + list_outer_h;

                                let list_box_fill = if dark {
                                    Color32::from_rgb(20, 25, 34)
                                } else {
                                    Color32::from_rgb(248, 250, 252)
                                };
                                let list_box_stroke = Stroke::new(
                                    1.0_f32,
                                    if dark {
                                        Color32::from_rgb(44, 52, 68)
                                    } else {
                                        Color32::from_rgb(215, 223, 234)
                                    },
                                );

                                let mut pending_add_code: Option<String> = None;
                                let mut pending_remove_code: Option<String> = None;
                                let mut pending_move_up = false;
                                let mut pending_move_down = false;

                                ui.horizontal(|ui| {
                                    ui.style_mut().spacing.item_spacing =
                                        egui::vec2(col_gap, 0.0);

                                    // Left Column: In-List (上位に表示する言語)
                                    ui.allocate_ui_with_layout(
                                        egui::vec2(pane_w, col_total_h),
                                        Layout::top_down(Align::Min),
                                        |ui| {
                                            ui.set_min_width(pane_w);
                                            ui.set_max_width(pane_w);
                                            ui.style_mut().spacing.item_spacing.y = strip_gap_y;

                                            ui.allocate_ui_with_layout(
                                                egui::vec2(pane_w, top_strip_h),
                                                Layout::left_to_right(Align::Center),
                                                |ui| {
                                                    ui.set_min_size(egui::vec2(
                                                        pane_w,
                                                        top_strip_h,
                                                    ));
                                                    ui.set_max_size(egui::vec2(
                                                        pane_w,
                                                        top_strip_h,
                                                    ));
                                                    ui.label(
                                                        RichText::new("上位に表示（上から順）")
                                                            .size(12.0)
                                                            .color(secondary_reading_fg),
                                                    );
                                                },
                                            );

                                            let prio_frame_resp = egui::Frame::new()
                                                .fill(list_box_fill)
                                                .stroke(list_box_stroke)
                                                .corner_radius(egui::CornerRadius::same(6))
                                                .inner_margin(egui::Margin::symmetric(
                                                    list_margin_xy,
                                                    list_margin_xy,
                                                ))
                                                .show(ui, |ui| {
                                                    ui.set_min_width(inner_scroll_w);
                                                    ui.set_max_width(inner_scroll_w);
                                                    ScrollArea::vertical()
                                                        .id_salt("settings_priority_langs_scroll")
                                                        .max_height(list_h)
                                                        .min_scrolled_height(list_h)
                                                        .auto_shrink([false, false])
                                                        .show(ui, |ui| {
                                                            ui.style_mut().wrap_mode = Some(
                                                                egui::TextWrapMode::Truncate,
                                                            );
                                                            ui.style_mut()
                                                                .spacing
                                                                .item_spacing
                                                                .y = 2.0;
                                                            ui.style_mut()
                                                                .spacing
                                                                .button_padding =
                                                                egui::vec2(6.0, 3.0);
                                                            ui.style_mut()
                                                                .spacing
                                                                .interact_size
                                                                .y = 22.0;

                                                            if priority_group.is_empty() {
                                                                ui.allocate_ui_with_layout(
                                                                    egui::vec2(
                                                                        ui.available_width(),
                                                                        (list_h - 8.0).max(40.0),
                                                                    ),
                                                                    Layout::centered_and_justified(
                                                                        egui::Direction::TopDown,
                                                                    ),
                                                                    |ui| {
                                                                        ui.label(
                                                                            RichText::new(
                                                                                "（上位表示なし）",
                                                                            )
                                                                            .small()
                                                                            .color(
                                                                                ui.visuals()
                                                                                    .weak_text_color(),
                                                                            ),
                                                                        );
                                                                    },
                                                                );
                                                            } else {
                                                                ui.with_layout(
                                                                    Layout::top_down_justified(
                                                                        Align::Min,
                                                                    ),
                                                                    |ui| {
                                                                        for (idx, info) in
                                                                            priority_group
                                                                                .iter()
                                                                                .enumerate()
                                                                        {
                                                                            let is_selected =
                                                                                selected_priority_idx
                                                                                    == Some(idx);
                                                                            let disp_name =
                                                                                language_display_name(
                                                                                    info.code,
                                                                                    &ui_lang,
                                                                                );
                                                                            let row_label =
                                                                                format!(
                                                                                    "{}. {}",
                                                                                    idx + 1,
                                                                                    disp_name
                                                                                );
                                                                            let resp = ui
                                                                                .selectable_label(
                                                                                    is_selected,
                                                                                    row_label,
                                                                                )
                                                                                .on_hover_text(
                                                                                    format!(
                                                                                        "{} ({})",
                                                                                        disp_name,
                                                                                        info.code
                                                                                    ),
                                                                                );
                                                                            if resp
                                                                                .double_clicked()
                                                                            {
                                                                                pending_remove_code =
                                                                                    Some(
                                                                                        info.code
                                                                                            .to_string(),
                                                                                    );
                                                                            } else if resp
                                                                                .clicked()
                                                                            {
                                                                                self.settings_selected_priority_lang =
                                                                                    Some(
                                                                                        info.code
                                                                                            .to_string(),
                                                                                    );
                                                                            }
                                                                        }
                                                                    },
                                                                );
                                                            }
                                                        });
                                                });
                                            #[cfg(test)]
                                            {
                                                metrics.priority_list_frame_rect =
                                                    prio_frame_resp.response.rect;
                                            }
                                            let _ = prio_frame_resp;
                                        },
                                    );

                                    // Center Column: Action Buttons
                                    let center_col_resp = ui.allocate_ui_with_layout(
                                        egui::vec2(center_col_w, col_total_h),
                                        Layout::top_down(Align::Center),
                                        |ui| {
                                            ui.set_min_size(egui::vec2(
                                                center_col_w,
                                                col_total_h,
                                            ));
                                            ui.set_max_width(center_col_w);
                                            ui.style_mut().spacing.button_padding =
                                                egui::vec2(6.0, 4.0);
                                            ui.style_mut().spacing.item_spacing.y = 0.0;

                                            let btn_stack_h =
                                                26.0 * 4.0 + 6.0 + 14.0 + 6.0;
                                            let top_pad = top_strip_h
                                                + strip_gap_y
                                                + ((list_outer_h - btn_stack_h) * 0.5).max(0.0);
                                            ui.add_space(top_pad);
                                            ui.style_mut().spacing.item_spacing.y = 6.0;

                                            let add_tooltip = "選択した対応言語を上位リストの末尾に追加します（ダブルクリックでも追加可能）";
                                            let add_resp = ui
                                                .add_enabled(
                                                    selected_available_code.is_some(),
                                                    egui::Button::new("← 追加").min_size(
                                                        egui::vec2(center_col_w, 26.0),
                                                    ),
                                                )
                                                .on_hover_text(add_tooltip)
                                                .on_disabled_hover_text(add_tooltip);
                                            #[cfg(test)]
                                            {
                                                metrics.add_lang_btn_rect = add_resp.rect;
                                            }
                                            if add_resp.clicked()
                                                && let Some(code) = selected_available_code
                                            {
                                                pending_add_code = Some(code.to_string());
                                            }

                                            let remove_tooltip = "選択した言語を上位リストから外し、通常の名前順リストへ戻します（ダブルクリックでも除外可能）";
                                            let remove_resp = ui
                                                .add_enabled(
                                                    selected_priority_idx.is_some(),
                                                    egui::Button::new("除外 →").min_size(
                                                        egui::vec2(center_col_w, 26.0),
                                                    ),
                                                )
                                                .on_hover_text(remove_tooltip)
                                                .on_disabled_hover_text(remove_tooltip);
                                            #[cfg(test)]
                                            {
                                                metrics.remove_lang_btn_rect = remove_resp.rect;
                                            }
                                            if remove_resp.clicked()
                                                && let Some(idx) = selected_priority_idx
                                            {
                                                pending_remove_code =
                                                    Some(priority_group[idx].code.to_string());
                                            }

                                            ui.add_space(8.0);

                                            let can_move_up = selected_priority_idx
                                                .is_some_and(|idx| idx > 0);
                                            let up_tooltip =
                                                "選択した上位言語の表示順を1つ上へ移動します";
                                            let up_resp = ui
                                                .add_enabled(
                                                    can_move_up,
                                                    egui::Button::new("↑ 上へ").min_size(
                                                        egui::vec2(center_col_w, 26.0),
                                                    ),
                                                )
                                                .on_hover_text(up_tooltip)
                                                .on_disabled_hover_text(up_tooltip);
                                            #[cfg(test)]
                                            {
                                                metrics.move_up_btn_rect = up_resp.rect;
                                            }
                                            if up_resp.clicked() {
                                                pending_move_up = true;
                                            }

                                            let can_move_down = selected_priority_idx
                                                .is_some_and(|idx| {
                                                    idx + 1 < priority_group.len()
                                                });
                                            let down_tooltip =
                                                "選択した上位言語の表示順を1つ下へ移動します";
                                            let down_resp = ui
                                                .add_enabled(
                                                    can_move_down,
                                                    egui::Button::new("↓ 下へ").min_size(
                                                        egui::vec2(center_col_w, 26.0),
                                                    ),
                                                )
                                                .on_hover_text(down_tooltip)
                                                .on_disabled_hover_text(down_tooltip);
                                            #[cfg(test)]
                                            {
                                                metrics.move_down_btn_rect = down_resp.rect;
                                            }
                                            if down_resp.clicked() {
                                                pending_move_down = true;
                                            }
                                        },
                                    );
                                    #[cfg(test)]
                                    {
                                        metrics.center_actions_col_rect =
                                            center_col_resp.response.rect;
                                    }
                                    let _ = center_col_resp;

                                    // Right Column: Out-List (その他の対応言語 + Search Filter)
                                    ui.allocate_ui_with_layout(
                                        egui::vec2(pane_w, col_total_h),
                                        Layout::top_down(Align::Min),
                                        |ui| {
                                            ui.set_min_width(pane_w);
                                            ui.set_max_width(pane_w);
                                            ui.style_mut().spacing.item_spacing.y = strip_gap_y;

                                            ui.allocate_ui_with_layout(
                                                egui::vec2(pane_w, top_strip_h),
                                                Layout::right_to_left(Align::Center),
                                                |ui| {
                                                    ui.set_min_size(egui::vec2(
                                                        pane_w,
                                                        top_strip_h,
                                                    ));
                                                    ui.set_max_size(egui::vec2(
                                                        pane_w,
                                                        top_strip_h,
                                                    ));
                                                    let clear_btn_size = 24.0_f32;
                                                    let search_gap = 4.0_f32;
                                                    ui.style_mut().spacing.item_spacing.x =
                                                        search_gap;

                                                    let has_query = !self
                                                        .settings_lang_search_query
                                                        .is_empty();
                                                    let clear_resp = ui
                                                        .scope(|ui| {
                                                            ui.style_mut()
                                                                .spacing
                                                                .button_padding =
                                                                egui::vec2(4.0, 2.0);
                                                            ui.style_mut()
                                                                .spacing
                                                                .interact_size = egui::vec2(
                                                                clear_btn_size,
                                                                clear_btn_size,
                                                            );
                                                            ui.add_enabled(
                                                                has_query,
                                                                egui::Button::new("×").min_size(
                                                                    egui::vec2(
                                                                        clear_btn_size,
                                                                        clear_btn_size,
                                                                    ),
                                                                ),
                                                            )
                                                        })
                                                        .inner
                                                        .on_hover_text("検索キーワードをクリア")
                                                        .on_disabled_hover_text(
                                                            "検索キーワードをクリア",
                                                        );
                                                    #[cfg(test)]
                                                    {
                                                        metrics.lang_search_clear_btn_rect =
                                                            clear_resp.rect;
                                                    }
                                                    if clear_resp.clicked() {
                                                        self.settings_lang_search_query.clear();
                                                    }

                                                    let remaining_w =
                                                        ui.available_width().max(40.0);
                                                    let search_margin =
                                                        egui::Margin::symmetric(6, 4);
                                                    let search_inner_w =
                                                        (remaining_w - 12.0).max(28.0);
                                                    let search_resp = ui.add(
                                                        egui::TextEdit::singleline(
                                                            &mut self.settings_lang_search_query,
                                                        )
                                                        .id_salt("settings_lang_search_input")
                                                        .margin(search_margin)
                                                        .hint_text("言語名・よみ・コード検索")
                                                        .desired_width(search_inner_w),
                                                    );
                                                    #[cfg(test)]
                                                    {
                                                        metrics.lang_search_input_rect =
                                                            search_resp.rect.expand2(
                                                                egui::vec2(6.0, 4.0),
                                                            );
                                                    }
                                                    let _ = search_resp;
                                                },
                                            );

                                            let avail_frame_resp = egui::Frame::new()
                                                .fill(list_box_fill)
                                                .stroke(list_box_stroke)
                                                .corner_radius(egui::CornerRadius::same(6))
                                                .inner_margin(egui::Margin::symmetric(
                                                    list_margin_xy,
                                                    list_margin_xy,
                                                ))
                                                .show(ui, |ui| {
                                                    ui.set_min_width(inner_scroll_w);
                                                    ui.set_max_width(inner_scroll_w);
                                                    ScrollArea::vertical()
                                                        .id_salt("settings_available_langs_scroll")
                                                        .max_height(list_h)
                                                        .min_scrolled_height(list_h)
                                                        .auto_shrink([false, false])
                                                        .show(ui, |ui| {
                                                            ui.style_mut().wrap_mode = Some(
                                                                egui::TextWrapMode::Truncate,
                                                            );
                                                            ui.style_mut()
                                                                .spacing
                                                                .item_spacing
                                                                .y = 2.0;
                                                            ui.style_mut()
                                                                .spacing
                                                                .button_padding =
                                                                egui::vec2(6.0, 3.0);
                                                            ui.style_mut()
                                                                .spacing
                                                                .interact_size
                                                                .y = 22.0;

                                                            if filtered_available.is_empty() {
                                                                ui.allocate_ui_with_layout(
                                                                    egui::vec2(
                                                                        ui.available_width(),
                                                                        (list_h - 8.0).max(40.0),
                                                                    ),
                                                                    Layout::centered_and_justified(
                                                                        egui::Direction::TopDown,
                                                                    ),
                                                                    |ui| {
                                                                        ui.label(
                                                                            RichText::new(
                                                                                "（該当する言語がありません）",
                                                                            )
                                                                            .small()
                                                                            .color(
                                                                                ui.visuals()
                                                                                    .weak_text_color(),
                                                                            ),
                                                                        );
                                                                    },
                                                                );
                                                            } else {
                                                                ui.with_layout(
                                                                    Layout::top_down_justified(
                                                                        Align::Min,
                                                                    ),
                                                                    |ui| {
                                                                        for info in
                                                                            &filtered_available
                                                                        {
                                                                            let is_selected =
                                                                                selected_available_code
                                                                                    == Some(
                                                                                        info.code,
                                                                                    );
                                                                            let disp_name =
                                                                                language_display_name(
                                                                                    info.code,
                                                                                    &ui_lang,
                                                                                );
                                                                            let resp = ui
                                                                                .selectable_label(
                                                                                    is_selected,
                                                                                    disp_name,
                                                                                )
                                                                                .on_hover_text(
                                                                                    format!(
                                                                                        "{} ({})",
                                                                                        disp_name,
                                                                                        info.code
                                                                                    ),
                                                                                );
                                                                            if resp
                                                                                .double_clicked()
                                                                            {
                                                                                pending_add_code =
                                                                                    Some(
                                                                                        info.code
                                                                                            .to_string(),
                                                                                    );
                                                                            } else if resp
                                                                                .clicked()
                                                                            {
                                                                                self.settings_selected_available_lang =
                                                                                    Some(
                                                                                        info.code
                                                                                            .to_string(),
                                                                                    );
                                                                            }
                                                                        }
                                                                    },
                                                                );
                                                            }
                                                        });
                                                });
                                            #[cfg(test)]
                                            {
                                                metrics.available_list_frame_rect =
                                                    avail_frame_resp.response.rect;
                                            }
                                            let _ = avail_frame_resp;
                                        },
                                    );
                                });

                                if let Some(code) = pending_add_code {
                                    let _ = self.settings_add_priority_language(&code);
                                } else if let Some(code) = pending_remove_code {
                                    let _ = self.settings_remove_priority_language(&code);
                                } else if pending_move_up {
                                    let _ = self.settings_move_priority_language_up();
                                } else if pending_move_down {
                                    let _ = self.settings_move_priority_language_down();
                                }
                            },
                        );
                        metrics.card_rects.push(card_lang_rect);

                        ui.add_space(12.0);

                        // Card 3: System Tray Residency, Global Hotkeys & OCR Settings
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
                                        metrics.col2_left_x[2] = tray_row1.response.rect.min.x;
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

                        // Card 4: Azure API Credentials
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
                                        metrics.col2_left_x[3] = ep_outer_rect.min.x;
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
                                        metrics.col2_left_x[4] = override_row.response.rect.min.x;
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
pub(super) struct SettingsModalLayoutMetrics {
    pub(super) card_rects: Vec<Rect>,
    pub(super) col2_left_x: [f32; 5],
    pub(super) endpoint_rect: Rect,
    pub(super) region_rect: Rect,
    pub(super) api_toggle_btn_rect: Rect,
    pub(super) font_slider_rect: Rect,
    #[cfg(test)]
    pub(super) fallback_combo_rect: Rect,
    #[cfg(test)]
    pub(super) restore_defaults_btn_rect: Rect,
    #[cfg(test)]
    pub(super) priority_list_frame_rect: Rect,
    #[cfg(test)]
    pub(super) center_actions_col_rect: Rect,
    #[cfg(test)]
    pub(super) available_list_frame_rect: Rect,
    #[cfg(test)]
    pub(super) lang_search_input_rect: Rect,
    #[cfg(test)]
    pub(super) lang_search_clear_btn_rect: Rect,
    #[cfg(test)]
    pub(super) add_lang_btn_rect: Rect,
    #[cfg(test)]
    pub(super) remove_lang_btn_rect: Rect,
    #[cfg(test)]
    pub(super) move_up_btn_rect: Rect,
    #[cfg(test)]
    pub(super) move_down_btn_rect: Rect,
}

impl Default for SettingsModalLayoutMetrics {
    fn default() -> Self {
        Self {
            card_rects: Vec::new(),
            col2_left_x: [0.0; 5],
            endpoint_rect: Rect::NOTHING,
            region_rect: Rect::NOTHING,
            api_toggle_btn_rect: Rect::NOTHING,
            font_slider_rect: Rect::NOTHING,
            #[cfg(test)]
            fallback_combo_rect: Rect::NOTHING,
            #[cfg(test)]
            restore_defaults_btn_rect: Rect::NOTHING,
            #[cfg(test)]
            priority_list_frame_rect: Rect::NOTHING,
            #[cfg(test)]
            center_actions_col_rect: Rect::NOTHING,
            #[cfg(test)]
            available_list_frame_rect: Rect::NOTHING,
            #[cfg(test)]
            lang_search_input_rect: Rect::NOTHING,
            #[cfg(test)]
            lang_search_clear_btn_rect: Rect::NOTHING,
            #[cfg(test)]
            add_lang_btn_rect: Rect::NOTHING,
            #[cfg(test)]
            remove_lang_btn_rect: Rect::NOTHING,
            #[cfg(test)]
            move_up_btn_rect: Rect::NOTHING,
            #[cfg(test)]
            move_down_btn_rect: Rect::NOTHING,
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
