use eframe::egui::{self, Align, FontId, Layout, Rect, Sense, TextStyle, Ui, UiBuilder};

use crate::config::SplitOrientation;
use crate::i18n;
use crate::icons::{
    SWAP_ICON_BTN_SIZE, ToolbarIcon, language_swap_icon_button, language_swap_icon_button_sized,
    query_mode_menu_row_locale, ratio_reset_badge_button, toolbar_icon_button,
};
use crate::languages::{
    AUTO_LANG_CODE, build_source_dropdown_groups_locale, build_target_dropdown_groups_locale,
    language_display_name_locale,
};
use crate::routing::QueryMode;

use super::{SPLITTER_THICKNESS, SettingsTab, TranslatorApp};

const CLUSTER_BUFFER_GAP: f32 = 6.0;
pub(super) const PREFERRED_LANG_COMBO_WIDTH: f32 = 140.0;
pub(super) const SWAP_SIDE_GAP: f32 = 4.0;
pub(super) const PIVOT_SLOT_WIDTH: f32 = SWAP_ICON_BTN_SIZE.x + SWAP_SIDE_GAP * 2.0;

#[cfg_attr(not(test), allow(dead_code))]
#[derive(Debug, Clone, Copy)]
pub(super) struct RenderedLanguagePairRects {
    pub source_combo_rect: Rect,
    pub swap_btn_rect: Rect,
    pub target_combo_rect: Rect,
    pub target_first_priority_item_rect: Rect,
}

#[cfg(test)]
#[derive(Debug, Clone, Copy)]
pub(crate) struct TestToolbarMetrics {
    pub row_rect: Rect,
    pub left_cluster_right_x: f32,
    pub right_cluster_left_x: f32,
    pub has_language_pair: bool,
    pub source_combo_rect: Rect,
    pub swap_btn_rect: Rect,
    pub target_combo_rect: Rect,
    pub query_mode_rect: Rect,
    pub pair_lock_rect: Rect,
    pub settings_gear_rect: Rect,
    pub target_first_priority_item_rect: Rect,
}

#[cfg(test)]
impl Default for TestToolbarMetrics {
    fn default() -> Self {
        Self {
            row_rect: Rect::NOTHING,
            left_cluster_right_x: 0.0,
            right_cluster_left_x: 0.0,
            has_language_pair: false,
            source_combo_rect: Rect::NOTHING,
            swap_btn_rect: Rect::NOTHING,
            target_combo_rect: Rect::NOTHING,
            query_mode_rect: Rect::NOTHING,
            pair_lock_rect: Rect::NOTHING,
            settings_gear_rect: Rect::NOTHING,
            target_first_priority_item_rect: Rect::NOTHING,
        }
    }
}

impl TranslatorApp {
    pub(crate) fn settings_gear_needs_attention(&self) -> bool {
        !self.has_saved_api_key && !self.config.ocr_only_mode
    }

