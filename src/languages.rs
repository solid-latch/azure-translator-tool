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
    pub name_zh_hans: &'static str,
    pub sort_key_zh_hans: &'static str,
    pub name_ko: &'static str,
    pub name_ru: &'static str,
    pub name_de: &'static str,
    pub name_es: &'static str,
    pub name_pt_br: &'static str,
    pub name_fr: &'static str,
    #[cfg_attr(not(test), allow(dead_code))]
    pub script_group: ScriptGroup,
}

pub const SUPPORTED_LANGUAGES: &[LanguageInfo] = &[
    LanguageInfo {
        code: "af",
        name_ja: "アフリカーンス語",
        sort_key_ja: "あふりかーんすご",
        name_en: "Afrikaans",
        name_zh_hans: "南非荷兰语",
        sort_key_zh_hans: "nanfeihelanyu",
        name_ko: "아프리칸스어",
        name_ru: "Африкаанс",
        name_de: "Afrikaans",
        name_es: "Afrikáans",
        name_pt_br: "Africâner",
        name_fr: "Afrikaans",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "am",
        name_ja: "アムハラ語",
        sort_key_ja: "あむはらご",
        name_en: "Amharic",
        name_zh_hans: "阿姆哈拉语",
        sort_key_zh_hans: "amuhalayu",
        name_ko: "암하라어",
        name_ru: "Амхарский",
        name_de: "Amharisch",
        name_es: "Amárico",
        name_pt_br: "Amárico",
        name_fr: "Amharique",
        script_group: ScriptGroup::Ethiopic,
    },
    LanguageInfo {
        code: "ar",
        name_ja: "アラビア語",
        sort_key_ja: "あらびあご",
        name_en: "Arabic",
        name_zh_hans: "阿拉伯语",
        sort_key_zh_hans: "alaboyu",
        name_ko: "아랍어",
        name_ru: "Арабский",
        name_de: "Arabisch",
        name_es: "Árabe",
        name_pt_br: "Árabe",
        name_fr: "Arabe",
        script_group: ScriptGroup::Arabic,
    },
    LanguageInfo {
        code: "as",
        name_ja: "アッサム語",
        sort_key_ja: "あっさむご",
        name_en: "Assamese",
        name_zh_hans: "阿萨姆语",
        sort_key_zh_hans: "asamuyu",
        name_ko: "아삼어",
        name_ru: "Ассамский",
        name_de: "Assamesisch",
        name_es: "Asamés",
        name_pt_br: "Assamês",
        name_fr: "Assamais",
        script_group: ScriptGroup::Bengali,
    },
    LanguageInfo {
        code: "az",
        name_ja: "アゼルバイジャン語",
        sort_key_ja: "あぜるばいじゃんご",
        name_en: "Azerbaijani",
        name_zh_hans: "阿塞拜疆语",
        sort_key_zh_hans: "asaibaijiangyu",
        name_ko: "아제르바이잔어",
        name_ru: "Азербайджанский",
        name_de: "Aserbaidschanisch",
        name_es: "Azerbaiyano",
        name_pt_br: "Azerbaijano",
        name_fr: "Azerbaïdjanais",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "ba",
        name_ja: "バシキール語",
        sort_key_ja: "ばしきーるご",
        name_en: "Bashkir",
        name_zh_hans: "巴什基尔语",
        sort_key_zh_hans: "bashijieryu",
        name_ko: "바시키르어",
        name_ru: "Башкирский",
        name_de: "Baschkirisch",
        name_es: "Baskir",
        name_pt_br: "Bashkir",
        name_fr: "Bachkir",
        script_group: ScriptGroup::Cyrillic,
    },
    LanguageInfo {
        code: "be",
        name_ja: "ベラルーシ語",
        sort_key_ja: "べらるーしご",
        name_en: "Belarusian",
        name_zh_hans: "白俄罗斯语",
        sort_key_zh_hans: "baieluosiyu",
        name_ko: "벨라루스어",
        name_ru: "Белорусский",
        name_de: "Belarussisch",
        name_es: "Bielorruso",
        name_pt_br: "Bielorrusso",
        name_fr: "Biélorusse",
        script_group: ScriptGroup::Cyrillic,
    },
    LanguageInfo {
        code: "bg",
        name_ja: "ブルガリア語",
        sort_key_ja: "ぶるがりあご",
        name_en: "Bulgarian",
        name_zh_hans: "保加利亚语",
        sort_key_zh_hans: "baojialiyayu",
        name_ko: "불가리아어",
        name_ru: "Болгарский",
        name_de: "Bulgarisch",
        name_es: "Búlgaro",
        name_pt_br: "Búlgaro",
        name_fr: "Bulgare",
        script_group: ScriptGroup::Cyrillic,
    },
    LanguageInfo {
        code: "bn",
        name_ja: "ベンガル語",
        sort_key_ja: "べんがるご",
        name_en: "Bengali",
        name_zh_hans: "孟加拉语",
        sort_key_zh_hans: "mengjialayu",
        name_ko: "벵골어",
        name_ru: "Бенгальский",
        name_de: "Bengalisch",
        name_es: "Bengalí",
        name_pt_br: "Bengali",
        name_fr: "Bengali",
        script_group: ScriptGroup::Bengali,
    },
    LanguageInfo {
        code: "bo",
        name_ja: "チベット語",
        sort_key_ja: "ちべっとご",
        name_en: "Tibetan",
        name_zh_hans: "藏语",
        sort_key_zh_hans: "zangyu",
        name_ko: "티베트어",
        name_ru: "Тибетский",
        name_de: "Tibetisch",
        name_es: "Tibetano",
        name_pt_br: "Tibetano",
        name_fr: "Tibétain",
        script_group: ScriptGroup::Tibetan,
    },
    LanguageInfo {
        code: "brx",
        name_ja: "ボド語",
        sort_key_ja: "ぼどご",
        name_en: "Bodo",
        name_zh_hans: "博多语",
        sort_key_zh_hans: "boduoyu",
        name_ko: "보도어",
        name_ru: "Бодо",
        name_de: "Bodo",
        name_es: "Bodo",
        name_pt_br: "Bodo",
        name_fr: "Bodo",
        script_group: ScriptGroup::Devanagari,
    },
    LanguageInfo {
        code: "bs",
        name_ja: "ボスニア語",
        sort_key_ja: "ぼすにあご",
        name_en: "Bosnian",
        name_zh_hans: "波斯尼亚语",
        sort_key_zh_hans: "bosiniyayu",
        name_ko: "보스니아어",
        name_ru: "Боснийский",
        name_de: "Bosnisch",
        name_es: "Bosnio",
        name_pt_br: "Bósnio",
        name_fr: "Bosniaque",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "ca",
        name_ja: "カタルーニャ語",
        sort_key_ja: "かたるーにゃご",
        name_en: "Catalan",
        name_zh_hans: "加泰罗尼亚语",
        sort_key_zh_hans: "jiatailuoniyayu",
        name_ko: "카탈로니아어",
        name_ru: "Каталанский",
        name_de: "Katalanisch",
        name_es: "Catalán",
        name_pt_br: "Catalão",
        name_fr: "Catalan",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "cs",
        name_ja: "チェコ語",
        sort_key_ja: "ちぇこご",
        name_en: "Czech",
        name_zh_hans: "捷克语",
        sort_key_zh_hans: "jiekeyu",
        name_ko: "체코어",
        name_ru: "Чешский",
        name_de: "Tschechisch",
        name_es: "Checo",
        name_pt_br: "Tcheco",
        name_fr: "Tchèque",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "cy",
        name_ja: "ウェールズ語",
        sort_key_ja: "うぇーるずご",
        name_en: "Welsh",
        name_zh_hans: "威尔士语",
        sort_key_zh_hans: "weiershiyu",
        name_ko: "웨일스어",
        name_ru: "Валлийский",
        name_de: "Walisisch",
        name_es: "Galés",
        name_pt_br: "Galês",
        name_fr: "Gallois",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "da",
        name_ja: "デンマーク語",
        sort_key_ja: "でんまーくご",
        name_en: "Danish",
        name_zh_hans: "丹麦语",
        sort_key_zh_hans: "danmaiyu",
        name_ko: "덴마크어",
        name_ru: "Датский",
        name_de: "Dänisch",
        name_es: "Danés",
        name_pt_br: "Dinamarquês",
        name_fr: "Danois",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "de",
        name_ja: "ドイツ語",
        sort_key_ja: "どいつご",
        name_en: "German",
        name_zh_hans: "德语",
        sort_key_zh_hans: "deyu",
        name_ko: "독일어",
        name_ru: "Немецкий",
        name_de: "Deutsch",
        name_es: "Alemán",
        name_pt_br: "Alemão",
        name_fr: "Allemand",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "doi",
        name_ja: "ドーグリー語",
        sort_key_ja: "どーぐりーご",
        name_en: "Dogri",
        name_zh_hans: "多格拉语",
        sort_key_zh_hans: "duogelayu",
        name_ko: "도그리어",
        name_ru: "Догри",
        name_de: "Dogri",
        name_es: "Dogri",
        name_pt_br: "Dogri",
        name_fr: "Dogri",
        script_group: ScriptGroup::Devanagari,
    },
    LanguageInfo {
        code: "dsb",
        name_ja: "低ソルブ語",
        sort_key_ja: "ていそるぶご",
        name_en: "Lower Sorbian",
        name_zh_hans: "下索布语",
        sort_key_zh_hans: "xiasuobuyu",
        name_ko: "저지 소르비아어",
        name_ru: "Нижнелужицкий",
        name_de: "Niedersorbisch",
        name_es: "Bajo sorabo",
        name_pt_br: "Baixo sorábio",
        name_fr: "Bas-sorabe",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "dv",
        name_ja: "ディベヒ語",
        sort_key_ja: "でぃべひご",
        name_en: "Divehi",
        name_zh_hans: "迪维希语",
        sort_key_zh_hans: "diweixiyu",
        name_ko: "디베히어",
        name_ru: "Дивехи",
        name_de: "Divehi",
        name_es: "Divehi",
        name_pt_br: "Divehi",
        name_fr: "Maldivien",
        script_group: ScriptGroup::Thaana,
    },
    LanguageInfo {
        code: "el",
        name_ja: "ギリシャ語",
        sort_key_ja: "ぎりしゃご",
        name_en: "Greek",
        name_zh_hans: "希腊语",
        sort_key_zh_hans: "xilayu",
        name_ko: "그리스어",
        name_ru: "Греческий",
        name_de: "Griechisch",
        name_es: "Griego",
        name_pt_br: "Grego",
        name_fr: "Grec",
        script_group: ScriptGroup::Greek,
    },
    LanguageInfo {
        code: "en",
        name_ja: "英語",
        sort_key_ja: "えいご",
        name_en: "English",
        name_zh_hans: "英语",
        sort_key_zh_hans: "yingyu",
        name_ko: "영어",
        name_ru: "Английский",
        name_de: "Englisch",
        name_es: "Inglés",
        name_pt_br: "Inglês",
        name_fr: "Anglais",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "es",
        name_ja: "スペイン語",
        sort_key_ja: "すぺいんご",
        name_en: "Spanish",
        name_zh_hans: "西班牙语",
        sort_key_zh_hans: "xibanyayu",
        name_ko: "스페인어",
        name_ru: "Испанский",
        name_de: "Spanisch",
        name_es: "Español",
        name_pt_br: "Espanhol",
        name_fr: "Espagnol",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "et",
        name_ja: "エストニア語",
        sort_key_ja: "えすとにあご",
        name_en: "Estonian",
        name_zh_hans: "爱沙尼亚语",
        sort_key_zh_hans: "aishaniyayu",
        name_ko: "에스토니아어",
        name_ru: "Эстонский",
        name_de: "Estnisch",
        name_es: "Estonio",
        name_pt_br: "Estoniano",
        name_fr: "Estonien",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "eu",
        name_ja: "バスク語",
        sort_key_ja: "ばすくご",
        name_en: "Basque",
        name_zh_hans: "巴斯克语",
        sort_key_zh_hans: "basikeyu",
        name_ko: "바스크어",
        name_ru: "Баскский",
        name_de: "Baskisch",
        name_es: "Euskera",
        name_pt_br: "Basco",
        name_fr: "Basque",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "fa",
        name_ja: "ペルシア語",
        sort_key_ja: "ぺるしあご",
        name_en: "Persian",
        name_zh_hans: "波斯语",
        sort_key_zh_hans: "bosiyu",
        name_ko: "페르시아어",
        name_ru: "Персидский",
        name_de: "Persisch",
        name_es: "Persa",
        name_pt_br: "Persa",
        name_fr: "Persan",
        script_group: ScriptGroup::Arabic,
    },
    LanguageInfo {
        code: "fi",
        name_ja: "フィンランド語",
        sort_key_ja: "ふぃんらんどご",
        name_en: "Finnish",
        name_zh_hans: "芬兰语",
        sort_key_zh_hans: "fenlanyu",
        name_ko: "핀란드어",
        name_ru: "Финский",
        name_de: "Finnisch",
        name_es: "Finés",
        name_pt_br: "Finlandês",
        name_fr: "Finnois",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "fil",
        name_ja: "フィリピノ語",
        sort_key_ja: "ふぃりぴのご",
        name_en: "Filipino",
        name_zh_hans: "菲律宾语",
        sort_key_zh_hans: "feilubinyu",
        name_ko: "필리핀어",
        name_ru: "Филиппинский",
        name_de: "Filipino",
        name_es: "Filipino",
        name_pt_br: "Filipino",
        name_fr: "Filipino",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "fj",
        name_ja: "フィジー語",
        sort_key_ja: "ふぃじーご",
        name_en: "Fijian",
        name_zh_hans: "斐济语",
        sort_key_zh_hans: "feijiyu",
        name_ko: "피지어",
        name_ru: "Фиджийский",
        name_de: "Fidschi",
        name_es: "Fiyiano",
        name_pt_br: "Fijiano",
        name_fr: "Fidjien",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "fo",
        name_ja: "フェロー語",
        sort_key_ja: "ふぇろーご",
        name_en: "Faroese",
        name_zh_hans: "法罗语",
        sort_key_zh_hans: "faluoyu",
        name_ko: "페로어",
        name_ru: "Фарерский",
        name_de: "Färöisch",
        name_es: "Feroés",
        name_pt_br: "Feroês",
        name_fr: "Féroïen",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "fr",
        name_ja: "フランス語",
        sort_key_ja: "ふらんすご",
        name_en: "French",
        name_zh_hans: "法语",
        sort_key_zh_hans: "fayu",
        name_ko: "프랑스어",
        name_ru: "Французский",
        name_de: "Französisch",
        name_es: "Francés",
        name_pt_br: "Francês",
        name_fr: "Français",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "fr-ca",
        name_ja: "フランス語 (カナダ)",
        sort_key_ja: "ふらんすごかなだ",
        name_en: "French (Canada)",
        name_zh_hans: "法语 (加拿大)",
        sort_key_zh_hans: "fayujianada",
        name_ko: "프랑스어 (캐나다)",
        name_ru: "Французский (Канада)",
        name_de: "Französisch (Kanada)",
        name_es: "Francés (Canadá)",
        name_pt_br: "Francês (Canadá)",
        name_fr: "Français (Canada)",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "ga",
        name_ja: "アイルランド語",
        sort_key_ja: "あいるらんどご",
        name_en: "Irish",
        name_zh_hans: "爱尔兰语",
        sort_key_zh_hans: "aierlanyu",
        name_ko: "아일랜드어",
        name_ru: "Ирландский",
        name_de: "Irisch",
        name_es: "Irlandés",
        name_pt_br: "Irlandês",
        name_fr: "Irlandais",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "gl",
        name_ja: "ガリシア語",
        sort_key_ja: "がりしあご",
        name_en: "Galician",
        name_zh_hans: "加利西亚语",
        sort_key_zh_hans: "jialixiyayu",
        name_ko: "갈리시아어",
        name_ru: "Галисийский",
        name_de: "Galicisch",
        name_es: "Gallego",
        name_pt_br: "Galego",
        name_fr: "Galicien",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "gom",
        name_ja: "コンカニ語",
        sort_key_ja: "こんかにご",
        name_en: "Konkani",
        name_zh_hans: "孔卡尼语",
        sort_key_zh_hans: "kongkaniyu",
        name_ko: "콩카니어",
        name_ru: "Конкани",
        name_de: "Konkani",
        name_es: "Konkaní",
        name_pt_br: "Concani",
        name_fr: "Konkani",
        script_group: ScriptGroup::Devanagari,
    },
    LanguageInfo {
        code: "gu",
        name_ja: "グジャラート語",
        sort_key_ja: "ぐじゃらーとご",
        name_en: "Gujarati",
        name_zh_hans: "古吉拉特语",
        sort_key_zh_hans: "gujilateyu",
        name_ko: "구자라트어",
        name_ru: "Гуджарати",
        name_de: "Gujarati",
        name_es: "Guyaratí",
        name_pt_br: "Guzerate",
        name_fr: "Gujarati",
        script_group: ScriptGroup::Gujarati,
    },
    LanguageInfo {
        code: "ha",
        name_ja: "ハウサ語",
        sort_key_ja: "はうさご",
        name_en: "Hausa",
        name_zh_hans: "豪萨语",
        sort_key_zh_hans: "haosayu",
        name_ko: "하우사어",
        name_ru: "Хауса",
        name_de: "Hausa",
        name_es: "Hausa",
        name_pt_br: "Hauçá",
        name_fr: "Haoussa",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "he",
        name_ja: "ヘブライ語",
        sort_key_ja: "へぶらいご",
        name_en: "Hebrew",
        name_zh_hans: "希伯来语",
        sort_key_zh_hans: "xibolaiyu",
        name_ko: "히브리어",
        name_ru: "Иврит",
        name_de: "Hebräisch",
        name_es: "Hebreo",
        name_pt_br: "Hebraico",
        name_fr: "Hébreu",
        script_group: ScriptGroup::Hebrew,
    },
    LanguageInfo {
        code: "hi",
        name_ja: "ヒンディー語",
        sort_key_ja: "ひんでぃーご",
        name_en: "Hindi",
        name_zh_hans: "印地语",
        sort_key_zh_hans: "yindiyu",
        name_ko: "힌디어",
        name_ru: "Хинди",
        name_de: "Hindi",
        name_es: "Hindi",
        name_pt_br: "Híndi",
        name_fr: "Hindi",
        script_group: ScriptGroup::Devanagari,
    },
    LanguageInfo {
        code: "hr",
        name_ja: "クロアチア語",
        sort_key_ja: "くろあちあご",
        name_en: "Croatian",
        name_zh_hans: "克罗地亚语",
        sort_key_zh_hans: "keluodiyayu",
        name_ko: "크로아티아어",
        name_ru: "Хорватский",
        name_de: "Kroatisch",
        name_es: "Croata",
        name_pt_br: "Croata",
        name_fr: "Croate",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "hsb",
        name_ja: "高ソルブ語",
        sort_key_ja: "こうそるぶご",
        name_en: "Upper Sorbian",
        name_zh_hans: "上索布语",
        sort_key_zh_hans: "shangsuobuyu",
        name_ko: "고지 소르비아어",
        name_ru: "Верхнелужицкий",
        name_de: "Obersorbisch",
        name_es: "Alto sorabo",
        name_pt_br: "Alto sorábio",
        name_fr: "Haut-sorabe",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "ht",
        name_ja: "ハイチ・クレオール語",
        sort_key_ja: "はいちくれおーるご",
        name_en: "Haitian Creole",
        name_zh_hans: "海地克里奥尔语",
        sort_key_zh_hans: "haidikeliaoeryu",
        name_ko: "아이티 크리올어",
        name_ru: "Гаитянский креольский",
        name_de: "Haitianisches Kreolisch",
        name_es: "Criollo haitiano",
        name_pt_br: "Crioulo haitiano",
        name_fr: "Créole haïtien",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "hu",
        name_ja: "ハンガリー語",
        sort_key_ja: "はんがりーご",
        name_en: "Hungarian",
        name_zh_hans: "匈牙利语",
        sort_key_zh_hans: "xiongyaliyu",
        name_ko: "헝가리어",
        name_ru: "Венгерский",
        name_de: "Ungarisch",
        name_es: "Húngaro",
        name_pt_br: "Húngaro",
        name_fr: "Hongrois",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "hy",
        name_ja: "アルメニア語",
        sort_key_ja: "あるめにあご",
        name_en: "Armenian",
        name_zh_hans: "亚美尼亚语",
        sort_key_zh_hans: "yameiniyayu",
        name_ko: "아르메니아어",
        name_ru: "Армянский",
        name_de: "Armenisch",
        name_es: "Armenio",
        name_pt_br: "Armênio",
        name_fr: "Arménien",
        script_group: ScriptGroup::Armenian,
    },
    LanguageInfo {
        code: "id",
        name_ja: "インドネシア語",
        sort_key_ja: "いんどねしあご",
        name_en: "Indonesian",
        name_zh_hans: "印度尼西亚语",
        sort_key_zh_hans: "yindunixiyayu",
        name_ko: "인도네시아어",
        name_ru: "Индонезийский",
        name_de: "Indonesisch",
        name_es: "Indonesio",
        name_pt_br: "Indonésio",
        name_fr: "Indonésien",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "ig",
        name_ja: "イボ語",
        sort_key_ja: "いぼご",
        name_en: "Igbo",
        name_zh_hans: "伊博语",
        sort_key_zh_hans: "yiboyu",
        name_ko: "이그보어",
        name_ru: "Игбо",
        name_de: "Igbo",
        name_es: "Igbo",
        name_pt_br: "Igbo",
        name_fr: "Igbo",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "ikt",
        name_ja: "イヌイナクトゥン語",
        sort_key_ja: "いぬいなくとぅんご",
        name_en: "Inuinnaqtun",
        name_zh_hans: "伊努伊纳克顿语",
        sort_key_zh_hans: "yinuyinakedunyu",
        name_ko: "이누이나크툰어",
        name_ru: "Инуиннактун",
        name_de: "Inuinnaqtun",
        name_es: "Inuinnaqtun",
        name_pt_br: "Inuinnaqtun",
        name_fr: "Inuinnaqtun",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "is",
        name_ja: "アイスランド語",
        sort_key_ja: "あいすらんどご",
        name_en: "Icelandic",
        name_zh_hans: "冰岛语",
        sort_key_zh_hans: "bingdaoyu",
        name_ko: "아이슬란드어",
        name_ru: "Исландский",
        name_de: "Isländisch",
        name_es: "Islandés",
        name_pt_br: "Islandês",
        name_fr: "Islandais",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "it",
        name_ja: "イタリア語",
        sort_key_ja: "いたりあご",
        name_en: "Italian",
        name_zh_hans: "意大利语",
        sort_key_zh_hans: "yidaliyu",
        name_ko: "이탈리아어",
        name_ru: "Итальянский",
        name_de: "Italienisch",
        name_es: "Italiano",
        name_pt_br: "Italiano",
        name_fr: "Italien",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "iu",
        name_ja: "イヌクティトゥット語",
        sort_key_ja: "いぬくてぃとぅっとご",
        name_en: "Inuktitut",
        name_zh_hans: "因纽特语",
        sort_key_zh_hans: "yinniuteyu",
        name_ko: "이누크티투트어",
        name_ru: "Инуктитут",
        name_de: "Inuktitut",
        name_es: "Inuktitut",
        name_pt_br: "Inuktitut",
        name_fr: "Inuktitut",
        script_group: ScriptGroup::Inuktitut,
    },
    LanguageInfo {
        code: "iu-Latn",
        name_ja: "イヌクティトゥット語 (ラテン文字)",
        sort_key_ja: "いぬくてぃとぅっとごらてんもじ",
        name_en: "Inuktitut (Latin)",
        name_zh_hans: "因纽特语 (拉丁文)",
        sort_key_zh_hans: "yinniuteyuladingwen",
        name_ko: "이누크티투트어 (라틴 문자)",
        name_ru: "Инуктитут (латиница)",
        name_de: "Inuktitut (Lateinisch)",
        name_es: "Inuktitut (latino)",
        name_pt_br: "Inuktitut (latino)",
        name_fr: "Inuktitut (latin)",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "ja",
        name_ja: "日本語",
        sort_key_ja: "にほんご",
        name_en: "Japanese",
        name_zh_hans: "日语",
        sort_key_zh_hans: "riyu",
        name_ko: "일본어",
        name_ru: "Японский",
        name_de: "Japanisch",
        name_es: "Japonés",
        name_pt_br: "Japonês",
        name_fr: "Japonais",
        script_group: ScriptGroup::Japanese,
    },
    LanguageInfo {
        code: "ka",
        name_ja: "ジョージア語",
        sort_key_ja: "じょーじあご",
        name_en: "Georgian",
        name_zh_hans: "格鲁吉亚语",
        sort_key_zh_hans: "gelujiyayu",
        name_ko: "조지아어",
        name_ru: "Грузинский",
        name_de: "Georgisch",
        name_es: "Georgiano",
        name_pt_br: "Georgiano",
        name_fr: "Géorgien",
        script_group: ScriptGroup::Georgian,
    },
    LanguageInfo {
        code: "kk",
        name_ja: "カザフ語",
        sort_key_ja: "かざふご",
        name_en: "Kazakh",
        name_zh_hans: "哈萨克语",
        sort_key_zh_hans: "hasakeyu",
        name_ko: "카자흐어",
        name_ru: "Казахский",
        name_de: "Kasachisch",
        name_es: "Kazajo",
        name_pt_br: "Cazaque",
        name_fr: "Kazakh",
        script_group: ScriptGroup::Cyrillic,
    },
    LanguageInfo {
        code: "km",
        name_ja: "クメール語",
        sort_key_ja: "くめーるご",
        name_en: "Khmer",
        name_zh_hans: "高棉语",
        sort_key_zh_hans: "gaomianyu",
        name_ko: "크메르어",
        name_ru: "Кхмерский",
        name_de: "Khmer",
        name_es: "Jemer",
        name_pt_br: "Khmer",
        name_fr: "Khmer",
        script_group: ScriptGroup::Khmer,
    },
    LanguageInfo {
        code: "kmr",
        name_ja: "クルド語 (北部)",
        sort_key_ja: "くるどごほくぶ",
        name_en: "Kurdish (Northern)",
        name_zh_hans: "库尔德语 (北部)",
        sort_key_zh_hans: "kuerdeyubeibu",
        name_ko: "쿠르드어 (북부)",
        name_ru: "Курдский (северный)",
        name_de: "Kurdisch (Nord)",
        name_es: "Kurdo (septentrional)",
        name_pt_br: "Curdo (setentrional)",
        name_fr: "Kurde (septentrional)",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "kn",
        name_ja: "カンナダ語",
        sort_key_ja: "かんなだご",
        name_en: "Kannada",
        name_zh_hans: "卡纳达语",
        sort_key_zh_hans: "kanadayu",
        name_ko: "칸나다어",
        name_ru: "Каннада",
        name_de: "Kannada",
        name_es: "Canarés",
        name_pt_br: "Canarês",
        name_fr: "Kannada",
        script_group: ScriptGroup::Kannada,
    },
    LanguageInfo {
        code: "ko",
        name_ja: "韓国語",
        sort_key_ja: "かんこくご",
        name_en: "Korean",
        name_zh_hans: "韩语",
        sort_key_zh_hans: "hanyu",
        name_ko: "한국어",
        name_ru: "Корейский",
        name_de: "Koreanisch",
        name_es: "Coreano",
        name_pt_br: "Coreano",
        name_fr: "Coréen",
        script_group: ScriptGroup::Hangul,
    },
    LanguageInfo {
        code: "ks",
        name_ja: "カシミール語",
        sort_key_ja: "かしみーるご",
        name_en: "Kashmiri",
        name_zh_hans: "克什米尔语",
        sort_key_zh_hans: "keshimieryu",
        name_ko: "카슈미르어",
        name_ru: "Кашмири",
        name_de: "Kaschmirisch",
        name_es: "Cachemir",
        name_pt_br: "Caxemira",
        name_fr: "Cachemiri",
        script_group: ScriptGroup::Arabic,
    },
    LanguageInfo {
        code: "ku",
        name_ja: "クルド語 (中部)",
        sort_key_ja: "くるどごちゅうぶ",
        name_en: "Kurdish (Central)",
        name_zh_hans: "库尔德语 (中部)",
        sort_key_zh_hans: "kuerdeyuzhongbu",
        name_ko: "쿠르드어 (중부)",
        name_ru: "Курдский (центральный)",
        name_de: "Kurdisch (Zentral)",
        name_es: "Kurdo (central)",
        name_pt_br: "Curdo (central)",
        name_fr: "Kurde (central)",
        script_group: ScriptGroup::Arabic,
    },
    LanguageInfo {
        code: "ky",
        name_ja: "キルギス語",
        sort_key_ja: "きるぎすご",
        name_en: "Kyrgyz",
        name_zh_hans: "吉尔吉斯语",
        sort_key_zh_hans: "jierjisiyu",
        name_ko: "키르기스어",
        name_ru: "Киргизский",
        name_de: "Kirgisisch",
        name_es: "Kirguís",
        name_pt_br: "Quirguiz",
        name_fr: "Kirghize",
        script_group: ScriptGroup::Cyrillic,
    },
    LanguageInfo {
        code: "ln",
        name_ja: "リンガラ語",
        sort_key_ja: "りんがらご",
        name_en: "Lingala",
        name_zh_hans: "林加拉语",
        sort_key_zh_hans: "linjialayu",
        name_ko: "링갈라어",
        name_ru: "Лингала",
        name_de: "Lingala",
        name_es: "Lingala",
        name_pt_br: "Lingala",
        name_fr: "Lingala",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "lo",
        name_ja: "ラオス語",
        sort_key_ja: "らおすご",
        name_en: "Lao",
        name_zh_hans: "老挝语",
        sort_key_zh_hans: "laowoyu",
        name_ko: "라오어",
        name_ru: "Лаосский",
        name_de: "Laotisch",
        name_es: "Lao",
        name_pt_br: "Laosiano",
        name_fr: "Lao",
        script_group: ScriptGroup::Lao,
    },
    LanguageInfo {
        code: "lt",
        name_ja: "リトアニア語",
        sort_key_ja: "りとあにあご",
        name_en: "Lithuanian",
        name_zh_hans: "立陶宛语",
        sort_key_zh_hans: "litaowanyu",
        name_ko: "리투아니아어",
        name_ru: "Литовский",
        name_de: "Litauisch",
        name_es: "Lituano",
        name_pt_br: "Lituano",
        name_fr: "Lituanien",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "lug",
        name_ja: "ガンダ語",
        sort_key_ja: "がんだご",
        name_en: "Ganda",
        name_zh_hans: "卢干达语",
        sort_key_zh_hans: "lugandayu",
        name_ko: "간다어",
        name_ru: "Луганда",
        name_de: "Luganda",
        name_es: "Luganda",
        name_pt_br: "Luganda",
        name_fr: "Luganda",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "lv",
        name_ja: "ラトビア語",
        sort_key_ja: "らとびあご",
        name_en: "Latvian",
        name_zh_hans: "拉脱维亚语",
        sort_key_zh_hans: "latuoweiyayu",
        name_ko: "라트비아어",
        name_ru: "Латышский",
        name_de: "Lettisch",
        name_es: "Letón",
        name_pt_br: "Letão",
        name_fr: "Letton",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "lzh",
        name_ja: "中国語 (文言)",
        sort_key_ja: "ちゅうごくごぶんげん",
        name_en: "Chinese (Literary)",
        name_zh_hans: "中文 (文言文)",
        sort_key_zh_hans: "zhongwenwenyanwen",
        name_ko: "중국어 (고문)",
        name_ru: "Китайский (литературный)",
        name_de: "Chinesisch (Klassisch)",
        name_es: "Chino (literario)",
        name_pt_br: "Chinês (Literário)",
        name_fr: "Chinois (littéraire)",
        script_group: ScriptGroup::Cjk,
    },
    LanguageInfo {
        code: "mai",
        name_ja: "マイティリー語",
        sort_key_ja: "まいてぃりーご",
        name_en: "Maithili",
        name_zh_hans: "迈蒂利语",
        sort_key_zh_hans: "maidiliyu",
        name_ko: "마이틸리어",
        name_ru: "Майтхили",
        name_de: "Maithili",
        name_es: "Maithili",
        name_pt_br: "Maithili",
        name_fr: "Maïthili",
        script_group: ScriptGroup::Devanagari,
    },
    LanguageInfo {
        code: "mg",
        name_ja: "マダガスカル語",
        sort_key_ja: "まだがすかるご",
        name_en: "Malagasy",
        name_zh_hans: "马拉加斯语",
        sort_key_zh_hans: "malajiasiyu",
        name_ko: "말라가시어",
        name_ru: "Малагасийский",
        name_de: "Madagassisch",
        name_es: "Malgache",
        name_pt_br: "Malgaxe",
        name_fr: "Malgache",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "mi",
        name_ja: "マオリ語",
        sort_key_ja: "まおりご",
        name_en: "Maori",
        name_zh_hans: "毛利语",
        sort_key_zh_hans: "maoliyu",
        name_ko: "마오리어",
        name_ru: "Маори",
        name_de: "Maori",
        name_es: "Maorí",
        name_pt_br: "Maori",
        name_fr: "Maori",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "mk",
        name_ja: "マケドニア語",
        sort_key_ja: "まけどにあご",
        name_en: "Macedonian",
        name_zh_hans: "马其顿语",
        sort_key_zh_hans: "maqidunyu",
        name_ko: "마케도니아어",
        name_ru: "Македонский",
        name_de: "Mazedonisch",
        name_es: "Macedonio",
        name_pt_br: "Macedônio",
        name_fr: "Macédonien",
        script_group: ScriptGroup::Cyrillic,
    },
    LanguageInfo {
        code: "ml",
        name_ja: "マラヤーラム語",
        sort_key_ja: "まらやーらむご",
        name_en: "Malayalam",
        name_zh_hans: "马拉雅拉姆语",
        sort_key_zh_hans: "malayalamuyu",
        name_ko: "말라얄람어",
        name_ru: "Малаялам",
        name_de: "Malayalam",
        name_es: "Malabar",
        name_pt_br: "Malaiala",
        name_fr: "Malayalam",
        script_group: ScriptGroup::Malayalam,
    },
    LanguageInfo {
        code: "mn-Cyrl",
        name_ja: "モンゴル語 (キリル文字)",
        sort_key_ja: "もんごるごきりるもじ",
        name_en: "Mongolian (Cyrillic)",
        name_zh_hans: "蒙古语 (西里尔文)",
        sort_key_zh_hans: "mengguyuxilierwen",
        name_ko: "몽골어 (키릴 문자)",
        name_ru: "Монгольский (кириллица)",
        name_de: "Mongolisch (Kyrillisch)",
        name_es: "Mongol (cirílico)",
        name_pt_br: "Mongol (cirílico)",
        name_fr: "Mongol (cyrillique)",
        script_group: ScriptGroup::Cyrillic,
    },
    LanguageInfo {
        code: "mn-Mong",
        name_ja: "モンゴル語 (伝統文字)",
        sort_key_ja: "もんごるごでんとうもじ",
        name_en: "Mongolian (Traditional)",
        name_zh_hans: "蒙古语 (传统蒙文)",
        sort_key_zh_hans: "mengguyuchuantongmengwen",
        name_ko: "몽골어 (전통 문자)",
        name_ru: "Монгольский (традиционный)",
        name_de: "Mongolisch (Traditionell)",
        name_es: "Mongol (tradicional)",
        name_pt_br: "Mongol (tradicional)",
        name_fr: "Mongol (traditionnel)",
        script_group: ScriptGroup::MongolianTrad,
    },
    LanguageInfo {
        code: "mni-Mtei",
        name_ja: "マニプリ語",
        sort_key_ja: "まにぷりご",
        name_en: "Manipuri",
        name_zh_hans: "曼尼普尔语",
        sort_key_zh_hans: "mannipueryu",
        name_ko: "마니푸르어",
        name_ru: "Манипури",
        name_de: "Manipuri",
        name_es: "Manipurí",
        name_pt_br: "Manipuri",
        name_fr: "Manipuri",
        script_group: ScriptGroup::Other,
    },
    LanguageInfo {
        code: "mr",
        name_ja: "マラーティー語",
        sort_key_ja: "まらーてぃーご",
        name_en: "Marathi",
        name_zh_hans: "马拉地语",
        sort_key_zh_hans: "maladiyu",
        name_ko: "마라티어",
        name_ru: "Маратхи",
        name_de: "Marathi",
        name_es: "Maratí",
        name_pt_br: "Marata",
        name_fr: "Marathi",
        script_group: ScriptGroup::Devanagari,
    },
    LanguageInfo {
        code: "ms",
        name_ja: "マレー語",
        sort_key_ja: "まれーご",
        name_en: "Malay",
        name_zh_hans: "马来语",
        sort_key_zh_hans: "malaiyu",
        name_ko: "말레이어",
        name_ru: "Малайский",
        name_de: "Malaiisch",
        name_es: "Malayo",
        name_pt_br: "Malaio",
        name_fr: "Malais",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "mt",
        name_ja: "マルタ語",
        sort_key_ja: "まるたご",
        name_en: "Maltese",
        name_zh_hans: "马耳他语",
        sort_key_zh_hans: "maertayu",
        name_ko: "몰타어",
        name_ru: "Мальтийский",
        name_de: "Maltesisch",
        name_es: "Maltés",
        name_pt_br: "Maltês",
        name_fr: "Maltais",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "mww",
        name_ja: "モン語",
        sort_key_ja: "もんご",
        name_en: "Hmong Daw",
        name_zh_hans: "白苗语",
        sort_key_zh_hans: "baimiaoyu",
        name_ko: "몽어",
        name_ru: "Хмонг-дау",
        name_de: "Hmong Daw",
        name_es: "Hmong Daw",
        name_pt_br: "Hmong Daw",
        name_fr: "Hmong Daw",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "my",
        name_ja: "ミャンマー語",
        sort_key_ja: "みゃんまーご",
        name_en: "Myanmar (Burmese)",
        name_zh_hans: "缅甸语",
        sort_key_zh_hans: "miandianyu",
        name_ko: "미얀마어",
        name_ru: "Бирманский",
        name_de: "Birmanisch",
        name_es: "Birmano",
        name_pt_br: "Birmanês",
        name_fr: "Birman",
        script_group: ScriptGroup::Myanmar,
    },
    LanguageInfo {
        code: "nb",
        name_ja: "ノルウェー語",
        sort_key_ja: "のるうぇーご",
        name_en: "Norwegian",
        name_zh_hans: "挪威语",
        sort_key_zh_hans: "nuoweiyu",
        name_ko: "노르웨이어",
        name_ru: "Норвежский",
        name_de: "Norwegisch",
        name_es: "Noruego",
        name_pt_br: "Norueguês",
        name_fr: "Norvégien",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "ne",
        name_ja: "ネパール語",
        sort_key_ja: "ねぱーるご",
        name_en: "Nepali",
        name_zh_hans: "尼泊尔语",
        sort_key_zh_hans: "niboeryu",
        name_ko: "네팔어",
        name_ru: "Непальский",
        name_de: "Nepalesisch",
        name_es: "Nepalí",
        name_pt_br: "Nepalês",
        name_fr: "Népalais",
        script_group: ScriptGroup::Devanagari,
    },
    LanguageInfo {
        code: "nl",
        name_ja: "オランダ語",
        sort_key_ja: "おらんだご",
        name_en: "Dutch",
        name_zh_hans: "荷兰语",
        sort_key_zh_hans: "helanyu",
        name_ko: "네덜란드어",
        name_ru: "Нидерландский",
        name_de: "Niederländisch",
        name_es: "Neerlandés",
        name_pt_br: "Holandês",
        name_fr: "Néerlandais",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "nso",
        name_ja: "北ソト語",
        sort_key_ja: "きたそとご",
        name_en: "Sesotho sa Leboa",
        name_zh_hans: "北索托语",
        sort_key_zh_hans: "beisuotuoyu",
        name_ko: "북소토어",
        name_ru: "Северный сото",
        name_de: "Nord-Sotho",
        name_es: "Sotho septentrional",
        name_pt_br: "Soto setentrional",
        name_fr: "Sotho du Nord",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "nya",
        name_ja: "チェワ語",
        sort_key_ja: "ちぇわご",
        name_en: "Nyanja",
        name_zh_hans: "尼扬贾语",
        sort_key_zh_hans: "niyangjiayu",
        name_ko: "니얀자어",
        name_ru: "Ньянджа",
        name_de: "Nyanja",
        name_es: "Nyanja",
        name_pt_br: "Nianja",
        name_fr: "Nyanja",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "or",
        name_ja: "オリヤー語",
        sort_key_ja: "おりやーご",
        name_en: "Odia",
        name_zh_hans: "奥里亚语",
        sort_key_zh_hans: "aoliyayu",
        name_ko: "오디아어",
        name_ru: "Ория",
        name_de: "Odia",
        name_es: "Odia",
        name_pt_br: "Ória",
        name_fr: "Odia",
        script_group: ScriptGroup::Oriya,
    },
    LanguageInfo {
        code: "otq",
        name_ja: "ケレタロ・オトミ語",
        sort_key_ja: "けれたろおとみご",
        name_en: "Queretaro Otomi",
        name_zh_hans: "克雷塔罗奥托米语",
        sort_key_zh_hans: "keleitaluoaotuomiyu",
        name_ko: "케레타로 오토미어",
        name_ru: "Керетарский отоми",
        name_de: "Querétaro-Otomi",
        name_es: "Otomí queretano",
        name_pt_br: "Otomi de Querétaro",
        name_fr: "Otomi de Querétaro",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "pa",
        name_ja: "パンジャーブ語",
        sort_key_ja: "ぱんじゃーぶご",
        name_en: "Punjabi",
        name_zh_hans: "旁遮普语",
        sort_key_zh_hans: "pangzhepuyu",
        name_ko: "펀자브어",
        name_ru: "Панджаби",
        name_de: "Punjabi",
        name_es: "Panyabí",
        name_pt_br: "Panjabi",
        name_fr: "Pendjabi",
        script_group: ScriptGroup::Gurmukhi,
    },
    LanguageInfo {
        code: "pl",
        name_ja: "ポーランド語",
        sort_key_ja: "ぽーらんどご",
        name_en: "Polish",
        name_zh_hans: "波兰语",
        sort_key_zh_hans: "bolanyu",
        name_ko: "폴란드어",
        name_ru: "Польский",
        name_de: "Polnisch",
        name_es: "Polaco",
        name_pt_br: "Polonês",
        name_fr: "Polonais",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "prs",
        name_ja: "ダリー語",
        sort_key_ja: "だりーご",
        name_en: "Dari",
        name_zh_hans: "达里语",
        sort_key_zh_hans: "daliyu",
        name_ko: "다리어",
        name_ru: "Дари",
        name_de: "Dari",
        name_es: "Darí",
        name_pt_br: "Dari",
        name_fr: "Dari",
        script_group: ScriptGroup::Arabic,
    },
    LanguageInfo {
        code: "ps",
        name_ja: "パシュトー語",
        sort_key_ja: "ぱしゅとーご",
        name_en: "Pashto",
        name_zh_hans: "普什图语",
        sort_key_zh_hans: "pushituyu",
        name_ko: "파슈토어",
        name_ru: "Пушту",
        name_de: "Paschtu",
        name_es: "Pastún",
        name_pt_br: "Pashto",
        name_fr: "Pachto",
        script_group: ScriptGroup::Arabic,
    },
    LanguageInfo {
        code: "pt",
        name_ja: "ポルトガル語 (ブラジル)",
        sort_key_ja: "ぽるとがるごぶらじる",
        name_en: "Portuguese (Brazil)",
        name_zh_hans: "葡萄牙语 (巴西)",
        sort_key_zh_hans: "putaoyayubaxi",
        name_ko: "포르투갈어 (브라질)",
        name_ru: "Португальский (Бразилия)",
        name_de: "Portugiesisch (Brasilien)",
        name_es: "Portugués (Brasil)",
        name_pt_br: "Português (Brasil)",
        name_fr: "Portugais (Brésil)",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "pt-pt",
        name_ja: "ポルトガル語 (ポルトガル)",
        sort_key_ja: "ぽるとがるごぽるとがる",
        name_en: "Portuguese (Portugal)",
        name_zh_hans: "葡萄牙语 (葡萄牙)",
        sort_key_zh_hans: "putaoyayuputaoya",
        name_ko: "포르투갈어 (포르투갈)",
        name_ru: "Португальский (Португалия)",
        name_de: "Portugiesisch (Portugal)",
        name_es: "Portugués (Portugal)",
        name_pt_br: "Português (Portugal)",
        name_fr: "Portugais (Portugal)",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "ro",
        name_ja: "ルーマニア語",
        sort_key_ja: "るーまにあご",
        name_en: "Romanian",
        name_zh_hans: "罗马尼亚语",
        sort_key_zh_hans: "luomaniyayu",
        name_ko: "루마니아어",
        name_ru: "Румынский",
        name_de: "Rumänisch",
        name_es: "Rumano",
        name_pt_br: "Romeno",
        name_fr: "Roumain",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "ru",
        name_ja: "ロシア語",
        sort_key_ja: "ろしあご",
        name_en: "Russian",
        name_zh_hans: "俄语",
        sort_key_zh_hans: "eyu",
        name_ko: "러시아어",
        name_ru: "Русский",
        name_de: "Russisch",
        name_es: "Ruso",
        name_pt_br: "Russo",
        name_fr: "Russe",
        script_group: ScriptGroup::Cyrillic,
    },
    LanguageInfo {
        code: "run",
        name_ja: "ルンディ語",
        sort_key_ja: "るんでぃご",
        name_en: "Rundi",
        name_zh_hans: "隆迪语",
        sort_key_zh_hans: "longdiyu",
        name_ko: "룬디어",
        name_ru: "Рунди",
        name_de: "Rundi",
        name_es: "Kirundi",
        name_pt_br: "Rundi",
        name_fr: "Rundi",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "rw",
        name_ja: "キニヤルワンダ語",
        sort_key_ja: "きにやるわんだご",
        name_en: "Kinyarwanda",
        name_zh_hans: "卢旺达语",
        sort_key_zh_hans: "luwangdayu",
        name_ko: "키냐르완다어",
        name_ru: "Киньяруанда",
        name_de: "Kinyarwanda",
        name_es: "Kiñaruanda",
        name_pt_br: "Quiniaruanda",
        name_fr: "Kinyarwanda",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "sd",
        name_ja: "シンド語",
        sort_key_ja: "しんどご",
        name_en: "Sindhi",
        name_zh_hans: "信德语",
        sort_key_zh_hans: "xindeyu",
        name_ko: "신디어",
        name_ru: "Синдхи",
        name_de: "Sindhi",
        name_es: "Sindhi",
        name_pt_br: "Sindi",
        name_fr: "Sindhi",
        script_group: ScriptGroup::Arabic,
    },
    LanguageInfo {
        code: "si",
        name_ja: "シンハラ語",
        sort_key_ja: "しんはらご",
        name_en: "Sinhala",
        name_zh_hans: "僧伽罗语",
        sort_key_zh_hans: "sengqieluoyu",
        name_ko: "싱할라어",
        name_ru: "Сингальский",
        name_de: "Singhalesisch",
        name_es: "Cingalés",
        name_pt_br: "Cingalês",
        name_fr: "Singhalais",
        script_group: ScriptGroup::Sinhala,
    },
    LanguageInfo {
        code: "sk",
        name_ja: "スロバキア語",
        sort_key_ja: "すろばきあご",
        name_en: "Slovak",
        name_zh_hans: "斯洛伐克语",
        sort_key_zh_hans: "siluofakeyu",
        name_ko: "슬로바키아어",
        name_ru: "Словацкий",
        name_de: "Slowakisch",
        name_es: "Eslovaco",
        name_pt_br: "Eslovaco",
        name_fr: "Slovaque",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "sl",
        name_ja: "スロベニア語",
        sort_key_ja: "すろべにあご",
        name_en: "Slovenian",
        name_zh_hans: "斯洛文尼亚语",
        sort_key_zh_hans: "siluowenniyayu",
        name_ko: "슬로베니아어",
        name_ru: "Словенский",
        name_de: "Slowenisch",
        name_es: "Esloveno",
        name_pt_br: "Esloveno",
        name_fr: "Slovène",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "sm",
        name_ja: "サモア語",
        sort_key_ja: "さもあご",
        name_en: "Samoan",
        name_zh_hans: "萨摩亚语",
        sort_key_zh_hans: "samoyayu",
        name_ko: "사모아어",
        name_ru: "Самоанский",
        name_de: "Samoanisch",
        name_es: "Samoano",
        name_pt_br: "Samoano",
        name_fr: "Samoan",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "sn",
        name_ja: "ショナ語",
        sort_key_ja: "しょなご",
        name_en: "Shona",
        name_zh_hans: "绍纳语",
        sort_key_zh_hans: "shaonayu",
        name_ko: "쇼나어",
        name_ru: "Шона",
        name_de: "Shona",
        name_es: "Shona",
        name_pt_br: "Xona",
        name_fr: "Shona",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "so",
        name_ja: "ソマリ語",
        sort_key_ja: "そまりご",
        name_en: "Somali",
        name_zh_hans: "索马里语",
        sort_key_zh_hans: "suomaliyu",
        name_ko: "소말리아어",
        name_ru: "Сомалийский",
        name_de: "Somali",
        name_es: "Somalí",
        name_pt_br: "Somali",
        name_fr: "Somali",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "sq",
        name_ja: "アルバニア語",
        sort_key_ja: "あるばにあご",
        name_en: "Albanian",
        name_zh_hans: "阿尔巴尼亚语",
        sort_key_zh_hans: "aerbaniyayu",
        name_ko: "알바니아어",
        name_ru: "Албанский",
        name_de: "Albanisch",
        name_es: "Albanés",
        name_pt_br: "Albanês",
        name_fr: "Albanais",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "sr-Cyrl",
        name_ja: "セルビア語 (キリル文字)",
        sort_key_ja: "せるびあごきりるもじ",
        name_en: "Serbian (Cyrillic)",
        name_zh_hans: "塞尔维亚语 (西里尔文)",
        sort_key_zh_hans: "saierweiyayuxilierwen",
        name_ko: "세르비아어 (키릴 문자)",
        name_ru: "Сербский (кириллица)",
        name_de: "Serbisch (Kyrillisch)",
        name_es: "Serbio (cirílico)",
        name_pt_br: "Sérvio (cirílico)",
        name_fr: "Serbe (cyrillique)",
        script_group: ScriptGroup::Cyrillic,
    },
    LanguageInfo {
        code: "sr-Latn",
        name_ja: "セルビア語 (ラテン文字)",
        sort_key_ja: "せるびあごらてんもじ",
        name_en: "Serbian (Latin)",
        name_zh_hans: "塞尔维亚语 (拉丁文)",
        sort_key_zh_hans: "saierweiyayuladingwen",
        name_ko: "세르비아어 (라틴 문자)",
        name_ru: "Сербский (латиница)",
        name_de: "Serbisch (Lateinisch)",
        name_es: "Serbio (latino)",
        name_pt_br: "Sérvio (latino)",
        name_fr: "Serbe (latin)",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "st",
        name_ja: "南ソト語",
        sort_key_ja: "みなみそとご",
        name_en: "Sesotho",
        name_zh_hans: "南索托语",
        sort_key_zh_hans: "nansuotuoyu",
        name_ko: "남소토어",
        name_ru: "Южный сото",
        name_de: "Süd-Sotho",
        name_es: "Sesotho",
        name_pt_br: "Sesoto",
        name_fr: "Sotho du Sud",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "sv",
        name_ja: "スウェーデン語",
        sort_key_ja: "すうぇーでんご",
        name_en: "Swedish",
        name_zh_hans: "瑞典语",
        sort_key_zh_hans: "ruidianyu",
        name_ko: "스웨덴어",
        name_ru: "Шведский",
        name_de: "Schwedisch",
        name_es: "Sueco",
        name_pt_br: "Sueco",
        name_fr: "Suédois",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "sw",
        name_ja: "スワヒリ語",
        sort_key_ja: "すわひりご",
        name_en: "Swahili",
        name_zh_hans: "斯瓦希里语",
        sort_key_zh_hans: "siwaxiliyu",
        name_ko: "스와힐리어",
        name_ru: "Суахили",
        name_de: "Swahili",
        name_es: "Suajili",
        name_pt_br: "Suaíli",
        name_fr: "Swahili",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "ta",
        name_ja: "タミル語",
        sort_key_ja: "たみるご",
        name_en: "Tamil",
        name_zh_hans: "泰米尔语",
        sort_key_zh_hans: "taimieryu",
        name_ko: "타밀어",
        name_ru: "Тамильский",
        name_de: "Tamil",
        name_es: "Tamil",
        name_pt_br: "Tâmil",
        name_fr: "Tamoul",
        script_group: ScriptGroup::Tamil,
    },
    LanguageInfo {
        code: "te",
        name_ja: "テルグ語",
        sort_key_ja: "てるぐご",
        name_en: "Telugu",
        name_zh_hans: "泰卢固语",
        sort_key_zh_hans: "tailuguyu",
        name_ko: "텔루구어",
        name_ru: "Телугу",
        name_de: "Telugu",
        name_es: "Telugu",
        name_pt_br: "Télugo",
        name_fr: "Télougou",
        script_group: ScriptGroup::Telugu,
    },
    LanguageInfo {
        code: "th",
        name_ja: "タイ語",
        sort_key_ja: "たいご",
        name_en: "Thai",
        name_zh_hans: "泰语",
        sort_key_zh_hans: "taiyu",
        name_ko: "태국어",
        name_ru: "Тайский",
        name_de: "Thailändisch",
        name_es: "Tailandés",
        name_pt_br: "Tailandês",
        name_fr: "Thaï",
        script_group: ScriptGroup::Thai,
    },
    LanguageInfo {
        code: "ti",
        name_ja: "ティグリニャ語",
        sort_key_ja: "てぃぐりにゃご",
        name_en: "Tigrinya",
        name_zh_hans: "提格里尼亚语",
        sort_key_zh_hans: "tigeliniyayu",
        name_ko: "티그리냐어",
        name_ru: "Тигринья",
        name_de: "Tigrinya",
        name_es: "Tigriña",
        name_pt_br: "Tigrínia",
        name_fr: "Tigrigna",
        script_group: ScriptGroup::Ethiopic,
    },
    LanguageInfo {
        code: "tk",
        name_ja: "トルクメン語",
        sort_key_ja: "とるくめんご",
        name_en: "Turkmen",
        name_zh_hans: "土库曼语",
        sort_key_zh_hans: "tukumanyu",
        name_ko: "투르크멘어",
        name_ru: "Туркменский",
        name_de: "Turkmenisch",
        name_es: "Turcomano",
        name_pt_br: "Turcomeno",
        name_fr: "Turkmène",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "tn",
        name_ja: "ツワナ語",
        sort_key_ja: "つわなご",
        name_en: "Setswana",
        name_zh_hans: "茨瓦纳语",
        sort_key_zh_hans: "ciwanayu",
        name_ko: "츠와나어",
        name_ru: "Тсвана",
        name_de: "Setswana",
        name_es: "Setsuana",
        name_pt_br: "Setsuana",
        name_fr: "Tswana",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "to",
        name_ja: "トンガ語",
        sort_key_ja: "とんがご",
        name_en: "Tongan",
        name_zh_hans: "汤加语",
        sort_key_zh_hans: "tangjiayu",
        name_ko: "통가어",
        name_ru: "Тонганский",
        name_de: "Tongaisch",
        name_es: "Tongano",
        name_pt_br: "Tonganês",
        name_fr: "Tongien",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "tr",
        name_ja: "トルコ語",
        sort_key_ja: "とるこご",
        name_en: "Turkish",
        name_zh_hans: "土耳其语",
        sort_key_zh_hans: "tuerqiyu",
        name_ko: "튀르키예어",
        name_ru: "Турецкий",
        name_de: "Türkisch",
        name_es: "Turco",
        name_pt_br: "Turco",
        name_fr: "Turc",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "tt",
        name_ja: "タタール語",
        sort_key_ja: "たたーるご",
        name_en: "Tatar",
        name_zh_hans: "鞑靼语",
        sort_key_zh_hans: "dadayu",
        name_ko: "타타르어",
        name_ru: "Татарский",
        name_de: "Tatarisch",
        name_es: "Tártaro",
        name_pt_br: "Tártaro",
        name_fr: "Tatar",
        script_group: ScriptGroup::Cyrillic,
    },
    LanguageInfo {
        code: "ty",
        name_ja: "タヒチ語",
        sort_key_ja: "たひちご",
        name_en: "Tahitian",
        name_zh_hans: "塔希提语",
        sort_key_zh_hans: "taxitiyu",
        name_ko: "타히티어",
        name_ru: "Таитянский",
        name_de: "Tahitianisch",
        name_es: "Tahitiano",
        name_pt_br: "Taitiano",
        name_fr: "Tahitien",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "ug",
        name_ja: "ウイグル語",
        sort_key_ja: "ういぐるご",
        name_en: "Uyghur",
        name_zh_hans: "维吾尔语",
        sort_key_zh_hans: "weiwueryu",
        name_ko: "위구르어",
        name_ru: "Уйгурский",
        name_de: "Uigurisch",
        name_es: "Uigur",
        name_pt_br: "Uigur",
        name_fr: "Ouïghour",
        script_group: ScriptGroup::Arabic,
    },
    LanguageInfo {
        code: "uk",
        name_ja: "ウクライナ語",
        sort_key_ja: "うくらいなご",
        name_en: "Ukrainian",
        name_zh_hans: "乌克兰语",
        sort_key_zh_hans: "wukelanyu",
        name_ko: "우크라이나어",
        name_ru: "Украинский",
        name_de: "Ukrainisch",
        name_es: "Ucraniano",
        name_pt_br: "Ucraniano",
        name_fr: "Ukrainien",
        script_group: ScriptGroup::Cyrillic,
    },
    LanguageInfo {
        code: "ur",
        name_ja: "ウルドゥー語",
        sort_key_ja: "うるどぅーご",
        name_en: "Urdu",
        name_zh_hans: "乌尔都语",
        sort_key_zh_hans: "wuerduyu",
        name_ko: "우르두어",
        name_ru: "Урду",
        name_de: "Urdu",
        name_es: "Urdu",
        name_pt_br: "Urdu",
        name_fr: "Ourdou",
        script_group: ScriptGroup::Arabic,
    },
    LanguageInfo {
        code: "uz",
        name_ja: "ウズベク語",
        sort_key_ja: "うずべくご",
        name_en: "Uzbek",
        name_zh_hans: "乌兹别克语",
        sort_key_zh_hans: "wuzibiekeyu",
        name_ko: "우즈베크어",
        name_ru: "Узбекский",
        name_de: "Usbekisch",
        name_es: "Uzbeko",
        name_pt_br: "Uzbeque",
        name_fr: "Ouzbek",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "vi",
        name_ja: "ベトナム語",
        sort_key_ja: "べとなむご",
        name_en: "Vietnamese",
        name_zh_hans: "越南语",
        sort_key_zh_hans: "yuenanyu",
        name_ko: "베트남어",
        name_ru: "Вьетнамский",
        name_de: "Vietnamesisch",
        name_es: "Vietnamita",
        name_pt_br: "Vietnamita",
        name_fr: "Vietnamien",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "xh",
        name_ja: "コサ語",
        sort_key_ja: "こさご",
        name_en: "Xhosa",
        name_zh_hans: "科萨语",
        sort_key_zh_hans: "kesayu",
        name_ko: "코사어",
        name_ru: "Коса",
        name_de: "Xhosa",
        name_es: "Xhosa",
        name_pt_br: "Xhosa",
        name_fr: "Xhosa",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "yo",
        name_ja: "ヨルバ語",
        sort_key_ja: "よるばご",
        name_en: "Yoruba",
        name_zh_hans: "约鲁巴语",
        sort_key_zh_hans: "yuelubayu",
        name_ko: "요루바어",
        name_ru: "Йоруба",
        name_de: "Yoruba",
        name_es: "Yoruba",
        name_pt_br: "Iorubá",
        name_fr: "Yoruba",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "yua",
        name_ja: "ユカテコ語",
        sort_key_ja: "ゆかてこご",
        name_en: "Yucatec Maya",
        name_zh_hans: "尤卡坦玛雅语",
        sort_key_zh_hans: "youkatanmayayu",
        name_ko: "유카텍 마야어",
        name_ru: "Юкатекский майя",
        name_de: "Yukatekisches Maya",
        name_es: "Maya yucateco",
        name_pt_br: "Maia iucateque",
        name_fr: "Maya yucatèque",
        script_group: ScriptGroup::Latin,
    },
    LanguageInfo {
        code: "yue",
        name_ja: "広東語 (繁体字)",
        sort_key_ja: "かんとんごはんたいじ",
        name_en: "Cantonese (Traditional)",
        name_zh_hans: "粤语 (繁体)",
        sort_key_zh_hans: "yueyufanti",
        name_ko: "광둥어 (번체)",
        name_ru: "Кантонский (традиционный)",
        name_de: "Kantonesisch (Traditionell)",
        name_es: "Cantonés (tradicional)",
        name_pt_br: "Cantonês (Tradicional)",
        name_fr: "Cantonais (traditionnel)",
        script_group: ScriptGroup::Cjk,
    },
    LanguageInfo {
        code: "zh-Hans",
        name_ja: "中国語 (簡体字)",
        sort_key_ja: "ちゅうごくごかんたいじ",
        name_en: "Chinese Simplified",
        name_zh_hans: "中文 (简体)",
        sort_key_zh_hans: "zhongwenjianti",
        name_ko: "중국어 (간체)",
        name_ru: "Китайский (упрощённый)",
        name_de: "Chinesisch (Vereinfacht)",
        name_es: "Chino (simplificado)",
        name_pt_br: "Chinês (Simplificado)",
        name_fr: "Chinois (simplifié)",
        script_group: ScriptGroup::Cjk,
    },
    LanguageInfo {
        code: "zh-Hant",
        name_ja: "中国語 (繁体字)",
        sort_key_ja: "ちゅうごくごはんたいじ",
        name_en: "Chinese Traditional",
        name_zh_hans: "中文 (繁体)",
        sort_key_zh_hans: "zhongwenfanti",
        name_ko: "중국어 (번체)",
        name_ru: "Китайский (традиционный)",
        name_de: "Chinesisch (Traditionell)",
        name_es: "Chino (tradicional)",
        name_pt_br: "Chinês (Tradicional)",
        name_fr: "Chinois (traditionnel)",
        script_group: ScriptGroup::Cjk,
    },
    LanguageInfo {
        code: "zu",
        name_ja: "ズールー語",
        sort_key_ja: "ずーるーご",
        name_en: "Zulu",
        name_zh_hans: "祖鲁语",
        sort_key_zh_hans: "zuluyu",
        name_ko: "줄루어",
        name_ru: "Зулу",
        name_de: "Zulu",
        name_es: "Zulú",
        name_pt_br: "Zulu",
        name_fr: "Zoulou",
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
    } else if trimmed.eq_ignore_ascii_case("pt-br") || trimmed.eq_ignore_ascii_case("pt_br") {
        "pt"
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
/// Catalog entries provide localized display names across all active `UiLocale` variants,
/// with phonetic/dictionary collation (`sort_key_ja` 50-on, `name_en` A–Z,
/// `sort_key_zh_hans` ASCII Pinyin A–Z, and `name_ko` precomposed Hangul `가나다` order).
pub fn language_display_name_locale(code: &str, locale: UiLocale) -> &str {
    let trimmed = code.trim();
    if trimmed.eq_ignore_ascii_case(AUTO_LANG_CODE) {
        match locale {
            UiLocale::Ja => "自動",
            UiLocale::En => "Auto Detect",
            UiLocale::ZhHans => "自动检测",
            UiLocale::Ko => "자동 감지",
            UiLocale::Ru => "Автоопределение",
            UiLocale::De => "Auto-Erkennung",
            UiLocale::Es => "Detectar idioma",
            UiLocale::PtBr => "Detectar idioma",
            UiLocale::Fr => "Détection auto",
        }
    } else if let Some(info) = find_language(trimmed) {
        match locale {
            UiLocale::Ja => info.name_ja,
            UiLocale::En => info.name_en,
            UiLocale::ZhHans => info.name_zh_hans,
            UiLocale::Ko => info.name_ko,
            UiLocale::Ru => info.name_ru,
            UiLocale::De => info.name_de,
            UiLocale::Es => info.name_es,
            UiLocale::PtBr => info.name_pt_br,
            UiLocale::Fr => info.name_fr,
        }
    } else {
        code
    }
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn language_display_name<'a>(code: &'a str, ui_lang: &str) -> &'a str {
    language_display_name_locale(code, UiLocale::from_code_lossy(ui_lang))
}

fn normalize_russian_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        for lc in c.to_lowercase() {
            if lc == 'ё' {
                out.push('е');
            } else {
                out.push(lc);
            }
        }
    }
    out
}

