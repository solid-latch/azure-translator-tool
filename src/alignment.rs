use crate::azure::SentenceLengths;

const MAX_EXTRACTED_WORD_CHARS: usize = 100;
const MAX_NEWLINE_SNAP_CHARS: usize = 16;
const MAX_WORD_SNAP_CHARS: usize = 16;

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

fn trim_card_display(raw: &str) -> &str {
    raw.trim_start_matches(['\r', '\n'])
        .trim_end_matches([' ', '\t', '\r', '\n'])
}

fn make_raw_card(index: usize, raw_src: &str, raw_trans: &str) -> SentenceCard {
    SentenceCard {
        index,
        source_text: trim_card_display(raw_src).to_string(),
        translated_text: trim_card_display(raw_trans).to_string(),
    }
}

fn is_unspaced_cjk_or_sea_script(ch: char) -> bool {
    matches!(
        ch,
        '\u{0E00}'..='\u{0EFF}'
            | '\u{1000}'..='\u{109F}'
            | '\u{1780}'..='\u{17FF}'
            | '\u{3000}'..='\u{303F}'
            | '\u{3040}'..='\u{309F}'
            | '\u{30A0}'..='\u{30FF}'
            | '\u{3100}'..='\u{312F}'
            | '\u{31A0}'..='\u{31BF}'
            | '\u{31F0}'..='\u{31FF}'
            | '\u{3400}'..='\u{4DBF}'
            | '\u{4E00}'..='\u{9FFF}'
            | '\u{F900}'..='\u{FAFF}'
            | '\u{FF01}'..='\u{FF60}'
            | '\u{FF65}'..='\u{FF9F}'
            | '\u{20000}'..='\u{2FA1F}'
    )
}

fn is_space_delimited_word_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || (ch.is_alphabetic() && !is_unspaced_cjk_or_sea_script(ch))
}

fn is_word_apostrophe(ch: char) -> bool {
    matches!(ch, '\'' | '’')
}

fn is_intra_word_cut(text: &str, byte_idx: usize) -> bool {
    if byte_idx == 0 || byte_idx >= text.len() || !text.is_char_boundary(byte_idx) {
        return false;
    }
    let mut back = text[..byte_idx].chars();
    let mut fwd = text[byte_idx..].chars();
    let (Some(prev_ch), Some(next_ch)) = (back.next_back(), fwd.next()) else {
        return false;
    };

    if is_space_delimited_word_char(prev_ch) && is_space_delimited_word_char(next_ch) {
        return true;
    }
    if is_word_apostrophe(prev_ch) && is_space_delimited_word_char(next_ch) {
        return back.next_back().is_some_and(is_space_delimited_word_char);
    }
    if is_space_delimited_word_char(prev_ch) && is_word_apostrophe(next_ch) {
        return fwd.next().is_some_and(is_space_delimited_word_char);
    }
    false
}

fn is_sentence_closer_char(ch: char) -> bool {
    matches!(
        ch,
        '.' | '!'
            | '?'
            | '。'
            | '！'
            | '？'
            | '…'
            | '．'
            | '"'
            | '”'
            | '\''
            | '’'
            | ')'
            | '）'
            | ']'
            | '］'
            | '】'
            | '」'
            | '』'
    )
}

fn ends_with_sentence_closer(s: &str) -> bool {
    s.chars().next_back().is_some_and(is_sentence_closer_char)
}

fn is_closing_sentence_punct(ch: char) -> bool {
    matches!(
        ch,
        '.' | '!'
            | '?'
            | '…'
            | ','
            | ';'
            | ':'
            | '"'
            | '”'
            | '\''
            | '’'
            | ')'
            | ']'
            | '}'
            | '。'
            | '！'
            | '？'
            | '．'
            | '、'
            | '，'
            | '；'
            | '：'
            | '）'
            | '］'
            | '｝'
            | '】'
            | '」'
            | '』'
    )
}

