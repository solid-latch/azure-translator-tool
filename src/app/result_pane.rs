use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

#[cfg(test)]
use eframe::egui::Id;
use eframe::egui::text::LayoutJob;
use eframe::egui::{
    self, Align, Color32, FontId, Layout, Pos2, Rect, RichText, ScrollArea, Sense, Stroke,
    TextFormat, TextStyle, Ui, UiBuilder,
};

use crate::alignment::{SentenceCard, extract_word_at_char};
use crate::azure::DictionaryExample;
use crate::config::SplitOrientation;
use crate::history::{
    DictionarySummaryGroup, HistoryEntry, HistoryEntryId, HistoryEntryKind,
    format_entry_primary_text,
};
use crate::i18n::{self, OcrSourceKind, UiLocale};
use crate::icons::{
    OutputBarToggleIcon, clear_output_icon_button, copy_all_badge_button, copy_bulk_badge_button,
    copy_icon_button, example_toggle_badge_button, history_banner_dismiss_button,
    history_undo_action_button, output_bar_toggle_icon_button, retranslate_sentence_badge_button,
};
use crate::routing::{QueryMode, normalize_input_lines};

use super::history_ui::{
    DraggedHistoryRow, render_card_context_menu_locale, render_dictionary_summary_card_locale,
    render_editable_history_entry_row, render_floating_drag_ghost_card,
};
use super::toolbar::{PIVOT_SLOT_WIDTH, PREFERRED_LANG_COMBO_WIDTH, SWAP_SIDE_GAP};
use super::{
    COPY_FEEDBACK_DURATION, CopyTargetId, DeferredUiAction, DictionaryViewState, ResultView,
    TranslatorApp, paint_subtle_card_divider, reading_palette, render_sentence_label,
};

const MIDDLE_CLUSTER_BUFFER_GAP: f32 = 6.0;
const OUTPUT_BAR_HEIGHT: f32 = 26.0;

#[cfg(test)]
pub(super) fn format_history_retain_tooltip(active: bool, entry_count: usize) -> String {
    i18n::format_history_retain_tooltip_locale(active, entry_count, UiLocale::Ja)
}

#[cfg(test)]
pub(super) fn hide_source_text_tooltip(hidden: bool) -> &'static str {
    i18n::hide_source_text_tooltip_locale(hidden, UiLocale::Ja)
}

#[cfg(test)]
pub(super) fn history_list_edit_tooltip(active: bool) -> &'static str {
    i18n::history_list_edit_tooltip_locale(active, UiLocale::Ja)
}

