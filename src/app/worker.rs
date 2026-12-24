use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use chrono::Utc;
use eframe::egui;

use crate::alignment::{SentenceCard, build_sentence_cards};
use crate::azure::{AzureAuth, AzureClient, DictionaryExample, DictionaryLookupItem};
use crate::history::HistoryEntryKind;
use crate::i18n::{self, UiLocale};
use crate::quota::{
    MONTHLY_F0_LIMIT_CHARS, QuotaOutcome, QuotaUsage, cost_dictionary_examples,
    cost_dictionary_lookup, cost_translate, format_rfc3339_utc, format_utc_ym,
};
use crate::routing::{
    ExecutionPlan, InitialRoute, QueryMode, RoutingParams, normalize_input_lines,
    plan_request_locale, resolve_after_detect_locale,
};

use super::result_pane::dictionary_view_to_summary_kind;
use super::{DictionaryViewState, ResultView, SettingsTab, TranslatorApp};

pub(super) enum WorkerCommand {
    ConnectionTest {
        request_id: u64,
        auth: AzureAuth,
        locale: UiLocale,
        ctx: egui::Context,
    },
    ExecuteQuery {
        request_id: u64,
        auth: AzureAuth,
        input_text: String,
        routing: RoutingParams,
        used_chars_snapshot: u64,
        monthly_limit_chars: u64,
        hard_guard_enabled: bool,
        locale: UiLocale,
        ctx: egui::Context,
    },
    FetchExamples {
        auth: AzureAuth,
        from: String,
        to: String,
        normalized_source: String,
        normalized_target: String,
        locale: UiLocale,
        ctx: egui::Context,
    },
}

pub(super) enum WorkerEvent {
    ConnectionTestDone {
        request_id: u64,
        result: Result<String, String>,
        outcomes: Vec<QuotaOutcome>,
    },
    TranslationDone {
        request_id: u64,
        source_lang_badge: String,
        target_lang: String,
        cards: Vec<SentenceCard>,
        fallback_from_dictionary: bool,
        outcomes: Vec<QuotaOutcome>,
    },
    DictionaryDone {
        request_id: u64,
        raw_input: String,
        from_lang: String,
        to_lang: String,
        lookup: DictionaryLookupItem,
        outcomes: Vec<QuotaOutcome>,
    },
    ExamplesDone {
        normalized_source: String,
        normalized_target: String,
        result: Result<Vec<DictionaryExample>, String>,
        outcomes: Vec<QuotaOutcome>,
    },
    QueryFailed {
        request_id: u64,
        error_message: String,
        outcomes: Vec<QuotaOutcome>,
    },
}

