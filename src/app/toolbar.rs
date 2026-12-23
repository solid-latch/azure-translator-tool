#[cfg(test)]
use eframe::egui::{Id, Rect};
use eframe::egui::{self, Align, FontId, Layout, TextStyle, Ui};

use crate::config::SplitOrientation;
use crate::icons::{
    ToolbarIcon, query_mode_menu_row, ratio_reset_badge_button, toolbar_icon_button,
};
use crate::languages::{AUTO_LANG_CODE, build_source_dropdown_groups, language_display_name};
use crate::routing::QueryMode;

use super::TranslatorApp;

#[cfg(test)]
#[derive(Clone, Copy, Debug)]
pub(super) struct TestToolbarMetrics {
    pub(super) source_combo_rect: Rect,
    pub(super) pair_lock_rect: Rect,
    pub(super) query_mode_rect: Rect,
    pub(super) theme_btn_rect: Rect,
    pub(super) pin_btn_rect: Rect,
    pub(super) settings_btn_rect: Rect,
}

#[cfg(test)]
impl Default for TestToolbarMetrics {
    fn default() -> Self {
        Self {
            source_combo_rect: Rect::NOTHING,
            pair_lock_rect: Rect::NOTHING,
            query_mode_rect: Rect::NOTHING,
            theme_btn_rect: Rect::NOTHING,
            pin_btn_rect: Rect::NOTHING,
            settings_btn_rect: Rect::NOTHING,
        }
    }
}

impl TranslatorApp {
    pub(crate) fn settings_gear_needs_attention(&self) -> bool {
        !self.has_saved_api_key && !self.config.ocr_only_mode
    }

