use crate::i18n::UiLocale;

pub const AUTO_LANG_CODE: &str = "auto";
pub const DEFAULT_UI_LANGUAGE: &str = "ja";
pub const DEFAULT_FALLBACK_TARGET_LANG: &str = "en";
pub const DEFAULT_PRIORITY_LANGS: [&str; 10] = [
    "en", "ja", "zh-Hans", "zh-Hant", "ko", "es", "fr", "de", "pt", "ru",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScriptGroup {
    Japanese,
    Cjk,
    Hangul,
    Latin,
    Cyrillic,
    Arabic,
    Devanagari,
    Bengali,
    Gurmukhi,
    Gujarati,
    Oriya,
    Tamil,
    Telugu,
    Kannada,
    Malayalam,
    Sinhala,
    Thai,
    Lao,
    Khmer,
    Myanmar,
    Tibetan,
    Georgian,
    Armenian,
    Hebrew,
    Greek,
    Ethiopic,
    Thaana,
    Inuktitut,
    MongolianTrad,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LanguageInfo {
    pub code: &'static str,
    pub name_ja: &'static str,
    pub sort_key_ja: &'static str,
    pub name_en: &'static str,
    #[cfg_attr(not(test), allow(dead_code))]
    pub script_group: ScriptGroup,
}

pub const SUPPORTED_LANGUAGES: &[LanguageInfo] = &[
    LanguageInfo {
        code: "af",
        name_ja: "アフリカーンス語",
        sort_key_ja: "あふりかーんすご",
        name_en: "Afrikaans",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "am",
        name_ja: "アムハラ語",
        sort_key_ja: "あむはらご",
        name_en: "Amharic",
        script_group: ScriptGroup::Ethiopic,
    },
    LanguageInfo {
        code: "ar",
        name_ja: "アラビア語",
        sort_key_ja: "あらびあご",
        name_en: "Arabic",
        script_group: ScriptGroup::Arabic,
    },
    LanguageInfo {
        code: "as",
        name_ja: "アッサム語",
        sort_key_ja: "あっさむご",
        name_en: "Assamese",
        script_group: ScriptGroup::Bengali,
    },
    LanguageInfo {
        code: "az",
        name_ja: "アゼルバイジャン語",
        sort_key_ja: "あぜるばいじゃんご",
        name_en: "Azerbaijani",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "ba",
        name_ja: "バシキール語",
        sort_key_ja: "ばしきーるご",
        name_en: "Bashkir",
        script_group: ScriptGroup::Cyrillic,
    },
    LanguageInfo {
        code: "be",
        name_ja: "ベラルーシ語",
        sort_key_ja: "べらるーしご",
        name_en: "Belarusian",
        script_group: ScriptGroup::Cyrillic,
    },
    LanguageInfo {
        code: "bg",
        name_ja: "ブルガリア語",
        sort_key_ja: "ぶるがりあご",
        name_en: "Bulgarian",
        script_group: ScriptGroup::Cyrillic,
    },
    LanguageInfo {
        code: "bn",
        name_ja: "ベンガル語",
        sort_key_ja: "べんがるご",
        name_en: "Bengali",
        script_group: ScriptGroup::Bengali,
    },
    LanguageInfo {
        code: "bo",
        name_ja: "チベット語",
        sort_key_ja: "ちべっとご",
        name_en: "Tibetan",
        script_group: ScriptGroup::Tibetan,
    },
    LanguageInfo {
        code: "brx",
        name_ja: "ボド語",
        sort_key_ja: "ぼどご",
        name_en: "Bodo",
        script_group: ScriptGroup::Devanagari,
    },
    LanguageInfo {
        code: "bs",
        name_ja: "ボスニア語",
        sort_key_ja: "ぼすにあご",
        name_en: "Bosnian",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "ca",
        name_ja: "カタルーニャ語",
        sort_key_ja: "かたるーにゃご",
        name_en: "Catalan",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "cs",
        name_ja: "チェコ語",
        sort_key_ja: "ちぇこご",
        name_en: "Czech",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "cy",
        name_ja: "ウェールズ語",
        sort_key_ja: "うぇーるずご",
        name_en: "Welsh",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "da",
        name_ja: "デンマーク語",
        sort_key_ja: "でんまーくご",
        name_en: "Danish",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "de",
        name_ja: "ドイツ語",
        sort_key_ja: "どいつご",
        name_en: "German",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "doi",
        name_ja: "ドーグリー語",
        sort_key_ja: "どーぐりーご",
        name_en: "Dogri",
        script_group: ScriptGroup::Devanagari,
    },
    LanguageInfo {
        code: "dsb",
        name_ja: "低ソルブ語",
        sort_key_ja: "ていそるぶご",
        name_en: "Lower Sorbian",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "dv",
        name_ja: "ディベヒ語",
        sort_key_ja: "でぃべひご",
        name_en: "Divehi",
        script_group: ScriptGroup::Thaana,
    },
    LanguageInfo {
        code: "el",
        name_ja: "ギリシャ語",
        sort_key_ja: "ぎりしゃご",
        name_en: "Greek",
        script_group: ScriptGroup::Greek,
    },
    LanguageInfo {
        code: "en",
        name_ja: "英語",
        sort_key_ja: "えいご",
        name_en: "English",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "es",
        name_ja: "スペイン語",
        sort_key_ja: "すぺいんご",
        name_en: "Spanish",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "et",
        name_ja: "エストニア語",
        sort_key_ja: "えすとにあご",
        name_en: "Estonian",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "eu",
        name_ja: "バスク語",
        sort_key_ja: "ばすくご",
        name_en: "Basque",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "fa",
        name_ja: "ペルシア語",
        sort_key_ja: "ぺるしあご",
        name_en: "Persian",
        script_group: ScriptGroup::Arabic,
    },
    LanguageInfo {
        code: "fi",
        name_ja: "フィンランド語",
        sort_key_ja: "ふぃんらんどご",
        name_en: "Finnish",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "fil",
        name_ja: "フィリピノ語",
        sort_key_ja: "ふぃりぴのご",
        name_en: "Filipino",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "fj",
        name_ja: "フィジー語",
        sort_key_ja: "ふぃじーご",
        name_en: "Fijian",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "fo",
        name_ja: "フェロー語",
        sort_key_ja: "ふぇろーご",
        name_en: "Faroese",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "fr",
        name_ja: "フランス語",
        sort_key_ja: "ふらんすご",
        name_en: "French",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "fr-ca",
        name_ja: "フランス語 (カナダ)",
        sort_key_ja: "ふらんすごかなだ",
        name_en: "French (Canada)",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "ga",
        name_ja: "アイルランド語",
        sort_key_ja: "あいるらんどご",
        name_en: "Irish",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "gl",
        name_ja: "ガリシア語",
        sort_key_ja: "がりしあご",
        name_en: "Galician",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "gom",
        name_ja: "コンカニ語",
        sort_key_ja: "こんかにご",
        name_en: "Konkani",
        script_group: ScriptGroup::Devanagari,
    },
    LanguageInfo {
        code: "gu",
        name_ja: "グジャラート語",
        sort_key_ja: "ぐじゃらーとご",
        name_en: "Gujarati",
        script_group: ScriptGroup::Gujarati,
    },
    LanguageInfo {
        code: "ha",
        name_ja: "ハウサ語",
        sort_key_ja: "はうさご",
        name_en: "Hausa",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "he",
        name_ja: "ヘブライ語",
        sort_key_ja: "へぶらいご",
        name_en: "Hebrew",
        script_group: ScriptGroup::Hebrew,
    },
    LanguageInfo {
        code: "hi",
        name_ja: "ヒンディー語",
        sort_key_ja: "ひんでぃーご",
        name_en: "Hindi",
        script_group: ScriptGroup::Devanagari,
    },
    LanguageInfo {
        code: "hr",
        name_ja: "クロアチア語",
        sort_key_ja: "くろあちあご",
        name_en: "Croatian",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "hsb",
        name_ja: "高ソルブ語",
        sort_key_ja: "こうそるぶご",
        name_en: "Upper Sorbian",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "ht",
        name_ja: "ハイチ・クレオール語",
        sort_key_ja: "はいちくれおーるご",
        name_en: "Haitian Creole",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "hu",
        name_ja: "ハンガリー語",
        sort_key_ja: "はんがりーご",
        name_en: "Hungarian",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "hy",
        name_ja: "アルメニア語",
        sort_key_ja: "あるめにあご",
        name_en: "Armenian",
        script_group: ScriptGroup::Armenian,
    },
    LanguageInfo {
        code: "id",
        name_ja: "インドネシア語",
        sort_key_ja: "いんどねしあご",
        name_en: "Indonesian",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "ig",
        name_ja: "イボ語",
        sort_key_ja: "いぼご",
        name_en: "Igbo",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "ikt",
        name_ja: "イヌイナクトゥン語",
        sort_key_ja: "いぬいなくとぅんご",
        name_en: "Inuinnaqtun",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "is",
        name_ja: "アイスランド語",
        sort_key_ja: "あいすらんどご",
        name_en: "Icelandic",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "it",
        name_ja: "イタリア語",
        sort_key_ja: "いたりあご",
        name_en: "Italian",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "iu",
        name_ja: "イヌクティトゥット語",
        sort_key_ja: "いぬくてぃとぅっとご",
        name_en: "Inuktitut",
        script_group: ScriptGroup::Inuktitut,
    },
    LanguageInfo {
        code: "iu-Latn",
        name_ja: "イヌクティトゥット語 (ラテン文字)",
        sort_key_ja: "いぬくてぃとぅっとごらてんもじ",
        name_en: "Inuktitut (Latin)",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "ja",
        name_ja: "日本語",
        sort_key_ja: "にほんご",
        name_en: "Japanese",
        script_group: ScriptGroup::Japanese,
    },
    LanguageInfo {
        code: "ka",
        name_ja: "ジョージア語",
        sort_key_ja: "じょーじあご",
        name_en: "Georgian",
        script_group: ScriptGroup::Georgian,
    },
    LanguageInfo {
        code: "kk",
        name_ja: "カザフ語",
        sort_key_ja: "かざふご",
        name_en: "Kazakh",
        script_group: ScriptGroup::Cyrillic,
    },
    LanguageInfo {
        code: "km",
        name_ja: "クメール語",
        sort_key_ja: "くめーるご",
        name_en: "Khmer",
        script_group: ScriptGroup::Khmer,
    },
    LanguageInfo {
        code: "kmr",
        name_ja: "クルド語 (北部)",
        sort_key_ja: "くるどごほくぶ",
        name_en: "Kurdish (Northern)",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "kn",
        name_ja: "カンナダ語",
        sort_key_ja: "かんなだご",
        name_en: "Kannada",
        script_group: ScriptGroup::Kannada,
    },
    LanguageInfo {
        code: "ko",
        name_ja: "韓国語",
        sort_key_ja: "かんこくご",
        name_en: "Korean",
        script_group: ScriptGroup::Hangul,
    },
    LanguageInfo {
        code: "ks",
        name_ja: "カシミール語",
        sort_key_ja: "かしみーるご",
        name_en: "Kashmiri",
        script_group: ScriptGroup::Arabic,
    },
    LanguageInfo {
        code: "ku",
        name_ja: "クルド語 (中部)",
        sort_key_ja: "くるどごちゅうぶ",
        name_en: "Kurdish (Central)",
        script_group: ScriptGroup::Arabic,
    },
    LanguageInfo {
        code: "ky",
        name_ja: "キルギス語",
        sort_key_ja: "きるぎすご",
        name_en: "Kyrgyz",
        script_group: ScriptGroup::Cyrillic,
    },
    LanguageInfo {
        code: "ln",
        name_ja: "リンガラ語",
        sort_key_ja: "りんがらご",
        name_en: "Lingala",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "lo",
        name_ja: "ラオス語",
        sort_key_ja: "らおすご",
        name_en: "Lao",
        script_group: ScriptGroup::Lao,
    },
    LanguageInfo {
        code: "lt",
        name_ja: "リトアニア語",
        sort_key_ja: "りとあにあご",
        name_en: "Lithuanian",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "lug",
        name_ja: "ガンダ語",
        sort_key_ja: "がんだご",
        name_en: "Ganda",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "lv",
        name_ja: "ラトビア語",
        sort_key_ja: "らとびあご",
        name_en: "Latvian",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "lzh",
        name_ja: "中国語 (文言)",
        sort_key_ja: "ちゅうごくごぶんげん",
        name_en: "Chinese (Literary)",
        script_group: ScriptGroup::Cjk,
    },
    LanguageInfo {
        code: "mai",
        name_ja: "マイティリー語",
        sort_key_ja: "まいてぃりーご",
        name_en: "Maithili",
        script_group: ScriptGroup::Devanagari,
    },
    LanguageInfo {
        code: "mg",
        name_ja: "マダガスカル語",
        sort_key_ja: "まだがすかるご",
        name_en: "Malagasy",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "mi",
        name_ja: "マオリ語",
        sort_key_ja: "まおりご",
        name_en: "Maori",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "mk",
        name_ja: "マケドニア語",
        sort_key_ja: "まけどにあご",
        name_en: "Macedonian",
        script_group: ScriptGroup::Cyrillic,
    },
    LanguageInfo {
        code: "ml",
        name_ja: "マラヤーラム語",
        sort_key_ja: "まらやーらむご",
        name_en: "Malayalam",
        script_group: ScriptGroup::Malayalam,
    },
    LanguageInfo {
        code: "mn-Cyrl",
        name_ja: "モンゴル語 (キリル文字)",
        sort_key_ja: "もんごるごきりるもじ",
        name_en: "Mongolian (Cyrillic)",
        script_group: ScriptGroup::Cyrillic,
    },
    LanguageInfo {
        code: "mn-Mong",
        name_ja: "モンゴル語 (伝統文字)",
        sort_key_ja: "もんごるごでんとうもじ",
        name_en: "Mongolian (Traditional)",
        script_group: ScriptGroup::MongolianTrad,
    },
    LanguageInfo {
        code: "mni-Mtei",
        name_ja: "マニプリ語",
        sort_key_ja: "まにぷりご",
        name_en: "Manipuri",
        script_group: ScriptGroup::Other,
    },
    LanguageInfo {
        code: "mr",
        name_ja: "マラーティー語",
        sort_key_ja: "まらーてぃーご",
        name_en: "Marathi",
        script_group: ScriptGroup::Devanagari,
    },
    LanguageInfo {
        code: "ms",
        name_ja: "マレー語",
        sort_key_ja: "まれーご",
        name_en: "Malay",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "mt",
        name_ja: "マルタ語",
        sort_key_ja: "まるたご",
        name_en: "Maltese",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "mww",
        name_ja: "モン語",
        sort_key_ja: "もんご",
        name_en: "Hmong Daw",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "my",
        name_ja: "ミャンマー語",
        sort_key_ja: "みゃんまーご",
        name_en: "Myanmar (Burmese)",
        script_group: ScriptGroup::Myanmar,
    },
    LanguageInfo {
        code: "nb",
        name_ja: "ノルウェー語",
        sort_key_ja: "のるうぇーご",
        name_en: "Norwegian",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "ne",
        name_ja: "ネパール語",
        sort_key_ja: "ねぱーるご",
        name_en: "Nepali",
        script_group: ScriptGroup::Devanagari,
    },
    LanguageInfo {
        code: "nl",
        name_ja: "オランダ語",
        sort_key_ja: "おらんだご",
        name_en: "Dutch",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "nso",
        name_ja: "北ソト語",
        sort_key_ja: "きたそとご",
        name_en: "Sesotho sa Leboa",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "nya",
        name_ja: "チェワ語",
        sort_key_ja: "ちぇわご",
        name_en: "Nyanja",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "or",
        name_ja: "オリヤー語",
        sort_key_ja: "おりやーご",
        name_en: "Odia",
        script_group: ScriptGroup::Oriya,
    },
    LanguageInfo {
        code: "otq",
        name_ja: "ケレタロ・オトミ語",
        sort_key_ja: "けれたろおとみご",
        name_en: "Queretaro Otomi",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "pa",
        name_ja: "パンジャーブ語",
        sort_key_ja: "ぱんじゃーぶご",
        name_en: "Punjabi",
        script_group: ScriptGroup::Gurmukhi,
    },
    LanguageInfo {
        code: "pl",
        name_ja: "ポーランド語",
        sort_key_ja: "ぽーらんどご",
        name_en: "Polish",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "prs",
        name_ja: "ダリー語",
        sort_key_ja: "だりーご",
        name_en: "Dari",
        script_group: ScriptGroup::Arabic,
    },
    LanguageInfo {
        code: "ps",
        name_ja: "パシュトー語",
        sort_key_ja: "ぱしゅとーご",
        name_en: "Pashto",
        script_group: ScriptGroup::Arabic,
    },
    LanguageInfo {
        code: "pt",
        name_ja: "ポルトガル語 (ブラジル)",
        sort_key_ja: "ぽるとがるごぶらじる",
        name_en: "Portuguese (Brazil)",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "pt-pt",
        name_ja: "ポルトガル語 (ポルトガル)",
        sort_key_ja: "ぽるとがるごぽるとがる",
        name_en: "Portuguese (Portugal)",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "ro",
        name_ja: "ルーマニア語",
        sort_key_ja: "るーまにあご",
        name_en: "Romanian",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "ru",
        name_ja: "ロシア語",
        sort_key_ja: "ろしあご",
        name_en: "Russian",
        script_group: ScriptGroup::Cyrillic,
    },
    LanguageInfo {
        code: "run",
        name_ja: "ルンディ語",
        sort_key_ja: "るんでぃご",
        name_en: "Rundi",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "rw",
        name_ja: "キニヤルワンダ語",
        sort_key_ja: "きにやるわんだご",
        name_en: "Kinyarwanda",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "sd",
        name_ja: "シンド語",
        sort_key_ja: "しんどご",
        name_en: "Sindhi",
        script_group: ScriptGroup::Arabic,
    },
    LanguageInfo {
        code: "si",
        name_ja: "シンハラ語",
        sort_key_ja: "しんはらご",
        name_en: "Sinhala",
        script_group: ScriptGroup::Sinhala,
    },
    LanguageInfo {
        code: "sk",
        name_ja: "スロバキア語",
        sort_key_ja: "すろばきあご",
        name_en: "Slovak",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "sl",
        name_ja: "スロベニア語",
        sort_key_ja: "すろべにあご",
        name_en: "Slovenian",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "sm",
        name_ja: "サモア語",
        sort_key_ja: "さもあご",
        name_en: "Samoan",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "sn",
        name_ja: "ショナ語",
        sort_key_ja: "しょなご",
        name_en: "Shona",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "so",
        name_ja: "ソマリ語",
        sort_key_ja: "そまりご",
        name_en: "Somali",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "sq",
        name_ja: "アルバニア語",
        sort_key_ja: "あるばにあご",
        name_en: "Albanian",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "sr-Cyrl",
        name_ja: "セルビア語 (キリル文字)",
        sort_key_ja: "せるびあごきりるもじ",
        name_en: "Serbian (Cyrillic)",
        script_group: ScriptGroup::Cyrillic,
    },
    LanguageInfo {
        code: "sr-Latn",
        name_ja: "セルビア語 (ラテン文字)",
        sort_key_ja: "せるびあごらてんもじ",
        name_en: "Serbian (Latin)",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "st",
        name_ja: "南ソト語",
        sort_key_ja: "みなみそとご",
        name_en: "Sesotho",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "sv",
        name_ja: "スウェーデン語",
        sort_key_ja: "すうぇーでんご",
        name_en: "Swedish",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "sw",
        name_ja: "スワヒリ語",
        sort_key_ja: "すわひりご",
        name_en: "Swahili",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "ta",
        name_ja: "タミル語",
        sort_key_ja: "たみるご",
        name_en: "Tamil",
        script_group: ScriptGroup::Tamil,
    },
    LanguageInfo {
        code: "te",
        name_ja: "テルグ語",
        sort_key_ja: "てるぐご",
        name_en: "Telugu",
        script_group: ScriptGroup::Telugu,
    },
    LanguageInfo {
        code: "th",
        name_ja: "タイ語",
        sort_key_ja: "たいご",
        name_en: "Thai",
        script_group: ScriptGroup::Thai,
    },
    LanguageInfo {
        code: "ti",
        name_ja: "ティグリニャ語",
        sort_key_ja: "てぃぐりにゃご",
        name_en: "Tigrinya",
        script_group: ScriptGroup::Ethiopic,
    },
    LanguageInfo {
        code: "tk",
        name_ja: "トルクメン語",
        sort_key_ja: "とるくめんご",
        name_en: "Turkmen",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "tn",
        name_ja: "ツワナ語",
        sort_key_ja: "つわなご",
        name_en: "Setswana",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "to",
        name_ja: "トンガ語",
        sort_key_ja: "とんがご",
        name_en: "Tongan",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "tr",
        name_ja: "トルコ語",
        sort_key_ja: "とるこご",
        name_en: "Turkish",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "tt",
        name_ja: "タタール語",
        sort_key_ja: "たたーるご",
        name_en: "Tatar",
        script_group: ScriptGroup::Cyrillic,
    },
    LanguageInfo {
        code: "ty",
        name_ja: "タヒチ語",
        sort_key_ja: "たひちご",
        name_en: "Tahitian",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "ug",
        name_ja: "ウイグル語",
        sort_key_ja: "ういぐるご",
        name_en: "Uyghur",
        script_group: ScriptGroup::Arabic,
    },
    LanguageInfo {
        code: "uk",
        name_ja: "ウクライナ語",
        sort_key_ja: "うくらいなご",
        name_en: "Ukrainian",
        script_group: ScriptGroup::Cyrillic,
    },
    LanguageInfo {
        code: "ur",
        name_ja: "ウルドゥー語",
        sort_key_ja: "うるどぅーご",
        name_en: "Urdu",
        script_group: ScriptGroup::Arabic,
    },
    LanguageInfo {
        code: "uz",
        name_ja: "ウズベク語",
        sort_key_ja: "うずべくご",
        name_en: "Uzbek",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "vi",
        name_ja: "ベトナム語",
        sort_key_ja: "べとなむご",
        name_en: "Vietnamese",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "xh",
        name_ja: "コサ語",
        sort_key_ja: "こさご",
        name_en: "Xhosa",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "yo",
        name_ja: "ヨルバ語",
        sort_key_ja: "よるばご",
        name_en: "Yoruba",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "yua",
        name_ja: "ユカテコ語",
        sort_key_ja: "ゆかてこご",
        name_en: "Yucatec Maya",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "yue",
        name_ja: "広東語 (繁体字)",
        sort_key_ja: "かんとんごはんたいじ",
        name_en: "Cantonese (Traditional)",
        script_group: ScriptGroup::Cjk,
    },
    LanguageInfo {
        code: "zh-Hans",
        name_ja: "中国語 (簡体字)",
        sort_key_ja: "ちゅうごくごかんたいじ",
        name_en: "Chinese Simplified",
        script_group: ScriptGroup::Cjk,
    },
    LanguageInfo {
        code: "zh-Hant",
        name_ja: "中国語 (繁体字)",
        sort_key_ja: "ちゅうごくごはんたいじ",
        name_en: "Chinese Traditional",
        script_group: ScriptGroup::Cjk,
    },
    LanguageInfo {
        code: "zu",
        name_ja: "ズールー語",
        sort_key_ja: "ずーるーご",
        name_en: "Zulu",
        script_group: ScriptGroup::Latin,
    },
];

pub fn find_language(code: &str) -> Option<&'static LanguageInfo> {
    let trimmed = code.trim();
    if trimmed.is_empty() {
        return None;
    }

    let resolved = if trimmed.eq_ignore_ascii_case("zh-cn")
        || trimmed.eq_ignore_ascii_case("zh-sg")
        || trimmed.eq_ignore_ascii_case("zh")
    {
        "zh-Hans"
    } else if trimmed.eq_ignore_ascii_case("zh-tw")
        || trimmed.eq_ignore_ascii_case("zh-hk")
        || trimmed.eq_ignore_ascii_case("zh-mo")
    {
        "zh-Hant"
    } else if trimmed.eq_ignore_ascii_case("iw") {
        "he"
    } else if trimmed.eq_ignore_ascii_case("in") {
        "id"
    } else if trimmed.eq_ignore_ascii_case("no") {
        "nb"
    } else {
        trimmed
    };

    SUPPORTED_LANGUAGES
        .iter()
        .find(|info| info.code.eq_ignore_ascii_case(resolved))
}

pub fn canonical_lang_code(code: &str) -> Option<&'static str> {
    find_language(code.trim()).map(|info| info.code)
}

