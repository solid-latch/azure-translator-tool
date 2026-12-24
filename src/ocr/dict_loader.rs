use std::fs;
use std::path::Path;

use crate::i18n::{self, UiLocale};

/// Loads and parses a PaddleOCR character dictionary from disk (`inference.yml` or `dict.txt`).
#[cfg_attr(not(test), allow(dead_code))]
pub fn load_paddle_dictionary_file(path: &Path) -> Result<Vec<String>, String> {
    load_paddle_dictionary_file_locale(path, UiLocale::Ja)
}

pub fn load_paddle_dictionary_file_locale(
    path: &Path,
    locale: UiLocale,
) -> Result<Vec<String>, String> {
    let bytes =
        fs::read(path).map_err(|e| i18n::format_ocr_dict_read_err(&path.display(), &e, locale))?;
    let raw_utf8 = std::str::from_utf8(&bytes)
        .map_err(|e| i18n::format_ocr_dict_utf8_err(&path.display(), &e, locale))?;
    let filename = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("dict.txt");
    parse_paddle_dictionary_locale(filename, raw_utf8, locale)
}

/// Parses either an official PaddleOCR `inference.yml` (`PostProcess.character_dict` YAML sequence)
/// or a plain 1-character-per-line `dict.txt` file without external YAML crates.
#[cfg_attr(not(test), allow(dead_code))]
pub fn parse_paddle_dictionary(filename: &str, raw_utf8: &str) -> Result<Vec<String>, String> {
    parse_paddle_dictionary_locale(filename, raw_utf8, UiLocale::Ja)
}

pub fn parse_paddle_dictionary_locale(
    filename: &str,
    raw_utf8: &str,
    locale: UiLocale,
) -> Result<Vec<String>, String> {
    let content = raw_utf8.strip_prefix('\u{FEFF}').unwrap_or(raw_utf8);

    let lower_name = trim_ascii_spaces_and_tabs(filename).to_ascii_lowercase();
    let has_yaml_ext = lower_name.ends_with(".yml") || lower_name.ends_with(".yaml");
    let has_character_dict_key = content.lines().any(|line| {
        let line = line.strip_suffix('\r').unwrap_or(line);
        trim_ascii_spaces_and_tabs(strip_inline_yaml_comment(line)) == "character_dict:"
    });
    let has_postprocess_marker = content.lines().any(|line| {
        let trimmed = trim_ascii_spaces_and_tabs(line.strip_suffix('\r').unwrap_or(line));
        trimmed == "PostProcess:" || trimmed.contains("CTCLabelDecode")
    });

    if has_yaml_ext || (has_character_dict_key && has_postprocess_marker) {
        parse_yaml_character_dict(filename, content, locale)
    } else {
        parse_plain_dict_txt(filename, content, locale)
    }
}

#[inline]
fn is_yaml_space_or_tab(b: u8) -> bool {
    b == b' ' || b == b'\t'
}

fn trim_start_ascii_spaces_and_tabs(s: &str) -> &str {
    let bytes = s.as_bytes();
    let mut start = 0usize;
    while start < bytes.len() && is_yaml_space_or_tab(bytes[start]) {
        start += 1;
    }
    &s[start..]
}

fn trim_end_ascii_spaces_and_tabs(s: &str) -> &str {
    let bytes = s.as_bytes();
    let mut end = bytes.len();
    while end > 0 && is_yaml_space_or_tab(bytes[end - 1]) {
        end -= 1;
    }
    &s[..end]
}

fn trim_ascii_spaces_and_tabs(s: &str) -> &str {
    trim_end_ascii_spaces_and_tabs(trim_start_ascii_spaces_and_tabs(s))
}

fn strip_inline_yaml_comment(s: &str) -> &str {
    let bytes = s.as_bytes();
    for i in 1..bytes.len() {
        if bytes[i] == b'#' && is_yaml_space_or_tab(bytes[i - 1]) {
            return trim_end_ascii_spaces_and_tabs(&s[..i]);
        }
    }
    s
}

