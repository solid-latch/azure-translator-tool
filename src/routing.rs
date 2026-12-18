use serde::{Deserialize, Serialize};

use crate::azure::DetectItem;

pub const MAX_TRANSLATE_CHARS: usize = 50_000;
pub const MAX_DICTIONARY_CHARS: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum LanguageDirection {
    #[default]
    #[serde(alias = "Auto", alias = "auto", alias = "auto_ja_en")]
    AutoJaEn,
    #[serde(alias = "auto_multi")]
    AutoMulti,
    #[serde(alias = "foreign_to_ja")]
    ForeignToJa,
    #[serde(alias = "ja_to_en")]
    JaToEn,
    #[serde(alias = "en_to_ja")]
    EnToJa,
}

impl LanguageDirection {
    pub const ALL: [Self; 5] = [
        Self::AutoJaEn,
        Self::AutoMulti,
        Self::ForeignToJa,
        Self::JaToEn,
        Self::EnToJa,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::AutoJaEn => "自動 (日⇔英)",
            Self::AutoMulti => "自動 (多言語⇔日)",
            Self::ForeignToJa => "他言語 → 日",
            Self::JaToEn => "日 → 英",
            Self::EnToJa => "英 → 日",
        }
    }

    pub fn tooltip(self) -> &'static str {
        match self {
            Self::AutoJaEn => {
                "日常用の高速日英モード（/detect 通信なし）。かな・漢字を含む入力は「日 → 英」、それ以外は「英 → 日」として辞書引き・対訳翻訳を自動判定します。"
            }
            Self::AutoMulti => {
                "多言語自動モード。日本の短い漢字熟語（8文字以下・CP932範囲内）や日本語文は「日 → 英」を維持しつつ、簡体字中国語や欧米語・韓国語などは直接「他言語 → 日」へ翻訳します。"
            }
            Self::ForeignToJa => {
                "強制多言語→日本語翻訳モード。日中同形語（「手紙」「汽車」「直立」等）を含むあらゆる入力を外国語として日本語へ対訳翻訳します。"
            }
            Self::JaToEn => "日本語から英語への固定方向で辞書引き・対訳翻訳を実行します。",
            Self::EnToJa => "英語から日本語への固定方向で辞書引き・対訳翻訳を実行します。",
        }
    }
}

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

    pub fn compact_label(self) -> &'static str {
        match self {
            Self::Auto => "モード: 自動",
            Self::SentenceOnly => "モード: 対訳",
            Self::DictionaryOnly => "モード: 辞書",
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
                "辞書引き専用モード: 日本語⇔英語の二言語辞書のみを検索します（自動フォールバックなし）。"
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExecutionPlan {
    Translate {
        from: Option<&'static str>,
        to: &'static str,
    },
    DictionaryOnly {
        from: &'static str,
        to: &'static str,
    },
    DictionaryWithFallback {
        dict_from: &'static str,
        dict_to: &'static str,
        fallback_from: Option<&'static str>,
        fallback_to: &'static str,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InitialRoute {
    Empty,
    ValidationError(String),
    NeedsCjkDetect,
    Ready(ExecutionPlan),
}

pub fn is_japanese_kana(c: char) -> bool {
    ('\u{3040}'..='\u{309F}').contains(&c)
        || ('\u{30A0}'..='\u{30FF}').contains(&c)
        || ('\u{31F0}'..='\u{31FF}').contains(&c)
        || ('\u{FF65}'..='\u{FF9F}').contains(&c)
}

pub fn is_cjk_ideograph(c: char) -> bool {
    ('\u{4E00}'..='\u{9FFF}').contains(&c)
        || ('\u{3400}'..='\u{4DBF}').contains(&c)
        || ('\u{F900}'..='\u{FAFF}').contains(&c)
        || ('\u{3005}'..='\u{3007}').contains(&c)
}

pub fn is_cp932_short_kanji_term(trimmed: &str) -> bool {
    let char_count = trimmed.chars().count();
    if !(1..=8).contains(&char_count) {
        return false;
    }
    if !trimmed.chars().all(is_cjk_ideograph) {
        return false;
    }
    let (_, _, had_unmappable) = encoding_rs::SHIFT_JIS.encode(trimmed);
    !had_unmappable
}

pub fn is_pure_ascii_latin(s: &str) -> bool {
    s.is_ascii() && s.chars().any(|c| c.is_ascii_alphabetic())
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

pub fn is_auto_dictionary_eligible(trimmed: &str, from: &str, to: &str) -> bool {
    if trimmed.is_empty() || contains_sentence_punctuation_or_newline(trimmed) {
        return false;
    }

    match (from, to) {
        ("en", "ja") => {
            let char_count = trimmed.chars().count();
            if char_count > 50 {
                return false;
            }
            let tokens: Vec<&str> = trimmed.split_whitespace().collect();
            if !(1..=3).contains(&tokens.len()) {
                return false;
            }
            tokens.iter().all(|tok| {
                tok.chars().any(|c| c.is_ascii_alphabetic())
                    && tok
                        .chars()
                        .all(|c| c.is_ascii_alphabetic() || c == '-' || c == '\'')
            })
        }
        ("ja", "en") => {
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
            true
        }
        _ => false,
    }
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
    dict_pair: Option<(&'static str, &'static str)>,
    translate_from: Option<&'static str>,
    translate_to: &'static str,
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
                from: translate_from,
                to: translate_to,
            })
        }
        QueryMode::DictionaryOnly => {
            let Some((d_from, d_to)) = dict_pair else {
                return Err(
                    "辞書引きは日本語⇔英語（ja ⇔ en）のみ対応しています。自動または対訳翻訳モードをご利用ください。"
                        .to_string(),
                );
            };
            if trimmed_chars > MAX_DICTIONARY_CHARS {
                return Err(format!(
                    "辞書引きの上限は100文字です（現在 {trimmed_chars} 文字）。対訳翻訳モードをご利用ください。"
                ));
            }
            Ok(ExecutionPlan::DictionaryOnly {
                from: d_from,
                to: d_to,
            })
        }
        QueryMode::Auto => {
            if let Some((d_from, d_to)) = dict_pair
                && trimmed_chars <= MAX_DICTIONARY_CHARS
                && is_auto_dictionary_eligible(trimmed, d_from, d_to)
            {
                return Ok(ExecutionPlan::DictionaryWithFallback {
                    dict_from: d_from,
                    dict_to: d_to,
                    fallback_from: translate_from,
                    fallback_to: translate_to,
                });
            }
            if full_chars > MAX_TRANSLATE_CHARS {
                return Err(format!(
                    "入力文字数が上限（50,000文字）を超えています（現在 {full_chars} 文字）。"
                ));
            }
            Ok(ExecutionPlan::Translate {
                from: translate_from,
                to: translate_to,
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

pub fn plan_request(input: &str, direction: LanguageDirection, mode: QueryMode) -> InitialRoute {
    let normalized = normalize_input_lines(input);
    let trimmed = normalized.trim();
    if trimmed.is_empty() {
        return InitialRoute::Empty;
    }

    match direction {
        // A. AutoJaEn ("自動 (日⇔英)") — Zero /detect calls
        LanguageDirection::AutoJaEn => {
            if trimmed
                .chars()
                .any(|c| is_japanese_kana(c) || is_cjk_ideograph(c))
            {
                into_initial_route(build_plan_for_languages(
                    &normalized,
                    trimmed,
                    mode,
                    Some(("ja", "en")),
                    Some("ja"),
                    "en",
                ))
            } else {
                into_initial_route(build_plan_for_languages(
                    &normalized,
                    trimmed,
                    mode,
                    Some(("en", "ja")),
                    Some("en"),
                    "ja",
                ))
            }
        }

        // B. AutoMulti ("自動 (多言語⇔日)")
        LanguageDirection::AutoMulti => {
            // 1. Contains Kana -> local ja -> en (zero /detect)
            if trimmed.chars().any(is_japanese_kana) {
                into_initial_route(build_plan_for_languages(
                    &normalized,
                    trimmed,
                    mode,
                    Some(("ja", "en")),
                    Some("ja"),
                    "en",
                ))
            } else if trimmed.chars().any(is_cjk_ideograph) {
                // 2a. Short (<= 8 chars) pure-CJK compound valid in Windows-31J / CP932 -> local ja -> en
                if is_cp932_short_kanji_term(trimmed) {
                    into_initial_route(build_plan_for_languages(
                        &normalized,
                        trimmed,
                        mode,
                        Some(("ja", "en")),
                        Some("ja"),
                        "en",
                    ))
                } else {
                    // 2b. Non-CP932 Simplified Chinese, > 8-char CJK clause, or punctuated/mixed CJK -> /detect
                    let full_chars = normalized.chars().count();
                    let trimmed_chars = trimmed.chars().count();
                    if mode == QueryMode::DictionaryOnly && trimmed_chars > MAX_DICTIONARY_CHARS {
                        return InitialRoute::ValidationError(format!(
                            "辞書引きの上限は100文字です（現在 {trimmed_chars} 文字）。対訳翻訳モードをご利用ください。"
                        ));
                    }
                    if mode != QueryMode::DictionaryOnly && full_chars > MAX_TRANSLATE_CHARS {
                        return InitialRoute::ValidationError(format!(
                            "入力文字数が上限（50,000文字）を超えています（現在 {full_chars} 文字）。"
                        ));
                    }
                    InitialRoute::NeedsCjkDetect
                }
            } else {
                // 3. No Kana and No CJK Ideographs (Option 2-A Enforcement)
                match mode {
                    QueryMode::Auto | QueryMode::SentenceOnly => {
                        let full_chars = normalized.chars().count();
                        if full_chars > MAX_TRANSLATE_CHARS {
                            return InitialRoute::ValidationError(format!(
                                "入力文字数が上限（50,000文字）を超えています（現在 {full_chars} 文字）。"
                            ));
                        }
                        InitialRoute::Ready(ExecutionPlan::Translate {
                            from: None,
                            to: "ja",
                        })
                    }
                    QueryMode::DictionaryOnly => {
                        if is_pure_ascii_latin(trimmed) {
                            into_initial_route(build_plan_for_languages(
                                &normalized,
                                trimmed,
                                QueryMode::DictionaryOnly,
                                Some(("en", "ja")),
                                None,
                                "ja",
                            ))
                        } else {
                            InitialRoute::ValidationError(
                                "辞書引きは日本語⇔英語（ja ⇔ en）のみ対応しています。外国語を翻訳する場合はモードを「自動」または「対訳翻訳のみ」に切り替えてください。"
                                    .to_string(),
                            )
                        }
                    }
                }
            }
        }

        // C. ForeignToJa ("他言語 → 日") — Forced foreign-to-Japanese translation
        LanguageDirection::ForeignToJa => match mode {
            QueryMode::Auto | QueryMode::SentenceOnly => {
                let full_chars = normalized.chars().count();
                if full_chars > MAX_TRANSLATE_CHARS {
                    return InitialRoute::ValidationError(format!(
                        "入力文字数が上限（50,000文字）を超えています（現在 {full_chars} 文字）。"
                    ));
                }
                InitialRoute::Ready(ExecutionPlan::Translate {
                    from: None,
                    to: "ja",
                })
            }
            QueryMode::DictionaryOnly => InitialRoute::ValidationError(
                "「他言語 → 日」では辞書引き専用モードは利用できません。辞書を引く場合は言語を「自動 (日⇔英)」または「英 → 日」に切り替えてください。"
                    .to_string(),
            ),
        },

        // D. Fixed pairs
        LanguageDirection::JaToEn => into_initial_route(build_plan_for_languages(
            &normalized,
            trimmed,
            mode,
            Some(("ja", "en")),
            Some("ja"),
            "en",
        )),
        LanguageDirection::EnToJa => into_initial_route(build_plan_for_languages(
            &normalized,
            trimmed,
            mode,
            Some(("en", "ja")),
            Some("en"),
            "ja",
        )),
    }
}

pub fn is_cjk_detected_as_japanese(detect: &DetectItem) -> bool {
    detect.language.eq_ignore_ascii_case("ja")
}

pub fn resolve_after_cjk_detect(
    input: &str,
    mode: QueryMode,
    detect: &DetectItem,
) -> Result<ExecutionPlan, String> {
    let normalized = normalize_input_lines(input);
    let trimmed = normalized.trim();
    if is_cjk_detected_as_japanese(detect) {
        build_plan_for_languages(
            &normalized,
            trimmed,
            mode,
            Some(("ja", "en")),
            Some("ja"),
            "en",
        )
    } else {
        build_plan_for_languages(&normalized, trimmed, mode, None, None, "ja")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::azure::DetectAlternative;

    #[test]
    fn hiragana_katakana_and_japanese_word_vs_polite_sentence() {
        for dir in [LanguageDirection::AutoJaEn, LanguageDirection::AutoMulti] {
            assert_eq!(
                plan_request("上書き", dir, QueryMode::Auto),
                InitialRoute::Ready(ExecutionPlan::DictionaryWithFallback {
                    dict_from: "ja",
                    dict_to: "en",
                    fallback_from: Some("ja"),
                    fallback_to: "en",
                })
            );

            assert_eq!(
                plan_request("オーバーライド", dir, QueryMode::Auto),
                InitialRoute::Ready(ExecutionPlan::DictionaryWithFallback {
                    dict_from: "ja",
                    dict_to: "en",
                    fallback_from: Some("ja"),
                    fallback_to: "en",
                })
            );

            assert_eq!(
                plan_request("設定を上書きします。", dir, QueryMode::Auto),
                InitialRoute::Ready(ExecutionPlan::Translate {
                    from: Some("ja"),
                    to: "en",
                })
            );

            assert_eq!(
                plan_request("設定を上書きします", dir, QueryMode::Auto),
                InitialRoute::Ready(ExecutionPlan::Translate {
                    from: Some("ja"),
                    to: "en",
                })
            );
        }
    }

    #[test]
    fn cp932_short_kanji_terms_route_to_ja_en_in_auto_ja_en_and_auto_multi() {
        for term in ["直立", "設定", "人々"] {
            assert!(
                is_cp932_short_kanji_term(term),
                "Expected {term} to pass CP932 short kanji check"
            );

            // 1. AutoJaEn -> local ja -> en dictionary-first without /detect
            assert_eq!(
                plan_request(term, LanguageDirection::AutoJaEn, QueryMode::Auto),
                InitialRoute::Ready(ExecutionPlan::DictionaryWithFallback {
                    dict_from: "ja",
                    dict_to: "en",
                    fallback_from: Some("ja"),
                    fallback_to: "en",
                }),
                "AutoJaEn failed for {term}"
            );

            // 2. AutoMulti -> local ja -> en dictionary-first without /detect
            assert_eq!(
                plan_request(term, LanguageDirection::AutoMulti, QueryMode::Auto),
                InitialRoute::Ready(ExecutionPlan::DictionaryWithFallback {
                    dict_from: "ja",
                    dict_to: "en",
                    fallback_from: Some("ja"),
                    fallback_to: "en",
                }),
                "AutoMulti failed for {term}"
            );
        }
    }

    #[test]
    fn simplified_chinese_and_long_cjk_clauses_use_detect_in_auto_multi() {
        // 3. Non-CP932 Simplified Chinese terms fail CP932 check and trigger /detect -> to="ja"
        for simplified in ["汽车", "设置"] {
            assert!(
                !is_cp932_short_kanji_term(simplified),
                "Expected {simplified} to fail CP932 check"
            );
            assert_eq!(
                plan_request(simplified, LanguageDirection::AutoMulti, QueryMode::Auto),
                InitialRoute::NeedsCjkDetect
            );
        }

        // Even if Azure /detect includes a "ja" alternative, non-"ja" primary detection stays foreign -> ja!
        let det_zh_with_ja_alt = DetectItem {
            language: "zh-Hans".to_string(),
            score: 0.72,
            is_translation_supported: true,
            is_transliteration_supported: true,
            alternatives: vec![DetectAlternative {
                language: "ja".to_string(),
                score: 0.65,
            }],
        };
        assert_eq!(
            resolve_after_cjk_detect("汽车", QueryMode::Auto, &det_zh_with_ja_alt).unwrap(),
            ExecutionPlan::Translate {
                from: None,
                to: "ja",
            }
        );
        assert!(
            resolve_after_cjk_detect("汽车", QueryMode::DictionaryOnly, &det_zh_with_ja_alt)
                .is_err()
        );

        // Primary "ja" detection on a >8-char Japanese kanji headline routes to ja -> en
        let det_primary_ja = DetectItem {
            language: "ja".to_string(),
            score: 0.95,
            is_translation_supported: true,
            is_transliteration_supported: true,
            alternatives: vec![],
        };
        assert_eq!(
            resolve_after_cjk_detect("東京都議会議員選挙結果", QueryMode::Auto, &det_primary_ja)
                .unwrap(),
            ExecutionPlan::DictionaryWithFallback {
                dict_from: "ja",
                dict_to: "en",
                fallback_from: Some("ja"),
                fallback_to: "en",
            }
        );

        // 4. > 8-character pure-kanji Chinese clause (10 chars) fails CP932 short-term length bound
        let long_clause = "我今天去了北京図書館";
        assert_eq!(long_clause.chars().count(), 10);
        assert!(!is_cp932_short_kanji_term(long_clause));
        assert_eq!(
            plan_request(long_clause, LanguageDirection::AutoMulti, QueryMode::Auto),
            InitialRoute::NeedsCjkDetect
        );
    }

    #[test]
    fn auto_ja_en_vs_auto_multi_option_2a_for_latin_and_foreign_words() {
        // 5. Under AutoJaEn + Auto: 1-3 ASCII words route to en -> ja dictionary-first
        for term in ["override", "pain", "look up", "state-of-the-art"] {
            assert_eq!(
                plan_request(term, LanguageDirection::AutoJaEn, QueryMode::Auto),
                InitialRoute::Ready(ExecutionPlan::DictionaryWithFallback {
                    dict_from: "en",
                    dict_to: "ja",
                    fallback_from: Some("en"),
                    fallback_to: "ja",
                }),
                "Expected en->ja dictionary route in AutoJaEn for {term}"
            );
        }

        // Under AutoJaEn + Auto: 4+ English words or punctuated sentences route to en -> ja translate
        assert_eq!(
            plan_request(
                "override the default configuration",
                LanguageDirection::AutoJaEn,
                QueryMode::Auto
            ),
            InitialRoute::Ready(ExecutionPlan::Translate {
                from: Some("en"),
                to: "ja",
            })
        );
        assert_eq!(
            plan_request("override.", LanguageDirection::AutoJaEn, QueryMode::Auto),
            InitialRoute::Ready(ExecutionPlan::Translate {
                from: Some("en"),
                to: "ja",
            })
        );

        // 5. Under AutoMulti + Auto (2-A): "override", "pain", "Bonjour", Cyrillic, Hangul all bypass
        // en -> ja dictionary lookup and route directly to /translate (from = None, to = "ja")
        for term in [
            "override",
            "pain",
            "Bonjour",
            "café",
            "Привет мир",
            "안녕하세요",
        ] {
            assert_eq!(
                plan_request(term, LanguageDirection::AutoMulti, QueryMode::Auto),
                InitialRoute::Ready(ExecutionPlan::Translate {
                    from: None,
                    to: "ja",
                }),
                "Expected direct /translate (to=ja) in AutoMulti for {term}"
            );
        }

        // AutoMulti + DictionaryOnly: pure ASCII/Latin still allows en -> ja dictionary, non-ASCII aborts pre-flight
        assert_eq!(
            plan_request(
                "override",
                LanguageDirection::AutoMulti,
                QueryMode::DictionaryOnly
            ),
            InitialRoute::Ready(ExecutionPlan::DictionaryOnly {
                from: "en",
                to: "ja",
            })
        );
        assert!(matches!(
            plan_request(
                "café",
                LanguageDirection::AutoMulti,
                QueryMode::DictionaryOnly
            ),
            InitialRoute::ValidationError(_)
        ));
    }

    #[test]
    fn foreign_to_ja_forces_translate_and_rejects_dictionary_only() {
        // 6. Sino-Japanese homographs ("手紙", "直立", "汽車") under ForeignToJa + Auto -> /translate (from=None, to="ja")
        for term in ["手紙", "直立", "汽車", "pain"] {
            assert_eq!(
                plan_request(term, LanguageDirection::ForeignToJa, QueryMode::Auto),
                InitialRoute::Ready(ExecutionPlan::Translate {
                    from: None,
                    to: "ja",
                }),
                "Expected forced ForeignToJa translate for {term}"
            );
        }

        // ForeignToJa + DictionaryOnly -> rejected pre-flight with 0 quota cost
        match plan_request(
            "直立",
            LanguageDirection::ForeignToJa,
            QueryMode::DictionaryOnly,
        ) {
            InitialRoute::ValidationError(msg) => {
                assert!(msg.contains("他言語 → 日"));
            }
            other => panic!("Expected ValidationError, got {other:?}"),
        }

        // Empty / whitespace input -> InitialRoute::Empty
        assert_eq!(
            plan_request("   \n\t  ", LanguageDirection::AutoJaEn, QueryMode::Auto),
            InitialRoute::Empty
        );
    }

    #[test]
    fn backward_compatible_serde_deserialization_of_legacy_auto() {
        // 7. Legacy "Auto" / "auto" maps cleanly to LanguageDirection::AutoJaEn
        assert_eq!(LanguageDirection::default(), LanguageDirection::AutoJaEn);
        let from_upper: LanguageDirection = serde_json::from_str(r#""Auto""#).unwrap();
        assert_eq!(from_upper, LanguageDirection::AutoJaEn);
        let from_lower: LanguageDirection = serde_json::from_str(r#""auto""#).unwrap();
        assert_eq!(from_lower, LanguageDirection::AutoJaEn);
        let from_new: LanguageDirection = serde_json::from_str(r#""AutoMulti""#).unwrap();
        assert_eq!(from_new, LanguageDirection::AutoMulti);
    }

    #[test]
    fn normalize_input_lines_strips_blank_and_whitespace_lines_only() {
        let ja_with_trailing_newlines = "コミット前の実機確認とクリーンアップ手順\n\n";
        let normalized_ja = normalize_input_lines(ja_with_trailing_newlines);
        assert_eq!(normalized_ja, "コミット前の実機確認とクリーンアップ手順");
        assert_eq!(normalized_ja.chars().count(), 20);

        assert_eq!(
            normalize_input_lines("Line 1\r\n   \r\n\nLine 2\n\t\n"),
            "Line 1\nLine 2"
        );
        assert_eq!(
            normalize_input_lines("First line.\r\n\r\n   \nSecond line.\n"),
            "First line.\nSecond line."
        );
        assert_eq!(normalize_input_lines("  \n\r\n\t "), "");

        // 50,000 valid characters + trailing blank lines remain within MAX_TRANSLATE_CHARS after normalization
        let padded_50k = format!("{}\n\n   \r\n", "あ".repeat(MAX_TRANSLATE_CHARS));
        assert_eq!(
            plan_request(
                &padded_50k,
                LanguageDirection::AutoJaEn,
                QueryMode::SentenceOnly
            ),
            InitialRoute::Ready(ExecutionPlan::Translate {
                from: Some("ja"),
                to: "en",
            })
        );
    }
}