pub fn canonical_source_code(code: &str) -> Option<&'static str> {
    let trimmed = code.trim();
    if trimmed.eq_ignore_ascii_case(AUTO_LANG_CODE) {
        Some(AUTO_LANG_CODE)
    } else {
        canonical_lang_code(trimmed)
    }
}

pub type SourceDropdownGroups = (Vec<&'static LanguageInfo>, Vec<&'static LanguageInfo>);
pub type TargetDropdownGroups = (
    &'static LanguageInfo,
    Vec<&'static LanguageInfo>,
    Vec<&'static LanguageInfo>,
);

/// Resolves the localized display name for `code` (`"auto"` or any catalog BCP-47 code)
/// according to the active UI display `locale`.
///
/// Architectural note: when 3rd+ `UiLocale` variants are added in the future without dedicated
/// 132-language name tables, they should map to `info.name_en` and A–Z sorting rather than
/// Japanese Kanji/50-on.
pub fn language_display_name_locale(code: &str, locale: UiLocale) -> &str {
    let trimmed = code.trim();
    if trimmed.eq_ignore_ascii_case(AUTO_LANG_CODE) {
        match locale {
            UiLocale::Ja => "自動",
            UiLocale::En => "Auto Detect",
        }
    } else if let Some(info) = find_language(trimmed) {
        match locale {
            UiLocale::Ja => info.name_ja,
            UiLocale::En => info.name_en,
        }
    } else {
        code
    }
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn language_display_name<'a>(code: &'a str, ui_lang: &str) -> &'a str {
    language_display_name_locale(code, UiLocale::from_code_lossy(ui_lang))
}

