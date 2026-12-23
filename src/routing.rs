use encoding_rs as _;
use serde::{Deserialize, Serialize};

use crate::azure::DetectItem;
use crate::languages::{
    AUTO_LANG_CODE, NONE_LANG_CODE, canonical_lang_code, is_cjk_ideograph_char,
    is_japanese_kana_char, is_latin_alphabetic, script_may_match_language,
};

pub const MAX_TRANSLATE_CHARS: usize = 50_000;
pub const MAX_DICTIONARY_CHARS: usize = 100;
pub const MAX_DETECT_SAMPLE_CHARS: usize = 2_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum QueryMode {
    #[default]
    Auto,
    SentenceOnly,
    DictionaryOnly,
}

impl QueryMode {
    pub const ALL: [Self; 3] = [Self::Auto, Self::SentenceOnly, Self::DictionaryOnly];

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "自動 (単語=辞書 / 文=対訳)",
            Self::SentenceOnly => "対訳翻訳のみ",
            Self::DictionaryOnly => "辞書引きのみ",
        }
    }

    pub fn tooltip(self) -> &'static str {
        match self {
            Self::Auto => {
                "自動モード: 単語・短い熟語は二言語辞書を引き（該当なしなら対訳へ自動フォールバック）、文章は対訳翻訳を実行します。"
            }
            Self::SentenceOnly => {
                "対訳翻訳専用モード: 単語でも辞書引きせず、常に文単位の対訳翻訳を実行します。"
            }
            Self::DictionaryOnly => {
                "辞書引き専用モード: 英語（en）を含む言語ペアの二言語辞書のみを検索します（自動フォールバックなし）。"
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutingParams {
    pub source_lang: String,
    pub target_lang: String,
    pub ui_language: String,
    pub fallback_target_lang: String,
    pub mode: QueryMode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExecutionPlan {
    Translate {
        from: Option<String>,
        to: String,
    },
    DictionaryOnly {
        from: String,
        to: String,
    },
    DictionaryWithFallback {
        dict_from: String,
        dict_to: String,
        fallback_from: Option<String>,
        fallback_to: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InitialRoute {
    Empty,
    ValidationError(String),
    NeedsDetect { detect_sample: String },
    Ready(ExecutionPlan),
}

pub fn is_japanese_kana(c: char) -> bool {
    is_japanese_kana_char(c)
}

pub fn is_cjk_ideograph(c: char) -> bool {
    is_cjk_ideograph_char(c)
}

pub fn truncate_detect_sample(trimmed: &str) -> String {
    match trimmed.char_indices().nth(MAX_DETECT_SAMPLE_CHARS) {
        Some((byte_idx, _)) => trimmed[..byte_idx].to_string(),
        None => trimmed.to_string(),
    }
}

pub fn is_foldback_armed(params: &RoutingParams) -> bool {
    if !params.source_lang.trim().eq_ignore_ascii_case(AUTO_LANG_CODE) {
        return false;
    }
    let Some(ui_canon) = canonical_lang_code(&params.ui_language) else {
        return false;
    };
    let Some(tgt_canon) = canonical_lang_code(&params.target_lang) else {
        return false;
    };
    if !tgt_canon.eq_ignore_ascii_case(ui_canon) {
        return false;
    }
    let fb_trimmed = params.fallback_target_lang.trim();
    if fb_trimmed.is_empty() || fb_trimmed.eq_ignore_ascii_case(NONE_LANG_CODE) {
        return false;
    }
    let Some(fb_canon) = canonical_lang_code(fb_trimmed) else {
        return false;
    };
    !fb_canon.eq_ignore_ascii_case(ui_canon)
}

fn contains_sentence_punctuation_or_newline(trimmed: &str) -> bool {
    trimmed.chars().any(|c| {
        matches!(
            c,
            '\n' | '\r' | '.' | '?' | '!' | '。' | '？' | '！' | ';' | '；'
        )
    })
}

fn ends_with_ja_sentence_inflection(trimmed: &str) -> bool {
    const SUFFIXES: &[&str] = &["ました", "でした", "ません", "である", "ます", "です", "だ"];
    SUFFIXES.iter().any(|sfx| trimmed.ends_with(sfx))
}

fn has_disallowed_dict_token_char(c: char) -> bool {
    c.is_numeric()
        || matches!(
            c,
            ',' | '，'
                | '、'
                | ':'
                | '：'
                | '"'
                | '“'
                | '”'
                | '「'
                | '」'
                | '『'
                | '』'
                | '('
                | ')'
                | '（'
                | '）'
                | '['
                | ']'
                | '{'
                | '}'
                | '/'
                | '\\'
        )
}

fn token_has_surrounding_single_quote(tok: &str) -> bool {
    tok.starts_with('\'') || tok.ends_with('\'') || tok.starts_with('‘') || tok.ends_with('’')
}

fn is_unspaced_non_ja_script_lang(code: &str) -> bool {
    matches!(
        code,
        "zh-Hans" | "zh-Hant" | "yue" | "lzh" | "th" | "lo" | "km" | "my"
    )
}

pub fn is_auto_dictionary_eligible(trimmed: &str, from_lang: &str, to_lang: &str) -> bool {
    if trimmed.is_empty()
        || from_lang.eq_ignore_ascii_case(to_lang)
        || (!from_lang.eq_ignore_ascii_case("en") && !to_lang.eq_ignore_ascii_case("en"))
        || contains_sentence_punctuation_or_newline(trimmed)
    {
        return false;
    }

    let from_canon = canonical_lang_code(from_lang).unwrap_or(from_lang);
    let to_canon = canonical_lang_code(to_lang).unwrap_or(to_lang);

    if from_canon == "en" {
        let char_count = trimmed.chars().count();
        if char_count > 50 {
            return false;
        }
        let tokens: Vec<&str> = trimmed.split_whitespace().collect();
        if !(1..=3).contains(&tokens.len()) {
            return false;
        }
        return tokens.iter().all(|tok| {
            !token_has_surrounding_single_quote(tok)
                && tok.chars().any(|c| c.is_ascii_alphabetic())
                && tok
                    .chars()
                    .all(|c| c.is_ascii_alphabetic() || c == '-' || c == '\'')
        });
    }

    if from_canon == "ja" && to_canon == "en" {
        let char_count = trimmed.chars().count();
        if !(1..=12).contains(&char_count) {
            return false;
        }
        if trimmed
            .chars()
            .any(|c| c.is_whitespace() || matches!(c, '、' | ',' | '，'))
        {
            return false;
        }
        if char_count > 4 && ends_with_ja_sentence_inflection(trimmed) {
            return false;
        }
        return true;
    }

    // Other `from_lang != "en"` with `to_lang == "en"`
    if to_canon == "en" {
        let char_count = trimmed.chars().count();
        if is_unspaced_non_ja_script_lang(from_canon) {
            if !(1..=12).contains(&char_count) {
                return false;
            }
            return !trimmed
                .chars()
                .any(|c| c.is_whitespace() || matches!(c, '、' | ',' | '，'));
        }

        if char_count > 50 {
            return false;
        }
        let tokens: Vec<&str> = trimmed.split_whitespace().collect();
        if !(1..=3).contains(&tokens.len()) {
            return false;
        }
        return tokens.iter().all(|tok| {
            !token_has_surrounding_single_quote(tok)
                && tok.chars().any(char::is_alphabetic)
                && !tok.chars().any(has_disallowed_dict_token_char)
        });
    }

    false
}

fn is_potential_auto_dict_candidate(
    trimmed: &str,
    tgt_canon: &str,
    foldback_armed: bool,
    fallback_target_lang: &str,
) -> bool {
    if trimmed.is_empty() || contains_sentence_punctuation_or_newline(trimmed) {
        return false;
    }

    let char_count = trimmed.chars().count();
    let tokens: Vec<&str> = trimmed.split_whitespace().collect();
    if !(1..=3).contains(&tokens.len()) {
        return false;
    }

    // (i) 1..=3 whitespace-token Latin-script term (<= 50 chars)
    let is_latin_term = char_count <= 50
        && tokens.iter().all(|tok| {
            !token_has_surrounding_single_quote(tok)
                && tok.chars().any(is_latin_alphabetic)
                && !tok.chars().any(has_disallowed_dict_token_char)
                && !tok.chars().any(is_cjk_ideograph)
        });
    if is_latin_term {
        return true;
    }

    // (ii) Target (or armed fold-back target) is "en" and trimmed is a short term (<= 30 chars, 1..=3 tokens)
    let fb_is_en = foldback_armed
        && canonical_lang_code(fallback_target_lang) == Some("en");
    if (tgt_canon == "en" || fb_is_en) && char_count <= 30 {
        return tokens.iter().all(|tok| {
            !token_has_surrounding_single_quote(tok)
                && tok.chars().any(char::is_alphabetic)
                && !tok.chars().any(has_disallowed_dict_token_char)
        });
    }

    false
}

pub fn normalize_input_lines(raw: &str) -> String {
    raw.lines()
        .map(|line| line.trim_end_matches('\r'))
        .filter(|line| !line.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

fn build_plan_for_languages(
    input: &str,
    trimmed: &str,
    mode: QueryMode,
    dict_pair: Option<(&str, &str)>,
    translate_from: Option<&str>,
    translate_to: &str,
) -> Result<ExecutionPlan, String> {
    let full_chars = input.chars().count();
    let trimmed_chars = trimmed.chars().count();

    match mode {
        QueryMode::SentenceOnly => {
            if full_chars > MAX_TRANSLATE_CHARS {
                return Err(format!(
                    "入力文字数が上限（50,000文字）を超えています（現在 {full_chars} 文字）。"
                ));
            }
            Ok(ExecutionPlan::Translate {
                from: translate_from.map(str::to_string),
                to: translate_to.to_string(),
            })
        }
        QueryMode::DictionaryOnly => {
            let Some((d_from, d_to)) = dict_pair else {
                return Err(
                    "辞書引きは英語（en）を含む言語ペアのみ対応しています。自動または対訳翻訳モードをご利用ください。"
                        .to_string(),
                );
            };
            if trimmed_chars > MAX_DICTIONARY_CHARS {
                return Err(format!(
                    "辞書引きの上限は100文字です（現在 {trimmed_chars} 文字）。対訳翻訳モードをご利用ください。"
                ));
            }
            Ok(ExecutionPlan::DictionaryOnly {
                from: d_from.to_string(),
                to: d_to.to_string(),
            })
        }
        QueryMode::Auto => {
            if let Some((d_from, d_to)) = dict_pair
                && trimmed_chars <= MAX_DICTIONARY_CHARS
                && is_auto_dictionary_eligible(trimmed, d_from, d_to)
            {
                return Ok(ExecutionPlan::DictionaryWithFallback {
                    dict_from: d_from.to_string(),
                    dict_to: d_to.to_string(),
                    fallback_from: translate_from.map(str::to_string),
                    fallback_to: translate_to.to_string(),
                });
            }
            if full_chars > MAX_TRANSLATE_CHARS {
                return Err(format!(
                    "入力文字数が上限（50,000文字）を超えています（現在 {full_chars} 文字）。"
                ));
            }
            Ok(ExecutionPlan::Translate {
                from: translate_from.map(str::to_string),
                to: translate_to.to_string(),
            })
        }
    }
}

fn into_initial_route(res: Result<ExecutionPlan, String>) -> InitialRoute {
    match res {
        Ok(plan) => InitialRoute::Ready(plan),
        Err(msg) => InitialRoute::ValidationError(msg),
    }
}

pub fn plan_request(raw_input: &str, params: &RoutingParams) -> InitialRoute {
    let normalized = normalize_input_lines(raw_input);
    let trimmed = normalized.trim();
    if trimmed.is_empty() {
        return InitialRoute::Empty;
    }

    let Some(tgt) = canonical_lang_code(&params.target_lang) else {
        return InitialRoute::ValidationError(format!(
            "翻訳先言語コード「{}」は未対応です。",
            params.target_lang.trim()
        ));
    };

    // Branch A — Explicit Source (`source_lang != "auto"`)
    if !params.source_lang.trim().eq_ignore_ascii_case(AUTO_LANG_CODE) {
        let Some(src) = canonical_lang_code(&params.source_lang) else {
            return InitialRoute::ValidationError(format!(
                "翻訳元言語コード「{}」は未対応です。",
                params.source_lang.trim()
            ));
        };

        if src == tgt {
            return match params.mode {
                QueryMode::DictionaryOnly => InitialRoute::ValidationError(
                    "翻訳元と翻訳先に同じ言語が指定されているため辞書引きできません。"
                        .to_string(),
                ),
                QueryMode::Auto | QueryMode::SentenceOnly => {
                    let full_chars = normalized.chars().count();
                    if full_chars > MAX_TRANSLATE_CHARS {
                        InitialRoute::ValidationError(format!(
                            "入力文字数が上限（50,000文字）を超えています（現在 {full_chars} 文字）。"
                        ))
                    } else {
                        InitialRoute::Ready(ExecutionPlan::Translate {
                            from: Some(src.to_string()),
                            to: tgt.to_string(),
                        })
                    }
                }
            };
        }

        let dict_pair = if src == "en" || tgt == "en" {
            Some((src, tgt))
        } else {
            None
        };
        return into_initial_route(build_plan_for_languages(
            &normalized,
            trimmed,
            params.mode,
            dict_pair,
            Some(src),
            tgt,
        ));
    }

    // Branch B — Auto Source (`source_lang == "auto"`)
    let foldback_armed = is_foldback_armed(params);

    // Sub-branch B1 — Local Japanese Kana Fast Path (0 `/detect` calls)
    if trimmed.chars().any(is_japanese_kana) {
        let eff_tgt = if foldback_armed
            && canonical_lang_code(&params.ui_language) == Some("ja")
        {
            canonical_lang_code(&params.fallback_target_lang).unwrap_or(tgt)
        } else {
            tgt
        };

        if eff_tgt == "ja" {
            return match params.mode {
                QueryMode::DictionaryOnly => InitialRoute::ValidationError(
                    "翻訳元と翻訳先が同じ言語（日本語）のため辞書引きできません。".to_string(),
                ),
                QueryMode::Auto | QueryMode::SentenceOnly => {
                    let full_chars = normalized.chars().count();
                    if full_chars > MAX_TRANSLATE_CHARS {
                        InitialRoute::ValidationError(format!(
                            "入力文字数が上限（50,000文字）を超えています（現在 {full_chars} 文字）。"
                        ))
                    } else {
                        InitialRoute::Ready(ExecutionPlan::Translate {
                            from: Some("ja".to_string()),
                            to: eff_tgt.to_string(),
                        })
                    }
                }
            };
        }

        let dict_pair = if eff_tgt == "en" {
            Some(("ja", "en"))
        } else {
            None
        };
        return into_initial_route(build_plan_for_languages(
            &normalized,
            trimmed,
            params.mode,
            dict_pair,
            Some("ja"),
            eff_tgt,
        ));
    }

    let full_chars = normalized.chars().count();
    let trimmed_chars = trimmed.chars().count();

    // Sub-branch B2 — `QueryMode::DictionaryOnly` (no Kana)
    if params.mode == QueryMode::DictionaryOnly {
        if trimmed_chars > MAX_DICTIONARY_CHARS {
            return InitialRoute::ValidationError(format!(
                "辞書引きの上限は100文字です（現在 {trimmed_chars} 文字）。対訳翻訳モードをご利用ください。"
            ));
        }
        return InitialRoute::NeedsDetect {
            detect_sample: truncate_detect_sample(trimmed),
        };
    }

    // Sub-branch B3 — `QueryMode::Auto` or `QueryMode::SentenceOnly` (no Kana)
    if full_chars > MAX_TRANSLATE_CHARS {
        return InitialRoute::ValidationError(format!(
            "入力文字数が上限（50,000文字）を超えています（現在 {full_chars} 文字）。"
        ));
    }

    let needs_foldback_detect =
        foldback_armed && script_may_match_language(trimmed, &params.ui_language);
    let needs_dict_detect = params.mode == QueryMode::Auto
        && trimmed_chars <= MAX_DICTIONARY_CHARS
        && is_potential_auto_dict_candidate(
            trimmed,
            tgt,
            foldback_armed,
            &params.fallback_target_lang,
        );

    if needs_foldback_detect || needs_dict_detect {
        InitialRoute::NeedsDetect {
            detect_sample: truncate_detect_sample(trimmed),
        }
    } else {
        InitialRoute::Ready(ExecutionPlan::Translate {
            from: None,
            to: tgt.to_string(),
        })
    }
}

pub fn resolve_after_detect(
    raw_input: &str,
    params: &RoutingParams,
    detect: &DetectItem,
) -> Result<ExecutionPlan, String> {
    let normalized = normalize_input_lines(raw_input);
    let trimmed = normalized.trim();

    let tgt = canonical_lang_code(&params.target_lang).ok_or_else(|| {
        format!(
            "翻訳先言語コード「{}」は未対応です。",
            params.target_lang.trim()
        )
    })?;
    let ui_canon = canonical_lang_code(&params.ui_language);
    let det_code_opt = canonical_lang_code(&detect.language);

    // Fold-back when armed and detected source matches `ui_language`
    if is_foldback_armed(params)
        && det_code_opt.is_some()
        && det_code_opt == ui_canon
    {
        let src = ui_canon.expect("ui_canon is Some");
        let eff_tgt = canonical_lang_code(&params.fallback_target_lang).unwrap_or(tgt);
        let dict_pair = if src != eff_tgt && (src == "en" || eff_tgt == "en") {
            Some((src, eff_tgt))
        } else {
            None
        };
        return build_plan_for_languages(
            &normalized,
            trimmed,
            params.mode,
            dict_pair,
            Some(src),
            eff_tgt,
        );
    }

    // No fold-back
    if let Some(det_src) = det_code_opt {
        if det_src == tgt {
            return match params.mode {
                QueryMode::DictionaryOnly => Err(
                    "翻訳元と翻訳先が同じ言語と判定されたため辞書引きできません。翻訳元または翻訳先を指定してください。"
                        .to_string(),
                ),
                QueryMode::Auto | QueryMode::SentenceOnly => {
                    let full_chars = normalized.chars().count();
                    if full_chars > MAX_TRANSLATE_CHARS {
                        Err(format!(
                            "入力文字数が上限（50,000文字）を超えています（現在 {full_chars} 文字）。"
                        ))
                    } else {
                        Ok(ExecutionPlan::Translate {
                            from: None,
                            to: tgt.to_string(),
                        })
                    }
                }
            };
        }

        let dict_pair = if det_src == "en" || tgt == "en" {
            Some((det_src, tgt))
        } else {
            None
        };
        // Keep `translate_from = None` when no fold-back occurred so Azure `/translate` inspects
        // the full text (not just the 2,000-char detect sample) while still using `det_src` for dictionary lookup.
        build_plan_for_languages(&normalized, trimmed, params.mode, dict_pair, None, tgt)
    } else {
        match params.mode {
            QueryMode::DictionaryOnly => {
                Err("辞書引きは英語（en）を含む対応言語ペアのみ利用できます。".to_string())
            }
            QueryMode::Auto | QueryMode::SentenceOnly => {
                let full_chars = normalized.chars().count();
                if full_chars > MAX_TRANSLATE_CHARS {
                    Err(format!(
                        "入力文字数が上限（50,000文字）を超えています（現在 {full_chars} 文字）。"
                    ))
                } else {
                    Ok(ExecutionPlan::Translate {
                        from: None,
                        to: tgt.to_string(),
                    })
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::azure::DetectAlternative;

    fn make_detect(lang: &str) -> DetectItem {
        DetectItem {
            language: lang.to_string(),
            score: 0.92,
            is_translation_supported: true,
            is_transliteration_supported: false,
            alternatives: Vec::new(),
        }
    }

    fn base_ja_params(mode: QueryMode) -> RoutingParams {
        RoutingParams {
            source_lang: "auto".to_string(),
            target_lang: "ja".to_string(),
            ui_language: "ja".to_string(),
            fallback_target_lang: "en".to_string(),
            mode,
        }
    }

    #[test]
    fn explicit_language_pairs_force_direction_without_foldback() {
        // 1. Cross-language CJK homograph "手紙": explicit `zh-Hans -> ja` forces Chinese -> Japanese translation
        let zh_to_ja = RoutingParams {
            source_lang: "zh-Hans".to_string(),
            target_lang: "ja".to_string(),
            ui_language: "ja".to_string(),
            fallback_target_lang: "en".to_string(),
            mode: QueryMode::Auto,
        };
        assert_eq!(
            plan_request("手紙", &zh_to_ja),
            InitialRoute::Ready(ExecutionPlan::Translate {
                from: Some("zh-Hans".to_string()),
                to: "ja".to_string(),
            })
        );

        // 2. False friends: explicit `fr -> en` on "pain" and `de -> en` on "gift" route to DictionaryWithFallback
        let fr_to_en = RoutingParams {
            source_lang: "fr".to_string(),
            target_lang: "en".to_string(),
            ui_language: "ja".to_string(),
            fallback_target_lang: "en".to_string(),
            mode: QueryMode::Auto,
        };
        assert_eq!(
            plan_request("pain", &fr_to_en),
            InitialRoute::Ready(ExecutionPlan::DictionaryWithFallback {
                dict_from: "fr".to_string(),
                dict_to: "en".to_string(),
                fallback_from: Some("fr".to_string()),
                fallback_to: "en".to_string(),
            })
        );

        let de_to_en = RoutingParams {
            source_lang: "de".to_string(),
            target_lang: "en".to_string(),
            ui_language: "ja".to_string(),
            fallback_target_lang: "en".to_string(),
            mode: QueryMode::Auto,
        };
        assert_eq!(
            plan_request("gift", &de_to_en),
            InitialRoute::Ready(ExecutionPlan::DictionaryWithFallback {
                dict_from: "de".to_string(),
                dict_to: "en".to_string(),
                fallback_from: Some("de".to_string()),
                fallback_to: "en".to_string(),
            })
        );

        // 3. Explicit same-language pair `ja -> ja` never folds back, skips dictionary in Auto, and rejects DictionaryOnly
        let ja_to_ja_auto = RoutingParams {
            source_lang: "ja".to_string(),
            target_lang: "ja".to_string(),
            ui_language: "ja".to_string(),
            fallback_target_lang: "en".to_string(),
            mode: QueryMode::Auto,
        };
        assert_eq!(
            plan_request("おつかれ", &ja_to_ja_auto),
            InitialRoute::Ready(ExecutionPlan::Translate {
                from: Some("ja".to_string()),
                to: "ja".to_string(),
            })
        );
        let ja_to_ja_dict = RoutingParams {
            mode: QueryMode::DictionaryOnly,
            ..ja_to_ja_auto
        };
        assert!(matches!(
            plan_request("おつかれ", &ja_to_ja_dict),
            InitialRoute::ValidationError(_)
        ));
    }

    #[test]
    fn auto_to_ja_kana_fast_path_cjk_detect_and_latin_disambiguation() {
        let params = base_ja_params(QueryMode::Auto);

        // 1. Kana inputs resolve locally to `ja -> en` with zero `/detect` calls
        assert_eq!(
            plan_request("ありがとうございました。", &params),
            InitialRoute::Ready(ExecutionPlan::Translate {
                from: Some("ja".to_string()),
                to: "en".to_string(),
            })
        );
        assert_eq!(
            plan_request("おつかれ", &params),
            InitialRoute::Ready(ExecutionPlan::DictionaryWithFallback {
                dict_from: "ja".to_string(),
                dict_to: "en".to_string(),
                fallback_from: Some("ja".to_string()),
                fallback_to: "en".to_string(),
            })
        );
        assert_eq!(
            plan_request("設定を上書きします", &params),
            InitialRoute::Ready(ExecutionPlan::Translate {
                from: Some("ja".to_string()),
                to: "en".to_string(),
            })
        );

        // 2. Pure-CJK inputs ("手紙", "你好世界") trigger pre-flight `/detect`
        for cjk in ["手紙", "你好世界"] {
            assert_eq!(
                plan_request(cjk, &params),
                InitialRoute::NeedsDetect {
                    detect_sample: cjk.to_string(),
                }
            );
        }
        assert_eq!(
            resolve_after_detect("手紙", &params, &make_detect("ja")).unwrap(),
            ExecutionPlan::DictionaryWithFallback {
                dict_from: "ja".to_string(),
                dict_to: "en".to_string(),
                fallback_from: Some("ja".to_string()),
                fallback_to: "en".to_string(),
            }
        );
        let det_zh_with_ja_alt = DetectItem {
            language: "zh-Hans".to_string(),
            score: 0.78,
            is_translation_supported: true,
            is_transliteration_supported: true,
            alternatives: vec![DetectAlternative {
                language: "ja".to_string(),
                score: 0.65,
            }],
        };
        assert_eq!(
            resolve_after_detect("你好世界", &params, &det_zh_with_ja_alt).unwrap(),
            ExecutionPlan::Translate {
                from: None,
                to: "ja".to_string(),
            }
        );

        // 3. Long English/French/Korean sentences route directly to `Translate { from: None, to: "ja" }` (0 `/detect`)
        for sentence in [
            "Thank you very much.",
            "Merci beaucoup pour votre aide aujourd'hui.",
            "안녕하세요 반갑습니다.",
        ] {
            assert_eq!(
                plan_request(sentence, &params),
                InitialRoute::Ready(ExecutionPlan::Translate {
                    from: None,
                    to: "ja".to_string(),
                }),
                "Expected zero-detect direct translate for {sentence:?}"
            );
        }

        // 4. Short 1-3 word Latin input ("apple", "pain") uses `/detect` so English gets dictionary while French translates
        for term in ["apple", "pain"] {
            assert_eq!(
                plan_request(term, &params),
                InitialRoute::NeedsDetect {
                    detect_sample: term.to_string(),
                }
            );
        }
        assert_eq!(
            resolve_after_detect("apple", &params, &make_detect("en")).unwrap(),
            ExecutionPlan::DictionaryWithFallback {
                dict_from: "en".to_string(),
                dict_to: "ja".to_string(),
                fallback_from: None,
                fallback_to: "ja".to_string(),
            }
        );
        assert_eq!(
            resolve_after_detect("pain", &params, &make_detect("fr")).unwrap(),
            ExecutionPlan::Translate {
                from: None,
                to: "ja".to_string(),
            }
        );
    }

    #[test]
    fn auto_to_en_foldback_and_multilingual_dictionary_routing() {
        let en_ui_params = RoutingParams {
            source_lang: "auto".to_string(),
            target_lang: "en".to_string(),
            ui_language: "en".to_string(),
            fallback_target_lang: "es".to_string(),
            mode: QueryMode::Auto,
        };

        // English sentence triggers `/detect` (Latin overlaps with `ui_language = "en"`) and folds back to `en -> es`
        assert!(matches!(
            plan_request("Good morning, how are you?", &en_ui_params),
            InitialRoute::NeedsDetect { .. }
        ));
        assert_eq!(
            resolve_after_detect(
                "Good morning, how are you?",
                &en_ui_params,
                &make_detect("en")
            )
            .unwrap(),
            ExecutionPlan::Translate {
                from: Some("en".to_string()),
                to: "es".to_string(),
            }
        );

        // English single word folds back to `en -> es` dictionary-first
        assert_eq!(
            resolve_after_detect("override", &en_ui_params, &make_detect("en")).unwrap(),
            ExecutionPlan::DictionaryWithFallback {
                dict_from: "en".to_string(),
                dict_to: "es".to_string(),
                fallback_from: Some("en".to_string()),
                fallback_to: "es".to_string(),
            }
        );

        // Spanish word "burro" does not fold back and routes to `DictionaryWithFallback("es" -> "en")`
        assert!(matches!(
            plan_request("burro", &en_ui_params),
            InitialRoute::NeedsDetect { .. }
        ));
        assert_eq!(
            resolve_after_detect("burro", &en_ui_params, &make_detect("es")).unwrap(),
            ExecutionPlan::DictionaryWithFallback {
                dict_from: "es".to_string(),
                dict_to: "en".to_string(),
                fallback_from: None,
                fallback_to: "en".to_string(),
            }
        );

        // Fold-back disabled (`fallback_target_lang = "none"`): never folds back
        let disabled_fb = RoutingParams {
            fallback_target_lang: "none".to_string(),
            ..en_ui_params
        };
        assert!(!is_foldback_armed(&disabled_fb));
        assert_eq!(
            plan_request("Good morning, how are you?", &disabled_fb),
            InitialRoute::Ready(ExecutionPlan::Translate {
                from: None,
                to: "en".to_string(),
            })
        );
    }

    #[test]
    fn detect_sample_truncates_at_2000_chars_on_multibyte_cjk_without_panic() {
        let long_cjk = "漢".repeat(12_345);
        let params = base_ja_params(QueryMode::SentenceOnly);
        match plan_request(&long_cjk, &params) {
            InitialRoute::NeedsDetect { detect_sample } => {
                assert_eq!(detect_sample.chars().count(), MAX_DETECT_SAMPLE_CHARS);
                assert_eq!(detect_sample.len(), MAX_DETECT_SAMPLE_CHARS * "漢".len());
            }
            other => panic!("Expected NeedsDetect with truncated sample, got {other:?}"),
        }
    }

    #[test]
    fn normalize_input_lines_and_length_limits() {
        let ja_with_trailing_newlines = "コミット前の実機確認とクリーンアップ手順\n\n";
        let normalized_ja = normalize_input_lines(ja_with_trailing_newlines);
        assert_eq!(normalized_ja, "コミット前の実機確認とクリーンアップ手順");
        assert_eq!(normalized_ja.chars().count(), 20);

        assert_eq!(
            normalize_input_lines("Line 1\r\n   \r\n\nLine 2\n\t\n"),
            "Line 1\nLine 2"
        );
        assert_eq!(normalize_input_lines("  \n\r\n\t "), "");
        assert_eq!(
            plan_request("   \n\t  ", &base_ja_params(QueryMode::Auto)),
            InitialRoute::Empty
        );

        let padded_50k = format!("{}\n\n   \r\n", "あ".repeat(MAX_TRANSLATE_CHARS));
        assert_eq!(
            plan_request(&padded_50k, &base_ja_params(QueryMode::SentenceOnly)),
            InitialRoute::Ready(ExecutionPlan::Translate {
                from: Some("ja".to_string()),
                to: "en".to_string(),
            })
        );
    }
}
