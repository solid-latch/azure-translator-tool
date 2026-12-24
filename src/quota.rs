use std::fs;
use std::path::PathBuf;

use chrono::{DateTime, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};

use crate::config::{resolve_portable_app_dir_locale, write_json_atomic_locale};
use crate::i18n::{self, UiLocale};

pub const MONTHLY_F0_LIMIT_CHARS: u64 = 2_000_000;

pub fn format_utc_ym(dt: DateTime<Utc>) -> String {
    dt.format("%Y-%m").to_string()
}

pub fn format_rfc3339_utc(dt: DateTime<Utc>) -> String {
    dt.to_rfc3339_opts(SecondsFormat::Secs, true)
}

pub fn format_chars_with_commas(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (idx, ch) in s.chars().enumerate() {
        if idx > 0 && (s.len() - idx).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

pub fn cost_translate(input_text: &str) -> u64 {
    input_text.chars().count() as u64
}

pub fn cost_dictionary_lookup(trimmed_term: &str) -> u64 {
    trimmed_term.chars().count() as u64
}

pub fn cost_dictionary_examples(normalized_source: &str, normalized_target: &str) -> u64 {
    (normalized_source.chars().count() + normalized_target.chars().count()) as u64
}

pub const fn cost_detect() -> u64 {
    0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuotaOutcome {
    pub http_status: u16,
    pub billable_chars: u64,
    pub is_billable_endpoint: bool,
}

impl QuotaOutcome {
    pub fn billable(http_status: u16, billable_chars: u64) -> Self {
        Self {
            http_status,
            billable_chars,
            is_billable_endpoint: true,
        }
    }

    pub fn detect(http_status: u16) -> Self {
        Self {
            http_status,
            billable_chars: cost_detect(),
            is_billable_endpoint: false,
        }
    }

    pub fn network_failure() -> Self {
        Self {
            http_status: 0,
            billable_chars: 0,
            is_billable_endpoint: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct QuotaUsage {
    pub period_utc_ym: String,
    pub used_chars: u64,
    pub monthly_limit_chars: u64,
    pub request_count: u64,
    pub last_updated_utc: String,
}

impl Default for QuotaUsage {
    fn default() -> Self {
        let now = Utc::now();
        Self::new_for_period(&format_utc_ym(now), &format_rfc3339_utc(now))
    }
}

impl QuotaUsage {
    pub fn new_for_period(period_utc_ym: &str, now_rfc3339: &str) -> Self {
        Self {
            period_utc_ym: period_utc_ym.to_string(),
            used_chars: 0,
            monthly_limit_chars: MONTHLY_F0_LIMIT_CHARS,
            request_count: 0,
            last_updated_utc: now_rfc3339.to_string(),
        }
    }

    pub fn ensure_period(&mut self, current_utc_ym: &str, now_rfc3339: &str) -> bool {
        if self.monthly_limit_chars == 0 {
            self.monthly_limit_chars = MONTHLY_F0_LIMIT_CHARS;
        }
        if self.period_utc_ym != current_utc_ym {
            self.period_utc_ym = current_utc_ym.to_string();
            self.used_chars = 0;
            self.request_count = 0;
            self.last_updated_utc = now_rfc3339.to_string();
            true
        } else {
            false
        }
    }

    pub fn would_exceed_hard_guard(&self, estimated_cost: u64, hard_guard_enabled: bool) -> bool {
        if !hard_guard_enabled || estimated_cost == 0 {
            return false;
        }
        let limit = if self.monthly_limit_chars == 0 {
            MONTHLY_F0_LIMIT_CHARS
        } else {
            self.monthly_limit_chars
        };
        self.used_chars.saturating_add(estimated_cost) > limit
    }

    pub fn apply_outcome(
        &mut self,
        current_utc_ym: &str,
        now_rfc3339: &str,
        outcome: QuotaOutcome,
    ) -> bool {
        let mut changed = self.ensure_period(current_utc_ym, now_rfc3339);
        if outcome.http_status == 200 && outcome.is_billable_endpoint {
            self.used_chars = self.used_chars.saturating_add(outcome.billable_chars);
            self.request_count = self.request_count.saturating_add(1);
            self.last_updated_utc = now_rfc3339.to_string();
            changed = true;
        }
        changed
    }

    pub fn set_manual_usage(&mut self, chars: u64, now_utc: DateTime<Utc>) {
        let ym = format_utc_ym(now_utc);
        let ts = format_rfc3339_utc(now_utc);
        self.ensure_period(&ym, &ts);
        self.used_chars = chars;
        self.last_updated_utc = ts;
    }

    pub fn reset_usage(&mut self, now_utc: DateTime<Utc>) {
        let ym = format_utc_ym(now_utc);
        let ts = format_rfc3339_utc(now_utc);
        self.period_utc_ym = ym;
        self.used_chars = 0;
        self.monthly_limit_chars = MONTHLY_F0_LIMIT_CHARS;
        self.request_count = 0;
        self.last_updated_utc = ts;
    }

    pub fn usage_percentage(&self) -> f64 {
        let limit = if self.monthly_limit_chars == 0 {
            MONTHLY_F0_LIMIT_CHARS
        } else {
            self.monthly_limit_chars
        };
        (self.used_chars as f64 / limit as f64) * 100.0
    }
}

#[derive(Debug, Clone)]
pub struct QuotaStore {
    dir: PathBuf,
    usage: QuotaUsage,
}

impl QuotaStore {
    #[allow(dead_code)]
    pub fn new_default() -> Result<Self, String> {
        Self::new_default_locale(UiLocale::Ja)
    }

    pub fn new_default_locale(locale: UiLocale) -> Result<Self, String> {
        let dir = resolve_portable_app_dir_locale(locale)?;
        Self::with_dir_locale(dir, locale)
    }

    #[allow(dead_code)]
    pub fn with_dir(dir: PathBuf) -> Result<Self, String> {
        Self::with_dir_locale(dir, UiLocale::Ja)
    }

    pub fn with_dir_locale(dir: PathBuf, locale: UiLocale) -> Result<Self, String> {
        let now = Utc::now();
        Self::with_dir_at_locale(
            dir,
            &format_utc_ym(now),
            &format_rfc3339_utc(now),
            locale,
        )
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn with_dir_at(
        dir: PathBuf,
        current_utc_ym: &str,
        now_rfc3339: &str,
    ) -> Result<Self, String> {
        Self::with_dir_at_locale(dir, current_utc_ym, now_rfc3339, UiLocale::Ja)
    }

    pub fn with_dir_at_locale(
        dir: PathBuf,
        current_utc_ym: &str,
        now_rfc3339: &str,
        locale: UiLocale,
    ) -> Result<Self, String> {
        fs::create_dir_all(&dir)
            .map_err(|e| i18n::format_quota_create_dir_err(&dir.display(), &e, locale))?;

        let usage_path = dir.join("usage.json");
        let (mut usage, existed) = if usage_path.exists() {
            let raw = fs::read_to_string(&usage_path).map_err(|e| {
                i18n::format_quota_read_file_err(&usage_path.display(), &e, locale)
            })?;
            let parsed: QuotaUsage = serde_json::from_str(&raw).map_err(|e| {
                i18n::format_quota_parse_file_err(&usage_path.display(), &e, locale)
            })?;
            (parsed, true)
        } else {
            (
                QuotaUsage::new_for_period(current_utc_ym, now_rfc3339),
                false,
            )
        };

        if usage.monthly_limit_chars == 0 {
            usage.monthly_limit_chars = MONTHLY_F0_LIMIT_CHARS;
        }
        let rolled_over = usage.ensure_period(current_utc_ym, now_rfc3339);

        let store = Self { dir, usage };
        if !existed || rolled_over {
            store.save_locale(locale)?;
        }
        Ok(store)
    }

    pub fn usage_path(&self) -> PathBuf {
        self.dir.join("usage.json")
    }

    pub fn usage(&self) -> &QuotaUsage {
        &self.usage
    }

    #[allow(dead_code)]
    pub fn save(&self) -> Result<(), String> {
        self.save_locale(UiLocale::Ja)
    }

    pub fn save_locale(&self, locale: UiLocale) -> Result<(), String> {
        let serialized = serde_json::to_string_pretty(&self.usage)
            .map_err(|e| i18n::format_quota_serialize_err(&e, locale))?;
        write_json_atomic_locale(&self.usage_path(), serialized.as_bytes(), locale)
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn sync_period(&mut self, current_utc_ym: &str, now_rfc3339: &str) -> Result<bool, String> {
        self.sync_period_locale(current_utc_ym, now_rfc3339, UiLocale::Ja)
    }

    pub fn sync_period_locale(
        &mut self,
        current_utc_ym: &str,
        now_rfc3339: &str,
        locale: UiLocale,
    ) -> Result<bool, String> {
        let rolled = self.usage.ensure_period(current_utc_ym, now_rfc3339);
        if rolled {
            self.save_locale(locale)?;
        }
        Ok(rolled)
    }

    #[allow(dead_code)]
    pub fn sync_utc_now(&mut self, now_utc: DateTime<Utc>) -> Result<bool, String> {
        self.sync_utc_now_locale(now_utc, UiLocale::Ja)
    }

    pub fn sync_utc_now_locale(
        &mut self,
        now_utc: DateTime<Utc>,
        locale: UiLocale,
    ) -> Result<bool, String> {
        self.sync_period_locale(
            &format_utc_ym(now_utc),
            &format_rfc3339_utc(now_utc),
            locale,
        )
    }

    #[cfg(test)]
    pub fn check_hard_guard_at(
        &mut self,
        current_utc_ym: &str,
        now_rfc3339: &str,
        estimated_cost: u64,
        hard_guard_enabled: bool,
    ) -> Result<bool, String> {
        self.sync_period(current_utc_ym, now_rfc3339)?;
        Ok(!self
            .usage
            .would_exceed_hard_guard(estimated_cost, hard_guard_enabled))
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn record_outcomes_at(
        &mut self,
        current_utc_ym: &str,
        now_rfc3339: &str,
        outcomes: &[QuotaOutcome],
    ) -> Result<(), String> {
        self.record_outcomes_at_locale(current_utc_ym, now_rfc3339, outcomes, UiLocale::Ja)
    }

    pub fn record_outcomes_at_locale(
        &mut self,
        current_utc_ym: &str,
        now_rfc3339: &str,
        outcomes: &[QuotaOutcome],
        locale: UiLocale,
    ) -> Result<(), String> {
        let mut changed = self.usage.ensure_period(current_utc_ym, now_rfc3339);
        for outcome in outcomes {
            if self
                .usage
                .apply_outcome(current_utc_ym, now_rfc3339, *outcome)
            {
                changed = true;
            }
        }
        if changed {
            self.save_locale(locale)?;
        }
        Ok(())
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn set_manual_usage(&mut self, chars: u64, now_utc: DateTime<Utc>) -> Result<(), String> {
        self.set_manual_usage_locale(chars, now_utc, UiLocale::Ja)
    }

    pub fn set_manual_usage_locale(
        &mut self,
        chars: u64,
        now_utc: DateTime<Utc>,
        locale: UiLocale,
    ) -> Result<(), String> {
        self.usage.set_manual_usage(chars, now_utc);
        self.save_locale(locale)
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn reset_usage(&mut self, now_utc: DateTime<Utc>) -> Result<(), String> {
        self.reset_usage_locale(now_utc, UiLocale::Ja)
    }

    pub fn reset_usage_locale(
        &mut self,
        now_utc: DateTime<Utc>,
        locale: UiLocale,
    ) -> Result<(), String> {
        self.usage.reset_usage(now_utc);
        self.save_locale(locale)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TempTestDir(PathBuf);

    impl TempTestDir {
        fn new(label: &str) -> Self {
            let id = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "azure_translator_tool_quota_test_{}_{}_{}",
                std::process::id(),
                label,
                id
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for TempTestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn exact_accumulation_on_200_ok_and_zero_on_detect_or_errors() {
        let tmp = TempTestDir::new("accum");
        let mut store =
            QuotaStore::with_dir_at(tmp.0.clone(), "2026-12", "2026-12-18T00:00:00Z").unwrap();
        assert_eq!(store.usage().used_chars, 0);
        assert_eq!(store.usage().request_count, 0);

        // /translate 200 OK ("設定を上書き😀" = 7 Unicode scalar values)
        let translate_cost = cost_translate("設定を上書き😀");
        assert_eq!(translate_cost, 7);
        store
            .record_outcomes_at(
                "2026-12",
                "2026-12-18T00:01:00Z",
                &[QuotaOutcome::billable(200, translate_cost)],
            )
            .unwrap();
        assert_eq!(store.usage().used_chars, 7);
        assert_eq!(store.usage().request_count, 1);

        // /dictionary/lookup 200 OK ("override" = 8 chars)
        let lookup_cost = cost_dictionary_lookup("override");
        assert_eq!(lookup_cost, 8);
        store
            .record_outcomes_at(
                "2026-12",
                "2026-12-18T00:02:00Z",
                &[QuotaOutcome::billable(200, lookup_cost)],
            )
            .unwrap();
        assert_eq!(store.usage().used_chars, 15);
        assert_eq!(store.usage().request_count, 2);

        // /dictionary/examples 200 OK ("override" 8 + "上書き" 3 = 11 chars)
        let ex_cost = cost_dictionary_examples("override", "上書き");
        assert_eq!(ex_cost, 11);
        store
            .record_outcomes_at(
                "2026-12",
                "2026-12-18T00:03:00Z",
                &[QuotaOutcome::billable(200, ex_cost)],
            )
            .unwrap();
        assert_eq!(store.usage().used_chars, 26);
        assert_eq!(store.usage().request_count, 3);

        // /detect 200 OK -> 0 chars, 0 billable request increment
        store
            .record_outcomes_at(
                "2026-12",
                "2026-12-18T00:04:00Z",
                &[QuotaOutcome::detect(200)],
            )
            .unwrap();
        assert_eq!(store.usage().used_chars, 26);
        assert_eq!(store.usage().request_count, 3);

        // Failed HTTP calls (401, 403, 429, 500) and network failure -> 0 increment
        store
            .record_outcomes_at(
                "2026-12",
                "2026-12-18T00:05:00Z",
                &[
                    QuotaOutcome::billable(401, 500),
                    QuotaOutcome::billable(403, 500),
                    QuotaOutcome::billable(429, 500),
                    QuotaOutcome::billable(500, 500),
                    QuotaOutcome::network_failure(),
                ],
            )
            .unwrap();
        assert_eq!(store.usage().used_chars, 26);
        assert_eq!(store.usage().request_count, 3);

        let raw_json = fs::read_to_string(store.usage_path()).unwrap();
        assert!(!raw_json.to_ascii_lowercase().contains("api_key"));
    }

    #[test]
    fn utc_month_rollover_resets_automatically() {
        let tmp = TempTestDir::new("rollover");
        let mut store =
            QuotaStore::with_dir_at(tmp.0.clone(), "2026-12", "2026-12-31T23:59:00Z").unwrap();
        store
            .record_outcomes_at(
                "2026-12",
                "2026-12-31T23:59:30Z",
                &[QuotaOutcome::billable(200, 125_000)],
            )
            .unwrap();
        assert_eq!(store.usage().used_chars, 125_000);
        assert_eq!(store.usage().period_utc_ym, "2026-12");

        // Transition from "2026-12" to "2027-01" resets to 0 and persists immediately.
        let rolled = store
            .sync_period("2027-01", "2027-01-01T00:00:01Z")
            .unwrap();
        assert!(rolled);
        assert_eq!(store.usage().period_utc_ym, "2027-01");
        assert_eq!(store.usage().used_chars, 0);
        assert_eq!(store.usage().request_count, 0);

        let reloaded =
            QuotaStore::with_dir_at(tmp.0.clone(), "2027-01", "2027-01-01T00:05:00Z").unwrap();
        assert_eq!(reloaded.usage().period_utc_ym, "2027-01");
        assert_eq!(reloaded.usage().used_chars, 0);
    }

    #[test]
    fn manual_override_reset_and_hard_guard_boundary() {
        let tmp = TempTestDir::new("guard");
        let now = Utc.with_ymd_and_hms(2026, 12, 18, 12, 0, 0).unwrap();
        let mut store =
            QuotaStore::with_dir_at(tmp.0.clone(), "2026-12", "2026-12-18T12:00:00Z").unwrap();

        store.set_manual_usage(1_999_990, now).unwrap();
        assert_eq!(store.usage().used_chars, 1_999_990);

        // Exactly 2,000,000 (1,999,990 + 10 <= 2,000,000) -> ALLOWED
        assert!(
            store
                .check_hard_guard_at("2026-12", "2026-12-18T12:01:00Z", 10, true)
                .unwrap()
        );
        // 2,000,001 (1,999,990 + 11 > 2,000,000) -> BLOCKED
        assert!(
            !store
                .check_hard_guard_at("2026-12", "2026-12-18T12:01:00Z", 11, true)
                .unwrap()
        );
        // When hard guard is disabled -> ALLOWED even above 2,000,000
        assert!(
            store
                .check_hard_guard_at("2026-12", "2026-12-18T12:01:00Z", 11, false)
                .unwrap()
        );
        // Zero-cost /detect (0 chars) -> ALLOWED even at/above 2,000,000
        store.set_manual_usage(2_000_000, now).unwrap();
        assert!(
            store
                .check_hard_guard_at("2026-12", "2026-12-18T12:02:00Z", 0, true)
                .unwrap()
        );
        assert!(
            !store
                .check_hard_guard_at("2026-12", "2026-12-18T12:02:00Z", 1, true)
                .unwrap()
        );

        // Reset usage sets used_chars back to 0.
        store.reset_usage(now).unwrap();
        assert_eq!(store.usage().used_chars, 0);
        assert_eq!(
            format_chars_with_commas(MONTHLY_F0_LIMIT_CHARS),
            "2,000,000"
        );
    }
}