pub fn sort_remaining_languages_locale(list: &mut [&'static LanguageInfo], locale: UiLocale) {
    match locale {
        UiLocale::Ja => {
            list.sort_by(|a, b| {
                a.sort_key_ja
                    .cmp(b.sort_key_ja)
                    .then_with(|| a.code.cmp(b.code))
            });
        }
        UiLocale::En => {
            list.sort_by(|a, b| {
                a.name_en
                    .to_ascii_lowercase()
                    .cmp(&b.name_en.to_ascii_lowercase())
                    .then_with(|| a.code.cmp(b.code))
            });
        }
    }
}

pub fn build_source_dropdown_groups_locale(
    priority_langs: &[String],
    locale: UiLocale,
) -> SourceDropdownGroups {
    let mut priority_group: Vec<&'static LanguageInfo> = Vec::with_capacity(priority_langs.len());
    for entry in priority_langs {
        if let Some(info) = find_language(entry)
            && !priority_group.iter().any(|existing| existing.code == info.code)
        {
            priority_group.push(info);
        }
    }

    let mut remaining_group: Vec<&'static LanguageInfo> = SUPPORTED_LANGUAGES
        .iter()
        .filter(|info| !priority_group.iter().any(|p| p.code == info.code))
        .collect();
    sort_remaining_languages_locale(&mut remaining_group, locale);

    (priority_group, remaining_group)
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn build_source_dropdown_groups(
    priority_langs: &[String],
    ui_lang: &str,
) -> SourceDropdownGroups {
    build_source_dropdown_groups_locale(priority_langs, UiLocale::from_code_lossy(ui_lang))
}

pub fn build_target_dropdown_groups_locale(
    pinned_base_target_lang: &str,
    priority_langs: &[String],
    locale: UiLocale,
) -> TargetDropdownGroups {
    let default_ja_lang =
        find_language(DEFAULT_UI_LANGUAGE).expect("DEFAULT_UI_LANGUAGE ('ja') exists in catalog");
    let top_ui_lang = find_language(pinned_base_target_lang).unwrap_or(default_ja_lang);
    let priority_already_has_ja = priority_langs
        .iter()
        .filter_map(|entry| find_language(entry))
        .any(|info| info.code == DEFAULT_UI_LANGUAGE);

    let mut priority_group: Vec<&'static LanguageInfo> = Vec::with_capacity(priority_langs.len());
    for entry in priority_langs {
        if let Some(info) = find_language(entry) {
            if info.code == top_ui_lang.code {
                if top_ui_lang.code != DEFAULT_UI_LANGUAGE
                    && !priority_already_has_ja
                    && !priority_group
                        .iter()
                        .any(|existing| existing.code == DEFAULT_UI_LANGUAGE)
                {
                    priority_group.push(default_ja_lang);
                }
            } else if !priority_group
                .iter()
                .any(|existing| existing.code == info.code)
            {
                priority_group.push(info);
            }
        }
    }

    let mut remaining_group: Vec<&'static LanguageInfo> = SUPPORTED_LANGUAGES
        .iter()
        .filter(|info| {
            info.code != top_ui_lang.code && !priority_group.iter().any(|p| p.code == info.code)
        })
        .collect();
    sort_remaining_languages_locale(&mut remaining_group, locale);

    (top_ui_lang, priority_group, remaining_group)
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn build_target_dropdown_groups(
    ui_lang: &str,
    priority_langs: &[String],
) -> TargetDropdownGroups {
    build_target_dropdown_groups_locale(
        ui_lang,
        priority_langs,
        UiLocale::from_code_lossy(ui_lang),
    )
}

fn katakana_to_hiragana_lower(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if ('\u{30A1}'..='\u{30F6}').contains(&c) {
            if let Some(h) = char::from_u32(c as u32 - 0x60) {
                out.push(h);
            } else {
                out.push(c);
            }
        } else if c.is_ascii_uppercase() {
            out.push(c.to_ascii_lowercase());
        } else {
            for lc in c.to_lowercase() {
                out.push(lc);
            }
        }
    }
    out
}

pub fn matches_language_search(info: &LanguageInfo, raw_query: &str) -> bool {
    let q = raw_query.trim();
    if q.is_empty() {
        return true;
    }
    let q_norm = katakana_to_hiragana_lower(q);
    let q_lower = q.to_lowercase();

    info.code.to_ascii_lowercase().contains(&q_lower)
        || info.name_en.to_ascii_lowercase().contains(&q_lower)
        || info.name_ja.to_lowercase().contains(&q_lower)
        || katakana_to_hiragana_lower(info.name_ja).contains(&q_norm)
        || info.sort_key_ja.contains(&q_norm)
}

pub fn is_japanese_kana_char(c: char) -> bool {
    ('\u{3040}'..='\u{309F}').contains(&c)
        || ('\u{30A0}'..='\u{30FF}').contains(&c)
        || ('\u{31F0}'..='\u{31FF}').contains(&c)
        || ('\u{FF65}'..='\u{FF9F}').contains(&c)
}

pub fn is_cjk_ideograph_char(c: char) -> bool {
    ('\u{4E00}'..='\u{9FFF}').contains(&c)
        || ('\u{3400}'..='\u{4DBF}').contains(&c)
        || ('\u{F900}'..='\u{FAFF}').contains(&c)
        || ('\u{3005}'..='\u{3007}').contains(&c)
        || ('\u{20000}'..='\u{2FA1F}').contains(&c)
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn is_hangul_char(c: char) -> bool {
    ('\u{AC00}'..='\u{D7AF}').contains(&c)
        || ('\u{1100}'..='\u{11FF}').contains(&c)
        || ('\u{3130}'..='\u{318F}').contains(&c)
        || ('\u{A960}'..='\u{A97F}').contains(&c)
        || ('\u{D7B0}'..='\u{D7FF}').contains(&c)
        || ('\u{FFA0}'..='\u{FFDC}').contains(&c)
}

pub fn is_latin_alphabetic(c: char) -> bool {
    c.is_ascii_alphabetic()
        || (('\u{00C0}'..='\u{024F}').contains(&c) && c.is_alphabetic())
        || ('\u{1E00}'..='\u{1EFF}').contains(&c)
        || ('\u{2C60}'..='\u{2C7F}').contains(&c)
        || ('\u{A720}'..='\u{A7FF}').contains(&c)
        || ('\u{FF21}'..='\u{FF3A}').contains(&c)
        || ('\u{FF41}'..='\u{FF5A}').contains(&c)
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn script_may_match_language(text: &str, lang_code: &str) -> bool {
    let Some(info) = find_language(lang_code) else {
        return true;
    };

    match info.script_group {
        ScriptGroup::Japanese => text
            .chars()
            .any(|c| is_japanese_kana_char(c) || is_cjk_ideograph_char(c)),
        ScriptGroup::Cjk => text.chars().any(is_cjk_ideograph_char),
        ScriptGroup::Hangul => text
            .chars()
            .any(|c| is_hangul_char(c) || is_cjk_ideograph_char(c)),
        ScriptGroup::Latin => text.chars().any(is_latin_alphabetic),
        ScriptGroup::Cyrillic => text.chars().any(|c| {
            ('\u{0400}'..='\u{052F}').contains(&c)
                || ('\u{2DE0}'..='\u{2DFF}').contains(&c)
                || ('\u{A640}'..='\u{A69F}').contains(&c)
        }),
        ScriptGroup::Arabic => text.chars().any(|c| {
            ('\u{0600}'..='\u{06FF}').contains(&c)
                || ('\u{0750}'..='\u{077F}').contains(&c)
                || ('\u{08A0}'..='\u{08FF}').contains(&c)
                || ('\u{FB50}'..='\u{FDFF}').contains(&c)
                || ('\u{FE70}'..='\u{FEFF}').contains(&c)
        }),
        ScriptGroup::Devanagari => text
            .chars()
            .any(|c| ('\u{0900}'..='\u{097F}').contains(&c) || ('\u{A8E0}'..='\u{A8FF}').contains(&c)),
        ScriptGroup::Bengali => text.chars().any(|c| ('\u{0980}'..='\u{09FF}').contains(&c)),
        ScriptGroup::Gurmukhi => text.chars().any(|c| ('\u{0A00}'..='\u{0A7F}').contains(&c)),
        ScriptGroup::Gujarati => text.chars().any(|c| ('\u{0A80}'..='\u{0AFF}').contains(&c)),
        ScriptGroup::Oriya => text.chars().any(|c| ('\u{0B00}'..='\u{0B7F}').contains(&c)),
        ScriptGroup::Tamil => text.chars().any(|c| ('\u{0B80}'..='\u{0BFF}').contains(&c)),
        ScriptGroup::Telugu => text.chars().any(|c| ('\u{0C00}'..='\u{0C7F}').contains(&c)),
        ScriptGroup::Kannada => text.chars().any(|c| ('\u{0C80}'..='\u{0CFF}').contains(&c)),
        ScriptGroup::Malayalam => text.chars().any(|c| ('\u{0D00}'..='\u{0D7F}').contains(&c)),
        ScriptGroup::Sinhala => text.chars().any(|c| ('\u{0D80}'..='\u{0DFF}').contains(&c)),
        ScriptGroup::Thai => text.chars().any(|c| ('\u{0E00}'..='\u{0E7F}').contains(&c)),
        ScriptGroup::Lao => text.chars().any(|c| ('\u{0E80}'..='\u{0EFF}').contains(&c)),
        ScriptGroup::Khmer => text
            .chars()
            .any(|c| ('\u{1780}'..='\u{17FF}').contains(&c) || ('\u{19E0}'..='\u{19FF}').contains(&c)),
        ScriptGroup::Myanmar => text
            .chars()
            .any(|c| ('\u{1000}'..='\u{109F}').contains(&c) || ('\u{AA60}'..='\u{AA7F}').contains(&c)),
        ScriptGroup::Tibetan => text.chars().any(|c| ('\u{0F00}'..='\u{0FFF}').contains(&c)),
        ScriptGroup::Georgian => text.chars().any(|c| {
            ('\u{10A0}'..='\u{10FF}').contains(&c)
                || ('\u{1C90}'..='\u{1CBF}').contains(&c)
                || ('\u{2D00}'..='\u{2D2F}').contains(&c)
        }),
        ScriptGroup::Armenian => text
            .chars()
            .any(|c| ('\u{0530}'..='\u{058F}').contains(&c) || ('\u{FB13}'..='\u{FB17}').contains(&c)),
        ScriptGroup::Hebrew => text
            .chars()
            .any(|c| ('\u{0590}'..='\u{05FF}').contains(&c) || ('\u{FB1D}'..='\u{FB4F}').contains(&c)),
        ScriptGroup::Greek => text
            .chars()
            .any(|c| ('\u{0370}'..='\u{03FF}').contains(&c) || ('\u{1F00}'..='\u{1FFF}').contains(&c)),
        ScriptGroup::Ethiopic => text.chars().any(|c| {
            ('\u{1200}'..='\u{139F}').contains(&c) || ('\u{2D80}'..='\u{2DDF}').contains(&c)
        }),
        ScriptGroup::Thaana => text.chars().any(|c| ('\u{0780}'..='\u{07BF}').contains(&c)),
        ScriptGroup::Inuktitut => text
            .chars()
            .any(|c| ('\u{1400}'..='\u{167F}').contains(&c) || ('\u{18B0}'..='\u{18F5}').contains(&c)),
        ScriptGroup::MongolianTrad => text.chars().any(|c| ('\u{1800}'..='\u{18AF}').contains(&c)),
        ScriptGroup::Other => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn catalog_integrity_no_klingon_unique_codes_and_pure_hiragana_50on_sort() {
        assert!(
            SUPPORTED_LANGUAGES.len() >= 115,
            "Expected >= 115 languages, got {}",
            SUPPORTED_LANGUAGES.len()
        );

        let mut seen_lower = HashSet::with_capacity(SUPPORTED_LANGUAGES.len());
        for info in SUPPORTED_LANGUAGES {
            assert!(!info.code.trim().is_empty());
            assert!(!info.name_ja.trim().is_empty());
            assert!(!info.name_en.trim().is_empty());
            assert!(!info.sort_key_ja.is_empty());

            // Exclude fictional Klingon codes
            assert!(
                !info.code.to_ascii_lowercase().starts_with("tlh"),
                "Fictional Klingon code must not appear in catalog: {}",
                info.code
            );

            // Case-insensitive uniqueness
            assert!(
                seen_lower.insert(info.code.to_ascii_lowercase()),
                "Duplicate language code in SUPPORTED_LANGUAGES: {}",
                info.code
            );

            // Pure Hiragana (+ prolonged sound mark 'ー') with zero Katakana or Kanji
            for ch in info.sort_key_ja.chars() {
                let valid = ('\u{3041}'..='\u{3096}').contains(&ch) || ch == '\u{30FC}';
                assert!(
                    valid,
                    "sort_key_ja for {} ({:?}) contains non-Hiragana char {:?} (U+{:04X})",
                    info.code, info.sort_key_ja, ch, ch as u32
                );
            }
        }

        // All 10 default priority languages exist with canonical case
        for p in DEFAULT_PRIORITY_LANGS {
            assert_eq!(canonical_lang_code(p), Some(p));
        }

        // Verify true 50-on sort ordering across all languages when priority_langs is empty
        let (prio, rem) = build_source_dropdown_groups(&[], "ja");
        assert!(prio.is_empty());
        assert_eq!(rem.len(), SUPPORTED_LANGUAGES.len());

        let pos_of = |ja_name: &str| -> usize {
            rem.iter()
                .position(|l| l.name_ja == ja_name)
                .unwrap_or_else(|| panic!("Missing {ja_name} in sorted catalog"))
        };
        let ordered_samples = [
            "アイスランド語",
            "英語",
            "韓国語",
            "スペイン語",
            "中国語 (簡体字)",
            "日本語",
            "ロシア語",
        ];
        for pair in ordered_samples.windows(2) {
            assert!(
                pos_of(pair[0]) < pos_of(pair[1]),
                "Expected 50-on order {:?} < {:?}, got indices {} vs {}",
                pair[0],
                pair[1],
                pos_of(pair[0]),
                pos_of(pair[1])
            );
        }
    }

    #[test]
    fn source_and_target_dropdown_groups_deduplicate_and_exclude_top_ui_lang() {
        let prio_list: Vec<String> = DEFAULT_PRIORITY_LANGS
            .iter()
            .map(|s| (*s).to_string())
            .collect();

        // Source dropdown preserves exact priority order
        let (src_prio, src_rem) = build_source_dropdown_groups(&prio_list, "ja");
        assert_eq!(src_prio.len(), 10);
        assert_eq!(src_prio[0].code, "en");
        assert_eq!(src_prio[1].code, "ja");
        assert_eq!(src_prio.len() + src_rem.len(), SUPPORTED_LANGUAGES.len());

        // Target dropdown with ui_lang = "ja" pins "ja" at top and skips "ja" from priority & remaining
        let (top_ja, tgt_prio_ja, tgt_rem_ja) = build_target_dropdown_groups("ja", &prio_list);
        assert_eq!(top_ja.code, "ja");
        assert_eq!(tgt_prio_ja.len(), 9);
        assert!(!tgt_prio_ja.iter().any(|l| l.code == "ja"));
        assert!(!tgt_rem_ja.iter().any(|l| l.code == "ja"));
        assert_eq!(
            1 + tgt_prio_ja.len() + tgt_rem_ja.len(),
            SUPPORTED_LANGUAGES.len()
        );

        // Target dropdown with ui_lang = "en" pins "en" at top, skips "en", and sorts remaining A-Z in English
        let (top_en, tgt_prio_en, tgt_rem_en) = build_target_dropdown_groups("en", &prio_list);
        assert_eq!(top_en.code, "en");
        assert_eq!(tgt_prio_en.len(), 9);
        assert!(!tgt_prio_en.iter().any(|l| l.code == "en"));
        assert!(!tgt_rem_en.iter().any(|l| l.code == "en"));
        for pair in tgt_rem_en.windows(2) {
            assert!(
                pair[0].name_en.to_ascii_lowercase() <= pair[1].name_en.to_ascii_lowercase(),
                "English A-Z order violated: {} vs {}",
                pair[0].name_en,
                pair[1].name_en
            );
        }

        // Empty priority list yields empty priority_group and full remaining_group (minus top_ui_lang)
        let (top_empty, prio_empty, rem_empty) = build_target_dropdown_groups("ja", &[]);
        assert_eq!(top_empty.code, "ja");
        assert!(prio_empty.is_empty());
        assert_eq!(1 + rem_empty.len(), SUPPORTED_LANGUAGES.len());
    }

    #[test]
    fn alias_normalization_display_names_and_script_matching() {
        assert_eq!(canonical_lang_code("zh-CN"), Some("zh-Hans"));
        assert_eq!(canonical_lang_code("zh"), Some("zh-Hans"));
        assert_eq!(canonical_lang_code("zh-TW"), Some("zh-Hant"));
        assert_eq!(canonical_lang_code("zh-HK"), Some("zh-Hant"));
        assert_eq!(canonical_lang_code("iw"), Some("he"));
        assert_eq!(canonical_lang_code("in"), Some("id"));
        assert_eq!(canonical_lang_code("no"), Some("nb"));
        assert_eq!(canonical_lang_code("ZH-HANS"), Some("zh-Hans"));
        assert_eq!(canonical_lang_code("auto"), None);
        assert_eq!(canonical_source_code("AUTO"), Some("auto"));
        assert_eq!(canonical_source_code("zh-CN"), Some("zh-Hans"));

        assert_eq!(language_display_name("auto", "ja"), "自動");
        assert_eq!(language_display_name("auto", "en"), "Auto Detect");
        assert_eq!(language_display_name("en", "ja"), "英語");
        assert_eq!(language_display_name("en", "en"), "English");
        assert_eq!(language_display_name("ja", "ja"), "日本語");
        assert_eq!(language_display_name("ja", "en"), "Japanese");

        // Script matching checks
        assert!(script_may_match_language("手紙", "ja"));
        assert!(script_may_match_language("手紙", "zh-Hans"));
        assert!(!script_may_match_language("Thank you.", "ja"));
        assert!(script_may_match_language("Thank you.", "en"));
        assert!(script_may_match_language("Café résumé", "fr"));
        assert!(script_may_match_language("Привет", "ru"));
        assert!(!script_may_match_language("Привет", "en"));
        assert!(script_may_match_language("안녕하세요", "ko"));
        assert!(!script_may_match_language("안녕하세요", "ja"));
        assert!(script_may_match_language("مرحبا", "ar"));
        assert!(script_may_match_language("שלום", "he"));
        assert!(script_may_match_language("Καλημέρα", "el"));
        assert!(script_may_match_language("नमस्ते", "hi"));
        assert!(script_may_match_language("สวัสดี", "th"));
    }

    #[test]
    fn matches_language_search_supports_code_english_japanese_and_kana_readings() {
        let en = find_language("en").expect("en exists");
        let sv = find_language("sv").expect("sv exists");
        let ko = find_language("ko").expect("ko exists");
        let zh_hant = find_language("zh-Hant").expect("zh-Hant exists");

        // Empty and whitespace queries match all supported languages
        for blank in ["", "   ", "\t\n "] {
            assert!(
                SUPPORTED_LANGUAGES
                    .iter()
                    .all(|info| matches_language_search(info, blank)),
                "Blank query {blank:?} must match every language"
            );
        }

        // BCP-47 code matching (case-insensitive, trimmed)
        assert!(matches_language_search(sv, "sv"));
        assert!(matches_language_search(sv, "  SV "));
        assert!(matches_language_search(zh_hant, "ZH-HANT"));
        assert!(!matches_language_search(en, "zh-hant"));

        // English name matching (case-insensitive)
        assert!(matches_language_search(sv, "swed"));
        assert!(matches_language_search(sv, "SWEDISH"));
        assert!(matches_language_search(zh_hant, "traditional"));

        // Japanese Kanji / Katakana name matching
        assert!(matches_language_search(en, "英語"));
        assert!(matches_language_search(sv, "スウェ"));
        assert!(matches_language_search(zh_hant, "繁体字"));

        // Hiragana reading & Katakana-to-Hiragana normalized reading matching
        assert!(matches_language_search(en, "えいご"));
        assert!(matches_language_search(en, "エイゴ"));
        assert!(matches_language_search(sv, "すうぇーでん"));
        assert!(matches_language_search(sv, "すうぇ"));
        assert!(matches_language_search(ko, "かんこく"));
        assert!(matches_language_search(ko, "カンコク"));
        assert!(matches_language_search(zh_hant, "はんたいじ"));

        // Non-matching query
        assert!(
            SUPPORTED_LANGUAGES
                .iter()
                .all(|info| !matches_language_search(info, "zzzz_nonexistent_lang"))
        );
    }

    #[test]
    fn decoupled_app_language_en_with_pinned_ja_base_target_sorts_az_and_localizes_names() {
        let prio_list: Vec<String> = DEFAULT_PRIORITY_LANGS
            .iter()
            .map(|s| (*s).to_string())
            .collect();

        assert_eq!(language_display_name_locale("auto", UiLocale::En), "Auto Detect");
        assert_eq!(language_display_name_locale("ja", UiLocale::En), "Japanese");
        assert_eq!(language_display_name_locale("en", UiLocale::En), "English");
        assert_eq!(language_display_name_locale("auto", UiLocale::Ja), "自動");
        assert_eq!(language_display_name_locale("ja", UiLocale::Ja), "日本語");
        assert_eq!(language_display_name_locale("en", UiLocale::Ja), "英語");

        // `pinned_base_target_lang = "ja"` + `locale = UiLocale::En`:
        // pins `"ja"` as #1 target entry while sorting remaining languages A–Z in English!
        let (top_lang, prio_group, rem_group) =
            build_target_dropdown_groups_locale("ja", &prio_list, UiLocale::En);
        assert_eq!(top_lang.code, "ja");
        assert_eq!(prio_group.len(), 9);
        assert!(!prio_group.iter().any(|l| l.code == "ja"));
        assert!(!rem_group.iter().any(|l| l.code == "ja"));
        assert_eq!(
            1 + prio_group.len() + rem_group.len(),
            SUPPORTED_LANGUAGES.len()
        );
        for pair in rem_group.windows(2) {
            assert!(
                pair[0].name_en.to_ascii_lowercase() <= pair[1].name_en.to_ascii_lowercase(),
                "Expected A-Z English collation under UiLocale::En, got {} before {}",
                pair[0].name_en,
                pair[1].name_en
            );
        }

        let (_, src_rem_en) = build_source_dropdown_groups_locale(&[], UiLocale::En);
        assert_eq!(src_rem_en.len(), SUPPORTED_LANGUAGES.len());
        assert_eq!(src_rem_en.first().unwrap().name_en, "Afrikaans");
        assert_eq!(src_rem_en.last().unwrap().name_en, "Zulu");
    }

    #[test]
    fn target_dropdown_vacated_slot_inserts_ja_without_duplication_and_keeps_empty_priority_empty()
    {
        // 1. Custom `priority_langs` containing `"en"` without `"ja"` places `"ja"` (`"Japanese"`)
        //    into the exact slot vacated by `"en"`, excludes `"en"` everywhere below `top_ui_lang`,
        //    and excludes `"ja"` from `remaining_group` without duplicates.
        let custom_no_ja = vec![
            "ko".to_string(),
            "EN".to_string(),
            "en".to_string(),
            "fr".to_string(),
        ];
        let (top_custom, prio_custom, rem_custom) =
            build_target_dropdown_groups_locale("en", &custom_no_ja, UiLocale::En);
        assert_eq!(top_custom.code, "en");
        let prio_codes: Vec<&str> = prio_custom.iter().map(|l| l.code).collect();
        assert_eq!(prio_codes, vec!["ko", "ja", "fr"]);
        assert_eq!(
            language_display_name_locale(prio_custom[1].code, UiLocale::En),
            "Japanese"
        );
        assert!(!prio_custom.iter().any(|l| l.code == "en"));
        assert!(!rem_custom.iter().any(|l| l.code == "en"));
        assert!(!rem_custom.iter().any(|l| l.code == "ja"));
        assert_eq!(
            1 + prio_custom.len() + rem_custom.len(),
            SUPPORTED_LANGUAGES.len()
        );

        // 2. Explicit empty `priority_langs` (`&[]`) with `pinned_base_target_lang == "en"`
        //    must keep `priority_group` strictly empty while placing `"ja"` in `remaining_group`.
        let (top_empty, prio_empty, rem_empty) =
            build_target_dropdown_groups_locale("en", &[], UiLocale::En);
        assert_eq!(top_empty.code, "en");
        assert!(prio_empty.is_empty());
        assert!(!rem_empty.iter().any(|l| l.code == "en"));
        assert!(rem_empty.iter().any(|l| l.code == "ja" && l.name_en == "Japanese"));
        assert_eq!(1 + rem_empty.len(), SUPPORTED_LANGUAGES.len());
    }
}
