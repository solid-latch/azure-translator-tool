use std::fmt;
use std::time::Duration;

use reqwest::blocking::Client;
use serde::{Deserialize, Deserializer, Serialize};

use crate::quota::{
    QuotaOutcome, cost_dictionary_examples, cost_dictionary_lookup, cost_translate,
};

pub const AZURE_API_VERSION: &str = "3.0";

const CONNECT_TIMEOUT_SECS: u64 = 10;
const REQUEST_TIMEOUT_SECS: u64 = 25;

#[derive(Clone)]
pub struct AzureAuth {
    pub endpoint: String,
    pub region: String,
    api_key: String,
}

impl AzureAuth {
    pub fn new(
        endpoint: impl Into<String>,
        region: impl Into<String>,
        api_key: impl Into<String>,
    ) -> Self {
        Self {
            endpoint: endpoint.into(),
            region: region.into(),
            api_key: api_key.into(),
        }
    }

    pub fn api_key(&self) -> &str {
        &self.api_key
    }
}

impl fmt::Debug for AzureAuth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AzureAuth")
            .field("endpoint", &self.endpoint)
            .field("region", &self.region)
            .field("api_key", &"<REDACTED>")
            .finish()
    }
}

pub fn redact_secret(text: &str, secret: &str) -> String {
    let trimmed = secret.trim();
    let mut out = if !secret.is_empty() && text.contains(secret) {
        text.replace(secret, "[REDACTED]")
    } else {
        text.to_string()
    };
    if !trimmed.is_empty() && out.contains(trimmed) {
        out = out.replace(trimmed, "[REDACTED]");
    }
    out
}

fn trim_endpoint(endpoint: &str) -> &str {
    let trimmed = endpoint.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        "https://api.cognitive.microsofttranslator.com"
    } else {
        trimmed
    }
}

pub fn build_detect_url(endpoint: &str) -> String {
    format!(
        "{}/detect?api-version={AZURE_API_VERSION}",
        trim_endpoint(endpoint)
    )
}

pub fn build_translate_url(endpoint: &str, from: Option<&str>, to: &str) -> String {
    let base = trim_endpoint(endpoint);
    match from {
        Some(src) if !src.trim().is_empty() => format!(
            "{base}/translate?api-version={AZURE_API_VERSION}&from={}&to={to}&includeSentenceLength=true",
            src.trim()
        ),
        _ => format!(
            "{base}/translate?api-version={AZURE_API_VERSION}&to={to}&includeSentenceLength=true"
        ),
    }
}

pub fn build_dictionary_lookup_url(endpoint: &str, from: &str, to: &str) -> String {
    format!(
        "{}/dictionary/lookup?api-version={AZURE_API_VERSION}&from={from}&to={to}",
        trim_endpoint(endpoint)
    )
}

pub fn build_dictionary_examples_url(endpoint: &str, from: &str, to: &str) -> String {
    format!(
        "{}/dictionary/examples?api-version={AZURE_API_VERSION}&from={from}&to={to}",
        trim_endpoint(endpoint)
    )
}

#[derive(Serialize)]
struct TextInputItem<'a> {
    #[serde(rename = "Text")]
    text: &'a str,
}