pub(super) fn dictionary_view_to_summary_kind(dict_state: &DictionaryViewState) -> HistoryEntryKind {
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

#[cfg(test)]
#[derive(Clone, Copy, Debug)]
pub(super) struct TestEditableRowRects {
    pub(super) entry_id: HistoryEntryId,
    pub(super) outer_rect: Rect,
    pub(super) grip_rect: Rect,
    pub(super) redo_rect: Rect,
    pub(super) delete_rect: Rect,
}

#[cfg(test)]
#[derive(Clone, Debug)]
pub(super) struct TestResultPaneMetrics {
    pub(super) has_middle_language_bar: bool,
    pub(super) middle_source_combo_rect: Rect,
    pub(super) middle_swap_btn_rect: Rect,
    pub(super) middle_target_combo_rect: Rect,
    pub(super) middle_target_first_priority_item_rect: Rect,
    pub(super) retain_pill_rect: Rect,
    pub(super) hide_source_pill_rect: Rect,
    pub(super) edit_pill_rect: Option<Rect>,
    pub(super) copy_all_rect: Rect,
    pub(super) clear_all_rect: Rect,
    pub(super) undo_bar_rect: Option<Rect>,
    pub(super) undo_restore_btn_rect: Option<Rect>,
    pub(super) undo_dismiss_btn_rect: Option<Rect>,
    pub(super) drag_ghost_rect: Option<Rect>,
    pub(super) editable_rows: Vec<TestEditableRowRects>,
}

#[cfg(test)]
impl Default for TestResultPaneMetrics {
    fn default() -> Self {
        Self {
            has_middle_language_bar: false,
            middle_source_combo_rect: Rect::NOTHING,
            middle_swap_btn_rect: Rect::NOTHING,
            middle_target_combo_rect: Rect::NOTHING,
            middle_target_first_priority_item_rect: Rect::NOTHING,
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

impl TranslatorApp {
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
        self.set_status(
            i18n::status_cleared_all_outputs(self.config.app_language),
            false,
        );
    }

    fn active_copy_target(&self) -> Option<CopyTargetId> {
        self.copy_feedback
            .and_then(|(id, started)| (started.elapsed() < COPY_FEEDBACK_DURATION).then_some(id))
    }

    fn trigger_copy_feedback(&mut self, ctx: &egui::Context, target: CopyTargetId) {
        self.copy_feedback = Some((target, Instant::now()));
        ctx.request_repaint_after(COPY_FEEDBACK_DURATION);
    }

    pub(super) fn expire_copy_feedback(&mut self) {
        if let Some((_, started)) = self.copy_feedback
            && started.elapsed() >= COPY_FEEDBACK_DURATION
        {
            self.copy_feedback = None;
        }
    }

    pub(super) fn render_result_pane(&mut self, ctx: &egui::Context, ui: &mut Ui) {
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
        let locale = self.config.app_language;
        let (_, primary_reading_fg, secondary_reading_fg) = reading_palette(dark);
        let active_copy_target = self.active_copy_target();
        let all_copied = active_copy_target == Some(CopyTargetId::AllTranslations);

        ui.scope(|ui| {
            {
                let style = ui.style_mut();
                style.spacing.item_spacing = egui::vec2(4.0, 4.0);
                style.spacing.button_padding = egui::vec2(6.0, 3.0);
                style.spacing.interact_size.y = OUTPUT_BAR_HEIGHT;
                style
                    .text_styles
                    .insert(TextStyle::Body, FontId::proportional(12.5));
                style
                    .text_styles
                    .insert(TextStyle::Button, FontId::proportional(12.0));
            }

            let (bar_rect, _) = ui.allocate_exact_size(
                egui::vec2(ui.available_width(), OUTPUT_BAR_HEIGHT),
                Sense::hover(),
            );

            let left_cluster_right_x = {
                let mut left_ui = ui.new_child(
                    UiBuilder::new()
                        .id_salt("output_bar_left_cluster")
                        .max_rect(bar_rect)
                        .layout(Layout::left_to_right(Align::Center)),
                );
                let retain_active = self.config.history_retain_mode;
                let retain_tooltip = i18n::format_history_retain_tooltip_locale(
                    retain_active,
                    self.history_log.len(),
                    locale,
                );
                let retain_resp = output_bar_toggle_icon_button(
                    &mut left_ui,
                    OutputBarToggleIcon::HistoryRetain,
                    retain_active,
                    &retain_tooltip,
                    dark,
                );
                #[cfg(test)]
                {
                    test_metrics.retain_pill_rect = retain_resp.rect;
                }
                if retain_resp.clicked() {
                    toggle_retain_target = Some(!retain_active);
                }

                let hide_src_resp = output_bar_toggle_icon_button(
                    &mut left_ui,
                    OutputBarToggleIcon::HideSourceText {
                        hidden: self.hide_source_text,
                    },
                    self.hide_source_text,
                    i18n::hide_source_text_tooltip_locale(self.hide_source_text, locale),
                    dark,
                );
                #[cfg(test)]
                {
                    test_metrics.hide_source_pill_rect = hide_src_resp.rect;
                }
                if hide_src_resp.clicked() {
                    self.hide_source_text = !self.hide_source_text;
                }

                if retain_active {
                    let edit_resp = output_bar_toggle_icon_button(
                        &mut left_ui,
                        OutputBarToggleIcon::HistoryListEdit,
                        self.list_edit_mode,
                        i18n::history_list_edit_tooltip_locale(self.list_edit_mode, locale),
                        dark,
                    );
                    #[cfg(test)]
                    {
                        test_metrics.edit_pill_rect = Some(edit_resp.rect);
                    }
                    if edit_resp.clicked() {
                        toggle_list_edit_target = Some(!self.list_edit_mode);
                    }
                    edit_resp.rect.right()
                } else {
                    hide_src_resp.rect.right()
                }
            };

            let right_cluster_left_x = {
                let mut right_ui = ui.new_child(
                    UiBuilder::new()
                        .id_salt("output_bar_right_cluster")
                        .max_rect(bar_rect)
                        .layout(Layout::right_to_left(Align::Center)),
                );
                let can_clear =
                    !self.history_log.is_empty() || !matches!(self.result_view, ResultView::Empty);
                let clear_resp = clear_output_icon_button(
                    &mut right_ui,
                    dark,
                    can_clear,
                    i18n::clear_output_tooltip(locale),
                );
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
                        &mut right_ui,
                        dark,
                        all_copied,
                        can_copy_all,
                        i18n::copy_all_history_tooltip(locale),
                        locale,
                    );
                    #[cfg(test)]
                    {
                        test_metrics.copy_all_rect = copy_resp.rect;
                    }
                    let left_edge = copy_resp.rect.left();
                    if copy_resp.clicked() {
                        let joined = self.history_log.format_all_for_copy(false);
                        ctx.copy_text(joined);
                        new_copy_feedback = Some(CopyTargetId::AllTranslations);
                        copy_status = Some(i18n::format_status_copied_all_history(
                            self.history_log.len(),
                            locale,
                        ));
                    }
                    left_edge
                } else {
                    match &self.result_view {
                        ResultView::Translation { cards, .. } => {
                            let copy_resp = copy_all_badge_button(
                                &mut right_ui,
                                dark,
                                all_copied,
                                !cards.is_empty(),
                                locale,
                            );
                            #[cfg(test)]
                            {
                                test_metrics.copy_all_rect = copy_resp.rect;
                            }
                            let left_edge = copy_resp.rect.left();
                            if copy_resp.clicked() {
                                let joined = cards
                                    .iter()
                                    .map(|c| c.translated_text.as_str())
                                    .collect::<Vec<_>>()
                                    .join("\n");
                                ctx.copy_text(joined);
                                new_copy_feedback = Some(CopyTargetId::AllTranslations);
                                copy_status = Some(i18n::format_status_copied_all_translations(
                                    cards.len(),
                                    locale,
                                ));
                            }
                            left_edge
                        }
                        ResultView::OcrOnly { extracted_text, .. } => {
                            let can_copy = !extracted_text.trim().is_empty();
                            let copy_resp = copy_bulk_badge_button(
                                &mut right_ui,
                                dark,
                                all_copied,
                                can_copy,
                                i18n::copy_bulk_ocr_tooltip(locale),
                                locale,
                            );
                            #[cfg(test)]
                            {
                                test_metrics.copy_all_rect = copy_resp.rect;
                            }
                            let left_edge = copy_resp.rect.left();
                            if copy_resp.clicked() {
                                ctx.copy_text(extracted_text.clone());
                                new_copy_feedback = Some(CopyTargetId::AllTranslations);
                                copy_status =
                                    Some(i18n::status_copied_bulk_ocr(locale).to_string());
                            }
                            left_edge
                        }
                        ResultView::Dictionary(dict_state) => {
                            let copy_resp = copy_bulk_badge_button(
                                &mut right_ui,
                                dark,
                                all_copied,
                                true,
                                i18n::copy_dict_summary_bulk_tooltip(locale),
                                locale,
                            );
                            #[cfg(test)]
                            {
                                test_metrics.copy_all_rect = copy_resp.rect;
                            }
                            let left_edge = copy_resp.rect.left();
                            if copy_resp.clicked() {
                                let summary_entry = HistoryEntry {
                                    id: 0,
                                    kind: dictionary_view_to_summary_kind(dict_state),
                                };
                                ctx.copy_text(format_entry_primary_text(&summary_entry));
                                new_copy_feedback = Some(CopyTargetId::AllTranslations);
                                copy_status =
                                    Some(i18n::format_status_copied_dict_summary_to_clipboard(
                                        &dict_state.lookup.display_source,
                                        locale,
                                    ));
                            }
                            left_edge
                        }
                        ResultView::Empty => {
                            let copy_resp = copy_bulk_badge_button(
                                &mut right_ui,
                                dark,
                                false,
                                false,
                                i18n::copy_nothing_tooltip(locale),
                                locale,
                            );
                            #[cfg(test)]
                            {
                                test_metrics.copy_all_rect = copy_resp.rect;
                            }
                            copy_resp.rect.left()
                        }
                    }
                }
            };

            if self.config.split_orientation == SplitOrientation::TopBottom {
                let track_min_x = left_cluster_right_x + MIDDLE_CLUSTER_BUFFER_GAP;
                let track_max_x = (right_cluster_left_x - MIDDLE_CLUSTER_BUFFER_GAP).max(track_min_x);
                let track_w = (track_max_x - track_min_x).max(0.0);
                let combo_w = ((track_w - PIVOT_SLOT_WIDTH) * 0.5)
                    .floor()
                    .clamp(40.0, PREFERRED_LANG_COMBO_WIDTH);
                let group_w = combo_w * 2.0 + PIVOT_SLOT_WIDTH;

                let ideal_group_left_x = bar_rect.center().x - group_w * 0.5;
                let max_group_left_x = (track_max_x - group_w).max(track_min_x);
                let group_left_x = ideal_group_left_x
                    .clamp(track_min_x, max_group_left_x)
                    .round();

                let source_rect = Rect::from_min_size(
                    Pos2::new(group_left_x, bar_rect.top()),
                    egui::vec2(combo_w, OUTPUT_BAR_HEIGHT),
                );
                let swap_rect = Rect::from_min_size(
                    Pos2::new(source_rect.right() + SWAP_SIDE_GAP, bar_rect.top()),
                    egui::vec2(28.0, OUTPUT_BAR_HEIGHT),
                );
                let target_rect = Rect::from_min_size(
                    Pos2::new(swap_rect.right() + SWAP_SIDE_GAP, bar_rect.top()),
                    egui::vec2(combo_w, OUTPUT_BAR_HEIGHT),
                );

                let rendered = self.render_language_pair_controls(
                    ui,
                    "middle_bar",
                    source_rect,
                    swap_rect,
                    target_rect,
                );
                #[cfg(test)]
                {
                    test_metrics.has_middle_language_bar = true;
                    test_metrics.middle_source_combo_rect = rendered.source_combo_rect;
                    test_metrics.middle_swap_btn_rect = rendered.swap_btn_rect;
                    test_metrics.middle_target_combo_rect = rendered.target_combo_rect;
                    test_metrics.middle_target_first_priority_item_rect =
                        rendered.target_first_priority_item_rect;
                }
                #[cfg(not(test))]
                let _ = rendered;
            }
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
                                    RichText::new(i18n::undo_banner_deleted_label(locale))
                                        .size(12.0)
                                        .color(primary_reading_fg),
                                )
                                .selectable(false),
                            );

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.style_mut().spacing.item_spacing.x = 4.0;
                                let dismiss_resp = history_banner_dismiss_button(
                                    ui,
                                    dark,
                                    i18n::undo_banner_dismiss_tooltip(locale),
                                );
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
                                    i18n::undo_banner_restore_tooltip(locale),
                                    locale,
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
                        RichText::new(i18n::empty_history_retain_title(locale))
                            .color(ui.visuals().weak_text_color()),
                    );
                    ui.add_space(6.0);
                    ui.small(i18n::empty_history_retain_subtext(locale));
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
                                        locale,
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
                                                    RichText::new(
                                                        i18n::format_history_translation_header(
                                                            &source_lang_badge.to_ascii_uppercase(),
                                                            &target_lang.to_ascii_uppercase(),
                                                            cards.len(),
                                                            locale,
                                                        ),
                                                    )
                                                    .size(11.5)
                                                    .monospace()
                                                    .color(ui.visuals().weak_text_color()),
                                                );
                                                if *fallback_from_dictionary {
                                                    ui.label(
                                                        RichText::new(
                                                            i18n::fallback_from_dict_badge(locale),
                                                        )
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
                                                let _ = render_sentence_card_locale(
                                                    ui,
                                                    ctx,
                                                    card,
                                                    Some(entry.id),
                                                    hide_source_text,
                                                    dark,
                                                    card_copied,
                                                    font_size,
                                                    pointer_pos,
                                                    locale,
                                                    &mut self.latched_context_words,
                                                    &mut new_copy_feedback,
                                                    &mut deferred_action,
                                                    &mut copy_status,
                                                );
                                            }
                                        }

                                        HistoryEntryKind::OcrOnly {
                                            extracted_text,
                                            source,
                                        } => {
                                            let entry_copied = active_copy_target
                                                == Some(CopyTargetId::HistoryEntry(entry.id));
                                            let _ = render_ocr_only_card_locale(
                                                ui,
                                                ctx,
                                                extracted_text,
                                                *source,
                                                Some(entry.id),
                                                dark,
                                                entry_copied,
                                                font_size,
                                                locale,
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
                                            let _ = render_dictionary_summary_card_locale(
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
                                                locale,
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
                    self.set_status(i18n::status_history_rows_reordered(locale), false);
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
                        locale,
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
                        let empty_title =
                            i18n::empty_oneshot_title(self.config.ocr_only_mode, locale);
                        ui.label(RichText::new(empty_title).color(ui.visuals().weak_text_color()));
                        ui.add_space(6.0);
                        ui.small(i18n::empty_oneshot_subtext(locale));
                    });
                }

                ResultView::Translation {
                    source_lang_badge,
                    target_lang,
                    cards,
                    fallback_from_dictionary,
                } => {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(i18n::oneshot_translation_header(locale))
                                .size(13.0)
                                .strong(),
                        );
                        ui.label(
                            RichText::new(i18n::format_oneshot_translation_meta(
                                &source_lang_badge.to_ascii_uppercase(),
                                &target_lang.to_ascii_uppercase(),
                                cards.len(),
                                locale,
                            ))
                            .size(12.0)
                            .monospace()
                            .color(ui.visuals().weak_text_color()),
                        );
                        if *fallback_from_dictionary {
                            ui.label(
                                RichText::new(i18n::fallback_from_dict_badge(locale))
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
                                let _ = render_sentence_card_locale(
                                    ui,
                                    ctx,
                                    card,
                                    None,
                                    hide_source_text,
                                    dark,
                                    card_copied,
                                    font_size,
                                    pointer_pos,
                                    locale,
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
                    source,
                } => {
                    let card_copied = active_copy_target == Some(CopyTargetId::OcrOnlyCard);
                    let font_size = self.config.font_size;
                    ScrollArea::vertical()
                        .id_salt("ocr_only_result_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let _ = render_ocr_only_card_locale(
                                ui,
                                ctx,
                                extracted_text,
                                *source,
                                None,
                                dark,
                                card_copied,
                                font_size,
                                locale,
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
                                locale,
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
                        ui.label(RichText::new(i18n::dict_empty_candidates_label(locale)).strong());
                        ui.small(i18n::dict_empty_candidates_helper(locale));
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
                                                    ui.small(i18n::format_dict_confidence(
                                                        item.confidence,
                                                        locale,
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
                                                                locale,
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
                                                                i18n::copied_tooltip(locale)
                                                            } else {
                                                                i18n::copy_dict_candidate_tooltip(
                                                                    locale,
                                                                )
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
                                                                copy_status = Some(
                                                                    i18n::format_status_copied_quoted(
                                                                        &item.display_target,
                                                                        locale,
                                                                    ),
                                                                );
                                                            }
                                                        },
                                                    );
                                                });

                                                if !item.back_translations.is_empty() {
                                                    ui.add_space(4.0);
                                                    ui.horizontal_wrapped(|ui| {
                                                        ui.small(i18n::back_translations_label(
                                                            locale,
                                                        ));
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
                                                        ui.small(i18n::loading_examples_label(
                                                            locale,
                                                        ));
                                                    } else if let Some(examples) = dict_state
                                                        .examples_cache
                                                        .get(&item.normalized_target)
                                                    {
                                                        if examples.is_empty() {
                                                            ui.add_space(6.0);
                                                            ui.small(i18n::empty_examples_label(
                                                                locale,
                                                            ));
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
                    self.start_query_with_overrides(ctx, None, None, Some(QueryMode::Auto), false);
                }
                DeferredUiAction::SetInputText(text) => {
                    self.input_text = text;
                    self.set_status(i18n::status_set_input_text(locale), false);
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
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(super) fn render_sentence_card(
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
    render_sentence_card_locale(
        ui,
        ctx,
        card,
        scope_entry_id,
        hide_source_text,
        dark,
        card_copied,
        font_size,
        pointer_pos,
        UiLocale::Ja,
        latched_context_words,
        new_copy_feedback,
        deferred_action,
        copy_status,
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_sentence_card_locale(
    ui: &mut Ui,
    ctx: &egui::Context,
    card: &SentenceCard,
    scope_entry_id: Option<HistoryEntryId>,
    hide_source_text: bool,
    dark: bool,
    card_copied: bool,
    font_size: f32,
    pointer_pos: Option<Pos2>,
    locale: UiLocale,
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
                                    i18n::copied_tooltip(locale)
                                } else {
                                    i18n::copy_sentence_card_tooltip(locale)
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
                                    *copy_status =
                                        Some(i18n::format_status_copied_sentence_translation(
                                            card.index + 1,
                                            locale,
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
                                render_card_context_menu_locale(
                                    ui,
                                    ctx,
                                    card,
                                    None,
                                    locale,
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
                        render_card_context_menu_locale(
                            ui,
                            ctx,
                            card,
                            latched_word.as_deref(),
                            locale,
                            deferred_action,
                            copy_status,
                        );
                    });
                }
                trans_resp.context_menu(|ui| {
                    render_card_context_menu_locale(
                        ui,
                        ctx,
                        card,
                        latched_word.as_deref(),
                        locale,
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

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(super) fn render_ocr_only_card(
    ui: &mut Ui,
    ctx: &egui::Context,
    extracted_text: &str,
    source: OcrSourceKind,
    scope_entry_id: Option<HistoryEntryId>,
    dark: bool,
    card_copied: bool,
    font_size: f32,
    new_copy_feedback: &mut Option<CopyTargetId>,
    deferred_action: &mut Option<DeferredUiAction>,
    copy_status: &mut Option<String>,
) -> egui::Response {
    render_ocr_only_card_locale(
        ui,
        ctx,
        extracted_text,
        source,
        scope_entry_id,
        dark,
        card_copied,
        font_size,
        UiLocale::Ja,
        new_copy_feedback,
        deferred_action,
        copy_status,
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_ocr_only_card_locale(
    ui: &mut Ui,
    ctx: &egui::Context,
    extracted_text: &str,
    source: OcrSourceKind,
    scope_entry_id: Option<HistoryEntryId>,
    dark: bool,
    card_copied: bool,
    font_size: f32,
    locale: UiLocale,
    new_copy_feedback: &mut Option<CopyTargetId>,
    deferred_action: &mut Option<DeferredUiAction>,
    copy_status: &mut Option<String>,
) -> egui::Response {
    let id_salt = ("ocr_only_card", scope_entry_id.unwrap_or(0));
    let source_label = source.label(locale);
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
                            RichText::new(i18n::ocr_card_header_badge(locale))
                                .size(11.5)
                                .strong()
                                .color(secondary_reading_fg),
                        );
                        ui.label(
                            RichText::new(format!("[{source_label}]"))
                                .size(11.0)
                                .color(ui.visuals().weak_text_color()),
                        );

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let tip = if card_copied {
                                i18n::copied_tooltip(locale)
                            } else {
                                i18n::copy_ocr_card_tooltip(locale)
                            };
                            let btn_resp = copy_icon_button(ui, dark, card_copied, tip);
                            if btn_resp.clicked() {
                                ctx.copy_text(extracted_text.to_string());
                                *new_copy_feedback = Some(match scope_entry_id {
                                    Some(entry_id) => CopyTargetId::HistoryEntry(entry_id),
                                    None => CopyTargetId::OcrOnlyCard,
                                });
                                *copy_status =
                                    Some(i18n::status_copied_ocr_card(locale).to_string());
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
                    if ui
                        .button(i18n::context_menu_copy_extracted_text(locale))
                        .clicked()
                    {
                        ctx.copy_text(extracted_text.to_string());
                        *copy_status = Some(i18n::status_copied_ocr_card(locale).to_string());
                        ui.close_menu();
                    }
                    if ui
                        .button(i18n::context_menu_send_text_to_input(locale))
                        .clicked()
                    {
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

fn render_selectable_sentence_label(
    ui: &mut Ui,
    text: &str,
    fg_color: Color32,
    font_size: f32,
) -> (egui::Response, Arc<egui::Galley>) {
    render_sentence_label(ui, text, fg_color, font_size, true)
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

#[allow(clippy::too_many_arguments)]
pub(super) fn render_dictionary_examples_list(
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