fn scan_word_start(text: &str, lower: usize, b: usize) -> usize {
    let mut cur = b;
    while cur > lower {
        let Some(ch) = text[lower..cur].chars().next_back() else {
            break;
        };
        let ch_pos = cur - ch.len_utf8();
        let is_flanked_apostrophe = is_word_apostrophe(ch)
            && ch_pos > lower
            && text[lower..ch_pos]
                .chars()
                .next_back()
                .is_some_and(is_space_delimited_word_char)
            && text[cur..]
                .chars()
                .next()
                .is_some_and(is_space_delimited_word_char);
        if is_space_delimited_word_char(ch) || is_flanked_apostrophe {
            cur = ch_pos;
        } else {
            break;
        }
    }
    cur
}

fn scan_word_end(text: &str, b: usize, upper: usize) -> usize {
    let mut cur = b;
    while cur < upper {
        let Some(ch) = text[cur..upper].chars().next() else {
            break;
        };
        let next_pos = cur + ch.len_utf8();
        let is_flanked_apostrophe = is_word_apostrophe(ch)
            && next_pos < upper
            && text[..cur]
                .chars()
                .next_back()
                .is_some_and(is_space_delimited_word_char)
            && text[next_pos..upper]
                .chars()
                .next()
                .is_some_and(is_space_delimited_word_char);
        if is_space_delimited_word_char(ch) || is_flanked_apostrophe {
            cur = next_pos;
        } else {
            break;
        }
    }
    cur
}

fn try_snap_newline_boundary(
    prev_src: &str,
    next_src: &str,
    trans_text: &str,
    lower: usize,
    b: usize,
    upper: usize,
) -> Option<usize> {
    let src_has_line_break = prev_src.ends_with('\n')
        || (!next_src.trim().is_empty()
            && (next_src.starts_with('\n') || next_src.starts_with("\r\n")));
    if !src_has_line_break || b <= lower {
        return None;
    }

    let prev_trans = &trans_text[lower..b];
    if prev_trans
        .trim_end_matches([' ', '\t', '\r'])
        .ends_with('\n')
    {
        return Some(b);
    }

    if let Some(rel_nl) = prev_trans.rfind('\n') {
        let nl_after = lower + rel_nl + 1;
        let before_nl = &trans_text[lower..nl_after];
        let leaked_tail = &trans_text[nl_after..b];
        let tail_trimmed = leaked_tail.trim_matches([' ', '\t', '\r']);
        let src_internal_newlines = prev_src
            .trim_end_matches(['\r', '\n'])
            .bytes()
            .filter(|&c| c == b'\n')
            .count();
        let prev_trans_newlines = prev_trans.bytes().filter(|&c| c == b'\n').count();

        if !before_nl.trim().is_empty()
            && leaked_tail.chars().count() <= MAX_NEWLINE_SNAP_CHARS
            && (prev_trans_newlines > src_internal_newlines
                || is_intra_word_cut(trans_text, b)
                || !ends_with_sentence_closer(tail_trimmed))
        {
            return Some(nl_after);
        }
    }

    if !next_src.trim().is_empty()
        && b < upper
        && let Some(rel_nl) = trans_text[b..upper].find('\n')
    {
        let next_trans = &trans_text[b..upper];
        let nl_after = b + rel_nl + 1;
        let prefix_before_nl = &next_trans[..rel_nl];
        let after_nl = &trans_text[nl_after..upper];

        let pure_ws_or_closing_punct = prefix_before_nl
            .chars()
            .all(|ch| matches!(ch, ' ' | '\t' | '\r') || is_closing_sentence_punct(ch));
        let split_word_tail_before_nl = is_intra_word_cut(trans_text, b)
            && !prefix_before_nl
                .trim_end_matches([' ', '\t', '\r'])
                .contains([' ', '\t']);

        if !after_nl.trim().is_empty()
            && prefix_before_nl.chars().count() <= MAX_NEWLINE_SNAP_CHARS
            && (pure_ws_or_closing_punct || split_word_tail_before_nl)
        {
            return Some(nl_after);
        }
    }

    None
}