fn normalize_german_sort_and_search(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if c == 'ß' || c == 'ẞ' {
            out.push_str("ss");
            continue;
        }
        for lc in c.to_lowercase() {
            match lc {
                'ä' | 'å' => out.push('a'),
                'ö' => out.push('o'),
                'ü' => out.push('u'),
                'ß' => out.push_str("ss"),
                'é' | 'è' | 'ê' => out.push('e'),
                other => out.push(other),
            }
        }
    }
    out
}

fn fold_latin_diacritics(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if c == 'ß' || c == 'ẞ' {
            out.push_str("ss");
            continue;
        }
        for lc in c.to_lowercase() {
            match lc {
                'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => out.push('a'),
                'é' | 'è' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' => out.push('e'),
                'í' | 'ì' | 'î' | 'ï' | 'ī' | 'į' => out.push('i'),
                'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' => out.push('o'),
                'ú' | 'ù' | 'û' | 'ü' | 'ū' | 'ů' => out.push('u'),
                'ý' | 'ÿ' => out.push('y'),
                'ç' | 'ć' | 'č' => out.push('c'),
                'ñ' | 'ń' | 'ň' => out.push('n'),
                'ß' => out.push_str("ss"),
                'æ' => out.push_str("ae"),
                'œ' => out.push_str("oe"),
                'ł' => out.push('l'),
                'ś' | 'š' | 'ş' => out.push('s'),
                'ź' | 'ż' | 'ž' => out.push('z'),
                'đ' => out.push('d'),
                other => out.push(other),
            }
        }
    }
    out
}

