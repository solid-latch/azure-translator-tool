use crate::alignment::SentenceCard;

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
        source_label: String,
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

    pub fn push(&mut self, kind: HistoryEntryKind) -> HistoryEntryId {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        self.entries.push(HistoryEntry { id, kind });
        id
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
            source_label: "トレイメニュー".to_string(),
        });
        let id2 = log.push(HistoryEntryKind::OcrOnly {
            extracted_text: "Second snip".to_string(),
            source_label: "ホットキー".to_string(),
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
            source_label: "入力ペインOCRボタン".to_string(),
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
            source_label: "ホットキー".to_string(),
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
}
