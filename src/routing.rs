use encoding_rs as _;
use serde::{Deserialize, Serialize};

use crate::azure::DetectItem;
use crate::i18n::{self, UiLocale};
use crate::languages::{
    AUTO_LANG_CODE, canonical_lang_code, is_cjk_ideograph_char, is_japanese_kana_char,
    is_latin_alphabetic,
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

    pub const fn label_locale(self, locale: UiLocale) -> &'static str {
        match locale {
            UiLocale::Ja => match self {
                Self::Auto => "自動 (単語=辞書 / 文=対訳)",
                Self::SentenceOnly => "対訳翻訳のみ",
                Self::DictionaryOnly => "辞書引きのみ",
            },
            UiLocale::En => match self {
                Self::Auto => "Auto (Dictionary / Translate)",
                Self::SentenceOnly => "Sentence Translation Only",
                Self::DictionaryOnly => "Dictionary Lookup Only",
            },
            UiLocale::ZhHans => match self {
                Self::Auto => "自动 (词典 / 翻译)",
                Self::SentenceOnly => "仅句子翻译",
                Self::DictionaryOnly => "仅词典查询",
            },
            UiLocale::Ko => match self {
                Self::Auto => "자동 (사전 / 번역)",
                Self::SentenceOnly => "문장 번역 전용",
                Self::DictionaryOnly => "사전 검색 전용",
            },
            UiLocale::Ru => match self {
                Self::Auto => "Авто (словарь / перевод)",
                Self::SentenceOnly => "Только перевод предложений",
                Self::DictionaryOnly => "Только поиск в словаре",
            },
            UiLocale::De => match self {
                Self::Auto => "Auto (Wörterbuch / Übersetzen)",
                Self::SentenceOnly => "Nur Satzübersetzung",
                Self::DictionaryOnly => "Nur Wörterbuchsuche",
            },
            UiLocale::Es => match self {
                Self::Auto => "Auto (Diccionario / Traducir)",
                Self::SentenceOnly => "Solo traducción de frases",
                Self::DictionaryOnly => "Solo búsqueda en diccionario",
            },
            UiLocale::PtBr => match self {
                Self::Auto => "Auto (Dicionário / Traduzir)",
                Self::SentenceOnly => "Somente tradução de frases",
                Self::DictionaryOnly => "Somente consulta ao dicionário",
            },
            UiLocale::Fr => match self {
                Self::Auto => "Auto (Dictionnaire / Traduire)",
                Self::SentenceOnly => "Traduction de phrases seule",
                Self::DictionaryOnly => "Recherche dictionnaire seule",
            },
        }
    }

    pub const fn tooltip_locale(self, locale: UiLocale) -> &'static str {
        match locale {
            UiLocale::Ja => match self {
                Self::Auto => {
                    "自動モード: 単語・短い熟語は二言語辞書を引き（該当なしなら対訳へ自動フォールバック）、文章は対訳翻訳を実行します。"
                }
                Self::SentenceOnly => {
                    "対訳翻訳専用モード: 単語でも辞書引きせず、常に文単位の対訳翻訳を実行します。"
                }
                Self::DictionaryOnly => {
                    "辞書引き専用モード: 英語（en）を含む言語ペアの二言語辞書のみを検索します（自動フォールバックなし）。"
                }
            },
            UiLocale::En => match self {
                Self::Auto => {
                    "Auto mode: looks up single words & short phrases in the bilingual dictionary (with automatic fallback to translation), and translates full sentences."
                }
                Self::SentenceOnly => {
                    "Translation-only mode: always runs sentence-level translation without dictionary lookup."
                }
                Self::DictionaryOnly => {
                    "Dictionary-only mode: searches the bilingual dictionary for language pairs including English (en) without automatic fallback."
                }
            },
            UiLocale::ZhHans => match self {
                Self::Auto => {
                    "自动模式：单词与短语优先查询双语词典（无匹配时自动回退至句子翻译），完整句子直接执行翻译。"
                }
                Self::SentenceOnly => {
                    "仅句子翻译模式：始终按句子执行对照翻译，不查询词典。"
                }
                Self::DictionaryOnly => {
                    "仅词典查询模式：仅在包含英语 (en) 的语言对双语词典中查询（不自动回退至翻译）。"
                }
            },
            UiLocale::Ko => match self {
                Self::Auto => {
                    "자동 모드: 단어·짧은 구문은 이중 언어 사전을 검색하고(결과가 없으면 문장 번역으로 자동 전환), 문장은 번역을 실행합니다."
                }
                Self::SentenceOnly => {
                    "문장 번역 전용 모드: 단어라도 사전을 검색하지 않고 항상 문장 단위로 번역합니다."
                }
                Self::DictionaryOnly => {
                    "사전 검색 전용 모드: 영어(en)를 포함한 언어 쌍의 이중 언어 사전만 검색합니다(자동 전환 없음)."
                }
            },
            UiLocale::Ru => match self {
                Self::Auto => {
                    "Авторежим: отдельные слова и короткие фразы ищутся в двуязычном словаре (при отсутствии совпадений выполняется переход к переводу), а полные предложения переводятся."
                }
                Self::SentenceOnly => {
                    "Режим только перевода: всегда выполняется перевод на уровне предложений без обращения к словарю."
                }
                Self::DictionaryOnly => {
                    "Режим только словаря: поиск в двуязычном словаре для языковых пар с английским (en) без автоматического перехода к переводу."
                }
            },
            UiLocale::De => match self {
                Self::Auto => {
                    "Automatikmodus: Einzelne Wörter und kurze Ausdrücke werden im zweisprachigen Wörterbuch nachgeschlagen (mit automatischem Fallback zur Satzübersetzung), ganze Sätze werden übersetzt."
                }
                Self::SentenceOnly => {
                    "Nur-Übersetzen-Modus: Führt immer eine Satzübersetzung ohne Wörterbuchsuche aus."
                }
                Self::DictionaryOnly => {
                    "Nur-Wörterbuch-Modus: Durchsucht das zweisprachige Wörterbuch für Sprachpaare mit Englisch (en) ohne automatischen Fallback."
                }
            },
            UiLocale::Es => match self {
                Self::Auto => {
                    "Modo automático: busca palabras sueltas y expresiones breves en el diccionario bilingüe (con paso automático a traducción si no hay resultados) y traduce oraciones completas."
                }
                Self::SentenceOnly => {
                    "Modo solo traducción: ejecuta siempre la traducción por oraciones sin consultar el diccionario."
                }
                Self::DictionaryOnly => {
                    "Modo solo diccionario: consulta el diccionario bilingüe para pares de idiomas que incluyan inglés (en) sin paso automático a traducción."
                }
            },
            UiLocale::PtBr => match self {
                Self::Auto => {
                    "Modo automático: consulta palavras isoladas e expressões curtas no dicionário bilíngue (com retorno automático à tradução se não houver resultado) e traduz frases completas."
                }
                Self::SentenceOnly => {
                    "Modo somente tradução: executa sempre a tradução por frases sem consultar o dicionário."
                }
                Self::DictionaryOnly => {
                    "Modo somente dicionário: pesquisa no dicionário bilíngue para pares de idiomas que incluam inglês (en) sem retorno automático à tradução."
                }
            },
            UiLocale::Fr => match self {
                Self::Auto => {
                    "Mode automatique: recherche les mots isolés et expressions courtes dans le dictionnaire bilingue (avec repli automatique vers la traduction) et traduit les phrases complètes."
                }
                Self::SentenceOnly => {
                    "Mode traduction seule: exécute toujours la traduction par phrases sans consulter le dictionnaire."
                }
                Self::DictionaryOnly => {
                    "Mode dictionnaire seul: interroge le dictionnaire bilingue pour les paires de langues incluant l'anglais (en) sans repli automatique."
                }
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutingParams {
    pub source_lang: String,
    pub target_lang: String,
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

fn is_potential_auto_dict_candidate(trimmed: &str, tgt_canon: &str) -> bool {
    if trimmed.is_empty() || contains_sentence_punctuation_or_newline(trimmed) {
        return false;
    }

    let char_count = trimmed.chars().count();
    let tokens: Vec<&str> = trimmed.split_whitespace().collect();
    if !(1..=3).contains(&tokens.len()) {
        return false;
    }

    // (i) `tgt != "en"` and `trimmed` is a 1..=3 whitespace-token Latin-script term (<= 50 chars)
    if tgt_canon != "en" && char_count <= 50 {
        return tokens.iter().all(|tok| {
            !token_has_surrounding_single_quote(tok)
                && tok.chars().any(is_latin_alphabetic)
                && !tok.chars().any(has_disallowed_dict_token_char)
                && !tok.chars().any(is_cjk_ideograph)
        });
    }

    // (ii) `tgt == "en"` and `trimmed` is a short term (<= 30 chars, 1..=3 whitespace tokens)
    if tgt_canon == "en" && char_count <= 30 {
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
    locale: UiLocale,
) -> Result<ExecutionPlan, String> {
    let full_chars = input.chars().count();
    let trimmed_chars = trimmed.chars().count();

    match mode {
        QueryMode::SentenceOnly => {
            if full_chars > MAX_TRANSLATE_CHARS {
                return Err(i18n::format_routing_err_translate_too_long(
                    full_chars, locale,
                ));
            }
            Ok(ExecutionPlan::Translate {
                from: translate_from.map(str::to_string),
                to: translate_to.to_string(),
            })
        }
        QueryMode::DictionaryOnly => {
            let Some((d_from, d_to)) = dict_pair else {
                return Err(i18n::routing_err_dict_requires_english(locale).to_string());
            };
            if trimmed_chars > MAX_DICTIONARY_CHARS {
                return Err(i18n::format_routing_err_dict_too_long(
                    trimmed_chars,
                    locale,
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
                return Err(i18n::format_routing_err_translate_too_long(
                    full_chars, locale,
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

#[cfg_attr(not(test), allow(dead_code))]
pub fn plan_request(raw_input: &str, params: &RoutingParams) -> InitialRoute {
    plan_request_locale(raw_input, params, UiLocale::Ja)
}

pub fn plan_request_locale(
    raw_input: &str,
    params: &RoutingParams,
    locale: UiLocale,
) -> InitialRoute {
    let normalized = normalize_input_lines(raw_input);
    let trimmed = normalized.trim();
    if trimmed.is_empty() {
        return InitialRoute::Empty;
    }

    let Some(tgt) = canonical_lang_code(&params.target_lang) else {
        return InitialRoute::ValidationError(i18n::format_routing_err_unsupported_target(
            params.target_lang.trim(),
            locale,
        ));
    };

    // Branch A — Explicit Source (`source_lang != "auto"`)
    if !params.source_lang.trim().eq_ignore_ascii_case(AUTO_LANG_CODE) {
        let Some(src) = canonical_lang_code(&params.source_lang) else {
            return InitialRoute::ValidationError(i18n::format_routing_err_unsupported_source(
                params.source_lang.trim(),
                locale,
            ));
        };

        if src == tgt {
            return match params.mode {
                QueryMode::DictionaryOnly => InitialRoute::ValidationError(
                    i18n::routing_err_same_lang_explicit(locale).to_string(),
                ),
                QueryMode::Auto | QueryMode::SentenceOnly => {
                    let full_chars = normalized.chars().count();
                    if full_chars > MAX_TRANSLATE_CHARS {
                        InitialRoute::ValidationError(i18n::format_routing_err_translate_too_long(
                            full_chars, locale,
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
            locale,
        ));
    }

    // Branch B — Auto Source (`source_lang == "auto"`)
    // Sub-branch B1 — Local Japanese Kana Fast Path (0 `/detect` calls)
    if trimmed.chars().any(is_japanese_kana) {
        if tgt == "ja" {
            return match params.mode {
                QueryMode::DictionaryOnly => InitialRoute::ValidationError(
                    i18n::routing_err_same_lang_kana_ja(locale).to_string(),
                ),
                QueryMode::Auto | QueryMode::SentenceOnly => {
                    let full_chars = normalized.chars().count();
                    if full_chars > MAX_TRANSLATE_CHARS {
                        InitialRoute::ValidationError(i18n::format_routing_err_translate_too_long(
                            full_chars, locale,
                        ))
                    } else {
                        InitialRoute::Ready(ExecutionPlan::Translate {
                            from: Some("ja".to_string()),
                            to: "ja".to_string(),
                        })
                    }
                }
            };
        }

        let dict_pair = if tgt == "en" {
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
            tgt,
            locale,
        ));
    }

    let full_chars = normalized.chars().count();
    let trimmed_chars = trimmed.chars().count();

    // Sub-branch B2 — `QueryMode::DictionaryOnly` (no Kana)
    if params.mode == QueryMode::DictionaryOnly {
        if trimmed_chars > MAX_DICTIONARY_CHARS {
            return InitialRoute::ValidationError(i18n::format_routing_err_dict_too_long(
                trimmed_chars,
                locale,
            ));
        }
        return InitialRoute::NeedsDetect {
            detect_sample: truncate_detect_sample(trimmed),
        };
    }

    // Sub-branch B3 — `QueryMode::Auto` or `QueryMode::SentenceOnly` (no Kana)
    if full_chars > MAX_TRANSLATE_CHARS {
        return InitialRoute::ValidationError(i18n::format_routing_err_translate_too_long(
            full_chars, locale,
        ));
    }

    let needs_dict_detect = params.mode == QueryMode::Auto
        && trimmed_chars <= MAX_DICTIONARY_CHARS
        && is_potential_auto_dict_candidate(trimmed, tgt);

    if needs_dict_detect {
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

#[cfg_attr(not(test), allow(dead_code))]
pub fn resolve_after_detect(
    raw_input: &str,
    params: &RoutingParams,
    detect: &DetectItem,
) -> Result<ExecutionPlan, String> {
    resolve_after_detect_locale(raw_input, params, detect, UiLocale::Ja)
}

pub fn resolve_after_detect_locale(
    raw_input: &str,
    params: &RoutingParams,
    detect: &DetectItem,
    locale: UiLocale,
) -> Result<ExecutionPlan, String> {
    let normalized = normalize_input_lines(raw_input);
    let trimmed = normalized.trim();

    let tgt = canonical_lang_code(&params.target_lang).ok_or_else(|| {
        i18n::format_routing_err_unsupported_target(params.target_lang.trim(), locale)
    })?;
    let det_code_opt = canonical_lang_code(&detect.language);

    if let Some(det_src) = det_code_opt {
        if det_src == tgt {
            return match params.mode {
                QueryMode::DictionaryOnly => {
                    Err(i18n::routing_err_same_lang_detected(locale).to_string())
                }
                QueryMode::Auto | QueryMode::SentenceOnly => {
                    let full_chars = normalized.chars().count();
                    if full_chars > MAX_TRANSLATE_CHARS {
                        Err(i18n::format_routing_err_translate_too_long(
                            full_chars, locale,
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
        // Keep `translate_from = None` so Azure `/translate` inspects the full text
        // (not just the 2,000-char detect sample) while still using `det_src` for dictionary lookup.
        build_plan_for_languages(
            &normalized,
            trimmed,
            params.mode,
            dict_pair,
            None,
            tgt,
            locale,
        )
    } else {
        match params.mode {
            QueryMode::DictionaryOnly => {
                Err(i18n::routing_err_dict_requires_english(locale).to_string())
            }
            QueryMode::Auto | QueryMode::SentenceOnly => {
                let full_chars = normalized.chars().count();
                if full_chars > MAX_TRANSLATE_CHARS {
                    Err(i18n::format_routing_err_translate_too_long(
                        full_chars, locale,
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
            mode,
        }
    }

    #[test]
    fn explicit_language_pairs_force_direction_without_foldback() {
        // 1. Cross-language CJK homograph "手紙": explicit `zh-Hans -> ja` forces Chinese -> Japanese translation
        let zh_to_ja = RoutingParams {
            source_lang: "zh-Hans".to_string(),
            target_lang: "ja".to_string(),
            mode: QueryMode::Auto,
        };
        assert_eq!(
            plan_request("手紙", &zh_to_ja),
            InitialRoute::Ready(ExecutionPlan::Translate {
                from: Some("zh-Hans".to_string()),
                to: "ja".to_string(),
            })
        );

        // Explicit `ja -> en` routes short Japanese terms to DictionaryWithFallback and sentences to Translate without `/detect`
        let ja_to_en = RoutingParams {
            source_lang: "ja".to_string(),
            target_lang: "en".to_string(),
            mode: QueryMode::Auto,
        };
        assert_eq!(
            plan_request("手紙", &ja_to_en),
            InitialRoute::Ready(ExecutionPlan::DictionaryWithFallback {
                dict_from: "ja".to_string(),
                dict_to: "en".to_string(),
                fallback_from: Some("ja".to_string()),
                fallback_to: "en".to_string(),
            })
        );
        assert_eq!(
            plan_request("ありがとうございました。", &ja_to_en),
            InitialRoute::Ready(ExecutionPlan::Translate {
                from: Some("ja".to_string()),
                to: "en".to_string(),
            })
        );

        // 2. False friends: explicit `fr -> en` on "pain" and `de -> en` on "gift" route to DictionaryWithFallback
        let fr_to_en = RoutingParams {
            source_lang: "fr".to_string(),
            target_lang: "en".to_string(),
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
        match plan_request("おつかれ", &ja_to_ja_dict) {
            InitialRoute::ValidationError(msg) => {
                assert!(msg.contains("中央の入れ替えボタン（⇄）"));
            }
            other => panic!("Expected ValidationError for ja->ja DictionaryOnly, got {other:?}"),
        }
    }

    #[test]
    fn auto_to_ja_strict_direction_zero_foldback_and_latin_disambiguation() {
        let params = base_ja_params(QueryMode::Auto);

        // 1. Kana inputs with `[Auto] -> [ja]` strictly execute toward `"ja"` (NO hidden fold-back to `"en"`!)
        for kana_input in ["ありがとうございました。", "おつかれ", "設定を上書きします"] {
            assert_eq!(
                plan_request(kana_input, &params),
                InitialRoute::Ready(ExecutionPlan::Translate {
                    from: Some("ja".to_string()),
                    to: "ja".to_string(),
                }),
                "Expected strict ja -> ja Translate without fold-back for {kana_input:?}"
            );
        }

        let dict_only_ja = base_ja_params(QueryMode::DictionaryOnly);
        match plan_request("おつかれ", &dict_only_ja) {
            InitialRoute::ValidationError(msg) => {
                assert!(msg.contains("中央の入れ替えボタン（⇄）"));
            }
            other => panic!("Expected ValidationError on Auto->ja Kana DictionaryOnly, got {other:?}"),
        }

        // 2. Pure-CJK inputs ("手紙", "你好世界") when target is `"ja"` route directly to `Translate { from: None, to: "ja" }` with 0 `/detect` calls!
        for cjk in ["手紙", "你好世界"] {
            assert_eq!(
                plan_request(cjk, &params),
                InitialRoute::Ready(ExecutionPlan::Translate {
                    from: None,
                    to: "ja".to_string(),
                }),
                "Expected zero-detect direct translate to 'ja' for CJK {cjk:?}"
            );
        }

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
    fn auto_to_en_kana_fast_path_and_strict_non_foldback_multilingual_dictionary_routing() {
        let auto_to_en = RoutingParams {
            source_lang: "auto".to_string(),
            target_lang: "en".to_string(),
            mode: QueryMode::Auto,
        };

        // 1. `[Auto] -> [en]` on `"おつかれ"` uses Kana fast path (0 `/detect` calls) for `ja -> en` dictionary-first
        assert_eq!(
            plan_request("おつかれ", &auto_to_en),
            InitialRoute::Ready(ExecutionPlan::DictionaryWithFallback {
                dict_from: "ja".to_string(),
                dict_to: "en".to_string(),
                fallback_from: Some("ja".to_string()),
                fallback_to: "en".to_string(),
            })
        );

        // 2. English sentence with `[Auto] -> [en]` executes directly toward `"en"` with 0 `/detect` calls (never folds back)
        assert_eq!(
            plan_request("Good morning, how are you?", &auto_to_en),
            InitialRoute::Ready(ExecutionPlan::Translate {
                from: None,
                to: "en".to_string(),
            })
        );

        // 3. Short single word `"override"` triggers `/detect`; if detected `"en"` (same as target `"en"`),
        //    never folds back: Auto translates toward `"en"` and DictionaryOnly guides user to `[⇄]`.
        assert_eq!(
            plan_request("override", &auto_to_en),
            InitialRoute::NeedsDetect {
                detect_sample: "override".to_string(),
            }
        );
        assert_eq!(
            resolve_after_detect("override", &auto_to_en, &make_detect("en")).unwrap(),
            ExecutionPlan::Translate {
                from: None,
                to: "en".to_string(),
            }
        );
        let dict_only_en = RoutingParams {
            mode: QueryMode::DictionaryOnly,
            ..auto_to_en.clone()
        };
        let same_lang_err =
            resolve_after_detect("override", &dict_only_en, &make_detect("en")).unwrap_err();
        assert!(same_lang_err.contains("中央の入れ替えボタン（⇄）"));

        // 4. Spanish word `"burro"` and pure-CJK word `"手紙"` with `[Auto] -> [en]` trigger `/detect`
        //    and route to `DictionaryWithFallback` toward `"en"`.
        for term in ["burro", "手紙"] {
            assert_eq!(
                plan_request(term, &auto_to_en),
                InitialRoute::NeedsDetect {
                    detect_sample: term.to_string(),
                }
            );
        }
        assert_eq!(
            resolve_after_detect("burro", &auto_to_en, &make_detect("es")).unwrap(),
            ExecutionPlan::DictionaryWithFallback {
                dict_from: "es".to_string(),
                dict_to: "en".to_string(),
                fallback_from: None,
                fallback_to: "en".to_string(),
            }
        );
        assert_eq!(
            resolve_after_detect("手紙", &auto_to_en, &make_detect("ja")).unwrap(),
            ExecutionPlan::DictionaryWithFallback {
                dict_from: "ja".to_string(),
                dict_to: "en".to_string(),
                fallback_from: None,
                fallback_to: "en".to_string(),
            }
        );
    }

    #[test]
    fn detect_sample_truncates_at_2000_chars_on_multibyte_cjk_without_panic() {
        let long_cjk = "漢".repeat(12_345);
        let truncated = truncate_detect_sample(&long_cjk);
        assert_eq!(truncated.chars().count(), MAX_DETECT_SAMPLE_CHARS);
        assert_eq!(truncated.len(), MAX_DETECT_SAMPLE_CHARS * "漢".len());

        // Under strict non-fold-back routing, long CJK in SentenceOnly routes directly to `/translate` with 0 `/detect` calls.
        let params = base_ja_params(QueryMode::SentenceOnly);
        assert_eq!(
            plan_request(&long_cjk, &params),
            InitialRoute::Ready(ExecutionPlan::Translate {
                from: None,
                to: "ja".to_string(),
            })
        );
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
                to: "ja".to_string(),
            })
        );
    }

    #[test]
    fn english_routing_validation_errors_cover_all_eight_templates() {
        // 1. > 50,000 chars in SentenceOnly & Auto
        let over_50k = "a".repeat(MAX_TRANSLATE_CHARS + 5);
        match plan_request_locale(
            &over_50k,
            &base_ja_params(QueryMode::SentenceOnly),
            UiLocale::En,
        ) {
            InitialRoute::ValidationError(msg) => {
                assert!(msg.contains("50,000"));
                assert!(msg.contains("50005"));
                assert!(msg.starts_with("Input exceeds the 50,000-character limit"));
            }
            other => panic!("Expected >50k ValidationError in En, got {other:?}"),
        }

        // 2. > 100 chars in DictionaryOnly
        let over_100 = "a".repeat(MAX_DICTIONARY_CHARS + 3);
        let en_to_ja_dict = RoutingParams {
            source_lang: "en".to_string(),
            target_lang: "ja".to_string(),
            mode: QueryMode::DictionaryOnly,
        };
        match plan_request_locale(&over_100, &en_to_ja_dict, UiLocale::En) {
            InitialRoute::ValidationError(msg) => {
                assert!(msg.contains("100"));
                assert!(msg.contains("103"));
                assert!(msg.starts_with("Dictionary lookup is limited to 100 characters"));
            }
            other => panic!("Expected >100 dict ValidationError in En, got {other:?}"),
        }

        // 3. Non-English pair in DictionaryOnly
        let fr_to_ja_dict = RoutingParams {
            source_lang: "fr".to_string(),
            target_lang: "ja".to_string(),
            mode: QueryMode::DictionaryOnly,
        };
        match plan_request_locale("bonjour", &fr_to_ja_dict, UiLocale::En) {
            InitialRoute::ValidationError(msg) => {
                assert!(msg.contains("English (en)"));
            }
            other => panic!("Expected English-pair ValidationError in En, got {other:?}"),
        }

        // 4. Unsupported target language code
        let bad_tgt = RoutingParams {
            source_lang: "en".to_string(),
            target_lang: "xx-invalid".to_string(),
            mode: QueryMode::Auto,
        };
        match plan_request_locale("hello", &bad_tgt, UiLocale::En) {
            InitialRoute::ValidationError(msg) => {
                assert_eq!(msg, "Unsupported target language code \"xx-invalid\".");
            }
            other => panic!("Expected unsupported target ValidationError in En, got {other:?}"),
        }

        // 5. Unsupported source language code
        let bad_src = RoutingParams {
            source_lang: "zz-unknown".to_string(),
            target_lang: "ja".to_string(),
            mode: QueryMode::Auto,
        };
        match plan_request_locale("hello", &bad_src, UiLocale::En) {
            InitialRoute::ValidationError(msg) => {
                assert_eq!(msg, "Unsupported source language code \"zz-unknown\".");
            }
            other => panic!("Expected unsupported source ValidationError in En, got {other:?}"),
        }

        // 6. Explicit same-language in DictionaryOnly
        let en_to_en_dict = RoutingParams {
            source_lang: "en".to_string(),
            target_lang: "en".to_string(),
            mode: QueryMode::DictionaryOnly,
        };
        match plan_request_locale("override", &en_to_en_dict, UiLocale::En) {
            InitialRoute::ValidationError(msg) => {
                assert!(msg.contains("identical"));
                assert!(msg.contains("(⇄)"));
            }
            other => panic!("Expected explicit same-lang ValidationError in En, got {other:?}"),
        }

        // 7. Auto -> ja Kana fast-path same-language in DictionaryOnly
        match plan_request_locale(
            "おつかれ",
            &base_ja_params(QueryMode::DictionaryOnly),
            UiLocale::En,
        ) {
            InitialRoute::ValidationError(msg) => {
                assert!(msg.contains("Japanese"));
                assert!(msg.contains("(⇄)"));
            }
            other => panic!("Expected Kana same-lang ValidationError in En, got {other:?}"),
        }

        // 8. Post-detect same-language in DictionaryOnly
        let auto_to_en_dict = RoutingParams {
            source_lang: "auto".to_string(),
            target_lang: "en".to_string(),
            mode: QueryMode::DictionaryOnly,
        };
        let det_err =
            resolve_after_detect_locale("override", &auto_to_en_dict, &make_detect("en"), UiLocale::En)
                .unwrap_err();
        assert!(det_err.contains("detected source language matches the target language"));
        assert!(det_err.contains("(⇄)"));

        // 9. ZhHans, Ko, Ru, De, Es, PtBr, and Fr mode labels/tooltips and routing error token parity
        for locale in [
            UiLocale::ZhHans,
            UiLocale::Ko,
            UiLocale::Ru,
            UiLocale::De,
            UiLocale::Es,
            UiLocale::PtBr,
            UiLocale::Fr,
        ] {
            for mode in QueryMode::ALL {
                let lbl = mode.label_locale(locale);
                let tip = mode.tooltip_locale(locale);
                assert!(!lbl.trim().is_empty());
                assert!(!tip.trim().is_empty());
                assert_ne!(lbl, mode.label_locale(UiLocale::Ja));
                assert_ne!(lbl, mode.label_locale(UiLocale::En));
            }

            match plan_request_locale(
                &over_50k,
                &base_ja_params(QueryMode::SentenceOnly),
                locale,
            ) {
                InitialRoute::ValidationError(msg) => {
                    assert!(msg.contains("50,000") && msg.contains("50005"));
                }
                other => panic!("Expected >50k ValidationError in {locale:?}, got {other:?}"),
            }

            match plan_request_locale(&over_100, &en_to_ja_dict, locale) {
                InitialRoute::ValidationError(msg) => {
                    assert!(msg.contains("100") && msg.contains("103"));
                }
                other => panic!("Expected >100 dict ValidationError in {locale:?}, got {other:?}"),
            }

            match plan_request_locale("bonjour", &fr_to_ja_dict, locale) {
                InitialRoute::ValidationError(msg) => {
                    assert!(msg.contains("(en)"));
                }
                other => panic!("Expected (en) dict ValidationError in {locale:?}, got {other:?}"),
            }

            match plan_request_locale("hello", &bad_tgt, locale) {
                InitialRoute::ValidationError(msg) => {
                    assert!(msg.contains("xx-invalid"));
                }
                other => panic!("Expected xx-invalid target error in {locale:?}, got {other:?}"),
            }

            match plan_request_locale("hello", &bad_src, locale) {
                InitialRoute::ValidationError(msg) => {
                    assert!(msg.contains("zz-unknown"));
                }
                other => panic!("Expected zz-unknown source error in {locale:?}, got {other:?}"),
            }

            match plan_request_locale("override", &en_to_en_dict, locale) {
                InitialRoute::ValidationError(msg) => {
                    assert!(msg.contains("(⇄)"));
                }
                other => panic!("Expected same-lang (⇄) error in {locale:?}, got {other:?}"),
            }

            match plan_request_locale(
                "おつかれ",
                &base_ja_params(QueryMode::DictionaryOnly),
                locale,
            ) {
                InitialRoute::ValidationError(msg) => {
                    assert!(msg.contains("(⇄)"));
                }
                other => panic!("Expected Kana same-lang (⇄) error in {locale:?}, got {other:?}"),
            }

            let det_loc_err =
                resolve_after_detect_locale("override", &auto_to_en_dict, &make_detect("en"), locale)
                    .unwrap_err();
            assert!(det_loc_err.contains("(⇄)"));
        }
    }
}