fn normalize_spanish_sort_key(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 4);
    for c in s.chars() {
        if c == 'ß' || c == 'ẞ' {
            out.push_str("ss");
            continue;
        }
        for lc in c.to_lowercase() {
            match lc {
                'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => out.push('a'),
                'é' | 'è' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' => out.push('e'),
                'í' | 'ì' | 'î' | 'ï' | 'ī' | 'į' => out.push('i'),
                'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' => out.push('o'),
                'ú' | 'ù' | 'û' | 'ü' | 'ū' | 'ů' => out.push('u'),
                'ý' | 'ÿ' => out.push('y'),
                'ç' | 'ć' | 'č' => out.push('c'),
                'n' | 'ń' | 'ň' => out.push_str("n0"),
                'ñ' => out.push_str("n1"),
                'ß' => out.push_str("ss"),
                'æ' => out.push_str("ae"),
                'œ' => out.push_str("oe"),
                'ł' => out.push('l'),
                'ś' | 'š' | 'ş' => out.push('s'),
                'ź' | 'ż' | 'ž' => out.push('z'),
                'đ' => out.push('d'),
                other => out.push(other),
            }
        }
    }
    out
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
        UiLocale::ZhHans => {
            list.sort_by(|a, b| {
                a.sort_key_zh_hans
                    .cmp(b.sort_key_zh_hans)
                    .then_with(|| a.code.cmp(b.code))
            });
        }
        UiLocale::Ko => {
            list.sort_by(|a, b| {
                a.name_ko
                    .cmp(b.name_ko)
                    .then_with(|| a.code.cmp(b.code))
            });
        }
        UiLocale::Ru => {
            list.sort_by(|a, b| {
                normalize_russian_text(a.name_ru)
                    .cmp(&normalize_russian_text(b.name_ru))
                    .then_with(|| a.name_ru.to_lowercase().cmp(&b.name_ru.to_lowercase()))
                    .then_with(|| a.code.cmp(b.code))
            });
        }
        UiLocale::De => {
            list.sort_by(|a, b| {
                normalize_german_sort_and_search(a.name_de)
                    .cmp(&normalize_german_sort_and_search(b.name_de))
                    .then_with(|| a.name_de.to_lowercase().cmp(&b.name_de.to_lowercase()))
                    .then_with(|| a.code.cmp(b.code))
            });
        }
        UiLocale::Es => {
            list.sort_by(|a, b| {
                normalize_spanish_sort_key(a.name_es)
                    .cmp(&normalize_spanish_sort_key(b.name_es))
                    .then_with(|| a.name_es.to_lowercase().cmp(&b.name_es.to_lowercase()))
                    .then_with(|| a.code.cmp(b.code))
            });
        }
        UiLocale::PtBr => {
            list.sort_by(|a, b| {
                fold_latin_diacritics(a.name_pt_br)
                    .cmp(&fold_latin_diacritics(b.name_pt_br))
                    .then_with(|| {
                        a.name_pt_br
                            .to_lowercase()
                            .cmp(&b.name_pt_br.to_lowercase())
                    })
                    .then_with(|| a.code.cmp(b.code))
            });
        }
        UiLocale::Fr => {
            list.sort_by(|a, b| {
                fold_latin_diacritics(a.name_fr)
                    .cmp(&fold_latin_diacritics(b.name_fr))
                    .then_with(|| a.name_fr.to_lowercase().cmp(&b.name_fr.to_lowercase()))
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
    let q_ru = normalize_russian_text(q);
    let q_de = normalize_german_sort_and_search(q);
    let q_folded = fold_latin_diacritics(q);

    info.code.to_ascii_lowercase().contains(&q_lower)
        || info.name_en.to_ascii_lowercase().contains(&q_lower)
        || info.name_ja.to_lowercase().contains(&q_lower)
        || katakana_to_hiragana_lower(info.name_ja).contains(&q_norm)
        || info.sort_key_ja.contains(&q_norm)
        || info.name_zh_hans.to_lowercase().contains(&q_lower)
        || info.sort_key_zh_hans.contains(&q_lower)
        || info.name_ko.to_lowercase().contains(&q_lower)
        || normalize_russian_text(info.name_ru).contains(&q_ru)
        || info.name_de.to_lowercase().contains(&q_lower)
        || normalize_german_sort_and_search(info.name_de).contains(&q_de)
        || info.name_es.to_lowercase().contains(&q_lower)
        || info.name_pt_br.to_lowercase().contains(&q_lower)
        || info.name_fr.to_lowercase().contains(&q_lower)
        || (!q_folded.is_empty()
            && (fold_latin_diacritics(info.name_es).contains(&q_folded)
                || fold_latin_diacritics(info.name_pt_br).contains(&q_folded)
                || fold_latin_diacritics(info.name_fr).contains(&q_folded)))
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

    #[test]
    fn zh_hans_and_ko_catalog_integrity_pinyin_and_ganada_collation_and_native_search() {
        assert_eq!(SUPPORTED_LANGUAGES.len(), 132);

        // 1. All 132 entries have non-empty, unique `name_zh_hans` and `name_ko`,
        //    pure lowercase ASCII alphanumeric `sort_key_zh_hans`, and precomposed Hangul `name_ko`.
        let mut seen_zh = HashSet::with_capacity(SUPPORTED_LANGUAGES.len());
        let mut seen_ko = HashSet::with_capacity(SUPPORTED_LANGUAGES.len());

        for info in SUPPORTED_LANGUAGES {
            assert!(
                !info.name_zh_hans.trim().is_empty(),
                "Empty name_zh_hans for {}",
                info.code
            );
            assert!(
                seen_zh.insert(info.name_zh_hans),
                "Duplicate name_zh_hans {:?} on {}",
                info.name_zh_hans,
                info.code
            );

            assert!(
                !info.sort_key_zh_hans.is_empty(),
                "Empty sort_key_zh_hans for {}",
                info.code
            );
            assert!(
                info.sort_key_zh_hans
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()),
                "sort_key_zh_hans for {} ({:?}) must contain only 'a'..='z' and '0'..='9'",
                info.code,
                info.sort_key_zh_hans
            );

            assert!(
                !info.name_ko.trim().is_empty(),
                "Empty name_ko for {}",
                info.code
            );
            assert!(
                seen_ko.insert(info.name_ko),
                "Duplicate name_ko {:?} on {}",
                info.name_ko,
                info.code
            );
            assert!(
                info.name_ko.chars().any(|c| ('\u{AC00}'..='\u{D7A3}').contains(&c)),
                "name_ko for {} ({:?}) must contain precomposed Hangul syllables",
                info.code,
                info.name_ko
            );
            assert!(
                !info.name_ko.chars().any(|c| {
                    ('\u{1100}'..='\u{11FF}').contains(&c)
                        || ('\u{3130}'..='\u{318F}').contains(&c)
                }),
                "name_ko for {} ({:?}) must not contain decomposed Hangul Jamo",
                info.code,
                info.name_ko
            );
        }

        assert_eq!(
            language_display_name_locale("auto", UiLocale::ZhHans),
            "自动检测"
        );
        assert_eq!(
            language_display_name_locale("auto", UiLocale::Ko),
            "자동 감지"
        );
        assert_eq!(language_display_name("en", "zh-Hans"), "英语");
        assert_eq!(language_display_name("ja", "zh-Hans"), "日语");
        assert_eq!(language_display_name("zh-Hans", "zh-Hans"), "中文 (简体)");
        assert_eq!(language_display_name("ko", "zh-Hans"), "韩语");
        assert_eq!(language_display_name("en", "ko"), "영어");
        assert_eq!(language_display_name("ja", "ko"), "일본어");
        assert_eq!(language_display_name("zh-Hans", "ko"), "중국어 (간체)");
        assert_eq!(language_display_name("ko", "ko"), "한국어");

        let prio_list: Vec<String> = DEFAULT_PRIORITY_LANGS
            .iter()
            .map(|s| (*s).to_string())
            .collect();

        // 2. `zh-Hans` target dropdown pins `"zh-Hans"` (`"中文 (简体)"`) at #1, sorts `remaining_group`
        //    in strict Pinyin order (`sort_key_zh_hans`), and keeps `"ja"` and `"en"` in priority languages without duplication.
        let (top_zh, prio_zh, rem_zh) =
            build_target_dropdown_groups_locale("zh-Hans", &prio_list, UiLocale::ZhHans);
        assert_eq!(top_zh.code, "zh-Hans");
        assert_eq!(
            language_display_name_locale(top_zh.code, UiLocale::ZhHans),
            "中文 (简体)"
        );
        assert_eq!(prio_zh.len(), 9);
        assert_eq!(prio_zh.iter().filter(|l| l.code == "en").count(), 1);
        assert_eq!(prio_zh.iter().filter(|l| l.code == "ja").count(), 1);
        assert!(!prio_zh.iter().any(|l| l.code == "zh-Hans"));
        assert!(!rem_zh.iter().any(|l| l.code == "zh-Hans"));
        assert!(!rem_zh.iter().any(|l| l.code == "ja" || l.code == "en"));
        assert_eq!(1 + prio_zh.len() + rem_zh.len(), SUPPORTED_LANGUAGES.len());
        for pair in rem_zh.windows(2) {
            assert!(
                (pair[0].sort_key_zh_hans, pair[0].code)
                    <= (pair[1].sort_key_zh_hans, pair[1].code),
                "Pinyin collation violated: {} ({}) vs {} ({})",
                pair[0].name_zh_hans,
                pair[0].sort_key_zh_hans,
                pair[1].name_zh_hans,
                pair[1].sort_key_zh_hans
            );
        }

        let (_, full_zh_sorted) = build_source_dropdown_groups_locale(&[], UiLocale::ZhHans);
        let pos_zh = |zh_name: &str| -> usize {
            full_zh_sorted
                .iter()
                .position(|l| l.name_zh_hans == zh_name)
                .unwrap_or_else(|| panic!("Missing {zh_name} in ZhHans catalog"))
        };
        let pinyin_samples = [
            "阿尔巴尼亚语",
            "德语",
            "俄语",
            "法语",
            "韩语",
            "日语",
            "西班牙语",
            "英语",
            "中文 (简体)",
            "祖鲁语",
        ];
        for pair in pinyin_samples.windows(2) {
            assert!(
                pos_zh(pair[0]) < pos_zh(pair[1]),
                "Expected Pinyin order {:?} < {:?}, got {} vs {}",
                pair[0],
                pair[1],
                pos_zh(pair[0]),
                pos_zh(pair[1])
            );
        }

        // 3. `ko` target dropdown pins `"ko"` (`"한국어"`) at #1, keeps `"ja"` and `"en"` in priority
        //    without duplication, and sorts `remaining_group` in Hangul `가나다` order.
        let (top_ko, prio_ko, rem_ko) =
            build_target_dropdown_groups_locale("ko", &prio_list, UiLocale::Ko);
        assert_eq!(top_ko.code, "ko");
        assert_eq!(
            language_display_name_locale(top_ko.code, UiLocale::Ko),
            "한국어"
        );
        assert_eq!(prio_ko.len(), 9);
        assert_eq!(prio_ko.iter().filter(|l| l.code == "en").count(), 1);
        assert_eq!(prio_ko.iter().filter(|l| l.code == "ja").count(), 1);
        assert!(!prio_ko.iter().any(|l| l.code == "ko"));
        assert!(!rem_ko.iter().any(|l| l.code == "ko"));
        assert!(!rem_ko.iter().any(|l| l.code == "ja" || l.code == "en"));
        assert_eq!(1 + prio_ko.len() + rem_ko.len(), SUPPORTED_LANGUAGES.len());
        for pair in rem_ko.windows(2) {
            assert!(
                (pair[0].name_ko, pair[0].code) <= (pair[1].name_ko, pair[1].code),
                "Korean Ganada collation violated: {} vs {}",
                pair[0].name_ko,
                pair[1].name_ko
            );
        }

        let (_, full_ko_sorted) = build_source_dropdown_groups_locale(&[], UiLocale::Ko);
        let pos_ko = |ko_name: &str| -> usize {
            full_ko_sorted
                .iter()
                .position(|l| l.name_ko == ko_name)
                .unwrap_or_else(|| panic!("Missing {ko_name} in Ko catalog"))
        };
        let ganada_samples = [
            "간다어",
            "독일어",
            "러시아어",
            "스페인어",
            "영어",
            "일본어",
            "중국어 (간체)",
            "프랑스어",
            "한국어",
            "힌디어",
        ];
        for pair in ganada_samples.windows(2) {
            assert!(
                pos_ko(pair[0]) < pos_ko(pair[1]),
                "Expected Ganada order {:?} < {:?}, got {} vs {}",
                pair[0],
                pair[1],
                pos_ko(pair[0]),
                pos_ko(pair[1])
            );
        }

        // 4. Native search matches Chinese Hanzi, Pinyin (case-insensitive), and Korean Hangul.
        let en = find_language("en").unwrap();
        let ko = find_language("ko").unwrap();
        let zh_hans = find_language("zh-Hans").unwrap();
        let zh_hant = find_language("zh-Hant").unwrap();

        assert!(matches_language_search(en, "英语"));
        assert!(matches_language_search(en, "yingyu"));
        assert!(matches_language_search(en, "  YINGYU "));
        assert!(matches_language_search(en, "영어"));

        assert!(matches_language_search(ko, "韩语"));
        assert!(matches_language_search(ko, "hanyu"));
        assert!(matches_language_search(ko, "한국어"));

        assert!(matches_language_search(zh_hans, "简体"));
        assert!(matches_language_search(zh_hans, "zhongwenjianti"));
        assert!(matches_language_search(zh_hans, "중국어"));
        assert!(matches_language_search(zh_hant, "중국어"));
        assert!(!matches_language_search(zh_hant, "简体"));
    }

    #[test]
    fn ru_and_de_catalog_integrity_cyrillic_yo_and_german_din_collation_and_native_search() {
        assert_eq!(SUPPORTED_LANGUAGES.len(), 132);

        // 1. All 132 entries have non-empty, unique `name_ru` and non-empty, unique `name_de`.
        let mut seen_ru = HashSet::with_capacity(SUPPORTED_LANGUAGES.len());
        let mut seen_de = HashSet::with_capacity(SUPPORTED_LANGUAGES.len());

        for info in SUPPORTED_LANGUAGES {
            assert!(
                !info.name_ru.trim().is_empty(),
                "Empty name_ru for {}",
                info.code
            );
            assert!(
                seen_ru.insert(info.name_ru),
                "Duplicate name_ru {:?} on {}",
                info.name_ru,
                info.code
            );
            assert!(
                info.name_ru.chars().any(|c| ('\u{0400}'..='\u{04FF}').contains(&c)),
                "name_ru for {} ({:?}) must contain Cyrillic characters",
                info.code,
                info.name_ru
            );

            assert!(
                !info.name_de.trim().is_empty(),
                "Empty name_de for {}",
                info.code
            );
            assert!(
                seen_de.insert(info.name_de),
                "Duplicate name_de {:?} on {}",
                info.name_de,
                info.code
            );
        }

        assert_eq!(
            language_display_name_locale("auto", UiLocale::Ru),
            "Автоопределение"
        );
        assert_eq!(
            language_display_name_locale("auto", UiLocale::De),
            "Auto-Erkennung"
        );
        assert_eq!(language_display_name("en", "ru"), "Английский");
        assert_eq!(language_display_name("ja", "ru"), "Японский");
        assert_eq!(
            language_display_name("zh-Hans", "ru"),
            "Китайский (упрощённый)"
        );
        assert_eq!(language_display_name("ru", "ru"), "Русский");
        assert_eq!(language_display_name("de", "ru"), "Немецкий");

        assert_eq!(language_display_name("en", "de"), "Englisch");
        assert_eq!(language_display_name("ja", "de"), "Japanisch");
        assert_eq!(
            language_display_name("zh-Hans", "de"),
            "Chinesisch (Vereinfacht)"
        );
        assert_eq!(language_display_name("ru", "de"), "Russisch");
        assert_eq!(language_display_name("de", "de"), "Deutsch");

        // Direct unit verification of Russian `ё` -> `е` folding and German DIN 5007-1 folding.
        assert_eq!(
            normalize_russian_text("Китайский (упрощённый)"),
            normalize_russian_text("китайский (упрощенный)")
        );
        assert!(
            normalize_russian_text("Ёлка") < normalize_russian_text("Журнал"),
            "Russian `ё` must fold to `е` before `ж`, not after `я`"
        );
        assert_eq!(normalize_german_sort_and_search("Färöisch"), "faroisch");
        assert_eq!(
            normalize_german_sort_and_search("Französisch"),
            "franzosisch"
        );
        assert_eq!(normalize_german_sort_and_search("Preußisch"), "preussisch");

        let prio_list: Vec<String> = DEFAULT_PRIORITY_LANGS
            .iter()
            .map(|s| (*s).to_string())
            .collect();

        // 2. `ru` target dropdown pins `"ru"` (`"Русский"`) at #1, keeps `"en"` and `"ja"` in
        //    priority languages without duplication, and sorts `remaining_group` in monotonic
        //    `normalize_russian_text` order (`ё` folded to `е`).
        let (top_ru, prio_ru, rem_ru) =
            build_target_dropdown_groups_locale("ru", &prio_list, UiLocale::Ru);
        assert_eq!(top_ru.code, "ru");
        assert_eq!(
            language_display_name_locale(top_ru.code, UiLocale::Ru),
            "Русский"
        );
        assert_eq!(prio_ru.len(), 9);
        assert_eq!(prio_ru.iter().filter(|l| l.code == "en").count(), 1);
        assert_eq!(prio_ru.iter().filter(|l| l.code == "ja").count(), 1);
        assert!(!prio_ru.iter().any(|l| l.code == "ru"));
        assert!(!rem_ru.iter().any(|l| l.code == "ru"));
        assert!(!rem_ru.iter().any(|l| l.code == "en" || l.code == "ja"));
        assert_eq!(1 + prio_ru.len() + rem_ru.len(), SUPPORTED_LANGUAGES.len());
        for pair in rem_ru.windows(2) {
            let key_a = (
                normalize_russian_text(pair[0].name_ru),
                pair[0].name_ru.to_lowercase(),
                pair[0].code,
            );
            let key_b = (
                normalize_russian_text(pair[1].name_ru),
                pair[1].name_ru.to_lowercase(),
                pair[1].code,
            );
            assert!(
                key_a <= key_b,
                "Russian collation violated: {} ({}) vs {} ({})",
                pair[0].name_ru,
                pair[0].code,
                pair[1].name_ru,
                pair[1].code
            );
        }

        let (_, full_ru_sorted) = build_source_dropdown_groups_locale(&[], UiLocale::Ru);
        let pos_ru = |ru_name: &str| -> usize {
            full_ru_sorted
                .iter()
                .position(|l| l.name_ru == ru_name)
                .unwrap_or_else(|| panic!("Missing {ru_name} in Ru catalog"))
        };
        let ru_samples = [
            "Азербайджанский",
            "Английский",
            "Испанский",
            "Китайский (традиционный)",
            "Китайский (упрощённый)",
            "Немецкий",
            "Русский",
            "Французский",
            "Японский",
        ];
        for pair in ru_samples.windows(2) {
            assert!(
                pos_ru(pair[0]) < pos_ru(pair[1]),
                "Expected Russian order {:?} < {:?}, got {} vs {}",
                pair[0],
                pair[1],
                pos_ru(pair[0]),
                pos_ru(pair[1])
            );
        }

        // 3. `de` target dropdown pins `"de"` (`"Deutsch"`) at #1, keeps `"en"` and `"ja"` in
        //    priority languages without duplication, and sorts `remaining_group` in monotonic
        //    `normalize_german_sort_and_search` (DIN 5007-1) order (umlauts under base letters).
        let (top_de, prio_de, rem_de) =
            build_target_dropdown_groups_locale("de", &prio_list, UiLocale::De);
        assert_eq!(top_de.code, "de");
        assert_eq!(
            language_display_name_locale(top_de.code, UiLocale::De),
            "Deutsch"
        );
        assert_eq!(prio_de.len(), 9);
        assert_eq!(prio_de.iter().filter(|l| l.code == "en").count(), 1);
        assert_eq!(prio_de.iter().filter(|l| l.code == "ja").count(), 1);
        assert!(!prio_de.iter().any(|l| l.code == "de"));
        assert!(!rem_de.iter().any(|l| l.code == "de"));
        assert!(!rem_de.iter().any(|l| l.code == "en" || l.code == "ja"));
        assert_eq!(1 + prio_de.len() + rem_de.len(), SUPPORTED_LANGUAGES.len());
        for pair in rem_de.windows(2) {
            let key_a = (
                normalize_german_sort_and_search(pair[0].name_de),
                pair[0].name_de.to_lowercase(),
                pair[0].code,
            );
            let key_b = (
                normalize_german_sort_and_search(pair[1].name_de),
                pair[1].name_de.to_lowercase(),
                pair[1].code,
            );
            assert!(
                key_a <= key_b,
                "German DIN 5007-1 collation violated: {} ({}) vs {} ({})",
                pair[0].name_de,
                pair[0].code,
                pair[1].name_de,
                pair[1].code
            );
        }

        let (_, full_de_sorted) = build_source_dropdown_groups_locale(&[], UiLocale::De);
        let pos_de = |de_name: &str| -> usize {
            full_de_sorted
                .iter()
                .position(|l| l.name_de == de_name)
                .unwrap_or_else(|| panic!("Missing {de_name} in De catalog"))
        };
        // Explicitly verify umlaut-containing entries ("Färöisch", "Französisch", "Hebräisch")
        // sort under their DIN 5007-1 base letters ('f', 'h') before later letters ('g', 'i', 'z').
        let de_samples = [
            "Afrikaans",
            "Chinesisch (Vereinfacht)",
            "Deutsch",
            "Englisch",
            "Färöisch",
            "Filipino",
            "Französisch",
            "Galicisch",
            "Hebräisch",
            "Hindi",
            "Japanisch",
            "Russisch",
            "Zulu",
        ];
        for pair in de_samples.windows(2) {
            assert!(
                pos_de(pair[0]) < pos_de(pair[1]),
                "Expected German DIN 5007-1 order {:?} < {:?}, got {} vs {}",
                pair[0],
                pair[1],
                pos_de(pair[0]),
                pos_de(pair[1])
            );
        }

        // 4. Native search matches Russian queries with either `е` or `ё` and German queries
        //    with or without umlauts.
        let zh_hans = find_language("zh-Hans").unwrap();
        let de_lang = find_language("de").unwrap();
        let fr_lang = find_language("fr").unwrap();
        let fo_lang = find_language("fo").unwrap();

        assert!(matches_language_search(zh_hans, "упрощенный"));
        assert!(matches_language_search(zh_hans, "упрощённый"));
        assert!(matches_language_search(zh_hans, "  УПРОЩЕННЫЙ "));
        assert!(matches_language_search(de_lang, "немецкий"));
        assert!(matches_language_search(de_lang, "НЕМЕЦКИЙ"));

        assert!(matches_language_search(fr_lang, "französisch"));
        assert!(matches_language_search(fr_lang, "franzosisch"));
        assert!(matches_language_search(fr_lang, "  FRANZOSISCH "));
        assert!(matches_language_search(fo_lang, "färöisch"));
        assert!(matches_language_search(fo_lang, "faroisch"));
        assert!(matches_language_search(zh_hans, "chinesisch"));
    }

    #[test]
    fn es_pt_br_and_fr_catalog_integrity_diacritic_collation_alias_and_accent_insensitive_search() {
        assert_eq!(SUPPORTED_LANGUAGES.len(), 132);

        // 1. All 132 entries have non-empty, unique `name_es`, `name_pt_br`, and `name_fr`.
        let mut seen_es = HashSet::with_capacity(SUPPORTED_LANGUAGES.len());
        let mut seen_pt = HashSet::with_capacity(SUPPORTED_LANGUAGES.len());
        let mut seen_fr = HashSet::with_capacity(SUPPORTED_LANGUAGES.len());

        for info in SUPPORTED_LANGUAGES {
            assert!(
                !info.name_es.trim().is_empty(),
                "Empty name_es for {}",
                info.code
            );
            assert!(
                seen_es.insert(info.name_es),
                "Duplicate name_es {:?} on {}",
                info.name_es,
                info.code
            );

            assert!(
                !info.name_pt_br.trim().is_empty(),
                "Empty name_pt_br for {}",
                info.code
            );
            assert!(
                seen_pt.insert(info.name_pt_br),
                "Duplicate name_pt_br {:?} on {}",
                info.name_pt_br,
                info.code
            );

            assert!(
                !info.name_fr.trim().is_empty(),
                "Empty name_fr for {}",
                info.code
            );
            assert!(
                seen_fr.insert(info.name_fr),
                "Duplicate name_fr {:?} on {}",
                info.name_fr,
                info.code
            );
        }

        // 2. Verify `pt-BR` / `pt_br` alias resolves to canonical `"pt"` while `"pt-PT"` resolves to `"pt-pt"`.
        assert_eq!(find_language("pt-BR").map(|l| l.code), Some("pt"));
        assert_eq!(find_language("pt_br").map(|l| l.code), Some("pt"));
        assert_eq!(canonical_lang_code("pt-br"), Some("pt"));
        assert_eq!(canonical_lang_code("  PT_BR "), Some("pt"));
        assert_eq!(find_language("pt-PT").map(|l| l.code), Some("pt-pt"));
        assert_eq!(canonical_lang_code("pt-PT"), Some("pt-pt"));

        assert_eq!(
            language_display_name_locale("auto", UiLocale::Es),
            "Detectar idioma"
        );
        assert_eq!(
            language_display_name_locale("auto", UiLocale::PtBr),
            "Detectar idioma"
        );
        assert_eq!(
            language_display_name_locale("auto", UiLocale::Fr),
            "Détection auto"
        );
        assert_eq!(language_display_name("ar", "es"), "Árabe");
        assert_eq!(language_display_name("es", "es"), "Español");
        assert_eq!(language_display_name("pt-BR", "es"), "Portugués (Brasil)");
        assert_eq!(language_display_name("pt-BR", "pt"), "Português (Brasil)");
        assert_eq!(
            language_display_name("pt-PT", "pt-BR"),
            "Português (Portugal)"
        );
        assert_eq!(language_display_name("fr", "fr"), "Français");
        assert_eq!(language_display_name("ko", "fr"), "Coréen");

        // Direct unit verification of Latin diacritic folding and Spanish RAE `'ñ'` ordering.
        assert_eq!(fold_latin_diacritics("Árabe"), "arabe");
        assert_eq!(fold_latin_diacritics("Português (Brasil)"), "portugues (brasil)");
        assert_eq!(fold_latin_diacritics("Français"), "francais");
        assert_eq!(fold_latin_diacritics("Ória"), "oria");
        assert!(
            normalize_spanish_sort_key("Nz") < normalize_spanish_sort_key("Ña")
                && normalize_spanish_sort_key("Ñz") < normalize_spanish_sort_key("Oa"),
            "Spanish RAE collation must order 'ñ' strictly after 'n' and strictly before 'o'"
        );
        assert!(
            normalize_spanish_sort_key("Kin") < normalize_spanish_sort_key("Kiñaruanda")
                && normalize_spanish_sort_key("Kiñaruanda") < normalize_spanish_sort_key("Kio")
                && normalize_spanish_sort_key("Kiñaruanda") < normalize_spanish_sort_key("Kirundi"),
            "Spanish 'Kiñaruanda' must sort between 'Kin' and 'Kio' (before 'Kirundi')"
        );

        let prio_list: Vec<String> = DEFAULT_PRIORITY_LANGS
            .iter()
            .map(|s| (*s).to_string())
            .collect();

        // 3a. Spanish (`es`) target dropdown pins `"es"` (`"Español"`) at #1, keeps `"en"` and `"ja"`
        //     in priority languages without duplication, sorts `remaining_group` monotonically by
        //     `normalize_spanish_sort_key`, places `"Árabe"` under `'A'` before `'B'`, and places
        //     `"Kiñaruanda"` (`'ñ'`) before `"Kirguís"` / `"Kirundi"` (`'r'`).
        let (top_es, prio_es, rem_es) =
            build_target_dropdown_groups_locale("es", &prio_list, UiLocale::Es);
        assert_eq!(top_es.code, "es");
        assert_eq!(
            language_display_name_locale(top_es.code, UiLocale::Es),
            "Español"
        );
        assert_eq!(prio_es.len(), 9);
        assert_eq!(prio_es.iter().filter(|l| l.code == "en").count(), 1);
        assert_eq!(prio_es.iter().filter(|l| l.code == "ja").count(), 1);
        assert!(!prio_es.iter().any(|l| l.code == "es"));
        assert!(!rem_es.iter().any(|l| l.code == "es"));
        assert!(!rem_es.iter().any(|l| l.code == "en" || l.code == "ja"));
        assert_eq!(1 + prio_es.len() + rem_es.len(), SUPPORTED_LANGUAGES.len());
        for pair in rem_es.windows(2) {
            let key_a = (
                normalize_spanish_sort_key(pair[0].name_es),
                pair[0].name_es.to_lowercase(),
                pair[0].code,
            );
            let key_b = (
                normalize_spanish_sort_key(pair[1].name_es),
                pair[1].name_es.to_lowercase(),
                pair[1].code,
            );
            assert!(
                key_a <= key_b,
                "Spanish RAE collation violated: {} ({}) vs {} ({})",
                pair[0].name_es,
                pair[0].code,
                pair[1].name_es,
                pair[1].code
            );
        }

        let (_, full_es_sorted) = build_source_dropdown_groups_locale(&[], UiLocale::Es);
        let pos_es = |es_name: &str| -> usize {
            full_es_sorted
                .iter()
                .position(|l| l.name_es == es_name)
                .unwrap_or_else(|| panic!("Missing {es_name} in Es catalog"))
        };
        let es_samples = [
            "Afrikáans",
            "Alemán",
            "Árabe",
            "Azerbaiyano",
            "Bielorruso",
            "Búlgaro",
            "Español",
            "Francés",
            "Inglés",
            "Japonés",
            "Kiñaruanda",
            "Kirguís",
            "Kirundi",
            "Portugués (Brasil)",
            "Ruso",
            "Zulú",
        ];
        for pair in es_samples.windows(2) {
            assert!(
                pos_es(pair[0]) < pos_es(pair[1]),
                "Expected Spanish RAE order {:?} < {:?}, got {} vs {}",
                pair[0],
                pair[1],
                pos_es(pair[0]),
                pos_es(pair[1])
            );
        }

        // 3b. Brazilian Portuguese (`pt`) target dropdown pins `"pt"` (`"Português (Brasil)"`) at #1,
        //     keeps `"en"` and `"ja"` in priority languages without duplication, and sorts accented
        //     entries like `"Árabe"` under `'A'` and `"Ória"` under `'O'` (before `'P'`, not after `'Z'`).
        let (top_pt, prio_pt, rem_pt) =
            build_target_dropdown_groups_locale("pt", &prio_list, UiLocale::PtBr);
        assert_eq!(top_pt.code, "pt");
        assert_eq!(
            language_display_name_locale(top_pt.code, UiLocale::PtBr),
            "Português (Brasil)"
        );
        assert_eq!(prio_pt.len(), 9);
        assert_eq!(prio_pt.iter().filter(|l| l.code == "en").count(), 1);
        assert_eq!(prio_pt.iter().filter(|l| l.code == "ja").count(), 1);
        assert!(!prio_pt.iter().any(|l| l.code == "pt"));
        assert!(!rem_pt.iter().any(|l| l.code == "pt"));
        assert!(!rem_pt.iter().any(|l| l.code == "en" || l.code == "ja"));
        assert_eq!(1 + prio_pt.len() + rem_pt.len(), SUPPORTED_LANGUAGES.len());
        for pair in rem_pt.windows(2) {
            let key_a = (
                fold_latin_diacritics(pair[0].name_pt_br),
                pair[0].name_pt_br.to_lowercase(),
                pair[0].code,
            );
            let key_b = (
                fold_latin_diacritics(pair[1].name_pt_br),
                pair[1].name_pt_br.to_lowercase(),
                pair[1].code,
            );
            assert!(
                key_a <= key_b,
                "Brazilian Portuguese collation violated: {} ({}) vs {} ({})",
                pair[0].name_pt_br,
                pair[0].code,
                pair[1].name_pt_br,
                pair[1].code
            );
        }

        let (_, full_pt_sorted) = build_source_dropdown_groups_locale(&[], UiLocale::PtBr);
        let pos_pt = |pt_name: &str| -> usize {
            full_pt_sorted
                .iter()
                .position(|l| l.name_pt_br == pt_name)
                .unwrap_or_else(|| panic!("Missing {pt_name} in PtBr catalog"))
        };
        let pt_samples = [
            "Africâner",
            "Alemão",
            "Árabe",
            "Azerbaijano",
            "Bielorrusso",
            "Búlgaro",
            "Chinês (Simplificado)",
            "Espanhol",
            "Francês",
            "Inglês",
            "Japonês",
            "Nianja",
            "Ória",
            "Panjabi",
            "Português (Brasil)",
            "Zulu",
        ];
        for pair in pt_samples.windows(2) {
            assert!(
                pos_pt(pair[0]) < pos_pt(pair[1]),
                "Expected Brazilian Portuguese order {:?} < {:?}, got {} vs {}",
                pair[0],
                pair[1],
                pos_pt(pair[0]),
                pos_pt(pair[1])
            );
        }

        // 3c. French (`fr`) target dropdown pins `"fr"` (`"Français"`) at #1, keeps `"en"` and `"ja"`
        //     in priority languages without duplication, and sorts accented French names monotonically.
        let (top_fr, prio_fr, rem_fr) =
            build_target_dropdown_groups_locale("fr", &prio_list, UiLocale::Fr);
        assert_eq!(top_fr.code, "fr");
        assert_eq!(
            language_display_name_locale(top_fr.code, UiLocale::Fr),
            "Français"
        );
        assert_eq!(prio_fr.len(), 9);
        assert_eq!(prio_fr.iter().filter(|l| l.code == "en").count(), 1);
        assert_eq!(prio_fr.iter().filter(|l| l.code == "ja").count(), 1);
        assert!(!prio_fr.iter().any(|l| l.code == "fr"));
        assert!(!rem_fr.iter().any(|l| l.code == "fr"));
        assert!(!rem_fr.iter().any(|l| l.code == "en" || l.code == "ja"));
        assert_eq!(1 + prio_fr.len() + rem_fr.len(), SUPPORTED_LANGUAGES.len());
        for pair in rem_fr.windows(2) {
            let key_a = (
                fold_latin_diacritics(pair[0].name_fr),
                pair[0].name_fr.to_lowercase(),
                pair[0].code,
            );
            let key_b = (
                fold_latin_diacritics(pair[1].name_fr),
                pair[1].name_fr.to_lowercase(),
                pair[1].code,
            );
            assert!(
                key_a <= key_b,
                "French collation violated: {} ({}) vs {} ({})",
                pair[0].name_fr,
                pair[0].code,
                pair[1].name_fr,
                pair[1].code
            );
        }

        let (_, full_fr_sorted) = build_source_dropdown_groups_locale(&[], UiLocale::Fr);
        let pos_fr = |fr_name: &str| -> usize {
            full_fr_sorted
                .iter()
                .position(|l| l.name_fr == fr_name)
                .unwrap_or_else(|| panic!("Missing {fr_name} in Fr catalog"))
        };
        let fr_samples = [
            "Afrikaans",
            "Allemand",
            "Anglais",
            "Arabe",
            "Biélorusse",
            "Bulgare",
            "Chinois (simplifié)",
            "Coréen",
            "Créole haïtien",
            "Croate",
            "Espagnol",
            "Féroïen",
            "Finnois",
            "Français",
            "Galicien",
            "Géorgien",
            "Grec",
            "Hébreu",
            "Hindi",
            "Japonais",
            "Néerlandais",
            "Norvégien",
            "Portugais (Brésil)",
            "Zoulou",
        ];
        for pair in fr_samples.windows(2) {
            assert!(
                pos_fr(pair[0]) < pos_fr(pair[1]),
                "Expected French order {:?} < {:?}, got {} vs {}",
                pair[0],
                pair[1],
                pos_fr(pair[0]),
                pos_fr(pair[1])
            );
        }

        // 4. Accent-insensitive search matches both accented and unaccented queries across Es, PtBr, and Fr.
        let ar_lang = find_language("ar").unwrap();
        let es_lang = find_language("es").unwrap();
        let rw_lang = find_language("rw").unwrap();
        let pt_lang = find_language("pt").unwrap();
        let or_lang = find_language("or").unwrap();
        let fr_lang = find_language("fr").unwrap();
        let ko_lang = find_language("ko").unwrap();

        assert!(matches_language_search(ar_lang, "árabe"));
        assert!(matches_language_search(ar_lang, "arabe"));
        assert!(matches_language_search(ar_lang, "  ÁRABE "));
        assert!(matches_language_search(es_lang, "español"));
        assert!(matches_language_search(es_lang, "espanol"));
        assert!(matches_language_search(rw_lang, "kiñaruanda"));
        assert!(matches_language_search(rw_lang, "kinaruanda"));
        assert!(matches_language_search(pt_lang, "português"));
        assert!(matches_language_search(pt_lang, "portugues"));
        assert!(matches_language_search(pt_lang, "brésil"));
        assert!(matches_language_search(pt_lang, "bresil"));
        assert!(matches_language_search(or_lang, "ória"));
        assert!(matches_language_search(or_lang, "oria"));
        assert!(matches_language_search(fr_lang, "français"));
        assert!(matches_language_search(fr_lang, "francais"));
        assert!(matches_language_search(ko_lang, "coréen"));
        assert!(matches_language_search(ko_lang, "coreen"));
    }
}