pub(super) fn spawn_azure_worker(
    window_hidden: Arc<AtomicBool>,
) -> (Sender<WorkerCommand>, Receiver<WorkerEvent>) {
    let (cmd_tx, cmd_rx) = mpsc::channel::<WorkerCommand>();
    let (evt_tx, evt_rx) = mpsc::channel::<WorkerEvent>();

    thread::spawn(move || {
        let client_init = AzureClient::try_new_raw();

        while let Ok(cmd) = cmd_rx.recv() {
            match cmd {
                WorkerCommand::ConnectionTest {
                    request_id,
                    auth,
                    locale,
                    ctx,
                } => {
                    let evt = match &client_init {
                        Ok(client) => {
                            let (res, outcome) = client.test_connection_locale(&auth, locale);
                            match res {
                                Ok(det) => WorkerEvent::ConnectionTestDone {
                                    request_id,
                                    result: Ok(i18n::format_worker_connection_test_ok(
                                        &det.language,
                                        det.score,
                                        locale,
                                    )),
                                    outcomes: vec![outcome],
                                },
                                Err(err) => WorkerEvent::ConnectionTestDone {
                                    request_id,
                                    result: Err(err.user_message),
                                    outcomes: vec![outcome],
                                },
                            }
                        }
                        Err(raw_init_err) => WorkerEvent::ConnectionTestDone {
                            request_id,
                            result: Err(i18n::format_http_client_init_err(raw_init_err, locale)),
                            outcomes: vec![],
                        },
                    };
                    let _ = evt_tx.send(evt);
                    if !window_hidden.load(Ordering::SeqCst) {
                        ctx.request_repaint();
                    }
                }

                WorkerCommand::ExecuteQuery {
                    request_id,
                    auth,
                    input_text,
                    routing,
                    used_chars_snapshot,
                    monthly_limit_chars,
                    hard_guard_enabled,
                    locale,
                    ctx,
                } => {
                    let evt = match &client_init {
                        Ok(client) => execute_query_on_worker_locale(
                            client,
                            request_id,
                            &auth,
                            &input_text,
                            &routing,
                            used_chars_snapshot,
                            monthly_limit_chars,
                            hard_guard_enabled,
                            locale,
                        ),
                        Err(raw_init_err) => WorkerEvent::QueryFailed {
                            request_id,
                            error_message: i18n::format_http_client_init_err(raw_init_err, locale),
                            outcomes: vec![],
                        },
                    };
                    let _ = evt_tx.send(evt);
                    if !window_hidden.load(Ordering::SeqCst) {
                        ctx.request_repaint();
                    }
                }

                WorkerCommand::FetchExamples {
                    auth,
                    from,
                    to,
                    normalized_source,
                    normalized_target,
                    locale,
                    ctx,
                } => {
                    let evt = match &client_init {
                        Ok(client) => {
                            let (res, outcome) = client.dictionary_examples_locale(
                                &auth,
                                &normalized_source,
                                &normalized_target,
                                &from,
                                &to,
                                locale,
                            );
                            match res {
                                Ok(item) => WorkerEvent::ExamplesDone {
                                    normalized_source,
                                    normalized_target,
                                    result: Ok(item.examples),
                                    outcomes: vec![outcome],
                                },
                                Err(err) => WorkerEvent::ExamplesDone {
                                    normalized_source,
                                    normalized_target,
                                    result: Err(err.user_message),
                                    outcomes: vec![outcome],
                                },
                            }
                        }
                        Err(raw_init_err) => WorkerEvent::ExamplesDone {
                            normalized_source,
                            normalized_target,
                            result: Err(i18n::format_http_client_init_err(raw_init_err, locale)),
                            outcomes: vec![],
                        },
                    };
                    let _ = evt_tx.send(evt);
                    if !window_hidden.load(Ordering::SeqCst) {
                        ctx.request_repaint();
                    }
                }
            }
        }
    });

    (cmd_tx, evt_rx)
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(super) fn execute_query_on_worker(
    client: &AzureClient,
    request_id: u64,
    auth: &AzureAuth,
    input_text: &str,
    routing: &RoutingParams,
    used_chars_snapshot: u64,
    monthly_limit_chars: u64,
    hard_guard_enabled: bool,
) -> WorkerEvent {
    execute_query_on_worker_locale(
        client,
        request_id,
        auth,
        input_text,
        routing,
        used_chars_snapshot,
        monthly_limit_chars,
        hard_guard_enabled,
        UiLocale::Ja,
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn execute_query_on_worker_locale(
    client: &AzureClient,
    request_id: u64,
    auth: &AzureAuth,
    input_text: &str,
    routing: &RoutingParams,
    used_chars_snapshot: u64,
    monthly_limit_chars: u64,
    hard_guard_enabled: bool,
    locale: UiLocale,
) -> WorkerEvent {
    let mut outcomes = Vec::new();
    let normalized_owned = normalize_input_lines(input_text);
    let effective_input = normalized_owned.as_str();
    let trimmed = effective_input.trim();

    let plan = match plan_request_locale(effective_input, routing, locale) {
        InitialRoute::Empty => {
            return WorkerEvent::QueryFailed {
                request_id,
                error_message: i18n::worker_err_empty_input(locale).to_string(),
                outcomes,
            };
        }
        InitialRoute::ValidationError(msg) => {
            return WorkerEvent::QueryFailed {
                request_id,
                error_message: msg,
                outcomes,
            };
        }
        InitialRoute::Ready(p) => p,
        InitialRoute::NeedsDetect { detect_sample } => {
            let (det_res, det_outcome) = client.detect_locale(auth, &detect_sample, locale);
            outcomes.push(det_outcome);
            match det_res {
                Ok(det) => {
                    match resolve_after_detect_locale(effective_input, routing, &det, locale) {
                        Ok(p) => p,
                        Err(msg) => {
                            return WorkerEvent::QueryFailed {
                                request_id,
                                error_message: msg,
                                outcomes,
                            };
                        }
                    }
                }
                Err(err) => {
                    return WorkerEvent::QueryFailed {
                        request_id,
                        error_message: err.user_message,
                        outcomes,
                    };
                }
            }
        }
    };

    let limit = if monthly_limit_chars == 0 {
        MONTHLY_F0_LIMIT_CHARS
    } else {
        monthly_limit_chars
    };

    match plan {
        ExecutionPlan::Translate { from, to } => {
            let cost = cost_translate(effective_input);
            if hard_guard_enabled && used_chars_snapshot.saturating_add(cost) > limit {
                return WorkerEvent::QueryFailed {
                    request_id,
                    error_message: i18n::format_worker_err_quota_blocked(limit, locale),
                    outcomes,
                };
            }

            let (res, outcome) =
                client.translate_locale(auth, effective_input, from.as_deref(), &to, locale);
            outcomes.push(outcome);
            match res {
                Ok(item) => {
                    let tr = &item.translations[0];
                    let cards =
                        build_sentence_cards(effective_input, &tr.text, tr.sent_len.as_ref());
                    let src_badge = from
                        .or_else(|| item.detected_language.as_ref().map(|d| d.language.clone()))
                        .unwrap_or_else(|| "auto".to_string());
                    WorkerEvent::TranslationDone {
                        request_id,
                        source_lang_badge: src_badge,
                        target_lang: to,
                        cards,
                        fallback_from_dictionary: false,
                        outcomes,
                    }
                }
                Err(err) => WorkerEvent::QueryFailed {
                    request_id,
                    error_message: err.user_message,
                    outcomes,
                },
            }
        }

        ExecutionPlan::DictionaryOnly { from, to } => {
            let cost = cost_dictionary_lookup(trimmed);
            if hard_guard_enabled && used_chars_snapshot.saturating_add(cost) > limit {
                return WorkerEvent::QueryFailed {
                    request_id,
                    error_message: i18n::format_worker_err_quota_blocked(limit, locale),
                    outcomes,
                };
            }

            let (res, outcome) =
                client.dictionary_lookup_locale(auth, trimmed, &from, &to, locale);
            outcomes.push(outcome);
            match res {
                Ok(lookup) => WorkerEvent::DictionaryDone {
                    request_id,
                    raw_input: effective_input.to_string(),
                    from_lang: from,
                    to_lang: to,
                    lookup,
                    outcomes,
                },
                Err(err) => {
                    let error_message = if err.is_http_bad_request() {
                        i18n::format_worker_err_dict_unsupported_pair(&from, &to, locale)
                    } else {
                        err.user_message
                    };
                    WorkerEvent::QueryFailed {
                        request_id,
                        error_message,
                        outcomes,
                    }
                }
            }
        }

        ExecutionPlan::DictionaryWithFallback {
            dict_from,
            dict_to,
            fallback_from,
            fallback_to,
        } => {
            let dict_cost = cost_dictionary_lookup(trimmed);
            if hard_guard_enabled && used_chars_snapshot.saturating_add(dict_cost) > limit {
                return WorkerEvent::QueryFailed {
                    request_id,
                    error_message: i18n::format_worker_err_quota_blocked(limit, locale),
                    outcomes,
                };
            }

            let (dict_res, dict_outcome) =
                client.dictionary_lookup_locale(auth, trimmed, &dict_from, &dict_to, locale);
            let dict_billed = if dict_outcome.http_status == 200 {
                dict_cost
            } else {
                0
            };
            outcomes.push(dict_outcome);

            let should_fallback_to_translate = match dict_res {
                Ok(lookup) if !lookup.translations.is_empty() => {
                    return WorkerEvent::DictionaryDone {
                        request_id,
                        raw_input: effective_input.to_string(),
                        from_lang: dict_from,
                        to_lang: dict_to,
                        lookup,
                        outcomes,
                    };
                }
                Ok(_) => true,
                Err(ref err) if err.is_http_bad_request() => true,
                Err(err) => {
                    return WorkerEvent::QueryFailed {
                        request_id,
                        error_message: err.user_message,
                        outcomes,
                    };
                }
            };

            debug_assert!(should_fallback_to_translate);
            let running_used = used_chars_snapshot.saturating_add(dict_billed);
            let trans_cost = cost_translate(effective_input);
            if hard_guard_enabled && running_used.saturating_add(trans_cost) > limit {
                return WorkerEvent::QueryFailed {
                    request_id,
                    error_message: i18n::format_worker_err_fallback_quota_blocked(limit, locale),
                    outcomes,
                };
            }

            let (tr_res, tr_outcome) = client.translate_locale(
                auth,
                effective_input,
                fallback_from.as_deref(),
                &fallback_to,
                locale,
            );
            outcomes.push(tr_outcome);
            match tr_res {
                Ok(item) => {
                    let tr = &item.translations[0];
                    let cards =
                        build_sentence_cards(effective_input, &tr.text, tr.sent_len.as_ref());
                    let src_badge = fallback_from
                        .or_else(|| item.detected_language.as_ref().map(|d| d.language.clone()))
                        .unwrap_or(dict_from);
                    WorkerEvent::TranslationDone {
                        request_id,
                        source_lang_badge: src_badge,
                        target_lang: fallback_to,
                        cards,
                        fallback_from_dictionary: true,
                        outcomes,
                    }
                }
                Err(err) => WorkerEvent::QueryFailed {
                    request_id,
                    error_message: err.user_message,
                    outcomes,
                },
            }
        }
    }
}

impl TranslatorApp {
    fn alloc_request_id(&mut self) -> u64 {
        let id = self.next_request_id;
        self.next_request_id = self.next_request_id.wrapping_add(1);
        id
    }

    pub(super) fn current_quota_usage(&self) -> &QuotaUsage {
        match &self.quota_store {
            Some(qs) => qs.usage(),
            None => &self.fallback_quota,
        }
    }

    fn sync_quota_period_now(&mut self) {
        let now = Utc::now();
        let locale = self.config.app_language;
        if let Some(qs) = &mut self.quota_store {
            if let Err(err) = qs.sync_utc_now_locale(now, locale) {
                self.set_status(err, true);
            }
        } else {
            self.fallback_quota
                .ensure_period(&format_utc_ym(now), &format_rfc3339_utc(now));
        }
    }

    fn record_quota_outcomes(&mut self, outcomes: &[QuotaOutcome]) {
        if outcomes.is_empty() {
            return;
        }
        let now = Utc::now();
        let ym = format_utc_ym(now);
        let ts = format_rfc3339_utc(now);
        let locale = self.config.app_language;
        if let Some(qs) = &mut self.quota_store {
            if let Err(err) = qs.record_outcomes_at_locale(&ym, &ts, outcomes, locale) {
                self.set_status(err, true);
            }
        } else {
            for outcome in outcomes {
                self.fallback_quota.apply_outcome(&ym, &ts, *outcome);
            }
        }
        self.manual_quota_draft = self.current_quota_usage().used_chars.to_string();
    }

    pub(super) fn resolve_auth_for_request(&mut self, allow_unsaved_draft: bool) -> Option<AzureAuth> {
        self.config.azure_endpoint = self.endpoint_draft.clone();
        self.config.azure_region = self.region_draft.clone();
        self.config.sanitize();
        self.endpoint_draft = self.config.azure_endpoint.clone();
        self.region_draft = self.config.azure_region.clone();

        if allow_unsaved_draft && !self.api_key_draft.trim().is_empty() {
            return Some(AzureAuth::new(
                self.config.azure_endpoint.clone(),
                self.config.azure_region.clone(),
                self.api_key_draft.trim().to_string(),
            ));
        }

        let locale = self.config.app_language;
        match self.cred_store.get_api_key_locale(locale) {
            Ok(Some(saved_key)) => {
                self.has_saved_api_key = true;
                Some(AzureAuth::new(
                    self.config.azure_endpoint.clone(),
                    self.config.azure_region.clone(),
                    saved_key,
                ))
            }
            Ok(None) => {
                self.has_saved_api_key = false;
                self.open_settings_modal(Some(SettingsTab::ApiQuota));
                self.set_status(i18n::status_missing_api_key_open_settings(locale), true);
                None
            }
            Err(err) => {
                self.set_status(err, true);
                None
            }
        }
    }

    pub(super) fn start_query(&mut self, ctx: &egui::Context, force_sentence: bool) {
        let override_mode = force_sentence.then_some(QueryMode::SentenceOnly);
        self.start_query_with_overrides(ctx, None, None, override_mode, !force_sentence);
    }

    pub(super) fn start_query_with_overrides(
        &mut self,
        ctx: &egui::Context,
        override_source_lang: Option<&str>,
        override_target_lang: Option<&str>,
        override_mode: Option<QueryMode>,
        consume_pending_replace: bool,
    ) {
        if consume_pending_replace
            && let Some(target_id) = self.pending_replace_entry_id
            && (!self.config.history_retain_mode || !self.history_log.contains_id(target_id))
        {
            self.pending_replace_entry_id = None;
        }

        let locale = self.config.app_language;
        if self.config.ocr_only_mode {
            self.set_status(
                crate::i18n::status_query_blocked_by_ocr_only(locale),
                false,
            );
            return;
        }
        if self.active_query_id.is_some() {
            return;
        }

        let effective_input = normalize_input_lines(&self.input_text);
        if effective_input.is_empty() {
            self.set_status(crate::i18n::status_enter_text_to_query(locale), false);
            return;
        }

        self.sync_quota_period_now();

        let trimmed = effective_input.trim();
        let routing = RoutingParams {
            source_lang: override_source_lang
                .unwrap_or(self.source_lang.as_str())
                .to_string(),
            target_lang: override_target_lang
                .unwrap_or(self.target_lang.as_str())
                .to_string(),
            mode: override_mode.unwrap_or(self.query_mode),
        };

        let estimated_min_cost = match plan_request_locale(&effective_input, &routing, locale) {
            InitialRoute::Empty => return,
            InitialRoute::ValidationError(msg) => {
                self.set_status(msg, true);
                return;
            }
            InitialRoute::NeedsDetect { .. } => {
                if routing.mode == QueryMode::SentenceOnly {
                    cost_translate(&effective_input)
                } else {
                    cost_dictionary_lookup(trimmed)
                }
            }
            InitialRoute::Ready(ExecutionPlan::Translate { .. }) => {
                cost_translate(&effective_input)
            }
            InitialRoute::Ready(ExecutionPlan::DictionaryOnly { .. })
            | InitialRoute::Ready(ExecutionPlan::DictionaryWithFallback { .. }) => {
                cost_dictionary_lookup(trimmed)
            }
        };

        if self
            .current_quota_usage()
            .would_exceed_hard_guard(estimated_min_cost, self.config.local_quota_hard_guard)
        {
            self.set_status(
                crate::i18n::format_status_preflight_quota_blocked(estimated_min_cost, locale),
                true,
            );
            return;
        }

        let Some(auth) = self.resolve_auth_for_request(false) else {
            return;
        };

        let latched_replace_id = if consume_pending_replace {
            self.pending_replace_entry_id.take()
        } else {
            None
        };

        let req_id = self.alloc_request_id();
        self.active_query_id = Some(req_id);
        self.in_flight_replace_entry_id = latched_replace_id;
        let usage = self.current_quota_usage().clone();

        self.set_status(crate::i18n::status_querying_azure(locale), false);

        if self
            .worker_tx
            .send(WorkerCommand::ExecuteQuery {
                request_id: req_id,
                auth,
                input_text: effective_input,
                routing,
                used_chars_snapshot: usage.used_chars,
                monthly_limit_chars: usage.monthly_limit_chars,
                hard_guard_enabled: self.config.local_quota_hard_guard,
                locale,
                ctx: ctx.clone(),
            })
            .is_err()
        {
            self.active_query_id = None;
            if let Some(target_id) = self.in_flight_replace_entry_id.take()
                && self.pending_replace_entry_id.is_none()
            {
                self.pending_replace_entry_id = Some(target_id);
            }
            self.set_status(crate::i18n::status_worker_send_failed(locale), true);
        }
    }

    pub(super) fn start_connection_test(&mut self, ctx: &egui::Context) {
        if self.active_conn_test_id.is_some() {
            return;
        }
        self.sync_quota_period_now();
        let Some(auth) = self.resolve_auth_for_request(true) else {
            return;
        };
        self.save_config();

        let locale = self.config.app_language;
        let req_id = self.alloc_request_id();
        self.active_conn_test_id = Some(req_id);
        self.set_status(crate::i18n::status_connection_test_running(locale), false);

        if self
            .worker_tx
            .send(WorkerCommand::ConnectionTest {
                request_id: req_id,
                auth,
                locale,
                ctx: ctx.clone(),
            })
            .is_err()
        {
            self.active_conn_test_id = None;
            self.set_status(crate::i18n::status_worker_send_failed(locale), true);
        }
    }

    pub(super) fn handle_toggle_example(
        &mut self,
        ctx: &egui::Context,
        normalized_source: String,
        normalized_target: String,
        from_lang: String,
        to_lang: String,
    ) {
        let mut need_network_fetch = false;
        if let ResultView::Dictionary(state) = &mut self.result_view {
            if state.expanded_targets.contains(&normalized_target) {
                state.expanded_targets.remove(&normalized_target);
                return;
            }
            state.expanded_targets.insert(normalized_target.clone());
            if !state.examples_cache.contains_key(&normalized_target)
                && !state.loading_examples_for.contains(&normalized_target)
            {
                need_network_fetch = true;
            }
        }

        if !need_network_fetch {
            return;
        }

        let locale = self.config.app_language;
        self.sync_quota_period_now();
        let ex_cost = cost_dictionary_examples(&normalized_source, &normalized_target);
        if self
            .current_quota_usage()
            .would_exceed_hard_guard(ex_cost, self.config.local_quota_hard_guard)
        {
            if let ResultView::Dictionary(state) = &mut self.result_view {
                state.expanded_targets.remove(&normalized_target);
            }
            self.set_status(
                crate::i18n::format_status_examples_quota_blocked(ex_cost, locale),
                true,
            );
            return;
        }

        let Some(auth) = self.resolve_auth_for_request(false) else {
            if let ResultView::Dictionary(state) = &mut self.result_view {
                state.expanded_targets.remove(&normalized_target);
            }
            return;
        };

        if let ResultView::Dictionary(state) = &mut self.result_view {
            state.loading_examples_for.insert(normalized_target.clone());
        }

        if self
            .worker_tx
            .send(WorkerCommand::FetchExamples {
                auth,
                from: from_lang,
                to: to_lang,
                normalized_source,
                normalized_target: normalized_target.clone(),
                locale,
                ctx: ctx.clone(),
            })
            .is_err()
        {
            if let ResultView::Dictionary(state) = &mut self.result_view {
                state.loading_examples_for.remove(&normalized_target);
            }
            self.set_status(crate::i18n::status_examples_send_failed(locale), true);
        }
    }

    pub(super) fn poll_worker_events(&mut self) {
        while let Ok(evt) = self.worker_rx.try_recv() {
            match evt {
                WorkerEvent::ConnectionTestDone {
                    request_id,
                    result,
                    outcomes,
                } => {
                    self.record_quota_outcomes(&outcomes);
                    if self.active_conn_test_id == Some(request_id) {
                        self.active_conn_test_id = None;
                    }
                    match result {
                        Ok(msg) => self.set_status(msg, false),
                        Err(err) => self.set_status(err, true),
                    }
                }

                WorkerEvent::TranslationDone {
                    request_id,
                    source_lang_badge,
                    target_lang,
                    cards,
                    fallback_from_dictionary,
                    outcomes,
                } => {
                    self.record_quota_outcomes(&outcomes);
                    if self.active_query_id != Some(request_id) {
                        continue;
                    }
                    self.active_query_id = None;
                    let card_count = cards.len();
                    self.copy_feedback = None;
                    let replace_target = self.in_flight_replace_entry_id.take();
                    let mut replaced_in_place = false;

                    if let Some(target_id) = replace_target {
                        if self.config.history_retain_mode && !cards.is_empty() {
                            let new_kind = HistoryEntryKind::Translation {
                                source_lang_badge: source_lang_badge.clone(),
                                target_lang: target_lang.clone(),
                                cards: cards.clone(),
                                fallback_from_dictionary,
                            };
                            if self.history_log.replace_kind_in_place(target_id, new_kind) {
                                self.latched_context_words.retain(|&(scope_id, _), _| {
                                    scope_id != Some(target_id) && scope_id.is_some()
                                });
                                replaced_in_place = true;
                            } else {
                                self.latched_context_words.clear();
                                self.history_log.push(HistoryEntryKind::Translation {
                                    source_lang_badge: source_lang_badge.clone(),
                                    target_lang: target_lang.clone(),
                                    cards: cards.clone(),
                                    fallback_from_dictionary,
                                });
                                self.scroll_history_to_bottom = true;
                            }
                        } else {
                            self.latched_context_words.clear();
                        }
                    } else {
                        self.latched_context_words.clear();
                        if self.config.history_retain_mode && !cards.is_empty() {
                            self.history_log.push(HistoryEntryKind::Translation {
                                source_lang_badge: source_lang_badge.clone(),
                                target_lang: target_lang.clone(),
                                cards: cards.clone(),
                                fallback_from_dictionary,
                            });
                            self.scroll_history_to_bottom = true;
                        }
                    }

                    self.result_view = ResultView::Translation {
                        source_lang_badge: source_lang_badge.clone(),
                        target_lang: target_lang.clone(),
                        cards,
                        fallback_from_dictionary,
                    };
                    let locale = self.config.app_language;
                    if replaced_in_place {
                        self.set_status(
                            crate::i18n::status_history_row_retranslated(locale),
                            false,
                        );
                    } else if fallback_from_dictionary {
                        self.set_status(
                            crate::i18n::format_status_translation_fallback_done(
                                &source_lang_badge,
                                &target_lang,
                                card_count,
                                locale,
                            ),
                            false,
                        );
                    } else {
                        self.set_status(
                            crate::i18n::format_status_translation_done(
                                &source_lang_badge,
                                &target_lang,
                                card_count,
                                locale,
                            ),
                            false,
                        );
                    }
                }

                WorkerEvent::DictionaryDone {
                    request_id,
                    raw_input,
                    from_lang,
                    to_lang,
                    lookup,
                    outcomes,
                } => {
                    self.record_quota_outcomes(&outcomes);
                    if self.active_query_id != Some(request_id) {
                        continue;
                    }
                    self.active_query_id = None;
                    let count = lookup.translations.len();
                    self.copy_feedback = None;
                    let dict_state = Box::new(DictionaryViewState {
                        raw_input,
                        from_lang: from_lang.clone(),
                        to_lang: to_lang.clone(),
                        lookup,
                        expanded_targets: HashSet::new(),
                        examples_cache: HashMap::new(),
                        loading_examples_for: HashSet::new(),
                    });
                    let replace_target = self.in_flight_replace_entry_id.take();
                    let mut replaced_in_place = false;

                    if let Some(target_id) = replace_target {
                        if self.config.history_retain_mode {
                            let summary_kind = dictionary_view_to_summary_kind(&dict_state);
                            if self.history_log.replace_kind_in_place(target_id, summary_kind) {
                                self.latched_context_words.retain(|&(scope_id, _), _| {
                                    scope_id != Some(target_id) && scope_id.is_some()
                                });
                                replaced_in_place = true;
                            } else {
                                self.latched_context_words.clear();
                                self.history_log
                                    .push(dictionary_view_to_summary_kind(&dict_state));
                                self.scroll_history_to_bottom = true;
                            }
                        } else {
                            self.latched_context_words.clear();
                        }
                    } else {
                        self.latched_context_words.clear();
                        if self.config.history_retain_mode {
                            self.history_log
                                .push(dictionary_view_to_summary_kind(&dict_state));
                            self.scroll_history_to_bottom = true;
                        }
                    }

                    let locale = self.config.app_language;
                    self.result_view = ResultView::Dictionary(dict_state);
                    if replaced_in_place {
                        self.set_status(
                            crate::i18n::status_history_row_dict_updated(locale),
                            false,
                        );
                    } else if count == 0 {
                        self.set_status(
                            crate::i18n::format_status_dict_no_entries(
                                &from_lang, &to_lang, locale,
                            ),
                            false,
                        );
                    } else {
                        self.set_status(
                            crate::i18n::format_status_dict_done(
                                &from_lang, &to_lang, count, locale,
                            ),
                            false,
                        );
                    }
                }

                WorkerEvent::ExamplesDone {
                    normalized_source,
                    normalized_target,
                    result,
                    outcomes,
                    ..
                } => {
                    self.record_quota_outcomes(&outcomes);
                    if let ResultView::Dictionary(state) = &mut self.result_view
                        && state.lookup.normalized_source == normalized_source
                    {
                        state.loading_examples_for.remove(&normalized_target);
                        match result {
                            Ok(examples) => {
                                let n = examples.len();
                                let locale = self.config.app_language;
                                state
                                    .examples_cache
                                    .insert(normalized_target.clone(), examples);
                                self.set_status(
                                    crate::i18n::format_status_examples_loaded(
                                        &normalized_target,
                                        n,
                                        locale,
                                    ),
                                    false,
                                );
                            }
                            Err(err) => {
                                state.expanded_targets.remove(&normalized_target);
                                self.set_status(err, true);
                            }
                        }
                    }
                }

                WorkerEvent::QueryFailed {
                    request_id,
                    error_message,
                    outcomes,
                } => {
                    self.record_quota_outcomes(&outcomes);
                    if self.active_query_id == Some(request_id) {
                        self.active_query_id = None;
                        if let Some(target_id) = self.in_flight_replace_entry_id.take()
                            && self.config.history_retain_mode
                            && self.history_log.contains_id(target_id)
                            && self.pending_replace_entry_id.is_none()
                        {
                            self.pending_replace_entry_id = Some(target_id);
                        }
                    }
                    self.set_status(error_message, true);
                }
            }
        }
    }
}