#[derive(Serialize)]
struct ExampleInputItem<'a> {
    #[serde(rename = "Text")]
    text: &'a str,
    #[serde(rename = "Translation")]
    translation: &'a str,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectItem {
    pub language: String,
    pub score: f32,
    #[serde(default)]
    pub is_translation_supported: bool,
    #[serde(default)]
    pub is_transliteration_supported: bool,
    #[serde(default)]
    pub alternatives: Vec<DetectAlternative>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectAlternative {
    pub language: String,
    pub score: f32,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranslateResponseItem {
    #[serde(default)]
    pub detected_language: Option<DetectedLanguage>,
    pub translations: Vec<TranslatedTextItem>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedLanguage {
    pub language: String,
    pub score: f32,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranslatedTextItem {
    pub text: String,
    #[serde(default)]
    pub to: String,
    #[serde(default)]
    pub sent_len: Option<SentenceLengths>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SentenceLengths {
    pub src_sent_len: Vec<usize>,
    pub trans_sent_len: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DictionaryLookupItem {
    pub normalized_source: String,
    pub display_source: String,
    #[serde(default)]
    pub translations: Vec<DictionaryTranslation>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DictionaryTranslation {
    pub normalized_target: String,
    pub display_target: String,
    #[serde(default)]
    pub pos_tag: String,
    #[serde(default)]
    pub confidence: f32,
    #[serde(default)]
    pub prefix_word: String,
    #[serde(default)]
    pub back_translations: Vec<BackTranslation>,
}

impl DictionaryTranslation {
    pub fn has_examples(&self) -> bool {
        self.back_translations.iter().any(|b| b.num_examples > 0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackTranslation {
    pub normalized_text: String,
    pub display_text: String,
    #[serde(default)]
    pub num_examples: usize,
    #[serde(default)]
    pub frequency_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DictionaryExamplesItem {
    #[serde(default)]
    pub normalized_source: String,
    #[serde(default)]
    pub normalized_target: String,
    #[serde(default)]
    pub examples: Vec<DictionaryExample>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DictionaryExample {
    #[serde(default)]
    pub source_prefix: String,
    #[serde(default)]
    pub source_term: String,
    #[serde(default)]
    pub source_suffix: String,
    #[serde(default)]
    pub target_prefix: String,
    #[serde(default)]
    pub target_term: String,
    #[serde(default)]
    pub target_suffix: String,
}

fn deserialize_error_code<'de, D>(deserializer: D) -> Result<u32, D::Error>
where
    D: Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum CodeValue {
        Num(u32),
        Str(String),
    }

    match CodeValue::deserialize(deserializer)? {
        CodeValue::Num(n) => Ok(n),
        CodeValue::Str(s) => Ok(s.parse::<u32>().unwrap_or(0)),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct AzureErrorEnvelope {
    pub error: AzureErrorDetail,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct AzureErrorDetail {
    #[serde(default, deserialize_with = "deserialize_error_code")]
    pub code: u32,
    #[serde(default)]
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AzureError {
    pub http_status: Option<u16>,
    pub azure_code: Option<u32>,
    pub user_message: String,
}

impl AzureError {
    pub fn is_http_bad_request(&self) -> bool {
        self.http_status == Some(400)
    }
}

impl fmt::Display for AzureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.user_message)
    }
}

pub fn map_http_error(http_status: u16, body_text: &str, secret_to_redact: &str) -> AzureError {
    let parsed = serde_json::from_str::<AzureErrorEnvelope>(body_text).ok();
    let azure_code = parsed.as_ref().map(|e| e.error.code).filter(|c| *c != 0);
    let detail_msg = parsed
        .as_ref()
        .map(|e| redact_secret(e.error.message.trim(), secret_to_redact))
        .unwrap_or_default();

    let user_message = match (http_status, azure_code) {
        (401, _) => {
            "認証エラー (401): APIキーまたはリージョン指定が無効です。⚙ 設定からキーとリージョンを確認してください。"
                .to_string()
        }
        (403, Some(403001)) => {
            "月間クォータ上限または制限超過 (403 / code 403001): Azure F0 無料枠の上限に達したか、サブスクリプションが制限されています。"
                .to_string()
        }
        (403, _) => {
            if detail_msg.to_ascii_lowercase().contains("quota")
                || detail_msg.to_ascii_lowercase().contains("out of call volume")
            {
                "月間クォータ上限超過 (403): Azure F0 無料枠の上限に達した可能性があります。".to_string()
            } else {
                "アクセス拒否 (403): APIキー・リージョンまたはリソース権限を確認してください。".to_string()
            }
        }
        (429, _) => {
            "レート制限 (429): 短時間の送信上限（約3.3万文字/分）に達しました。少し待ってから再実行してください。"
                .to_string()
        }
        (400, _) => {
            if detail_msg.is_empty() {
                "リクエスト不正 (400): 言語指定または入力テキストを確認してください。".to_string()
            } else {
                format!("リクエスト不正 (400): {detail_msg}")
            }
        }
        (500..=599, _) => {
            format!("Azure サーバーエラー ({http_status}): しばらく待ってから再試行してください。")
        }
        _ => {
            if detail_msg.is_empty() {
                format!("Azure API エラー (HTTP {http_status})")
            } else {
                format!("Azure API エラー (HTTP {http_status}): {detail_msg}")
            }
        }
    };

    AzureError {
        http_status: Some(http_status),
        azure_code,
        user_message: redact_secret(&user_message, secret_to_redact),
    }
}

pub fn map_transport_error(err: &reqwest::Error, secret_to_redact: &str) -> AzureError {
    let reason = if err.is_timeout() {
        "通信タイムアウト: Azure Translator から時間内に応答がありませんでした。".to_string()
    } else if err.is_connect() {
        "接続エラー: エンドポイントへ接続できませんでした。URLおよびネットワーク接続を確認してください。"
            .to_string()
    } else {
        let sanitized = redact_secret(&err.to_string(), secret_to_redact);
        format!("通信エラー: {sanitized}")
    };

    AzureError {
        http_status: None,
        azure_code: None,
        user_message: redact_secret(&reason, secret_to_redact),
    }
}

pub struct AzureClient {
    http: Client,
}

impl AzureClient {
    pub fn new() -> Result<Self, String> {
        let http = Client::builder()
            .connect_timeout(Duration::from_secs(CONNECT_TIMEOUT_SECS))
            .timeout(Duration::from_secs(REQUEST_TIMEOUT_SECS))
            .build()
            .map_err(|e| format!("HTTPクライアントの初期化に失敗しました: {e}"))?;
        Ok(Self { http })
    }

    fn post_json<B: Serialize + ?Sized>(
        &self,
        url: &str,
        auth: &AzureAuth,
        body: &B,
    ) -> Result<(u16, String), AzureError> {
        let mut req = self
            .http
            .post(url)
            .header("Ocp-Apim-Subscription-Key", auth.api_key())
            .header("Content-Type", "application/json; charset=UTF-8");

        let region = auth.region.trim();
        if !region.is_empty() {
            req = req.header("Ocp-Apim-Subscription-Region", region);
        }

        let resp = req
            .json(body)
            .send()
            .map_err(|e| map_transport_error(&e, auth.api_key()))?;
        let status = resp.status().as_u16();
        let text = resp
            .text()
            .map_err(|e| map_transport_error(&e, auth.api_key()))?;
        Ok((status, text))
    }

    pub fn detect(
        &self,
        auth: &AzureAuth,
        text: &str,
    ) -> (Result<DetectItem, AzureError>, QuotaOutcome) {
        let url = build_detect_url(&auth.endpoint);
        let payload = [TextInputItem { text }];
        match self.post_json(&url, auth, &payload) {
            Ok((status, body)) => {
                let outcome = QuotaOutcome::detect(status);
                if status != 200 {
                    return (Err(map_http_error(status, &body, auth.api_key())), outcome);
                }
                let parsed = serde_json::from_str::<Vec<DetectItem>>(&body)
                    .map_err(|e| AzureError {
                        http_status: Some(status),
                        azure_code: None,
                        user_message: redact_secret(
                            &format!("言語検出レスポンスの解析に失敗しました: {e}"),
                            auth.api_key(),
                        ),
                    })
                    .and_then(|mut list| {
                        if list.is_empty() {
                            Err(AzureError {
                                http_status: Some(status),
                                azure_code: None,
                                user_message: "言語検出レスポンスが空でした。".to_string(),
                            })
                        } else {
                            Ok(list.swap_remove(0))
                        }
                    });
                (parsed, outcome)
            }
            Err(err) => (Err(err), QuotaOutcome::detect(0)),
        }
    }

    pub fn test_connection(
        &self,
        auth: &AzureAuth,
    ) -> (Result<DetectItem, AzureError>, QuotaOutcome) {
        self.detect(auth, "hello")
    }

    pub fn translate(
        &self,
        auth: &AzureAuth,
        full_input_text: &str,
        from: Option<&str>,
        to: &str,
    ) -> (Result<TranslateResponseItem, AzureError>, QuotaOutcome) {
        let url = build_translate_url(&auth.endpoint, from, to);
        let cost = cost_translate(full_input_text);
        let payload = [TextInputItem {
            text: full_input_text,
        }];
        match self.post_json(&url, auth, &payload) {
            Ok((status, body)) => {
                let outcome = QuotaOutcome::billable(status, cost);
                if status != 200 {
                    return (Err(map_http_error(status, &body, auth.api_key())), outcome);
                }
                let parsed = serde_json::from_str::<Vec<TranslateResponseItem>>(&body)
                    .map_err(|e| AzureError {
                        http_status: Some(status),
                        azure_code: None,
                        user_message: redact_secret(
                            &format!("翻訳レスポンスの解析に失敗しました: {e}"),
                            auth.api_key(),
                        ),
                    })
                    .and_then(|mut list| {
                        if list.is_empty() || list[0].translations.is_empty() {
                            Err(AzureError {
                                http_status: Some(status),
                                azure_code: None,
                                user_message: "翻訳結果が空でした。".to_string(),
                            })
                        } else {
                            Ok(list.swap_remove(0))
                        }
                    });
                (parsed, outcome)
            }
            Err(err) => (Err(err), QuotaOutcome::network_failure()),
        }
    }

    pub fn dictionary_lookup(
        &self,
        auth: &AzureAuth,
        trimmed_input: &str,
        from: &str,
        to: &str,
    ) -> (Result<DictionaryLookupItem, AzureError>, QuotaOutcome) {
        let url = build_dictionary_lookup_url(&auth.endpoint, from, to);
        let cost = cost_dictionary_lookup(trimmed_input);
        let payload = [TextInputItem {
            text: trimmed_input,
        }];
        match self.post_json(&url, auth, &payload) {
            Ok((status, body)) => {
                let outcome = QuotaOutcome::billable(status, cost);
                if status != 200 {
                    return (Err(map_http_error(status, &body, auth.api_key())), outcome);
                }
                let parsed = serde_json::from_str::<Vec<DictionaryLookupItem>>(&body)
                    .map_err(|e| AzureError {
                        http_status: Some(status),
                        azure_code: None,
                        user_message: redact_secret(
                            &format!("辞書レスポンスの解析に失敗しました: {e}"),
                            auth.api_key(),
                        ),
                    })
                    .and_then(|mut list| {
                        if list.is_empty() {
                            Err(AzureError {
                                http_status: Some(status),
                                azure_code: None,
                                user_message: "辞書レスポンスが空でした。".to_string(),
                            })
                        } else {
                            Ok(list.swap_remove(0))
                        }
                    });
                (parsed, outcome)
            }
            Err(err) => (Err(err), QuotaOutcome::network_failure()),
        }
    }

    pub fn dictionary_examples(
        &self,
        auth: &AzureAuth,
        normalized_source: &str,
        normalized_target: &str,
        from: &str,
        to: &str,
    ) -> (Result<DictionaryExamplesItem, AzureError>, QuotaOutcome) {
        let url = build_dictionary_examples_url(&auth.endpoint, from, to);
        let cost = cost_dictionary_examples(normalized_source, normalized_target);
        let payload = [ExampleInputItem {
            text: normalized_source,
            translation: normalized_target,
        }];
        match self.post_json(&url, auth, &payload) {
            Ok((status, body)) => {
                let outcome = QuotaOutcome::billable(status, cost);
                if status != 200 {
                    return (Err(map_http_error(status, &body, auth.api_key())), outcome);
                }
                let parsed = serde_json::from_str::<Vec<DictionaryExamplesItem>>(&body)
                    .map_err(|e| AzureError {
                        http_status: Some(status),
                        azure_code: None,
                        user_message: redact_secret(
                            &format!("辞書例文レスポンスの解析に失敗しました: {e}"),
                            auth.api_key(),
                        ),
                    })
                    .map(|mut list| {
                        if list.is_empty() {
                            DictionaryExamplesItem {
                                normalized_source: normalized_source.to_string(),
                                normalized_target: normalized_target.to_string(),
                                examples: Vec::new(),
                            }
                        } else {
                            list.swap_remove(0)
                        }
                    });
                (parsed, outcome)
            }
            Err(err) => (Err(err), QuotaOutcome::network_failure()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_builders_pin_api_version_3_0() {
        let ep = "https://api.cognitive.microsofttranslator.com/";
        assert_eq!(
            build_detect_url(ep),
            "https://api.cognitive.microsofttranslator.com/detect?api-version=3.0"
        );
        let tr_with_from = build_translate_url(ep, Some("en"), "ja");
        assert_eq!(
            tr_with_from,
            "https://api.cognitive.microsofttranslator.com/translate?api-version=3.0&from=en&to=ja&includeSentenceLength=true"
        );
        assert!(!tr_with_from.contains("includeAlignment"));

        let tr_auto = build_translate_url(ep, None, "ja");
        assert_eq!(
            tr_auto,
            "https://api.cognitive.microsofttranslator.com/translate?api-version=3.0&to=ja&includeSentenceLength=true"
        );
        assert!(!tr_auto.contains("includeAlignment"));

        assert_eq!(
            build_dictionary_lookup_url(ep, "en", "ja"),
            "https://api.cognitive.microsofttranslator.com/dictionary/lookup?api-version=3.0&from=en&to=ja"
        );
        assert_eq!(
            build_dictionary_examples_url(ep, "en", "ja"),
            "https://api.cognitive.microsofttranslator.com/dictionary/examples?api-version=3.0&from=en&to=ja"
        );
    }

    #[test]
    fn deserialize_translate_with_sentlen() {
        let json = r#"[
            {
                "detectedLanguage": { "language": "en", "score": 1.0 },
                "translations": [
                    {
                        "text": "猫は眠る。犬は吠える。",
                        "to": "ja",
                        "sentLen": {
                            "srcSentLen": [12, 10],
                            "transSentLen": [5, 6]
                        }
                    }
                ]
            }
        ]"#;
        let items: Vec<TranslateResponseItem> = serde_json::from_str(json).unwrap();
        assert_eq!(items.len(), 1);
        let det = items[0].detected_language.as_ref().unwrap();
        assert_eq!(det.language, "en");
        let tr = &items[0].translations[0];
        assert_eq!(tr.text, "猫は眠る。犬は吠える。");
        let sl = tr.sent_len.as_ref().unwrap();
        assert_eq!(sl.src_sent_len, vec![12, 10]);
        assert_eq!(sl.trans_sent_len, vec![5, 6]);
    }

    #[test]
    fn deserialize_dictionary_lookup_and_examples() {
        let lookup_json = r#"[
            {
                "normalizedSource": "override",
                "displaySource": "override",
                "translations": [
                    {
                        "normalizedTarget": "上書き",
                        "displayTarget": "上書き",
                        "posTag": "NOUN",
                        "confidence": 0.68,
                        "prefixWord": "",
                        "backTranslations": [
                            {
                                "normalizedText": "override",
                                "displayText": "override",
                                "numExamples": 5,
                                "frequencyCount": 142
                            }
                        ]
                    },
                    {
                        "normalizedTarget": "優先",
                        "displayTarget": "優先",
                        "posTag": "VERB",
                        "confidence": 0.32,
                        "prefixWord": "",
                        "backTranslations": [
                            {
                                "normalizedText": "priority",
                                "displayText": "priority",
                                "numExamples": 0,
                                "frequencyCount": 12
                            }
                        ]
                    }
                ]
            }
        ]"#;
        let items: Vec<DictionaryLookupItem> = serde_json::from_str(lookup_json).unwrap();
        assert_eq!(items[0].display_source, "override");
        assert_eq!(items[0].translations.len(), 2);
        assert!(items[0].translations[0].has_examples());
        assert!(!items[0].translations[1].has_examples());

        let examples_json = r#"[
            {
                "normalizedSource": "override",
                "normalizedTarget": "上書き",
                "examples": [
                    {
                        "sourcePrefix": "You can ",
                        "sourceTerm": "override",
                        "sourceSuffix": " the default configuration.",
                        "targetPrefix": "既定の設定を",
                        "targetTerm": "上書き",
                        "targetSuffix": "できます。"
                    }
                ]
            }
        ]"#;
        let ex_items: Vec<DictionaryExamplesItem> = serde_json::from_str(examples_json).unwrap();
        assert_eq!(ex_items[0].examples.len(), 1);
        assert_eq!(ex_items[0].examples[0].source_term, "override");
        assert_eq!(ex_items[0].examples[0].target_term, "上書き");
    }

    #[test]
    fn deserialize_detect_and_azure_errors_without_key_leakage() {
        let detect_json = r#"[
            {
                "language": "zh-Hans",
                "score": 0.75,
                "isTranslationSupported": true,
                "isTransliterationSupported": true,
                "alternatives": [
                    { "language": "ja", "score": 0.65 }
                ]
            }
        ]"#;
        let det: Vec<DetectItem> = serde_json::from_str(detect_json).unwrap();
        assert_eq!(det[0].language, "zh-Hans");
        assert_eq!(det[0].alternatives[0].language, "ja");
        assert!((det[0].alternatives[0].score - 0.65).abs() < 1e-6);

        let secret = "TEST_API_KEY_99999_NEVER_LEAK";
        let auth = AzureAuth::new(
            "https://api.cognitive.microsofttranslator.com",
            "japaneast",
            secret,
        );
        let auth_dbg = format!("{auth:?}");
        assert!(!auth_dbg.contains(secret));
        assert!(auth_dbg.contains("<REDACTED>"));

        let err_401 = map_http_error(
            401,
            &format!(
                r#"{{"error":{{"code":401001,"message":"The request is not authorized because credentials ({secret}) are missing or invalid."}}}}"#
            ),
            secret,
        );
        assert_eq!(err_401.http_status, Some(401));
        assert_eq!(err_401.azure_code, Some(401001));
        assert!(!err_401.to_string().contains(secret));
        assert!(!format!("{err_401:?}").contains(secret));

        let err_403 = map_http_error(
            403,
            r#"{"error":{"code":403001,"message":"The operation is not allowed because the subscription has exceeded its free quota."}}"#,
            secret,
        );
        assert_eq!(err_403.http_status, Some(403));
        assert_eq!(err_403.azure_code, Some(403001));
        assert!(err_403.user_message.contains("403001"));
        assert!(!err_403.is_http_bad_request());

        let err_400 = map_http_error(
            400,
            r#"{"error":{"code":400005,"message":"The input text is not valid."}}"#,
            secret,
        );
        assert!(err_400.is_http_bad_request());
        assert!(!err_401.is_http_bad_request());
    }
}