fn parse_yaml_character_dict(
    filename: &str,
    content: &str,
    locale: UiLocale,
) -> Result<Vec<String>, String> {
    let mut lines = content.split('\n');
    let mut base_indent: Option<usize> = None;

    for raw_line in lines.by_ref() {
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        let uncommented = strip_inline_yaml_comment(line);
        if trim_ascii_spaces_and_tabs(uncommented) == "character_dict:" {
            let indent = line.bytes().take_while(|&b| b == b' ').count();
            base_indent = Some(indent);
            break;
        }
    }

    let Some(base_indent) = base_indent else {
        return Err(i18n::format_ocr_dict_missing_yaml_section(filename, locale));
    };

    let mut entries = Vec::new();
    for raw_line in lines {
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        let trimmed_ws = trim_start_ascii_spaces_and_tabs(line);
        if trimmed_ws.is_empty() || trimmed_ws.starts_with('#') {
            continue;
        }

        let indent = line.bytes().take_while(|&b| b == b' ').count();
        let trimmed = &line[indent..];

        if indent < base_indent {
            break;
        }
        if indent == base_indent && !trimmed.starts_with('-') {
            break;
        }

        if trimmed != "-" && !trimmed.starts_with("- ") && !trimmed.starts_with("-\t") {
            return Err(i18n::format_ocr_dict_invalid_yaml_seq_line(
                filename, trimmed, locale,
            ));
        }

        let raw_val = if trimmed == "-" {
            ""
        } else {
            trim_ascii_spaces_and_tabs(&trimmed[2..])
        };

        if let Some(token) = parse_yaml_scalar_item(filename, raw_val, locale)? {
            entries.push(token);
        }
    }

    if entries.is_empty() {
        return Err(i18n::format_ocr_dict_empty_yaml_section(filename, locale));
    }

    Ok(entries)
}

fn verify_trailing_yaml_comment_or_empty(
    filename: &str,
    rest: &str,
    locale: UiLocale,
) -> Result<(), String> {
    if rest.is_empty() {
        return Ok(());
    }
    let has_leading_ws = is_yaml_space_or_tab(rest.as_bytes()[0]);
    let trimmed = trim_start_ascii_spaces_and_tabs(rest);
    if trimmed.is_empty() || (has_leading_ws && trimmed.starts_with('#')) {
        Ok(())
    } else {
        Err(i18n::format_ocr_dict_trailing_quote_token(
            filename, rest, locale,
        ))
    }
}

fn parse_yaml_scalar_item(
    filename: &str,
    raw_val: &str,
    locale: UiLocale,
) -> Result<Option<String>, String> {
    if raw_val.is_empty() {
        return Ok(None);
    }

    if let Some(after_open) = raw_val.strip_prefix('\'') {
        let mut out = String::with_capacity(after_open.len());
        let mut chars = after_open.char_indices().peekable();
        let mut closed_rest: Option<&str> = None;

        while let Some((idx, ch)) = chars.next() {
            if ch == '\'' {
                if chars.peek().is_some_and(|&(_, next_ch)| next_ch == '\'') {
                    let _ = chars.next();
                    out.push('\'');
                } else {
                    closed_rest = Some(&after_open[idx + 1..]);
                    break;
                }
            } else {
                out.push(ch);
            }
        }

        let rest = closed_rest.ok_or_else(|| {
            i18n::format_ocr_dict_unclosed_single_quote(filename, raw_val, locale)
        })?;
        verify_trailing_yaml_comment_or_empty(filename, rest, locale)?;
        return Ok(Some(out));
    }

    if let Some(after_open) = raw_val.strip_prefix('"') {
        let (unescaped, rest) = unescape_yaml_double_quoted(filename, after_open, locale)?;
        verify_trailing_yaml_comment_or_empty(filename, rest, locale)?;
        return Ok(Some(unescaped));
    }

    let plain = trim_end_ascii_spaces_and_tabs(strip_inline_yaml_comment(raw_val));
    if plain.is_empty() {
        Ok(None)
    } else {
        Ok(Some(plain.to_string()))
    }
}

fn parse_hex_u32(
    filename: &str,
    chars: &mut std::iter::Peekable<std::str::CharIndices<'_>>,
    digits: usize,
    locale: UiLocale,
) -> Result<u32, String> {
    let mut val = 0u32;
    for _ in 0..digits {
        let Some((_, ch)) = chars.next() else {
            return Err(i18n::format_ocr_dict_short_hex_escape(filename, locale));
        };
        let d = ch
            .to_digit(16)
            .ok_or_else(|| i18n::format_ocr_dict_invalid_hex_char(filename, ch, locale))?;
        val = (val << 4) | d;
    }
    Ok(val)
}