    pub(super) fn render_top_toolbar(&mut self, ctx: &egui::Context, ui: &mut Ui) {
        #[cfg(test)]
        let mut toolbar_metrics = TestToolbarMetrics::default();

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
                // Left Cluster: [SplitLeftRight] [SplitTopBottom] [50:50] [AutoResizeWindow] | [Source ComboBox] [PairLock] [QueryMode]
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

                // 1. Source Language ComboBox: reserve space for [gap(4) + Lock(32) + gap(4) + Mode(32) + gap(4) + RightCluster(104)] = 180.0 px
                let reserved_after_source = 4.0 + 32.0 + 4.0 + 32.0 + 4.0 + 104.0;
                let source_combo_w =
                    (ui.available_width() - reserved_after_source).clamp(84.0, 148.0);
                let ui_lang = self.config.ui_language.clone();
                let (src_priority_group, src_remaining_group) =
                    build_source_dropdown_groups(&self.config.priority_languages, &ui_lang);
                let mut next_source_lang = self.source_lang.clone();

                let src_combo_resp = ui
                    .allocate_ui_with_layout(
                        egui::vec2(source_combo_w, 28.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.set_max_width(source_combo_w);
                            egui::ComboBox::from_id_salt("toolbar_source_lang")
                                .width(source_combo_w)
                                .truncate()
                                .height(340.0)
                                .selected_text(language_display_name(&next_source_lang, &ui_lang))
                                .show_ui(ui, |ui| {
                                    ui.set_min_width(220.0);
                                    ui.selectable_value(
                                        &mut next_source_lang,
                                        AUTO_LANG_CODE.to_string(),
                                        language_display_name(AUTO_LANG_CODE, &ui_lang),
                                    );
                                    if !src_priority_group.is_empty() {
                                        ui.separator();
                                        for info in &src_priority_group {
                                            ui.selectable_value(
                                                &mut next_source_lang,
                                                info.code.to_string(),
                                                language_display_name(info.code, &ui_lang),
                                            );
                                        }
                                    }
                                    if !src_remaining_group.is_empty() {
                                        ui.separator();
                                        for info in &src_remaining_group {
                                            ui.selectable_value(
                                                &mut next_source_lang,
                                                info.code.to_string(),
                                                language_display_name(info.code, &ui_lang),
                                            );
                                        }
                                    }
                                })
                                .response
                        },
                    )
                    .inner;
                #[cfg(test)]
                {
                    toolbar_metrics.source_combo_rect = src_combo_resp.rect;
                }
                if next_source_lang != self.source_lang {
                    self.source_lang = next_source_lang;
                    if self.config.pair_locked {
                        self.save_config();
                    }
                }
                src_combo_resp.on_hover_text(format!(
                    "翻訳元言語: {}",
                    language_display_name(&self.source_lang, &ui_lang)
                ));

                // 2. Pair Lock Icon Button (32 x 28)
                let lock_tooltip = if self.config.pair_locked {
                    "言語ペア固定: オン（ウィンドウを閉じても翻訳元・翻訳先を保持します）"
                } else {
                    "言語ペア固定: オフ（ウィンドウを閉じると「自動 → アプリ設定言語」に戻ります）"
                };
                let lock_resp = toolbar_icon_button(
                    ui,
                    ToolbarIcon::PairLock {
                        locked: self.config.pair_locked,
                    },
                    dark,
                    self.config.pair_locked,
                )
                .on_hover_text(lock_tooltip);
                #[cfg(test)]
                {
                    toolbar_metrics.pair_lock_rect = lock_resp.rect;
                }
                if lock_resp.clicked() {
                    self.config.pair_locked = !self.config.pair_locked;
                    self.save_config();
                }

                // 3. Query Mode Icon Button (32 x 28) + 3-Item Popup Menu
                let mode_popup_id = ui.make_persistent_id("toolbar_query_mode_popup");
                let mode_btn_raw = toolbar_icon_button(
                    ui,
                    ToolbarIcon::QueryModeIcon {
                        mode: self.query_mode,
                    },
                    dark,
                    self.query_mode != QueryMode::Auto,
                );
                #[cfg(test)]
                {
                    toolbar_metrics.query_mode_rect = mode_btn_raw.rect;
                }
                if mode_btn_raw.clicked() {
                    ui.memory_mut(|mem| mem.toggle_popup(mode_popup_id));
                }
                egui::popup::popup_below_widget(
                    ui,
                    mode_popup_id,
                    &mode_btn_raw,
                    egui::popup::PopupCloseBehavior::CloseOnClick,
                    |ui| {
                        ui.set_min_width(220.0);
                        ui.style_mut().spacing.item_spacing.y = 3.0;
                        for mode_opt in QueryMode::ALL {
                            if query_mode_menu_row(ui, mode_opt, self.query_mode == mode_opt, dark)
                                .clicked()
                            {
                                self.query_mode = mode_opt;
                                ui.memory_mut(|mem| mem.close_popup());
                            }
                        }
                    },
                );
                if !ui.memory(|mem| mem.is_popup_open(mode_popup_id)) {
                    let mode_tooltip = format!(
                        "翻訳・辞書モード: {}\n{}",
                        self.query_mode.label(),
                        self.query_mode.tooltip()
                    );
                    mode_btn_raw.on_hover_text(mode_tooltip);
                }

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
                    let gear_resp = toolbar_icon_button(
                        ui,
                        ToolbarIcon::SettingsGear {
                            needs_attention: gear_needs_attention,
                        },
                        dark,
                        self.show_settings_modal,
                    )
                    .on_hover_text(gear_tooltip);
                    #[cfg(test)]
                    {
                        toolbar_metrics.settings_btn_rect = gear_resp.rect;
                    }
                    if gear_resp.clicked() {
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
                    let pin_resp = toolbar_icon_button(
                        ui,
                        ToolbarIcon::AlwaysOnTopPin,
                        dark,
                        self.config.always_on_top,
                    )
                    .on_hover_text(format!("最前面固定: {pin_state}"));
                    #[cfg(test)]
                    {
                        toolbar_metrics.pin_btn_rect = pin_resp.rect;
                    }
                    if pin_resp.clicked() {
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
                    let theme_resp = toolbar_icon_button(
                        ui,
                        ToolbarIcon::ThemeToggle { dark_mode: dark },
                        dark,
                        false,
                    )
                    .on_hover_text(theme_tooltip);
                    #[cfg(test)]
                    {
                        toolbar_metrics.theme_btn_rect = theme_resp.rect;
                    }
                    if theme_resp.clicked() {
                        self.config.dark_mode = !self.config.dark_mode;
                        self.save_config();
                    }
                });
            });
        });

        #[cfg(test)]
        ctx.data_mut(|d| {
            d.insert_temp(Id::new("test_toolbar_metrics"), toolbar_metrics);
        });
    }
}