fn refine_same_line_boundary(trans_text: &str, lower: usize, b: usize, upper: usize) -> usize {
    if b <= lower || b >= upper {
        return b;
    }

    if is_intra_word_cut(trans_text, b) {
        let word_start = scan_word_start(trans_text, lower, b);
        let word_end = scan_word_end(trans_text, b, upper);
        let left_chars = trans_text[word_start..b].chars().count();
        let right_chars = trans_text[b..word_end].chars().count();

        let mut punct_end = word_end;
        while punct_end < upper {
            let Some(ch) = trans_text[punct_end..upper].chars().next() else {
                break;
            };
            if is_closing_sentence_punct(ch) {
                punct_end += ch.len_utf8();
            } else {
                break;
            }
        }

        let mut after_ws = punct_end;
        while after_ws < upper {
            let Some(ch) = trans_text[after_ws..upper].chars().next() else {
                break;
            };
            if matches!(ch, ' ' | '\t') {
                after_ws += ch.len_utf8();
            } else {
                break;
            }
        }

        let right_target = if !trans_text[after_ws..upper].trim().is_empty() {
            after_ws
        } else {
            punct_end
        };

        let left_valid = left_chars <= MAX_WORD_SNAP_CHARS
            && !trans_text[lower..word_start].trim().is_empty()
            && !trans_text[word_start..upper].trim().is_empty();
        let right_valid = right_chars <= MAX_WORD_SNAP_CHARS
            && !trans_text[lower..right_target].trim().is_empty()
            && !trans_text[right_target..upper].trim().is_empty();

        let left_trimmed = trans_text[lower..word_start].trim_end_matches([' ', '\t', '\r']);
        let left_has_cue = trans_text[lower..word_start].ends_with([' ', '\t', '\n'])
            && (left_trimmed.ends_with('\n') || ends_with_sentence_closer(left_trimmed));
        let right_has_cue = right_target > word_end;

        if left_valid && right_valid {
            if left_has_cue && !right_has_cue {
                return word_start;
            } else if right_has_cue && !left_has_cue {
                return right_target;
            } else if left_chars <= right_chars {
                return word_start;
            } else {
                return right_target;
            }
        } else if left_valid {
            return word_start;
        } else if right_valid {
            return right_target;
        }
        return b;
    }

    let prev_trans = &trans_text[lower..b];
    let next_trans = &trans_text[b..upper];
    if !prev_trans.ends_with([' ', '\t', '\r', '\n']) {
        let mut punct_chars = 0usize;
        let mut punct_bytes = 0usize;
        for ch in next_trans.chars() {
            if is_closing_sentence_punct(ch) {
                punct_chars += 1;
                punct_bytes += ch.len_utf8();
            } else {
                break;
            }
        }

        if (1..=4).contains(&punct_chars)
            && next_trans[punct_bytes..]
                .chars()
                .next()
                .is_some_and(|ch| matches!(ch, ' ' | '\t' | '\r' | '\n'))
        {
            let mut cand = b + punct_bytes;
            while cand < upper {
                let Some(ch) = trans_text[cand..upper].chars().next() else {
                    break;
                };
                if matches!(ch, ' ' | '\t') {
                    cand += ch.len_utf8();
                } else {
                    break;
                }
            }
            if !trans_text[cand..upper].trim().is_empty() {
                return cand;
            }
        }
    }

    b
}

