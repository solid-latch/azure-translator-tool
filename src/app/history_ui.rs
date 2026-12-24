use eframe::egui::text::LayoutJob;
use eframe::egui::{
    self, Align, Color32, FontId, Id, Layout, Pos2, Rect, RichText, Sense, Stroke, TextFormat, Ui,
    Vec2,
};

use crate::alignment::SentenceCard;
use crate::history::{
    DictionarySummaryGroup, HistoryEntry, HistoryEntryId, HistoryEntryKind,
    extract_entry_redo_input_text, format_entry_ghost_preview_text_locale,
    format_entry_primary_text,
};
use crate::i18n::{self, OcrSourceKind, UiLocale};
use crate::icons::{
    copy_icon_button, history_delete_icon_button, history_drag_grip_handle,
    history_redo_icon_button, paint_static_grip_dots,
};

use super::result_pane::dictionary_view_to_summary_kind;
use super::{
    CopyTargetId, DeferredUiAction, INPUT_TEXT_EDIT_ID, ResultView, TranslatorApp,
    paint_subtle_card_divider, reading_palette, render_sentence_label,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct DraggedHistoryRow(pub(super) HistoryEntryId);

impl TranslatorApp {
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
                    source,
                } if !extracted_text.trim().is_empty() => {
                    self.history_log.push(HistoryEntryKind::OcrOnly {
                        extracted_text: extracted_text.clone(),
                        source: *source,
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
        let locale = self.config.app_language;
        if enabled {
            self.list_edit_mode = true;
            self.set_status(i18n::status_list_edit_entered(locale), false);
        } else {
            self.list_edit_mode = false;
            self.pending_replace_entry_id = None;
            self.in_flight_replace_entry_id = None;
            self.last_deleted_entry = None;
            self.drag_ghost_anchor = None;
            self.set_status(i18n::status_list_edit_exited(locale), false);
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
            i18n::status_history_row_deleted(self.config.app_language),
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
                        source,
                    } => {
                        self.result_view = ResultView::OcrOnly {
                            extracted_text,
                            source,
                        };
                    }
                    HistoryEntryKind::DictionarySummary { .. } => {}
                }
            }
            self.set_status(
                i18n::status_history_row_restored(self.config.app_language),
                false,
            );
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
        let locale = self.config.app_language;
        if self.pending_replace_entry_id == Some(entry_id) {
            self.pending_replace_entry_id = None;
            self.set_status(i18n::status_history_replace_canceled(locale), false);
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
        self.set_status(
            i18n::status_history_replace_armed(self.config.ocr_only_mode, locale),
            false,
        );
    }

    pub(crate) fn commit_ocr_only_pending_replacement(&mut self) {
        let Some(target_id) = self.pending_replace_entry_id else {
            return;
        };
        if !self.config.history_retain_mode || !self.history_log.contains_id(target_id) {
            self.pending_replace_entry_id = None;
            return;
        }
        let locale = self.config.app_language;
        if self.input_text.trim().is_empty() {
            self.set_status(i18n::status_cannot_overwrite_empty_input(locale), false);
            return;
        }

        let source = match self.history_log.get(target_id).map(|e| &e.kind) {
            Some(HistoryEntryKind::OcrOnly { source, .. }) => *source,
            _ => OcrSourceKind::ManualEdit,
        };
        let updated_text = self.input_text.clone();
        self.latched_context_words
            .retain(|&(scope_id, _), _| scope_id != Some(target_id) && scope_id.is_some());
        self.copy_feedback = None;
        self.history_log.replace_kind_in_place(
            target_id,
            HistoryEntryKind::OcrOnly {
                extracted_text: updated_text.clone(),
                source,
            },
        );
        self.result_view = ResultView::OcrOnly {
            extracted_text: updated_text,
            source,
        };
        self.pending_replace_entry_id = None;
        self.set_status(
            i18n::status_history_row_overwritten_locally(locale),
            false,
        );
    }
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(super) fn render_dictionary_summary_card(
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
    render_dictionary_summary_card_locale(
        ui,
        ctx,
        entry,
        source_lang_badge,
        target_lang,
        headword,
        groups,
        dark,
        card_copied,
        font_size,
        UiLocale::Ja,
        new_copy_feedback,
        copy_status,
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_dictionary_summary_card_locale(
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
    locale: UiLocale,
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
                            RichText::new(i18n::dict_card_header_badge(locale))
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
                                i18n::copied_tooltip(locale)
                            } else {
                                i18n::copy_this_dict_summary_tooltip(locale)
                            };
                            let btn_resp = copy_icon_button(ui, dark, card_copied, tip);
                            if btn_resp.clicked() {
                                ctx.copy_text(format_entry_primary_text(entry));
                                *new_copy_feedback = Some(CopyTargetId::HistoryEntry(entry.id));
                                *copy_status =
                                    Some(i18n::format_status_copied_dict_summary_short(
                                        headword, locale,
                                    ));
                            }
                            btn_resp
                        })
                        .inner
                    })
                    .inner;

                ui.add_space(4.0);
                if groups.is_empty() {
                    ui.small(i18n::dict_empty_candidates_label(locale));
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

pub(super) struct EditableHistoryRowInfo {
    pub(super) outer_rect: Rect,
    #[cfg(test)]
    pub(super) grip_rect: Rect,
    #[cfg(test)]
    pub(super) redo_rect: Rect,
    #[cfg(test)]
    pub(super) delete_rect: Rect,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_editable_history_entry_row(
    ui: &mut Ui,
    ctx: &egui::Context,
    entry: &HistoryEntry,
    hide_source_text: bool,
    dark: bool,
    font_size: f32,
    is_armed: bool,
    is_dragged: bool,
    locale: UiLocale,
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
                        let grip_resp = history_drag_grip_handle(
                            ui,
                            dark,
                            i18n::history_drag_grip_tooltip(locale),
                        );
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
                                        RichText::new(i18n::format_history_translation_header(
                                            &source_lang_badge.to_ascii_uppercase(),
                                            &target_lang.to_ascii_uppercase(),
                                            cards.len(),
                                            locale,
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
                                            RichText::new(
                                                i18n::fallback_from_dict_compact_badge(locale),
                                            )
                                            .size(10.5)
                                            .color(ui.visuals().weak_text_color()),
                                        )
                                        .selectable(false),
                                    );
                                }
                            }
                            HistoryEntryKind::OcrOnly { source, .. } => {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(i18n::ocr_card_header_badge(locale))
                                            .size(11.5)
                                            .strong()
                                            .color(secondary_reading_fg),
                                    )
                                    .selectable(false),
                                );
                                if !is_armed {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(format!("[{}]", source.label(locale)))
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
                                        RichText::new(i18n::format_history_dict_header(
                                            &source_lang_badge.to_ascii_uppercase(),
                                            &target_lang.to_ascii_uppercase(),
                                            locale,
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
                                            RichText::new(i18n::history_armed_replace_badge(
                                                locale,
                                            ))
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
                            let del_resp = history_delete_icon_button(
                                ui,
                                dark,
                                i18n::history_delete_row_tooltip(locale),
                            );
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
                                i18n::history_redo_row_tooltip(locale),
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
                                        RichText::new(i18n::dict_empty_candidates_label(locale))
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

pub(super) fn render_floating_drag_ghost_card(
    ctx: &egui::Context,
    entry: &HistoryEntry,
    anchor: Option<(HistoryEntryId, Vec2, f32)>,
    pointer_pos: Pos2,
    dark: bool,
    font_size: f32,
    locale: UiLocale,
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
        } => i18n::format_history_translation_header(
            &source_lang_badge.to_ascii_uppercase(),
            &target_lang.to_ascii_uppercase(),
            cards.len(),
            locale,
        ),
        HistoryEntryKind::OcrOnly { source, .. } => {
            format!(
                "{} [{}]",
                i18n::ocr_card_header_badge(locale),
                source.label(locale)
            )
        }
        HistoryEntryKind::DictionarySummary {
            source_lang_badge,
            target_lang,
            ..
        } => i18n::format_history_dict_header(
            &source_lang_badge.to_ascii_uppercase(),
            &target_lang.to_ascii_uppercase(),
            locale,
        ),
    };

    let ghost_frame = egui::Frame::new()
        .fill(ghost_fill)
        .stroke(ghost_stroke)
        .corner_radius(8.0)
        .inner_margin(egui::Margin::symmetric(10, 8))
        .shadow(ghost_shadow);
    let inner_width = (ghost_width - ghost_frame.total_margin().sum().x).max(120.0);
    let preview_text = format_entry_ghost_preview_text_locale(entry, locale);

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

pub(super) fn render_card_context_menu_locale(
    ui: &mut Ui,
    ctx: &egui::Context,
    card: &SentenceCard,
    hovered_word: Option<&str>,
    locale: UiLocale,
    deferred_action: &mut Option<DeferredUiAction>,
    copy_status: &mut Option<String>,
) {
    if let Some(word) = hovered_word
        && !word.trim().is_empty()
    {
        let clean = word.trim();
        if ui
            .button(i18n::format_context_menu_copy_word(clean, locale))
            .clicked()
        {
            ctx.copy_text(clean.to_string());
            *copy_status = Some(i18n::format_status_copied_quoted(clean, locale));
            ui.close_menu();
        }
        if ui
            .button(i18n::format_context_menu_lookup_word(clean, locale))
            .clicked()
        {
            *deferred_action = Some(DeferredUiAction::LookupWordInDictionary(clean.to_string()));
            ui.close_menu();
        }
        ui.separator();
    }

    if ui
        .button(i18n::context_menu_copy_translation(locale))
        .clicked()
    {
        ctx.copy_text(card.translated_text.clone());
        *copy_status = Some(i18n::format_status_copied_sentence_translation(
            card.index + 1,
            locale,
        ));
        ui.close_menu();
    }
    if ui.button(i18n::context_menu_copy_source(locale)).clicked() {
        ctx.copy_text(card.source_text.clone());
        *copy_status = Some(i18n::format_status_copied_sentence_source(
            card.index + 1,
            locale,
        ));
        ui.close_menu();
    }
    if ui
        .button(i18n::context_menu_copy_source_and_translation(locale))
        .clicked()
    {
        let pair = format!("{}\n{}", card.source_text, card.translated_text);
        ctx.copy_text(pair);
        *copy_status = Some(i18n::format_status_copied_sentence_pair(
            card.index + 1,
            locale,
        ));
        ui.close_menu();
    }
    if ui
        .button(i18n::context_menu_send_source_to_input(locale))
        .clicked()
    {
        *deferred_action = Some(DeferredUiAction::SetInputText(card.source_text.clone()));
        ui.close_menu();
    }
}