fn unescape_yaml_double_quoted<'a>(
    filename: &str,
    after_open: &'a str,
    locale: UiLocale,
) -> Result<(String, &'a str), String> {
    let mut out = String::with_capacity(after_open.len());
    let mut chars = after_open.char_indices().peekable();

    while let Some((idx, ch)) = chars.next() {
        if ch == '"' {
            return Ok((out, &after_open[idx + 1..]));
        }
        if ch != '\\' {
            out.push(ch);
            continue;
        }

        let Some((_, esc)) = chars.next() else {
            return Err(i18n::format_ocr_dict_incomplete_double_quote_escape(
                filename, locale,
            ));
        };

        match esc {
            '\\' => out.push('\\'),
            '"' => out.push('"'),
            '\'' => out.push('\''),
            '/' => out.push('/'),
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            't' => out.push('\t'),
            '0' => out.push('\0'),
            'a' => out.push('\x07'),
            'b' => out.push('\x08'),
            'e' => out.push('\x1B'),
            'f' => out.push('\x0C'),
            'v' => out.push('\x0B'),
            ' ' => out.push(' '),
            'N' => out.push('\u{0085}'),
            '_' => out.push('\u{00A0}'),
            'x' => {
                let code = parse_hex_u32(filename, &mut chars, 2, locale)?;
                let decoded = char::from_u32(code).ok_or_else(|| {
                    i18n::format_ocr_dict_invalid_hex_byte(filename, code, locale)
                })?;
                out.push(decoded);
            }
            'u' => {
                let cu1 = parse_hex_u32(filename, &mut chars, 4, locale)? as u16;
                if (0xD800..=0xDBFF).contains(&cu1) {
                    // Expect immediately following `\uDDDD` UTF-16 low surrogate.
                    let has_backslash = chars.next().is_some_and(|(_, c)| c == '\\');
                    let has_u = has_backslash && chars.next().is_some_and(|(_, c)| c == 'u');
                    if !has_u {
                        return Err(i18n::format_ocr_dict_lone_high_surrogate(
                            filename, cu1, locale,
                        ));
                    }
                    let cu2 = parse_hex_u32(filename, &mut chars, 4, locale)? as u16;
                    if !(0xDC00..=0xDFFF).contains(&cu2) {
                        return Err(i18n::format_ocr_dict_invalid_low_surrogate(
                            filename, cu2, locale,
                        ));
                    }
                    let scalar =
                        0x10000 + (((cu1 as u32 - 0xD800) << 10) | (cu2 as u32 - 0xDC00));
                    let decoded = char::from_u32(scalar).ok_or_else(|| {
                        i18n::format_ocr_dict_invalid_surrogate_pair(filename, scalar, locale)
                    })?;
                    out.push(decoded);
                } else if (0xDC00..=0xDFFF).contains(&cu1) {
                    return Err(i18n::format_ocr_dict_lone_low_surrogate(
                        filename, cu1, locale,
                    ));
                } else {
                    let decoded = char::from_u32(cu1 as u32).ok_or_else(|| {
                        i18n::format_ocr_dict_invalid_u16_scalar(filename, cu1, locale)
                    })?;
                    out.push(decoded);
                }
            }
            'U' => {
                let scalar = parse_hex_u32(filename, &mut chars, 8, locale)?;
                let decoded = char::from_u32(scalar).ok_or_else(|| {
                    i18n::format_ocr_dict_invalid_u32_scalar(filename, scalar, locale)
                })?;
                out.push(decoded);
            }
            other => {
                return Err(i18n::format_ocr_dict_unsupported_yaml_escape(
                    filename, other, locale,
                ));
            }
        }
    }

    Err(i18n::format_ocr_dict_unclosed_double_quote(
        filename, locale,
    ))
}

