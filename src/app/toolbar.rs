use eframe::egui::{self, Align, FontId, Layout, TextStyle, Ui};

use crate::config::SplitOrientation;
use crate::icons::{ToolbarIcon, ratio_reset_badge_button, toolbar_icon_button};
use crate::routing::{LanguageDirection, QueryMode};

use super::TranslatorApp;

impl TranslatorApp {
    pub(crate) fn settings_gear_needs_attention(&self) -> bool {
        !self.has_saved_api_key && !self.config.ocr_only_mode
    }

    pub(super) fn render_top_toolbar(&mut self, ctx: &egui::Context, ui: &mut Ui) {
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
}
