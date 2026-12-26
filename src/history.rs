use crate::alignment::SentenceCard;
use crate::i18n::{OcrSourceKind, UiLocale, empty_history_row_ghost_preview};

pub type HistoryEntryId = u64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DictionarySummaryGroup {
    pub pos_label: String,
    pub terms: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HistoryEntryKind {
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
    DictionarySummary {
        source_lang_badge: String,
        target_lang: String,
        headword: String,
        groups: Vec<DictionarySummaryGroup>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryEntry {
    pub id: HistoryEntryId,
    pub kind: HistoryEntryKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeletedHistoryEntry {
    pub entry: HistoryEntry,
    pub index: usize,
}

#[derive(Debug, Clone)]
pub struct HistoryLog {
    next_id: HistoryEntryId,
    entries: Vec<HistoryEntry>,
}

impl Default for HistoryLog {
    fn default() -> Self {
        Self::new()
    }
}

pub fn format_dictionary_summary_text(
    headword: &str,
    groups: &[DictionarySummaryGroup],
) -> String {
    let formatted_groups: Vec<String> = groups
        .iter()
        .filter(|g| !g.terms.is_empty())
        .map(|g| {
            let joined_terms = g.terms.join(", ");
            let pos = g.pos_label.trim();
            if pos.is_empty() {
                joined_terms
            } else {
                format!("[{pos}] {joined_terms}")
            }
        })
        .collect();

    if formatted_groups.is_empty() {
        headword.to_string()
    } else {
        format!("{headword}: {}", formatted_groups.join(" / "))
    }
}

pub fn format_entry_primary_text(entry: &HistoryEntry) -> String {
    match &entry.kind {
        HistoryEntryKind::Translation { cards, .. } => cards
            .iter()
            .map(|c| c.translated_text.as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        HistoryEntryKind::OcrOnly { extracted_text, .. } => extracted_text.clone(),
        HistoryEntryKind::DictionarySummary {
            headword, groups, ..
        } => format_dictionary_summary_text(headword, groups),
    }
}

pub fn extract_entry_redo_input_text(entry: &HistoryEntry) -> String {
    match &entry.kind {
        HistoryEntryKind::Translation { cards, .. } => cards
            .iter()
            .map(|c| c.source_text.as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        HistoryEntryKind::OcrOnly { extracted_text, .. } => extracted_text.clone(),
        HistoryEntryKind::DictionarySummary { headword, .. } => headword.clone(),
    }
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn format_entry_ghost_preview_text(entry: &HistoryEntry) -> String {
    format_entry_ghost_preview_text_locale(entry, UiLocale::Ja)
}

pub fn format_entry_ghost_preview_text_locale(entry: &HistoryEntry, locale: UiLocale) -> String {
    let primary = format_entry_primary_text(entry);
    let collapsed = primary
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    if collapsed.is_empty() {
        empty_history_row_ghost_preview(locale).to_string()
    } else {
        collapsed
    }
}

impl HistoryLog {
    pub fn new() -> Self {
        Self {
            next_id: 1,
            entries: Vec::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn entries(&self) -> &[HistoryEntry] {
        &self.entries
    }

    pub fn contains_id(&self, id: HistoryEntryId) -> bool {
        self.entries.iter().any(|entry| entry.id == id)
    }

    pub fn get(&self, id: HistoryEntryId) -> Option<&HistoryEntry> {
        self.entries.iter().find(|entry| entry.id == id)
    }

    pub fn push(&mut self, kind: HistoryEntryKind) -> HistoryEntryId {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        self.entries.push(HistoryEntry { id, kind });
        id
    }

    pub fn remove_by_id_with_undo(&mut self, id: HistoryEntryId) -> Option<DeletedHistoryEntry> {
        let index = self.entries.iter().position(|entry| entry.id == id)?;
        let entry = self.entries.remove(index);
        Some(DeletedHistoryEntry { entry, index })
    }

    #[allow(dead_code)]
    pub fn remove_by_id(&mut self, id: HistoryEntryId) -> bool {
        self.remove_by_id_with_undo(id).is_some()
    }

    pub fn restore_deleted_entry(&mut self, deleted: DeletedHistoryEntry) -> Option<HistoryEntryId> {
        if self.contains_id(deleted.entry.id) {
            return None;
        }
        let insert_idx = deleted.index.min(self.entries.len());
        let restored_id = deleted.entry.id;
        self.next_id = self.next_id.max(restored_id.saturating_add(1));
        self.entries.insert(insert_idx, deleted.entry);
        Some(restored_id)
    }

    pub fn replace_kind_in_place(&mut self, id: HistoryEntryId, new_kind: HistoryEntryKind) -> bool {
        let Some(entry) = self.entries.iter_mut().find(|entry| entry.id == id) else {
            return false;
        };
        entry.kind = new_kind;
        true
    }

    pub fn move_entry_to_slot(&mut self, id: HistoryEntryId, target_slot: usize) -> bool {
        let target_slot = target_slot.min(self.entries.len());
        let Some(source_idx) = self.entries.iter().position(|entry| entry.id == id) else {
            return false;
        };
        if target_slot == source_idx || target_slot == source_idx + 1 {
            return false;
        }
        let entry = self.entries.remove(source_idx);
        let dest_idx = if source_idx < target_slot {
            target_slot - 1
        } else {
            target_slot
        };
        self.entries.insert(dest_idx, entry);
        true
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn format_all_for_copy(&self, include_source_for_translations: bool) -> String {
        self.entries
            .iter()
            .map(|entry| match (&entry.kind, include_source_for_translations) {
                (HistoryEntryKind::Translation { cards, .. }, true) => cards
                    .iter()
                    .map(|c| {
                        if c.source_text.trim().is_empty() {
                            c.translated_text.clone()
                        } else {
                            format!("{}\n{}", c.source_text, c.translated_text)
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("\n"),
                _ => format_entry_primary_text(entry),
            })
            .filter(|block| !block.trim().is_empty())
            .collect::<Vec<_>>()
            .join("\n\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_log_appends_chronologically_with_monotonic_ids_across_clear() {
        let mut log = HistoryLog::new();
        assert!(log.is_empty());
        assert_eq!(log.len(), 0);

        let id1 = log.push(HistoryEntryKind::OcrOnly {
            extracted_text: "First snip".to_string(),
            source: OcrSourceKind::TrayMenu,
        });
        let id2 = log.push(HistoryEntryKind::OcrOnly {
            extracted_text: "Second snip".to_string(),
            source: OcrSourceKind::GlobalHotkey,
        });

        assert_eq!(id1, 1);
        assert_eq!(id2, 2);
        assert_eq!(log.len(), 2);
        assert_eq!(log.entries()[0].id, 1);
        assert_eq!(log.entries()[1].id, 2);
        assert_eq!(
            format_entry_primary_text(&log.entries()[0]),
            "First snip"
        );
        assert_eq!(
            format_entry_primary_text(&log.entries()[1]),
            "Second snip"
        );

        // Clearing removes entries but never reuses prior IDs (prevents stale egui widget state).
        log.clear();
        assert!(log.is_empty());
        assert_eq!(log.len(), 0);

        let id3 = log.push(HistoryEntryKind::OcrOnly {
            extracted_text: "Third snip after clear".to_string(),
            source: OcrSourceKind::InputPaneButton,
        });
        assert_eq!(id3, 3);
        assert!(id3 > id2);
        assert_eq!(log.len(), 1);
        assert_eq!(log.entries()[0].id, 3);
    }

    #[test]
    fn history_log_copy_all_formats_translation_ocr_and_dictionary_entries() {
        let mut log = HistoryLog::new();

        log.push(HistoryEntryKind::Translation {
            source_lang_badge: "EN".to_string(),
            target_lang: "JA".to_string(),
            cards: vec![
                SentenceCard {
                    index: 0,
                    source_text: "Cats sleep.".to_string(),
                    translated_text: "猫は眠る。".to_string(),
                },
                SentenceCard {
                    index: 1,
                    source_text: "Dogs bark.".to_string(),
                    translated_text: "犬は吠える。".to_string(),
                },
            ],
            fallback_from_dictionary: false,
        });

        log.push(HistoryEntryKind::OcrOnly {
            extracted_text: "Extracted manga bubble line.".to_string(),
            source: OcrSourceKind::GlobalHotkey,
        });

        log.push(HistoryEntryKind::DictionarySummary {
            source_lang_badge: "EN".to_string(),
            target_lang: "JA".to_string(),
            headword: "override".to_string(),
            groups: vec![
                DictionarySummaryGroup {
                    pos_label: "NOUN".to_string(),
                    terms: vec!["上書き".to_string(), "オーバーライド".to_string()],
                },
                DictionarySummaryGroup {
                    pos_label: "VERB".to_string(),
                    terms: vec!["優先する".to_string()],
                },
            ],
        });

        assert_eq!(
            log.format_all_for_copy(false),
            "猫は眠る。\n犬は吠える。\n\nExtracted manga bubble line.\n\noverride: [NOUN] 上書き, オーバーライド / [VERB] 優先する"
        );

        assert_eq!(
            log.format_all_for_copy(true),
            "Cats sleep.\n猫は眠る。\nDogs bark.\n犬は吠える。\n\nExtracted manga bubble line.\n\noverride: [NOUN] 上書き, オーバーライド / [VERB] 優先する"
        );
    }

    #[test]
    fn history_log_remove_and_replace_in_place_preserve_order_and_entry_ids() {
        let mut log = HistoryLog::new();

        let id1 = log.push(HistoryEntryKind::Translation {
            source_lang_badge: "EN".to_string(),
            target_lang: "JA".to_string(),
            cards: vec![
                SentenceCard {
                    index: 0,
                    source_text: "Line one.".to_string(),
                    translated_text: "1行目。".to_string(),
                },
                SentenceCard {
                    index: 1,
                    source_text: "Line two.".to_string(),
                    translated_text: "2行目。".to_string(),
                },
            ],
            fallback_from_dictionary: false,
        });
        let id2 = log.push(HistoryEntryKind::OcrOnly {
            extracted_text: "Middle typo OCR".to_string(),
            source: OcrSourceKind::GlobalHotkey,
        });
        let id3 = log.push(HistoryEntryKind::DictionarySummary {
            source_lang_badge: "EN".to_string(),
            target_lang: "JA".to_string(),
            headword: "anchor".to_string(),
            groups: vec![DictionarySummaryGroup {
                pos_label: "NOUN".to_string(),
                terms: vec!["錨".to_string()],
            }],
        });

        assert!(log.contains_id(id1));
        assert!(log.contains_id(id2));
        assert!(log.contains_id(id3));
        assert!(!log.contains_id(999));

        // Verify `extract_entry_redo_input_text` across all three entry variants.
        assert_eq!(
            extract_entry_redo_input_text(log.get(id1).expect("id1 exists")),
            "Line one.\nLine two."
        );
        assert_eq!(
            extract_entry_redo_input_text(log.get(id2).expect("id2 exists")),
            "Middle typo OCR"
        );
        assert_eq!(
            extract_entry_redo_input_text(log.get(id3).expect("id3 exists")),
            "anchor"
        );

        // Replace middle entry in place: keeps exact slice index `1` and `id2 == 2`.
        assert!(log.replace_kind_in_place(
            id2,
            HistoryEntryKind::OcrOnly {
                extracted_text: "Middle corrected OCR".to_string(),
                source: OcrSourceKind::ManualEdit,
            }
        ));
        assert!(!log.replace_kind_in_place(
            999,
            HistoryEntryKind::OcrOnly {
                extracted_text: "No-op".to_string(),
                source: OcrSourceKind::ManualEdit,
            }
        ));
        assert_eq!(
            log.entries().iter().map(|e| e.id).collect::<Vec<_>>(),
            vec![id1, id2, id3]
        );
        assert_eq!(
            extract_entry_redo_input_text(&log.entries()[1]),
            "Middle corrected OCR"
        );

        // Remove first entry: preserves relative order `[id2, id3]` and keeps `next_id` monotonic.
        assert!(log.remove_by_id(id1));
        assert!(!log.remove_by_id(id1));
        assert!(!log.contains_id(id1));
        assert_eq!(
            log.entries().iter().map(|e| e.id).collect::<Vec<_>>(),
            vec![id2, id3]
        );

        let id4 = log.push(HistoryEntryKind::OcrOnly {
            extracted_text: "Fourth entry".to_string(),
            source: OcrSourceKind::TrayMenu,
        });
        assert_eq!(id4, 4);
        assert_eq!(
            log.entries().iter().map(|e| e.id).collect::<Vec<_>>(),
            vec![id2, id3, id4]
        );
    }

    #[test]
    fn history_log_move_entry_to_slot_handles_forward_backward_and_noop_slots() {
        let make_abcd = || {
            let mut log = HistoryLog::new();
            for label in ["A", "B", "C", "D"] {
                log.push(HistoryEntryKind::OcrOnly {
                    extracted_text: label.to_string(),
                    source: OcrSourceKind::ManualEdit,
                });
            }
            log
        };
        let labels = |log: &HistoryLog| -> Vec<String> {
            log.entries()
                .iter()
                .map(extract_entry_redo_input_text)
                .collect()
        };

        // No-op boundaries for `B` (id=2, index=1): slot 1 (before B) and slot 2 (after B), plus missing ID.
        let mut log = make_abcd();
        assert!(!log.move_entry_to_slot(2, 1));
        assert_eq!(labels(&log), vec!["A", "B", "C", "D"]);
        assert!(!log.move_entry_to_slot(2, 2));
        assert_eq!(labels(&log), vec!["A", "B", "C", "D"]);
        assert!(!log.move_entry_to_slot(999, 0));
        assert_eq!(labels(&log), vec!["A", "B", "C", "D"]);

        // Forward: `A` (id=1, index=0) -> slot 3 (between C and D) => `[B, C, A, D]`.
        let mut log = make_abcd();
        assert!(log.move_entry_to_slot(1, 3));
        assert_eq!(labels(&log), vec!["B", "C", "A", "D"]);
        assert_eq!(
            log.entries().iter().map(|e| e.id).collect::<Vec<_>>(),
            vec![2, 3, 1, 4]
        );

        // Forward to end (and clamped past end): `A` (id=1, index=0) -> slot 4 => `[B, C, D, A]`.
        let mut log = make_abcd();
        assert!(log.move_entry_to_slot(1, 4));
        assert_eq!(labels(&log), vec!["B", "C", "D", "A"]);

        // Backward: `D` (id=4, index=3) -> slot 1 (between A and B) => `[A, D, B, C]`.
        let mut log = make_abcd();
        assert!(log.move_entry_to_slot(4, 1));
        assert_eq!(labels(&log), vec!["A", "D", "B", "C"]);

        // Backward to start: `D` (id=4, index=3) -> slot 0 (before A) => `[D, A, B, C]`.
        let mut log = make_abcd();
        assert!(log.move_entry_to_slot(4, 0));
        assert_eq!(labels(&log), vec!["D", "A", "B", "C"]);
    }

    #[test]
    fn history_log_remove_with_undo_and_restore_preserves_id_and_clamps_index() {
        let mut log = HistoryLog::new();
        let id_a = log.push(HistoryEntryKind::OcrOnly {
            extracted_text: "Row A".to_string(),
            source: OcrSourceKind::GlobalHotkey,
        });
        let id_b = log.push(HistoryEntryKind::OcrOnly {
            extracted_text: "  Line 1  \n\n   \n  Line 2 \n\n Line 3\n\nLine 4 ".to_string(),
            source: OcrSourceKind::GlobalHotkey,
        });
        let id_c = log.push(HistoryEntryKind::OcrOnly {
            extracted_text: "Row C".to_string(),
            source: OcrSourceKind::GlobalHotkey,
        });

        // Verify ghost preview helper collapses consecutive blank/whitespace lines into single '\n'.
        assert_eq!(
            format_entry_ghost_preview_text(log.get(id_b).expect("id_b exists")),
            "Line 1\nLine 2\nLine 3\nLine 4"
        );

        // 1. Delete middle row `B` (`index == 1`) and restore -> returns to exact index `1` with original `id_b`.
        let deleted_b = log
            .remove_by_id_with_undo(id_b)
            .expect("remove_by_id_with_undo should return B");
        assert_eq!(deleted_b.index, 1);
        assert_eq!(deleted_b.entry.id, id_b);
        assert_eq!(
            log.entries().iter().map(|e| e.id).collect::<Vec<_>>(),
            vec![id_a, id_c]
        );

        assert_eq!(log.restore_deleted_entry(deleted_b.clone()), Some(id_b));
        // Duplicate restore of already-present ID is safely rejected.
        assert_eq!(log.restore_deleted_entry(deleted_b), None);
        assert_eq!(
            log.entries().iter().map(|e| e.id).collect::<Vec<_>>(),
            vec![id_a, id_b, id_c]
        );

        // 2. Delete sole row (`[only]` -> `[]` -> restore -> `[only]`).
        let mut single_log = HistoryLog::new();
        let sole_id = single_log.push(HistoryEntryKind::OcrOnly {
            extracted_text: "Only row".to_string(),
            source: OcrSourceKind::ManualEdit,
        });
        let deleted_sole = single_log
            .remove_by_id_with_undo(sole_id)
            .expect("sole entry removed");
        assert!(single_log.is_empty());
        assert_eq!(single_log.restore_deleted_entry(deleted_sole), Some(sole_id));
        assert_eq!(single_log.len(), 1);
        assert_eq!(single_log.entries()[0].id, sole_id);

        // 3. Restore after intermediate deletions shrinks list below original `deleted.index`:
        // delete `C` (`index == 2`), then remove `A` and `B` so `len == 0` -> restoring `C` clamps safely to index `0`.
        let deleted_c = log
            .remove_by_id_with_undo(id_c)
            .expect("remove_by_id_with_undo should return C");
        assert_eq!(deleted_c.index, 2);
        assert!(log.remove_by_id(id_a));
        assert!(log.remove_by_id(id_b));
        assert!(log.is_empty());

        assert_eq!(log.restore_deleted_entry(deleted_c), Some(id_c));
        assert_eq!(
            log.entries().iter().map(|e| e.id).collect::<Vec<_>>(),
            vec![id_c]
        );
        let id_next = log.push(HistoryEntryKind::OcrOnly {
            extracted_text: "After restore".to_string(),
            source: OcrSourceKind::ManualEdit,
        });
        assert!(id_next > id_c);
    }

    #[test]
    fn ocr_source_kind_and_ghost_preview_relocalize_between_ja_and_en() {
        let mut log = HistoryLog::new();
        let id_blank = log.push(HistoryEntryKind::OcrOnly {
            extracted_text: "   \n  ".to_string(),
            source: OcrSourceKind::TrayMenu,
        });
        let entry = log.get(id_blank).unwrap();
        assert_eq!(
            format_entry_ghost_preview_text_locale(entry, UiLocale::Ja),
            "(空のロウ)"
        );
        assert_eq!(
            format_entry_ghost_preview_text_locale(entry, UiLocale::En),
            "(Empty row)"
        );
        assert_eq!(
            format_entry_ghost_preview_text_locale(entry, UiLocale::ZhHans),
            "(空记录行)"
        );
        assert_eq!(
            format_entry_ghost_preview_text_locale(entry, UiLocale::Ko),
            "(빈 행)"
        );
        assert_eq!(
            format_entry_ghost_preview_text_locale(entry, UiLocale::Ru),
            "(Пустая строка)"
        );
        assert_eq!(
            format_entry_ghost_preview_text_locale(entry, UiLocale::De),
            "(Leere Zeile)"
        );
        assert_eq!(
            format_entry_ghost_preview_text_locale(entry, UiLocale::Es),
            "(Fila vacía)"
        );
        assert_eq!(
            format_entry_ghost_preview_text_locale(entry, UiLocale::PtBr),
            "(Linha vazia)"
        );
        assert_eq!(
            format_entry_ghost_preview_text_locale(entry, UiLocale::Fr),
            "(Ligne vide)"
        );
        match &entry.kind {
            HistoryEntryKind::OcrOnly { source, .. } => {
                assert_eq!(source.label(UiLocale::Ja), "トレイメニュー");
                assert_eq!(source.label(UiLocale::En), "Tray Menu");
                assert_eq!(source.label(UiLocale::ZhHans), "托盘菜单");
                assert_eq!(source.label(UiLocale::Ko), "트레이 메뉴");
                assert_eq!(source.label(UiLocale::Ru), "Меню трея");
                assert_eq!(source.label(UiLocale::De), "Tray-Menü");
                assert_eq!(source.label(UiLocale::Es), "Menú de bandeja");
                assert_eq!(source.label(UiLocale::PtBr), "Menu da bandeja");
                assert_eq!(source.label(UiLocale::Fr), "Menu de notification");
            }
            _ => panic!("Expected OcrOnly entry"),
        }
    }
}