fn parse_plain_dict_txt(
    filename: &str,
    content: &str,
    locale: UiLocale,
) -> Result<Vec<String>, String> {
    let mut entries = Vec::new();
    for raw_line in content.split('\n') {
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        if line.is_empty() {
            continue;
        }
        entries.push(line.to_string());
    }

    if entries.is_empty() {
        return Err(i18n::format_ocr_dict_empty_plain(filename, locale));
    }

    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yaml_character_dict_parser_handles_indentless_quotes_escapes_unicode_and_cjk() {
        let indentless_yml = "\u{FEFF}Global:\r\n  model_name: PP-OCRv6_small_rec\r\nPostProcess:\r\n  name: CTCLabelDecode\r\n  character_dict:\r\n  # PyYAML indentless sequence items (indent == base_indent)\r\n  - ''''\r\n  - '\"'\r\n  - '#'\r\n  - ':'\r\n  - '-'\r\n  - ' '\r\n  - \"\\\\\"\r\n  - \"\\\"\"\r\n  - \"\\u3042\"\r\n  - \"\\uD83D\\uDE00\"\r\n  - \"\\U0001F600\"\r\n  - 0\r\n  - a # trailing inline comment\r\n  - 語\r\n  - 漢\r\n  use_space_char: true\r\n";

        let parsed_indentless = parse_paddle_dictionary("inference.yml", indentless_yml)
            .expect("indentless PaddleOCR inference.yml must parse cleanly");
        assert_eq!(
            parsed_indentless,
            vec![
                "'", "\"", "#", ":", "-", " ", "\\", "\"", "あ", "😀", "😀", "0", "a", "語", "漢",
            ]
        );

        // Verify indented sequence (`indent > base_indent`) and content-based auto-detection without `.yml` extension.
        let indented_yml = "PostProcess:\n  name: CTCLabelDecode\n  character_dict:\n    - 'A'\n    - \"\\x42\"\n    - \"\\t\"\n    - ' '\n    - 日\n    - 本\nPreProcess:\n  transform_ops: []\n";
        let parsed_indented = parse_paddle_dictionary("custom_config.txt", indented_yml)
            .expect("indented character_dict with PostProcess marker must auto-detect YAML");
        assert_eq!(parsed_indented, vec!["A", "B", "\t", " ", "日", "本"]);
    }

    #[test]
    fn yaml_character_dict_preserves_unquoted_fullwidth_ideographic_space_without_index_shift() {
        let yml = "PostProcess:\r\n  name: CTCLabelDecode\r\n  character_dict:\r\n  - ⭕\r\n  - \u{3000}\r\n  - 、\r\n  - 。\r\n  - あ\r\n  - \u{00A0} # non-breaking space\r\n  -   \r\n  - 漢\r\n  use_space_char: true\r\n";
        let dict = parse_paddle_dictionary("inference.yml", yml)
            .expect("unquoted U+3000 and U+00A0 must not be stripped as YAML whitespace");
        assert_eq!(
            dict,
            vec!["⭕", "\u{3000}", "、", "。", "あ", "\u{00A0}", "漢"]
        );
        assert_eq!(dict[1], "\u{3000}");
        assert_eq!(dict[2], "、");

        // Optional read-only parity verification if official v6.0.0 release dictionaries are staged locally.
        let small_yml = Path::new("target/release/models/ppocr-v6-small/inference.yml");
        if fs::metadata(small_yml).is_ok_and(|m| m.is_file() && m.len() == 150_579) {
            let small_dict = load_paddle_dictionary_file(small_yml)
                .expect("local ppocr-v6-small/inference.yml must parse cleanly");
            assert_eq!(small_dict.len(), 18_708);
            assert_eq!(small_dict[1748], "\u{3000}");
            assert_eq!(small_dict[1749], "、");
        }
        let tiny_yml = Path::new("target/release/models/ppocr-v6-tiny/inference.yml");
        if fs::metadata(tiny_yml).is_ok_and(|m| m.is_file() && m.len() == 55_571) {
            let tiny_dict = load_paddle_dictionary_file(tiny_yml)
                .expect("local ppocr-v6-tiny/inference.yml must parse cleanly");
            assert_eq!(tiny_dict.len(), 6_904);
            assert_eq!(tiny_dict[616], "\u{3000}");
        }
    }

    #[test]
    fn plain_dict_txt_parser_preserves_literal_space_line_and_strips_crlf() {
        let raw_dict = "\u{FEFF}0\r\n1\r\n \r\nA\r\nあ\r\n語\r\n漢\r\n";
        let parsed = parse_paddle_dictionary("ppocr_keys_v1.txt", raw_dict)
            .expect("plain dict.txt with CRLF, BOM, and literal space line must parse");
        assert_eq!(parsed, vec!["0", "1", " ", "A", "あ", "語", "漢"]);
    }

    #[test]
    fn yaml_character_dict_preserves_east_slavic_cyrillic_and_ascii_tokens_in_order() {
        let eslav_yml = "Global:\n  model_name: eslav_PP-OCRv5_mobile_rec\nPostProcess:\n  name: CTCLabelDecode\n  character_dict:\n  - '!'\n  - ''''\n  - ':'\n  - '-'\n  - '0'\n  - '9'\n  - A\n  - z\n  - А\n  - Я\n  - Ё\n  - ё\n  - Ґ\n  - ґ\n  - Є\n  - є\n  - І\n  - і\n  - Ї\n  - ї\n  - Ў\n  - ў\n  - «\n  - »\n  - №\n";
        let parsed = parse_paddle_dictionary("inference.yml", eslav_yml)
            .expect("East Slavic inference.yml snippet must parse cleanly");
        assert_eq!(
            parsed,
            vec![
                "!", "'", ":", "-", "0", "9", "A", "z", "А", "Я", "Ё", "ё", "Ґ", "ґ", "Є", "є",
                "І", "і", "Ї", "ї", "Ў", "ў", "«", "»", "№",
            ]
        );
    }
}
