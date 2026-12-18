use crate::azure::SentenceLengths;

const MAX_EXTRACTED_WORD_CHARS: usize = 100;

pub fn utf16_to_byte_offsets(s: &str) -> Vec<Option<usize>> {
    let mut table = Vec::with_capacity(s.len() + 1);
    for (byte_idx, ch) in s.char_indices() {
        table.push(Some(byte_idx));
        if ch.len_utf16() == 2 {
            table.push(None);
        }
    }
    table.push(Some(s.len()));
    table
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SentenceCard {
    pub index: usize,
    pub source_text: String,
    pub translated_text: String,
}

fn is_katakana_word_char(c: char) -> bool {
    // Excludes Katakana word-separator punctuation: '゠' (\u{30A0}), '・' (\u{30FB}), '･' (\u{FF65}).
    ('\u{30A1}'..='\u{30FA}').contains(&c)
        || ('\u{30FC}'..='\u{30FF}').contains(&c)
        || ('\u{31F0}'..='\u{31FF}').contains(&c)
        || ('\u{FF66}'..='\u{FF9F}').contains(&c)
}

fn is_kanji_word_char(c: char) -> bool {
    ('\u{4E00}'..='\u{9FFF}').contains(&c)
        || ('\u{3400}'..='\u{4DBF}').contains(&c)
        || ('\u{F900}'..='\u{FAFF}').contains(&c)
        || ('\u{3005}'..='\u{3007}').contains(&c)
        || ('\u{20000}'..='\u{2FA1F}').contains(&c)
}

fn is_kana_or_cjk_char(c: char) -> bool {
    ('\u{3040}'..='\u{30FF}').contains(&c)
        || ('\u{31F0}'..='\u{31FF}').contains(&c)
        || ('\u{FF65}'..='\u{FF9F}').contains(&c)
        || ('\u{3000}'..='\u{303F}').contains(&c)
        || ('\u{3400}'..='\u{4DBF}').contains(&c)
        || ('\u{4E00}'..='\u{9FFF}').contains(&c)
        || ('\u{F900}'..='\u{FAFF}').contains(&c)
        || ('\u{20000}'..='\u{2FA1F}').contains(&c)
}

fn is_latin_alnum_word_char(c: char) -> bool {
    (c.is_alphabetic() || c.is_numeric()) && !is_kana_or_cjk_char(c)
}

pub fn extract_word_at_char(text: &str, char_idx: usize) -> Option<String> {
    let chars: Vec<char> = text.chars().collect();
    let ch = *chars.get(char_idx)?;

    let (start, end) = if is_katakana_word_char(ch) {
        let mut s = char_idx;
        while s > 0 && is_katakana_word_char(chars[s - 1]) {
            s -= 1;
        }
        let mut e = char_idx + 1;
        while e < chars.len() && is_katakana_word_char(chars[e]) {
            e += 1;
        }
        (s, e)
    } else if is_kanji_word_char(ch) {
        let mut s = char_idx;
        while s > 0 && is_kanji_word_char(chars[s - 1]) {
            s -= 1;
        }
        let mut e = char_idx + 1;
        while e < chars.len() && is_kanji_word_char(chars[e]) {
            e += 1;
        }
        (s, e)
    } else if is_latin_alnum_word_char(ch) {
        let mut s = char_idx;
        while s > 0 {
            let prev = chars[s - 1];
            if is_latin_alnum_word_char(prev)
                || (matches!(prev, '-' | '\'') && s >= 2 && is_latin_alnum_word_char(chars[s - 2]))
            {
                s -= 1;
            } else {
                break;
            }
        }
        let mut e = char_idx + 1;
        while e < chars.len() {
            let next = chars[e];
            if is_latin_alnum_word_char(next)
                || (matches!(next, '-' | '\'')
                    && e + 1 < chars.len()
                    && is_latin_alnum_word_char(chars[e + 1]))
            {
                e += 1;
            } else {
                break;
            }
        }
        (s, e)
    } else {
        return None;
    };

    let raw_token: String = chars[start..end].iter().collect();
    let cleaned = raw_token.trim_matches(['-', '\'']);
    let char_len = cleaned.chars().count();
    if cleaned.is_empty() || char_len > MAX_EXTRACTED_WORD_CHARS {
        None
    } else {
        Some(cleaned.to_string())
    }
}

fn trim_trailing_display(raw: &str) -> &str {
    raw.trim_end_matches([' ', '\t', '\r', '\n'])
}

fn make_raw_card(index: usize, raw_src: &str, raw_trans: &str) -> SentenceCard {
    SentenceCard {
        index,
        source_text: trim_trailing_display(raw_src).to_string(),
        translated_text: trim_trailing_display(raw_trans).to_string(),
    }
}

fn slice_cards_by_sent_len(
    src_text: &str,
    trans_text: &str,
    sent_len: Option<&SentenceLengths>,
) -> Vec<SentenceCard> {
    let src_u16_to_byte = utf16_to_byte_offsets(src_text);
    let trans_u16_to_byte = utf16_to_byte_offsets(trans_text);
    let src_u16_total = src_u16_to_byte.len() - 1;
    let trans_u16_total = trans_u16_to_byte.len() - 1;

    if let Some(sl) = sent_len
        && !sl.src_sent_len.is_empty()
        && sl.src_sent_len.len() == sl.trans_sent_len.len()
    {
        let src_sum = sl
            .src_sent_len
            .iter()
            .try_fold(0usize, |acc, &x| acc.checked_add(x));
        let trans_sum = sl
            .trans_sent_len
            .iter()
            .try_fold(0usize, |acc, &x| acc.checked_add(x));

        if src_sum == Some(src_u16_total) && trans_sum == Some(trans_u16_total) {
            let mut cards = Vec::with_capacity(sl.src_sent_len.len());
            let mut cur_src_u16 = 0usize;
            let mut cur_trans_u16 = 0usize;
            let mut valid = true;

            for (idx, (&s_len, &t_len)) in sl
                .src_sent_len
                .iter()
                .zip(sl.trans_sent_len.iter())
                .enumerate()
            {
                let next_src_u16 = cur_src_u16 + s_len;
                let next_trans_u16 = cur_trans_u16 + t_len;

                let (Some(Some(s_b0)), Some(Some(s_b1)), Some(Some(t_b0)), Some(Some(t_b1))) = (
                    src_u16_to_byte.get(cur_src_u16),
                    src_u16_to_byte.get(next_src_u16),
                    trans_u16_to_byte.get(cur_trans_u16),
                    trans_u16_to_byte.get(next_trans_u16),
                ) else {
                    valid = false;
                    break;
                };

                cards.push(make_raw_card(
                    idx,
                    &src_text[*s_b0..*s_b1],
                    &trans_text[*t_b0..*t_b1],
                ));

                cur_src_u16 = next_src_u16;
                cur_trans_u16 = next_trans_u16;
            }

            if valid && !cards.is_empty() {
                return cards;
            }
        }
    }

    vec![make_raw_card(0, src_text, trans_text)]
}

fn filter_and_reindex_non_empty_cards(cards: &mut Vec<SentenceCard>) {
    cards.retain(|card| {
        !(card.source_text.trim().is_empty() && card.translated_text.trim().is_empty())
    });
    for (new_idx, card) in cards.iter_mut().enumerate() {
        card.index = new_idx;
    }
}

pub fn build_sentence_cards(
    src_text: &str,
    trans_text: &str,
    sent_len: Option<&SentenceLengths>,
) -> Vec<SentenceCard> {
    let mut cards = slice_cards_by_sent_len(src_text, trans_text, sent_len);
    filter_and_reindex_non_empty_cards(&mut cards);
    cards
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_sentence_slicing_splits_utf16_sentlen_accurately() {
        let src = "Cats sleep. Dogs bark.\nBirds fly!";
        let trans = "猫は眠る。犬は吠える。\n鳥が飛ぶ！";

        let sent_len = SentenceLengths {
            src_sent_len: vec![12, 11, 10],
            trans_sent_len: vec![5, 7, 5],
        };

        let cards = build_sentence_cards(src, trans, Some(&sent_len));
        assert_eq!(cards.len(), 3);

        assert_eq!(cards[0].index, 0);
        assert_eq!(cards[0].source_text, "Cats sleep.");
        assert_eq!(cards[0].translated_text, "猫は眠る。");

        assert_eq!(cards[1].index, 1);
        assert_eq!(cards[1].source_text, "Dogs bark.");
        assert_eq!(cards[1].translated_text, "犬は吠える。");

        assert_eq!(cards[2].index, 2);
        assert_eq!(cards[2].source_text, "Birds fly!");
        assert_eq!(cards[2].translated_text, "鳥が飛ぶ！");
    }

    #[test]
    fn supplementary_plane_emoji_safety_and_sentlen_mismatch_fallback() {
        // '😀' takes 2 UTF-16 code units (0..=1), 1 Rust char (0..1), 4 UTF-8 bytes (0..4).
        let src = "😀 smiles";
        let trans = "😀が笑う";

        let u16_table = utf16_to_byte_offsets(src);
        assert_eq!(u16_table.len(), 10);
        assert_eq!(u16_table[0], Some(0));
        assert_eq!(u16_table[1], None); // inside surrogate pair
        assert_eq!(u16_table[2], Some(4));

        let valid_sl = SentenceLengths {
            src_sent_len: vec![9],
            trans_sent_len: vec![5],
        };
        let cards = build_sentence_cards(src, trans, Some(&valid_sl));
        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0].source_text, src);
        assert_eq!(cards[0].translated_text, trans);

        // Mismatched sentLen sum or mid-surrogate boundary -> graceful single-card fallback without panic!
        let bad_sum_sl = SentenceLengths {
            src_sent_len: vec![4, 99],
            trans_sent_len: vec![2, 3],
        };
        let fallback_cards = build_sentence_cards(src, trans, Some(&bad_sum_sl));
        assert_eq!(fallback_cards.len(), 1);
        assert_eq!(fallback_cards[0].source_text, src);
        assert_eq!(fallback_cards[0].translated_text, trans);

        let mid_surrogate_sl = SentenceLengths {
            src_sent_len: vec![1, 8],
            trans_sent_len: vec![1, 4],
        };
        let fallback_surrogate = build_sentence_cards(src, trans, Some(&mid_surrogate_sl));
        assert_eq!(fallback_surrogate.len(), 1);
        assert_eq!(fallback_surrogate[0].source_text, src);
    }

    #[test]
    fn empty_blank_line_segments_are_filtered_and_reindexed() {
        let src = "コミット前の実機確認とクリーンアップ手順\n\n";
        let trans = "Pre-commit physical inspection and cleanup procedures\n";
        let sl = SentenceLengths {
            src_sent_len: vec![21, 1],
            trans_sent_len: vec![54, 0],
        };
        let cards = build_sentence_cards(src, trans, Some(&sl));
        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0].index, 0);
        assert_eq!(
            cards[0].source_text,
            "コミット前の実機確認とクリーンアップ手順"
        );
        assert_eq!(
            cards[0].translated_text,
            "Pre-commit physical inspection and cleanup procedures"
        );

        let multi_src = "Cats sleep.\n\nDogs bark.\n";
        let multi_trans = "猫は眠る。\n\n犬は吠える。\n";
        let multi_sl = SentenceLengths {
            src_sent_len: vec![12, 1, 11],
            trans_sent_len: vec![6, 1, 7],
        };
        let multi_cards = build_sentence_cards(multi_src, multi_trans, Some(&multi_sl));
        assert_eq!(multi_cards.len(), 2);
        assert_eq!(multi_cards[0].index, 0);
        assert_eq!(multi_cards[0].source_text, "Cats sleep.");
        assert_eq!(multi_cards[1].index, 1);
        assert_eq!(multi_cards[1].source_text, "Dogs bark.");
    }

    #[test]
    fn extract_word_at_char_handles_english_katakana_kanji_and_ignores_particles_or_spaces() {
        let ja = "コミット前の実機確認とクリーンアップ手順（リード・タイム）";
        assert_eq!(extract_word_at_char(ja, 1).as_deref(), Some("コミット"));
        assert_eq!(extract_word_at_char(ja, 4).as_deref(), Some("前"));
        assert_eq!(extract_word_at_char(ja, 5), None); // Hiragana particle 'の'
        assert_eq!(extract_word_at_char(ja, 7).as_deref(), Some("実機確認"));
        assert_eq!(extract_word_at_char(ja, 10), None); // Hiragana particle 'と'
        assert_eq!(
            extract_word_at_char(ja, 12).as_deref(),
            Some("クリーンアップ")
        );
        assert_eq!(extract_word_at_char(ja, 19).as_deref(), Some("手順"));
        assert_eq!(extract_word_at_char(ja, 20), None); // '（'
        assert_eq!(extract_word_at_char(ja, 22).as_deref(), Some("リード"));
        assert_eq!(extract_word_at_char(ja, 24), None); // '・'
        assert_eq!(extract_word_at_char(ja, 26).as_deref(), Some("タイム"));

        let en = "Pre-commit don't inspection.";
        assert_eq!(extract_word_at_char(en, 0).as_deref(), Some("Pre-commit"));
        assert_eq!(extract_word_at_char(en, 6).as_deref(), Some("Pre-commit"));
        assert_eq!(extract_word_at_char(en, 3), None); // clicking directly on '-'
        assert_eq!(extract_word_at_char(en, 10), None); // ' '
        assert_eq!(extract_word_at_char(en, 12).as_deref(), Some("don't"));
        assert_eq!(extract_word_at_char(en, 20).as_deref(), Some("inspection"));
        assert_eq!(extract_word_at_char(en, 27), None); // '.'
        assert_eq!(extract_word_at_char(en, 999), None); // out of bounds
    }
}