fn refine_translation_boundaries(
    src_text: &str,
    src_b: &[usize],
    trans_text: &str,
    trans_b: &mut [usize],
) {
    let n = src_b.len().saturating_sub(1);
    if n < 2 || trans_b.len() != n + 1 {
        return;
    }

    for i in 1..n {
        let prev_src = &src_text[src_b[i - 1]..src_b[i]];
        let next_src = &src_text[src_b[i]..src_b[i + 1]];
        let lower = trans_b[i - 1];
        let b = trans_b[i];
        let upper = trans_b[i + 1];

        if lower > b || b > upper {
            continue;
        }

        let candidate = if let Some(snapped_nl) =
            try_snap_newline_boundary(prev_src, next_src, trans_text, lower, b, upper)
        {
            snapped_nl
        } else {
            refine_same_line_boundary(trans_text, lower, b, upper)
        };

        if candidate >= lower && candidate <= upper && trans_text.is_char_boundary(candidate) {
            trans_b[i] = candidate;
        }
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
        let n = sl.src_sent_len.len();
        let src_sum = sl
            .src_sent_len
            .iter()
            .try_fold(0usize, |acc, &x| acc.checked_add(x));
        let trans_sum = sl
            .trans_sent_len
            .iter()
            .try_fold(0usize, |acc, &x| acc.checked_add(x));

        if src_sum == Some(src_u16_total) && trans_sum == Some(trans_u16_total) {
            let mut src_b = Vec::with_capacity(n + 1);
            let mut trans_b = Vec::with_capacity(n + 1);
            src_b.push(0);
            trans_b.push(0);

            let mut cur_src_u16 = 0usize;
            let mut cur_trans_u16 = 0usize;
            let mut valid = true;

            for (&s_len, &t_len) in sl.src_sent_len.iter().zip(sl.trans_sent_len.iter()) {
                cur_src_u16 += s_len;
                cur_trans_u16 += t_len;

                let (Some(Some(s_byte)), Some(Some(t_byte))) = (
                    src_u16_to_byte.get(cur_src_u16),
                    trans_u16_to_byte.get(cur_trans_u16),
                ) else {
                    valid = false;
                    break;
                };

                src_b.push(*s_byte);
                trans_b.push(*t_byte);
            }

            if valid {
                if n >= 2 {
                    refine_translation_boundaries(src_text, &src_b, trans_text, &mut trans_b);
                }

                let mut cards = Vec::with_capacity(n);
                for idx in 0..n {
                    cards.push(make_raw_card(
                        idx,
                        &src_text[src_b[idx]..src_b[idx + 1]],
                        &trans_text[trans_b[idx]..trans_b[idx + 1]],
                    ));
                }

                if !cards.is_empty() {
                    return cards;
                }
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

    #[test]
    fn reproduced_three_line_ellipsis_newline_overshoot_snaps_cleanly_without_bleeding_t() {
        let src = "【忖度なし】フェーズ4以降でも屈指の酷さ...\n\
7年間待ち望んだアベンジャーズが今年ワースト級に！\n\
未完成品としか思えない理由を全部話す【アベンジャーズドゥームズデイ/MCU/アメコミ】";

        let line1_en =
            "[No Bias] Even from Phase 4 onward, it's among the worst of the situation...";
        let line2_en =
            "The Avengers, which they have waited seven years for, are now ranked worst this year!";
        let line3_en = "I'll explain all the reasons it only feels like an unfinished product [Avengers: Doomsday/MCU/American Comics]";
        let trans = format!("{line1_en}\n{line2_en}\n{line3_en}");

        // True UTF-16 segment lengths are [77, 86, 110]; Azure drifted +1 / -1 to [78, 85, 110].
        let sl = SentenceLengths {
            src_sent_len: vec![24, 26, 43],
            trans_sent_len: vec![78, 85, 110],
        };

        let cards = build_sentence_cards(src, &trans, Some(&sl));
        assert_eq!(cards.len(), 3);

        assert_eq!(cards[0].index, 0);
        assert_eq!(cards[0].source_text, "【忖度なし】フェーズ4以降でも屈指の酷さ...");
        assert_eq!(cards[0].translated_text, line1_en);
        assert!(!cards[0].translated_text.contains('\n'));

        assert_eq!(cards[1].index, 1);
        assert_eq!(
            cards[1].source_text,
            "7年間待ち望んだアベンジャーズが今年ワースト級に！"
        );
        assert_eq!(cards[1].translated_text, line2_en);

        assert_eq!(cards[2].index, 2);
        assert_eq!(
            cards[2].source_text,
            "未完成品としか思えない理由を全部話す【アベンジャーズドゥームズデイ/MCU/アメコミ】"
        );
        assert_eq!(cards[2].translated_text, line3_en);

        let joined_copy_all = cards
            .iter()
            .map(|c| c.translated_text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(joined_copy_all, trans);
    }

    #[test]
    fn newline_overshoot_with_single_letter_word_or_bracket_and_newline_undershoot_snap_cleanly() {
        let src = "1行目の終わり...\n映画の感想です";

        // 1. +2 overshoot across "\nA " (single-letter word followed by space, so not mid-word)
        let trans_a = "End of line one...\nA movie review";
        let sl_a = SentenceLengths {
            src_sent_len: vec![11, 7],
            trans_sent_len: vec![21, 12],
        };
        let cards_a = build_sentence_cards(src, trans_a, Some(&sl_a));
        assert_eq!(cards_a.len(), 2);
        assert_eq!(cards_a[0].translated_text, "End of line one...");
        assert_eq!(cards_a[1].translated_text, "A movie review");

        // 2. +1 overshoot across "\n[" (opening bracket) and "\n7" (digit)
        let trans_bracket = "End of line one...\n[Part 2]";
        let sl_bracket = SentenceLengths {
            src_sent_len: vec![11, 7],
            trans_sent_len: vec![20, 7],
        };
        let cards_bracket = build_sentence_cards(src, trans_bracket, Some(&sl_bracket));
        assert_eq!(cards_bracket.len(), 2);
        assert_eq!(cards_bracket[0].translated_text, "End of line one...");
        assert_eq!(cards_bracket[1].translated_text, "[Part 2]");

        let trans_digit = "End of line one...\n7 years later";
        let sl_digit = SentenceLengths {
            src_sent_len: vec![11, 7],
            trans_sent_len: vec![20, 12],
        };
        let cards_digit = build_sentence_cards(src, trans_digit, Some(&sl_digit));
        assert_eq!(cards_digit.len(), 2);
        assert_eq!(cards_digit[0].translated_text, "End of line one...");
        assert_eq!(cards_digit[1].translated_text, "7 years later");

        // 3. -1 undershoot ("...situation..." | "\n  - The Avengers...") preserving horizontal indent
        let trans_indent = "End of line one...\n  - The Avengers";
        let sl_undershoot_1 = SentenceLengths {
            src_sent_len: vec![11, 7],
            trans_sent_len: vec![18, 17],
        };
        let cards_u1 = build_sentence_cards(src, trans_indent, Some(&sl_undershoot_1));
        assert_eq!(cards_u1.len(), 2);
        assert_eq!(cards_u1[0].translated_text, "End of line one...");
        assert_eq!(cards_u1[1].translated_text, "  - The Avengers");

        // 4. -2 undershoot ("...situation.." | ".\nThe Avengers...")
        let trans_two = "The worst of the situation...\nThe Avengers return!";
        let sl_undershoot_2 = SentenceLengths {
            src_sent_len: vec![11, 7],
            trans_sent_len: vec![28, 22],
        };
        let cards_u2 = build_sentence_cards(src, trans_two, Some(&sl_undershoot_2));
        assert_eq!(cards_u2.len(), 2);
        assert_eq!(cards_u2[0].translated_text, "The worst of the situation...");
        assert_eq!(cards_u2[1].translated_text, "The Avengers return!");
    }

    #[test]
    fn same_line_intra_word_and_split_ellipsis_cuts_snap_across_latin_cyrillic_and_hangul() {
        // 1. English +1 overshoot into next sentence's leading word: "Cats sleep. T" | "he dog barks."
        let src_en = "猫は眠る。犬が吠える。";
        let trans_en = "Cats sleep. The dog barks.";
        let cards_en_over = build_sentence_cards(
            src_en,
            trans_en,
            Some(&SentenceLengths {
                src_sent_len: vec![5, 6],
                trans_sent_len: vec![13, 13],
            }),
        );
        assert_eq!(cards_en_over.len(), 2);
        assert_eq!(cards_en_over[0].translated_text, "Cats sleep.");
        assert_eq!(cards_en_over[1].translated_text, "The dog barks.");

        // 2. English -3 undershoot inside first sentence's final word: "Cats slee" | "p. The dog barks."
        let cards_en_under = build_sentence_cards(
            src_en,
            trans_en,
            Some(&SentenceLengths {
                src_sent_len: vec![5, 6],
                trans_sent_len: vec![9, 17],
            }),
        );
        assert_eq!(cards_en_under.len(), 2);
        assert_eq!(cards_en_under[0].translated_text, "Cats sleep.");
        assert_eq!(cards_en_under[1].translated_text, "The dog barks.");

        // 3. Cyrillic mid-word drift: "Привет. М" | "ир ждёт."
        let src_ru = "やあ。世界が待つ。";
        let trans_ru = "Привет. Мир ждёт.";
        let cards_ru = build_sentence_cards(
            src_ru,
            trans_ru,
            Some(&SentenceLengths {
                src_sent_len: vec![3, 6],
                trans_sent_len: vec![9, 8],
            }),
        );
        assert_eq!(cards_ru.len(), 2);
        assert_eq!(cards_ru[0].translated_text, "Привет.");
        assert_eq!(cards_ru[1].translated_text, "Мир ждёт.");

        // 4. Hangul mid-eojeol drift: "안녕. 세" | "상이 넓다."
        let src_ko = "やあ。世界は広い。";
        let trans_ko = "안녕. 세상이 넓다.";
        let cards_ko = build_sentence_cards(
            src_ko,
            trans_ko,
            Some(&SentenceLengths {
                src_sent_len: vec![3, 6],
                trans_sent_len: vec![5, 6],
            }),
        );
        assert_eq!(cards_ko.len(), 2);
        assert_eq!(cards_ko[0].translated_text, "안녕.");
        assert_eq!(cards_ko[1].translated_text, "세상이 넓다.");

        // 5. Contraction intra-word cut: "Don'" | "t stop. Go now."
        let src_contr = "止まるな。今すぐ行け。";
        let trans_contr = "Don't stop. Go now.";
        let cards_contr = build_sentence_cards(
            src_contr,
            trans_contr,
            Some(&SentenceLengths {
                src_sent_len: vec![5, 6],
                trans_sent_len: vec![4, 15],
            }),
        );
        assert_eq!(cards_contr.len(), 2);
        assert_eq!(cards_contr[0].translated_text, "Don't");
        assert_eq!(cards_contr[1].translated_text, "stop. Go now.");

        // 6. Same-line split ellipsis: "Wait.." | ". Go now."
        let src_ell = "待って…今すぐ行け。";
        let trans_ell = "Wait... Go now.";
        let cards_ell = build_sentence_cards(
            src_ell,
            trans_ell,
            Some(&SentenceLengths {
                src_sent_len: vec![4, 6],
                trans_sent_len: vec![6, 9],
            }),
        );
        assert_eq!(cards_ell.len(), 2);
        assert_eq!(cards_ell[0].translated_text, "Wait...");
        assert_eq!(cards_ell[1].translated_text, "Go now.");

        // 7. Unspaced Japanese remains untouched by space-delimited word scanning
        let src_ja_target = "Cats sleep. Dogs bark.";
        let trans_ja_target = "猫は眠る。犬は吠える。";
        let cards_ja_target = build_sentence_cards(
            src_ja_target,
            trans_ja_target,
            Some(&SentenceLengths {
                src_sent_len: vec![12, 10],
                trans_sent_len: vec![5, 6],
            }),
        );
        assert_eq!(cards_ja_target.len(), 2);
        assert_eq!(cards_ja_target[0].translated_text, "猫は眠る。");
        assert_eq!(cards_ja_target[1].translated_text, "犬は吠える。");
    }
}