    pub(super) fn render_language_pair_controls(
        &mut self,
        ui: &mut egui::Ui,
        id_prefix: &str,
        source_rect: egui::Rect,
        swap_rect: egui::Rect,
        target_rect: egui::Rect,
    ) -> RenderedLanguagePairRects {
        let pinned_base_target = self.config.ui_language.clone();
        let locale = self.config.app_language;
        let row_h = source_rect.height();
        let btn_padding = if row_h <= 26.5 {
            egui::vec2(6.0, 3.0)
        } else {
            egui::vec2(6.0, 4.0)
        };
        let mut target_first_priority_item_rect = Rect::NOTHING;

        let source_combo_rect = {
            let combo_w = source_rect.width();
            let (src_priority_group, src_remaining_group) =
                build_source_dropdown_groups_locale(&self.config.priority_languages, locale);
            let mut next_source_lang = self.source_lang.clone();
            let mut source_ui = ui.new_child(
                UiBuilder::new()
                    .id_salt(format!("{id_prefix}_source_slot"))
                    .max_rect(source_rect)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            source_ui.set_max_width(combo_w);
            source_ui.spacing_mut().combo_width = combo_w;
            source_ui.spacing_mut().interact_size.y = row_h;
            source_ui.spacing_mut().button_padding = btn_padding;
            let src_combo_resp =
                egui::ComboBox::from_id_salt(format!("{id_prefix}_source_lang"))
                    .width(combo_w)
                    .truncate()
                    .height(340.0)
                    .selected_text(language_display_name_locale(&next_source_lang, locale))
                    .show_ui(&mut source_ui, |popup_ui| {
                        popup_ui.set_min_width(220.0);
                        popup_ui.selectable_value(
                            &mut next_source_lang,
                            AUTO_LANG_CODE.to_string(),
                            language_display_name_locale(AUTO_LANG_CODE, locale),
                        );
                        if !src_priority_group.is_empty() {
                            popup_ui.separator();
                            for info in &src_priority_group {
                                popup_ui.selectable_value(
                                    &mut next_source_lang,
                                    info.code.to_string(),
                                    language_display_name_locale(info.code, locale),
                                );
                            }
                        }
                        if !src_remaining_group.is_empty() {
                            popup_ui.separator();
                            for info in &src_remaining_group {
                                popup_ui.selectable_value(
                                    &mut next_source_lang,
                                    info.code.to_string(),
                                    language_display_name_locale(info.code, locale),
                                );
                            }
                        }
                    })
                    .response;
            let rect = src_combo_resp.rect;
            if next_source_lang != self.source_lang {
                self.source_lang = next_source_lang;
                if self.config.pair_locked {
                    self.save_config();
                }
            }
            src_combo_resp.on_hover_text(i18n::format_source_lang_tooltip(
                language_display_name_locale(&self.source_lang, locale),
                locale,
            ));
            rect
        };

        let swap_btn_rect = {
            let swap_tooltip = self.swap_button_tooltip();
            let mut swap_ui = ui.new_child(
                UiBuilder::new()
                    .id_salt(format!("{id_prefix}_swap_slot"))
                    .max_rect(swap_rect)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            swap_ui.spacing_mut().interact_size.y = swap_rect.height();
            let swap_resp = if (swap_rect.size() - SWAP_ICON_BTN_SIZE).length_sq() < 1e-4 {
                language_swap_icon_button(&mut swap_ui, &swap_tooltip, self.config.dark_mode)
            } else {
                language_swap_icon_button_sized(
                    &mut swap_ui,
                    swap_rect.size(),
                    &swap_tooltip,
                    self.config.dark_mode,
                )
            };
            let rect = swap_resp.rect;
            if swap_resp.clicked() {
                self.swap_translation_languages();
            }
            rect
        };

        let target_combo_rect = {
            let combo_w = target_rect.width();
            let (top_ui_lang, tgt_priority_group, tgt_remaining_group) =
                build_target_dropdown_groups_locale(
                    &pinned_base_target,
                    &self.config.priority_languages,
                    locale,
                );
            let mut next_target_lang = self.target_lang.clone();
            let mut target_ui = ui.new_child(
                UiBuilder::new()
                    .id_salt(format!("{id_prefix}_target_slot"))
                    .max_rect(target_rect)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            target_ui.set_max_width(combo_w);
            target_ui.spacing_mut().combo_width = combo_w;
            target_ui.spacing_mut().interact_size.y = target_rect.height();
            target_ui.spacing_mut().button_padding = btn_padding;
            let tgt_combo_resp =
                egui::ComboBox::from_id_salt(format!("{id_prefix}_target_lang"))
                    .width(combo_w)
                    .truncate()
                    .height(340.0)
                    .selected_text(language_display_name_locale(&next_target_lang, locale))
                    .show_ui(&mut target_ui, |popup_ui| {
                        popup_ui.set_min_width(220.0);
                        popup_ui.selectable_value(
                            &mut next_target_lang,
                            top_ui_lang.code.to_string(),
                            language_display_name_locale(top_ui_lang.code, locale),
                        );
                        if !tgt_priority_group.is_empty() {
                            popup_ui.separator();
                            for (idx, info) in tgt_priority_group.iter().enumerate() {
                                let item_resp = popup_ui.selectable_value(
                                    &mut next_target_lang,
                                    info.code.to_string(),
                                    language_display_name_locale(info.code, locale),
                                );
                                if idx == 0 {
                                    target_first_priority_item_rect = item_resp.rect;
                                }
                            }
                        }
                        if !tgt_remaining_group.is_empty() {
                            popup_ui.separator();
                            for info in &tgt_remaining_group {
                                popup_ui.selectable_value(
                                    &mut next_target_lang,
                                    info.code.to_string(),
                                    language_display_name_locale(info.code, locale),
                                );
                            }
                        }
                    })
                    .response;
            let rect = tgt_combo_resp.rect;
            if next_target_lang != self.target_lang {
                self.target_lang = next_target_lang;
                if self.config.pair_locked {
                    self.save_config();
                }
            }
            tgt_combo_resp.on_hover_text(i18n::format_target_lang_tooltip(
                language_display_name_locale(&self.target_lang, locale),
                locale,
            ));
            rect
        };

        RenderedLanguagePairRects {
            source_combo_rect,
            swap_btn_rect,
            target_combo_rect,
            target_first_priority_item_rect,
        }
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

            let (row_rect, _) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), 28.0), Sense::hover());

            // Step A — Left Fixed Cluster:
            // [SplitLeftRight] [SplitTopBottom] [50:50] [AutoResizeWindow] | [QueryModeIcon] [PairLock]
            let locale = self.config.app_language;
            let left_cluster_right_x = {
                let mut left_ui = ui.new_child(
                    UiBuilder::new()
                        .id_salt("toolbar_left_cluster")
                        .max_rect(row_rect)
                        .layout(Layout::left_to_right(Align::Center)),
                );
                let is_lr = self.config.split_orientation == SplitOrientation::LeftRight;
                let dark = self.config.dark_mode;

                if toolbar_icon_button(&mut left_ui, ToolbarIcon::SplitLeftRight, dark, is_lr)
                    .on_hover_text(i18n::split_lr_tooltip(locale))
                    .clicked()
                {
                    self.switch_orientation(ctx, SplitOrientation::LeftRight);
                }

                if toolbar_icon_button(&mut left_ui, ToolbarIcon::SplitTopBottom, dark, !is_lr)
                    .on_hover_text(i18n::split_tb_tooltip(locale))
                    .clicked()
                {
                    self.switch_orientation(ctx, SplitOrientation::TopBottom);
                }

                let active_ratio = self.config.active_split_ratio();
                let first_pct = (active_ratio * 100.0).round() as i32;
                let second_pct = 100 - first_pct;
                if ratio_reset_badge_button(&mut left_ui, dark, active_ratio)
                    .on_hover_text(i18n::format_split_ratio_reset_tooltip(
                        first_pct,
                        second_pct,
                        locale,
                    ))
                    .clicked()
                {
                    self.config.set_active_split_ratio(0.50);
                    self.save_config();
                }

                if toolbar_icon_button(
                    &mut left_ui,
                    ToolbarIcon::AutoResizeWindow,
                    dark,
                    self.config.auto_resize_window,
                )
                .on_hover_text(i18n::format_auto_resize_tooltip(
                    self.config.auto_resize_window,
                    locale,
                ))
                .clicked()
                {
                    self.config.auto_resize_window = !self.config.auto_resize_window;
                    self.save_config();
                }

                left_ui.separator();

                let mode_popup_id = left_ui.make_persistent_id("toolbar_query_mode_popup");
                let mode_btn_raw = toolbar_icon_button(
                    &mut left_ui,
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
                    left_ui.memory_mut(|mem| mem.toggle_popup(mode_popup_id));
                }
                egui::popup::popup_below_widget(
                    &left_ui,
                    mode_popup_id,
                    &mode_btn_raw,
                    egui::popup::PopupCloseBehavior::CloseOnClick,
                    |popup_ui| {
                        popup_ui.set_min_width(220.0);
                        popup_ui.style_mut().spacing.item_spacing.y = 3.0;
                        for mode_opt in QueryMode::ALL {
                            if query_mode_menu_row_locale(
                                popup_ui,
                                mode_opt,
                                self.query_mode == mode_opt,
                                dark,
                                locale,
                            )
                            .clicked()
                            {
                                self.query_mode = mode_opt;
                                popup_ui.memory_mut(|mem| mem.close_popup());
                            }
                        }
                    },
                );
                if !left_ui.memory(|mem| mem.is_popup_open(mode_popup_id)) {
                    let mode_tooltip = i18n::format_query_mode_button_tooltip(
                        self.query_mode.label_locale(locale),
                        self.query_mode.tooltip_locale(locale),
                        locale,
                    );
                    mode_btn_raw.on_hover_text(mode_tooltip);
                }

                let base_target_name =
                    language_display_name_locale(&self.config.ui_language, locale);
                let lock_tooltip = i18n::format_pair_lock_tooltip(
                    self.config.pair_locked,
                    base_target_name,
                    locale,
                );
                let pair_lock_response = toolbar_icon_button(
                    &mut left_ui,
                    ToolbarIcon::PairLock {
                        locked: self.config.pair_locked,
                    },
                    dark,
                    self.config.pair_locked,
                )
                .on_hover_text(lock_tooltip);
                let right_edge = pair_lock_response.rect.right();
                #[cfg(test)]
                {
                    toolbar_metrics.pair_lock_rect = pair_lock_response.rect;
                }
                if pair_lock_response.clicked() {
                    self.config.pair_locked = !self.config.pair_locked;
                    self.save_config();
                }

                right_edge
            };

            // Step B — Right Fixed Cluster (visual left-to-right: [ThemeToggle] [AlwaysOnTopPin] [SettingsGear])
            let right_cluster_left_x = {
                let mut right_ui = ui.new_child(
                    UiBuilder::new()
                        .id_salt("toolbar_right_cluster")
                        .max_rect(row_rect)
                        .layout(Layout::right_to_left(Align::Center)),
                );
                let dark = self.config.dark_mode;
                let gear_needs_attention = self.settings_gear_needs_attention();
                let gear_tooltip = i18n::settings_gear_tooltip(
                    self.has_saved_api_key,
                    self.config.ocr_only_mode,
                    locale,
                );
                let gear_resp = toolbar_icon_button(
                    &mut right_ui,
                    ToolbarIcon::SettingsGear {
                        needs_attention: gear_needs_attention,
                    },
                    dark,
                    self.show_settings_modal,
                )
                .on_hover_text(gear_tooltip);
                #[cfg(test)]
                {
                    toolbar_metrics.settings_gear_rect = gear_resp.rect;
                }
                if gear_resp.clicked() {
                    if self.show_settings_modal {
                        self.close_settings_modal();
                    } else if gear_needs_attention {
                        self.open_settings_modal(Some(SettingsTab::ApiQuota));
                    } else {
                        self.open_settings_modal(None);
                    }
                }

                let pin_resp = toolbar_icon_button(
                    &mut right_ui,
                    ToolbarIcon::AlwaysOnTopPin,
                    dark,
                    self.config.always_on_top,
                )
                .on_hover_text(i18n::format_always_on_top_tooltip(
                    self.config.always_on_top,
                    locale,
                ));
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

                let theme_tooltip = i18n::theme_toggle_tooltip(dark, locale);
                let theme_toggle_response = toolbar_icon_button(
                    &mut right_ui,
                    ToolbarIcon::ThemeToggle { dark_mode: dark },
                    dark,
                    false,
                )
                .on_hover_text(theme_tooltip);
                let left_edge = theme_toggle_response.rect.left();
                if theme_toggle_response.clicked() {
                    self.config.dark_mode = !self.config.dark_mode;
                    self.save_config();
                }

                left_edge
            };

            // Step C — Splitter-Following Language Pair Group (ONLY in `SplitOrientation::LeftRight`)
            if self.config.split_orientation == SplitOrientation::LeftRight {
                let track_min_x = left_cluster_right_x + CLUSTER_BUFFER_GAP;
                let track_max_x = (right_cluster_left_x - CLUSTER_BUFFER_GAP).max(track_min_x);
                let track_w = (track_max_x - track_min_x).max(0.0);
                let combo_w = ((track_w - PIVOT_SLOT_WIDTH) * 0.5)
                    .floor()
                    .clamp(36.0, PREFERRED_LANG_COMBO_WIDTH);
                let group_w = combo_w * 2.0 + PIVOT_SLOT_WIDTH;

                let usable_split_w = (row_rect.width() - SPLITTER_THICKNESS).max(20.0);
                let left_pane_w = (usable_split_w * self.config.lr_split_ratio).round();
                let desired_pivot_x = row_rect.left() + left_pane_w + SPLITTER_THICKNESS * 0.5;
                let group_left_x = (desired_pivot_x - group_w * 0.5)
                    .clamp(track_min_x, (track_max_x - group_w).max(track_min_x))
                    .round();

                let source_rect = Rect::from_min_size(
                    egui::pos2(group_left_x, row_rect.top()),
                    egui::vec2(combo_w, 28.0),
                );
                let swap_rect = Rect::from_min_size(
                    egui::pos2(source_rect.right() + SWAP_SIDE_GAP, row_rect.top()),
                    egui::vec2(28.0, 28.0),
                );
                let target_rect = Rect::from_min_size(
                    egui::pos2(swap_rect.right() + SWAP_SIDE_GAP, row_rect.top()),
                    egui::vec2(combo_w, 28.0),
                );

                let rendered = self.render_language_pair_controls(
                    ui,
                    "toolbar",
                    source_rect,
                    swap_rect,
                    target_rect,
                );
                #[cfg(test)]
                {
                    toolbar_metrics.has_language_pair = true;
                    toolbar_metrics.source_combo_rect = rendered.source_combo_rect;
                    toolbar_metrics.swap_btn_rect = rendered.swap_btn_rect;
                    toolbar_metrics.target_combo_rect = rendered.target_combo_rect;
                    toolbar_metrics.target_first_priority_item_rect =
                        rendered.target_first_priority_item_rect;
                }
                #[cfg(not(test))]
                let _ = rendered;
            }

            #[cfg(test)]
            {
                toolbar_metrics.row_rect = row_rect;
                toolbar_metrics.left_cluster_right_x = left_cluster_right_x;
                toolbar_metrics.right_cluster_left_x = right_cluster_left_x;
            }
        });

        #[cfg(test)]
        {
            self.last_toolbar_metrics = toolbar_metrics;
        }
    }
}
