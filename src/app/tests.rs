use super::*;
use eframe::egui::Modifiers;

fn enter_key_event(modifiers: Modifiers) -> egui::Event {
    egui::Event::Key {
        key: Key::Enter,
        physical_key: Some(Key::Enter),
        pressed: true,
        repeat: false,
        modifiers,
    }
}

#[test]
fn japanese_ime_enter_guard_blocks_submission_during_ime_events() {
    // Bare Enter with focus and zero IME events -> BareEnter submission
    let normal_events = vec![enter_key_event(Modifiers::NONE)];
    assert_eq!(
        evaluate_ime_safe_submit(&normal_events, true, true, false),
        SubmitTrigger::BareEnter
    );

    // Bare Enter when an Ime(Commit) or Ime(Preedit) event exists in frame -> BLOCKED
    let ime_commit_frame = vec![
        egui::Event::Ime(egui::ImeEvent::Commit("変換確定".to_string())),
        enter_key_event(Modifiers::NONE),
    ];
    assert_eq!(
        evaluate_ime_safe_submit(&ime_commit_frame, true, true, false),
        SubmitTrigger::None
    );

    // Bare Enter while preedit was active -> BLOCKED
    assert_eq!(
        evaluate_ime_safe_submit(&normal_events, true, true, true),
        SubmitTrigger::None
    );

    // Shift+Enter -> inserts newline (SubmitTrigger::None)
    let shift_enter = vec![enter_key_event(Modifiers::SHIFT)];
    assert_eq!(
        evaluate_ime_safe_submit(&shift_enter, true, true, false),
        SubmitTrigger::None
    );

    // Ctrl+Enter -> ALWAYS submits regardless of enter_to_submit checkbox
    let ctrl_enter = vec![enter_key_event(Modifiers::CTRL)];
    assert_eq!(
        evaluate_ime_safe_submit(&ctrl_enter, false, false, false),
        SubmitTrigger::CtrlEnter
    );
}

#[test]
fn sentence_card_copy_icon_button_receives_hover_and_primary_click_with_context_menus() {
    let cards = build_sentence_cards("Cats sleep.", "猫は眠る。", None);
    assert_eq!(cards.len(), 1);
    let card = &cards[0];

    let ctx = egui::Context::default();
    let screen_rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(640.0, 360.0));
    let mut latched_words = HashMap::new();

    let mut run_card_frame = |events: Vec<egui::Event>| {
        let raw_input = egui::RawInput {
            screen_rect: Some(screen_rect),
            events,
            ..Default::default()
        };
        let mut copy_rect = Rect::NOTHING;
        let mut copy_hovered = false;
        let mut copy_clicked = false;
        let mut copy_feedback = None;
        let mut deferred = None;
        let mut status = None;

        let _ = ctx.run(raw_input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let pointer_pos =
                    ctx.input(|i| i.pointer.interact_pos().or_else(|| i.pointer.hover_pos()));
                let resp = render_sentence_card(
                    ui,
                    ctx,
                    card,
                    None,
                    false,
                    true,
                    false,
                    15.0,
                    pointer_pos,
                    &mut latched_words,
                    &mut copy_feedback,
                    &mut deferred,
                    &mut status,
                );
                copy_rect = resp.rect;
                copy_hovered = resp.hovered();
                copy_clicked = resp.clicked();
            });
        });

        (copy_rect, copy_hovered, copy_clicked, copy_feedback, status)
    };

    // Pass 1: Initial layout pass establishes widget rects in egui memory.
    let (copy_rect, _, _, _, _) = run_card_frame(Vec::new());
    assert!(
        (copy_rect.width() - 30.0).abs() < 1e-3 && (copy_rect.height() - 26.0).abs() < 1e-3,
        "Unexpected copy button rect: {copy_rect:?}"
    );
    let target_pos = copy_rect.center();

    // Pass 2: Move pointer over copy_icon_button and press Primary mouse button.
    let (_, hovered_on_press, clicked_on_press, _, _) = run_card_frame(vec![
        egui::Event::PointerMoved(target_pos),
        egui::Event::PointerButton {
            pos: target_pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        },
    ]);
    assert!(
        hovered_on_press,
        "Expected copy_icon_button to be hovered (unoccluded by outer Frame)"
    );
    assert!(!clicked_on_press);

    // Pass 3: Release Primary mouse button over copy_icon_button -> must fire clicked()!
    let (_, hovered_on_release, clicked_on_release, copy_feedback, status) =
        run_card_frame(vec![
            egui::Event::PointerMoved(target_pos),
            egui::Event::PointerButton {
                pos: target_pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            },
        ]);
    assert!(hovered_on_release);
    assert!(
        clicked_on_release,
        "Expected primary click on Sentence Card copy_icon_button to succeed"
    );
    assert_eq!(copy_feedback, Some(CopyTargetId::SentenceCard(0)));
    assert_eq!(status.as_deref(), Some("#1 の訳文をコピーしました。"));
}

#[test]
fn dark_and_light_reading_palettes_maintain_high_contrast() {
    let (dark_editor, dark_primary, dark_secondary) = reading_palette(true);
    assert_eq!(dark_editor, Color32::from_rgb(243, 246, 252));
    assert_eq!(dark_primary, Color32::from_rgb(243, 246, 252));
    assert_eq!(dark_secondary, Color32::from_rgb(186, 198, 216));
    assert!(dark_editor.r() >= 235 && dark_editor.g() >= 235 && dark_editor.b() >= 235);
    assert!(dark_primary.r() >= 235 && dark_primary.g() >= 235 && dark_primary.b() >= 235);
    assert!(
        dark_secondary.r() >= 175 && dark_secondary.g() >= 175 && dark_secondary.b() >= 175
    );

    let (light_editor, light_primary, light_secondary) = reading_palette(false);
    assert_eq!(light_editor, Color32::from_rgb(15, 23, 42));
    assert_eq!(light_primary, Color32::from_rgb(15, 23, 42));
    assert_eq!(light_secondary, Color32::from_rgb(71, 85, 105));
    assert!(light_primary.r() <= 30 && light_primary.g() <= 30 && light_primary.b() <= 50);
    assert!(light_secondary.r() <= 90 && light_secondary.g() <= 95);
}

#[test]
fn ime_confirmation_enter_never_inserts_newline_in_multiline_text_edit() {
    fn key_enter(pressed: bool, repeat: bool, modifiers: Modifiers) -> egui::Event {
        egui::Event::Key {
            key: Key::Enter,
            physical_key: Some(Key::Enter),
            pressed,
            repeat,
            modifiers,
        }
    }

    let screen_rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(640.0, 360.0));
    let input_id = Id::new(INPUT_TEXT_EDIT_ID);

    for enter_to_submit in [true, false] {
        let ctx = egui::Context::default();
        let mut text = String::new();
        let mut ime_preedit_active = false;
        let mut suppress_ime_enter_until_release = false;

        let run_editor_frame = |ctx: &egui::Context,
                                text: &mut String,
                                enter_to_submit: bool,
                                ime_preedit_active: &mut bool,
                                suppress_until_release: &mut bool,
                                events: Vec<egui::Event>| {
            let mut trigger = SubmitTrigger::None;
            let raw_input = egui::RawInput {
                screen_rect: Some(screen_rect),
                events,
                ..Default::default()
            };
            let _ = ctx.run(raw_input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let has_focus = ctx.memory(|m| m.has_focus(input_id));
                    trigger = ctx.input_mut(|i| {
                        filter_input_ime_and_enter_events(
                            &mut i.events,
                            enter_to_submit,
                            has_focus,
                            ime_preedit_active,
                            suppress_until_release,
                        )
                    });
                    ui.add(
                        egui::TextEdit::multiline(text)
                            .id(input_id)
                            .desired_width(f32::INFINITY),
                    );
                });
            });
            trigger
        };

        // Initial layout + focus acquisition on TextEdit::multiline
        let _ = run_editor_frame(
            &ctx,
            &mut text,
            enter_to_submit,
            &mut ime_preedit_active,
            &mut suppress_ime_enter_until_release,
            Vec::new(),
        );
        ctx.memory_mut(|m| m.request_focus(input_id));

        // Case A: Windows sends standalone Ime(Enabled) on focus, then Preedit("じっき"),
        // then same-frame [Key(Enter, pressed: true), Ime(Disabled), Ime(Commit("実機")), Ime(Disabled), Key(Enter, pressed: false)].
        let trig_enabled = run_editor_frame(
            &ctx,
            &mut text,
            enter_to_submit,
            &mut ime_preedit_active,
            &mut suppress_ime_enter_until_release,
            vec![egui::Event::Ime(egui::ImeEvent::Enabled)],
        );
        assert_eq!(trig_enabled, SubmitTrigger::None);
        assert!(!ime_preedit_active);

        let trig_preedit_a = run_editor_frame(
            &ctx,
            &mut text,
            enter_to_submit,
            &mut ime_preedit_active,
            &mut suppress_ime_enter_until_release,
            vec![egui::Event::Ime(egui::ImeEvent::Preedit(
                "じっき".to_string(),
            ))],
        );
        assert_eq!(trig_preedit_a, SubmitTrigger::None);
        assert!(ime_preedit_active);

        let trig_commit_a = run_editor_frame(
            &ctx,
            &mut text,
            enter_to_submit,
            &mut ime_preedit_active,
            &mut suppress_ime_enter_until_release,
            vec![
                key_enter(true, false, Modifiers::NONE),
                egui::Event::Ime(egui::ImeEvent::Disabled),
                egui::Event::Ime(egui::ImeEvent::Commit("実機".to_string())),
                egui::Event::Ime(egui::ImeEvent::Disabled),
                key_enter(false, false, Modifiers::NONE),
            ],
        );
        assert_eq!(trig_commit_a, SubmitTrigger::None);
        assert_eq!(
            text, "実機",
            "Same-frame IME confirmation Enter inserted newline when enter_to_submit={enter_to_submit}"
        );
        assert!(!ime_preedit_active);
        assert!(!suppress_ime_enter_until_release);

        // Case B: Split-frame IME confirmation + held auto-repeat Enter across frames
        let _ = run_editor_frame(
            &ctx,
            &mut text,
            enter_to_submit,
            &mut ime_preedit_active,
            &mut suppress_ime_enter_until_release,
            vec![egui::Event::Ime(egui::ImeEvent::Preedit(
                "かくにん".to_string(),
            ))],
        );
        assert!(ime_preedit_active);

        // Frame 2: VK_PROCESSKEY Key(Enter, pressed: true) arrives one frame BEFORE Ime(Commit)
        let trig_split_press = run_editor_frame(
            &ctx,
            &mut text,
            enter_to_submit,
            &mut ime_preedit_active,
            &mut suppress_ime_enter_until_release,
            vec![key_enter(true, false, Modifiers::NONE)],
        );
        assert_eq!(trig_split_press, SubmitTrigger::None);
        assert!(suppress_ime_enter_until_release);

        // Frame 3: Ime(Commit("確認")) + Ime(Disabled) (key still held down -> suppress_ime_enter_until_release stays true)
        let trig_split_commit = run_editor_frame(
            &ctx,
            &mut text,
            enter_to_submit,
            &mut ime_preedit_active,
            &mut suppress_ime_enter_until_release,
            vec![
                egui::Event::Ime(egui::ImeEvent::Commit("確認".to_string())),
                egui::Event::Ime(egui::ImeEvent::Disabled),
            ],
        );
        assert_eq!(trig_split_commit, SubmitTrigger::None);
        assert_eq!(text, "実機確認");
        assert!(suppress_ime_enter_until_release);

        // Frame 4: Held auto-repeat Key(Enter, repeat: true) followed by Key(Enter, pressed: false)
        let trig_repeat_release = run_editor_frame(
            &ctx,
            &mut text,
            enter_to_submit,
            &mut ime_preedit_active,
            &mut suppress_ime_enter_until_release,
            vec![
                key_enter(true, true, Modifiers::NONE),
                key_enter(false, false, Modifiers::NONE),
            ],
        );
        assert_eq!(trig_repeat_release, SubmitTrigger::None);
        assert_eq!(
            text, "実機確認",
            "Split-frame/repeat IME Enter inserted newline when enter_to_submit={enter_to_submit}"
        );
        assert!(!suppress_ime_enter_until_release);

        // Case C: Normal English/post-commit bare Enter after standalone Ime(Enabled)
        let _ = run_editor_frame(
            &ctx,
            &mut text,
            enter_to_submit,
            &mut ime_preedit_active,
            &mut suppress_ime_enter_until_release,
            vec![egui::Event::Ime(egui::ImeEvent::Enabled)],
        );
        let trig_normal_enter = run_editor_frame(
            &ctx,
            &mut text,
            enter_to_submit,
            &mut ime_preedit_active,
            &mut suppress_ime_enter_until_release,
            vec![
                key_enter(true, false, Modifiers::NONE),
                key_enter(false, false, Modifiers::NONE),
            ],
        );
        if enter_to_submit {
            assert_eq!(trig_normal_enter, SubmitTrigger::BareEnter);
            assert_eq!(text, "実機確認");
        } else {
            assert_eq!(trig_normal_enter, SubmitTrigger::None);
            assert_eq!(text, "実機確認\n");
        }

        // Case D: Shift+Enter ALWAYS inserts '\n' without submitting
        let expected_after_shift = format!("{text}\n");
        let trig_shift_enter = run_editor_frame(
            &ctx,
            &mut text,
            enter_to_submit,
            &mut ime_preedit_active,
            &mut suppress_ime_enter_until_release,
            vec![
                key_enter(true, false, Modifiers::SHIFT),
                key_enter(false, false, Modifiers::SHIFT),
            ],
        );
        assert_eq!(trig_shift_enter, SubmitTrigger::None);
        assert_eq!(text, expected_after_shift);
    }
}

#[test]
fn dictionary_examples_accent_bar_renders_multi_pair_layout_without_id_collisions() {
    let examples = vec![
        DictionaryExample {
            source_prefix: "You can ".to_string(),
            source_term: "override".to_string(),
            source_suffix: " the default setting.".to_string(),
            target_prefix: "既定の設定を".to_string(),
            target_term: "上書き".to_string(),
            target_suffix: "できます。".to_string(),
        },
        DictionaryExample {
            source_prefix: "Manual ".to_string(),
            source_term: "override".to_string(),
            source_suffix: " is available during emergencies.".to_string(),
            target_prefix: "緊急時には手動での".to_string(),
            target_term: "上書き".to_string(),
            target_suffix: "操作が可能です。".to_string(),
        },
        DictionaryExample {
            source_prefix: "When multiple configuration layers exist, local policies "
                .to_string(),
            source_term: "override".to_string(),
            source_suffix:
                " inherited global defaults across every active workspace environment."
                    .to_string(),
            target_prefix: "複数の設定レイヤーが存在する場合、ローカルポリシーは全体の既定値を"
                .to_string(),
            target_term: "上書き".to_string(),
            target_suffix: "してすべてのアクティブな環境に適用されます。".to_string(),
        },
    ];

    let screen_rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(380.0, 480.0));

    for dark in [true, false] {
        let ctx = egui::Context::default();
        let (_, primary_fg, secondary_fg) = reading_palette(dark);
        let (hl_bg, hl_fg) = if dark {
            (
                Color32::from_rgb(217, 119, 6),
                Color32::from_rgb(255, 251, 235),
            )
        } else {
            (
                Color32::from_rgb(254, 240, 138),
                Color32::from_rgb(15, 23, 42),
            )
        };

        let mut last_rects = Vec::new();
        for _pass in 0..2 {
            let raw_input = egui::RawInput {
                screen_rect: Some(screen_rect),
                ..Default::default()
            };
            let _ = ctx.run(raw_input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    paint_subtle_card_divider(ui, dark);
                    ui.add_space(8.0);
                    last_rects = render_dictionary_examples_list(
                        ui,
                        0,
                        &examples,
                        dark,
                        14.5,
                        primary_fg,
                        secondary_fg,
                        hl_bg,
                        hl_fg,
                    );
                });
            });
        }

        assert_eq!(last_rects.len(), 3);
        for (idx, r) in last_rects.iter().enumerate() {
            assert!(
                r.width() > 100.0 && r.height() > 20.0,
                "Invalid example pair #{idx} rect in dark={dark}: {r:?}"
            );
        }
        // Verify exact 11.0 px inter-pair spacing rhythm and multi-line expansion on pair #3
        assert!(((last_rects[1].min.y - last_rects[0].max.y) - 11.0).abs() < 0.5);
        assert!(((last_rects[2].min.y - last_rects[1].max.y) - 11.0).abs() < 0.5);
        assert!(
            last_rects[2].height() >= last_rects[0].height(),
            "Multi-line wrapped example pair must expand vertically"
        );
    }
}

#[test]
fn settings_modal_five_section_cards_align_columns_cleanly() {
    assert!((SETTINGS_LABEL_COL_WIDTH - 144.0).abs() < f32::EPSILON);

    let screen_rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(960.0, 1480.0));

    for dark in [true, false] {
        for modal_width in [520.0_f32, 532.0_f32, 580.0_f32] {
            let ctx = egui::Context::default();
            ctx.options_mut(|o| o.warn_on_id_clash = true);
            let (cmd_tx, _cmd_rx) = mpsc::channel();
            let (_evt_tx, evt_rx) = mpsc::channel();
            let (_capture_tx, capture_rx) = mpsc::channel();
            let (ocr_tx, _ocr_cmd_rx) = mpsc::channel();
            let (ocr_evt_tx, ocr_rx) = mpsc::channel();
            let cred_store: Arc<dyn CredentialStore> =
                Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));

            let mut cfg = AppConfig {
                dark_mode: dark,
                font_size: 15.0,
                ..AppConfig::default()
            };
            cfg.sanitize();

            let mut app = TranslatorApp {
                endpoint_draft: cfg.azure_endpoint.clone(),
                region_draft: cfg.azure_region.clone(),
                config: cfg,
                config_store: None,
                quota_store: None,
                fallback_quota: QuotaUsage::default(),
                cred_store,
                loaded_system_fonts: HashMap::new(),
                loaded_cjk_fallback_fonts: Vec::new(),
                applied_font_key: Some(("Yu Gothic UI".to_string(), false, UiLocale::Ja)),
                applied_theme_key: None,
                source_lang: AUTO_LANG_CODE.to_string(),
                target_lang: "ja".to_string(),
                query_mode: QueryMode::Auto,
                input_text: String::new(),
                ime_preedit_active: false,
                suppress_ime_enter_until_release: false,
                result_view: ResultView::Empty,
                history_log: HistoryLog::new(),
                hide_source_text: false,
                list_edit_mode: false,
                pending_replace_entry_id: None,
                in_flight_replace_entry_id: None,
                last_deleted_entry: None,
                drag_ghost_anchor: None,
                scroll_history_to_bottom: false,
                latched_context_words: HashMap::new(),
                copy_feedback: None,
                worker_tx: cmd_tx,
                worker_rx: evt_rx,
                next_request_id: 1,
                active_query_id: None,
                active_conn_test_id: None,
                show_settings_modal: true,
                settings_viewport_open_initial_size: DEFAULT_SETTINGS_WINDOW_SIZE,
                pending_focus_settings_viewport: false,
                active_settings_tab: SettingsTab::AppearanceTray,
                settings_lang_search_query: String::new(),
                settings_selected_priority_lang: Some("ja".to_string()),
                settings_selected_available_lang: Some("sv".to_string()),
                last_toolbar_metrics: TestToolbarMetrics::default(),
                api_key_draft: String::new(),
                show_api_key: false,
                has_saved_api_key: true,
                manual_quota_draft: "12500".to_string(),
                confirm_quota_reset: false,
                status_message: String::new(),
                status_is_error: false,
                pending_programmatic_resize_frames: 0,
                tray_handle: None,
                window_hidden: Arc::new(AtomicBool::new(false)),
                exit_requested: false,
                recording_hotkey: None,
                hotkey_record_hint: None,
                toggle_hotkey_status: HotkeyRegStatus::Disabled,
                ocr_hotkey_status: HotkeyRegStatus::Disabled,
                capture_ctrl: None,
                capture_rx,
                ocr_tx,
                ocr_evt_tx,
                ocr_rx,
                ocr_in_flight: false,
                ocr_models_dir: PathBuf::from("models"),
                ocr_manifest: crate::ocr::manifest::builtin_models_manifest(),
                installed_ocr_models: Vec::new(),
                active_ocr_model_id_shared: Arc::new(Mutex::new("en-ocrs".to_string())),
                ocr_manifest_url_draft: String::new(),
                ocr_manifest_fetch_in_flight: false,
                active_ocr_download: None,
                ctrl_v_down_latched: false,
            };

            let mut run_modal_pass = |tab: SettingsTab, font_size: f32| {
                app.active_settings_tab = tab;
                app.config.font_size = font_size;
                app.sync_fonts_and_visuals(&ctx);
                let mut metrics = SettingsModalLayoutMetrics::default();
                let modal_screen_rect =
                    Rect::from_min_size(Pos2::ZERO, egui::vec2(modal_width, screen_rect.height()));
                let raw_input = egui::RawInput {
                    screen_rect: Some(modal_screen_rect),
                    ..Default::default()
                };
                let _ = ctx.run(raw_input, |ctx| {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE)
                        .show(ctx, |ui| {
                            ui.set_min_width(modal_width);
                            ui.set_max_width(modal_width);
                            metrics = app.render_settings_modal_contents(ctx, ui);
                        });
                });
                metrics
            };

            let mut all_col2_x_15 = Vec::new();
            let mut all_col2_x_22 = Vec::new();

            for tab in SettingsTab::ALL {
                // Warm-up + measure at default 15.0 px and max 22.0 px body font size
                let _ = run_modal_pass(tab, 15.0);
                let m15 = run_modal_pass(tab, 15.0);
                let m22 = run_modal_pass(tab, 22.0);

                let expected_cards = match tab {
                    SettingsTab::AppearanceTray => 2,
                    SettingsTab::TranslationLanguage => 1,
                    SettingsTab::Ocr => 2,
                    SettingsTab::ApiQuota => 2,
                };
                assert_eq!(m15.card_rects.len(), expected_cards);
                assert_eq!(m22.card_rects.len(), expected_cards);
                assert_eq!(m15.col2_left_x.len(), expected_cards);
                assert_eq!(m22.col2_left_x.len(), expected_cards);

                // Stationary 4-tab horizontal strip across 15.0 px -> 22.0 px body font size
                assert_eq!(m15.tab_rects.len(), 4);
                assert_eq!(m22.tab_rects.len(), 4);
                for idx in 0..4 {
                    assert!(
                        (m15.tab_rects[idx].min.x - m22.tab_rects[idx].min.x).abs() < 0.5
                            && (m15.tab_rects[idx].min.y - m22.tab_rects[idx].min.y).abs() < 0.5
                            && (m15.tab_rects[idx].width() - m22.tab_rects[idx].width()).abs()
                                < 0.5
                            && (m15.tab_rects[idx].height() - m22.tab_rects[idx].height()).abs()
                                < 0.5,
                        "Tab #{idx} shifted when body font_size changed 15->22 on {tab:?}: {:?} vs {:?}",
                        m15.tab_rects[idx],
                        m22.tab_rects[idx]
                    );
                }

                for m in [&m15, &m22] {
                    let ref_tab_cy = m.tab_rects[0].center().y;
                    for (idx, tr) in m.tab_rects.iter().enumerate() {
                        assert!(
                            (tr.center().y - ref_tab_cy).abs() <= 0.5,
                            "Tab #{idx} wrapped off single horizontal row on {tab:?}: {tr:?}"
                        );
                    }
                    for i in 0..3 {
                        assert!(
                            m.tab_rects[i].right() + 5.5 <= m.tab_rects[i + 1].left(),
                            "Tabs #{i} and #{} overlapped or lost gap at width={modal_width}: {:?}",
                            i + 1,
                            m.tab_rects
                        );
                    }
                    assert!(
                        m.tab_rects[3].right() <= modal_width + 0.5,
                        "Rightmost tab overflowed modal_width={modal_width}: {:?}",
                        m.tab_rects[3]
                    );

                    // Verify 12.0 px inter-card spacing on 2-card tabs
                    for pair in m.card_rects.windows(2) {
                        assert!(
                            ((pair[1].min.y - pair[0].max.y) - 12.0).abs() < 0.5,
                            "Expected 12.0px spacing between cards on {tab:?} at width={modal_width}, got {} ({pair:?})",
                            pair[1].min.y - pair[0].max.y
                        );
                    }

                    match tab {
                        SettingsTab::AppearanceTray => {}
                        SettingsTab::TranslationLanguage => {
                            // Verify zero horizontal overflow and clean 3-column geometry in "翻訳・言語設定"
                            let card_lang = m.card_rects[0];
                            let inner_left = card_lang.min.x + 15.0;
                            let inner_right = card_lang.max.x - 15.0;
                            for (name, r) in [
                                ("fallback_combo", m.fallback_combo_rect),
                                ("restore_defaults_btn", m.restore_defaults_btn_rect),
                                ("priority_list_frame", m.priority_list_frame_rect),
                                ("center_actions_col", m.center_actions_col_rect),
                                ("available_list_frame", m.available_list_frame_rect),
                                ("lang_search_input", m.lang_search_input_rect),
                                ("lang_search_clear_btn", m.lang_search_clear_btn_rect),
                                ("add_lang_btn", m.add_lang_btn_rect),
                                ("remove_lang_btn", m.remove_lang_btn_rect),
                                ("move_up_btn", m.move_up_btn_rect),
                                ("move_down_btn", m.move_down_btn_rect),
                            ] {
                                assert!(
                                    r.width() >= 20.0 && r.height() >= 20.0,
                                    "Invalid TranslationLanguage widget rect {name} at width={modal_width}: {r:?}"
                                );
                                assert!(
                                    r.min.x >= inner_left - 1.0 && r.max.x <= inner_right + 1.0,
                                    "TranslationLanguage widget {name} ({r:?}) overflowed card inner bounds [{inner_left}, {inner_right}] at width={modal_width}"
                                );
                            }

                            assert!(
                                m.restore_defaults_btn_rect.width() >= 103.5,
                                "Restore Defaults button must reserve >= 104px for English localization: {:?}",
                                m.restore_defaults_btn_rect
                            );
                            assert!(
                                m.priority_list_frame_rect.max.x <= m.add_lang_btn_rect.min.x - 4.0
                                    && m.add_lang_btn_rect.max.x
                                        <= m.available_list_frame_rect.min.x - 4.0,
                                "3-column In/Out customizer columns collided at width={modal_width}: left={:?}, center_btn={:?}, right={:?}",
                                m.priority_list_frame_rect,
                                m.add_lang_btn_rect,
                                m.available_list_frame_rect
                            );
                            assert!(
                                (m.priority_list_frame_rect.min.y
                                    - m.available_list_frame_rect.min.y)
                                    .abs()
                                    < 0.5
                                    && (m.priority_list_frame_rect.max.y
                                        - m.available_list_frame_rect.max.y)
                                        .abs()
                                        < 0.5,
                                "Left and Right list boxes misaligned vertically: {:?} vs {:?}",
                                m.priority_list_frame_rect,
                                m.available_list_frame_rect
                            );
                            assert!(
                                m.lang_search_input_rect.max.x
                                    <= m.lang_search_clear_btn_rect.min.x + 0.5
                                    && m.lang_search_clear_btn_rect.max.x
                                        <= m.available_list_frame_rect.max.x + 1.0,
                                "Search input ({:?}) and clear button ({:?}) collided or overflowed right pane ({:?})",
                                m.lang_search_input_rect,
                                m.lang_search_clear_btn_rect,
                                m.available_list_frame_rect
                            );
                        }
                        SettingsTab::Ocr => {}
                        SettingsTab::ApiQuota => {
                            // Verify Endpoint input, Region input, and API key [表示]/[隠す] button align flush on right edge
                            assert!(
                                (m.endpoint_rect.max.x - m.region_rect.max.x).abs() < 1.0,
                                "Endpoint and Region right edges differ: {:?} vs {:?}",
                                m.endpoint_rect,
                                m.region_rect
                            );
                            assert!(
                                (m.endpoint_rect.max.x - m.api_toggle_btn_rect.max.x).abs() < 1.0,
                                "Endpoint right edge and API toggle button right edge differ: {:?} vs {:?}",
                                m.endpoint_rect,
                                m.api_toggle_btn_rect
                            );
                        }
                    }
                }

                if tab == SettingsTab::AppearanceTray {
                    // Verify pinned modal font metrics keep the font-size slider stationary when font_size changes 15 -> 22 px
                    assert!(
                        (m15.font_slider_rect.min.y - m22.font_slider_rect.min.y).abs() < 1.0
                            && (m15.font_slider_rect.height() - m22.font_slider_rect.height())
                                .abs()
                                < 1.0,
                        "Font-size slider shifted when body font_size changed 15->22: {:?} vs {:?}",
                        m15.font_slider_rect,
                        m22.font_slider_rect
                    );
                }

                all_col2_x_15.extend_from_slice(&m15.col2_left_x);
                all_col2_x_22.extend_from_slice(&m22.col2_left_x);
            }

            assert_eq!(all_col2_x_15.len(), 7);
            assert_eq!(all_col2_x_22.len(), 7);
            for col2_list in [&all_col2_x_15, &all_col2_x_22] {
                for &x in &col2_list[1..] {
                    assert!(
                        (col2_list[0] - x).abs() < 1.0,
                        "Column 2 left edges misaligned across all 7 cards in 4 tabs at width={modal_width}: {col2_list:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn hotkey_recording_captures_modified_keys_rejects_bare_keys_and_clears() {
    let ctx = egui::Context::default();
    let cred_store: Arc<dyn CredentialStore> =
        Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));
    let mut app = TranslatorApp::new(
        &ctx,
        AppConfig::default(),
        None,
        None,
        cred_store,
        None,
        None,
    );

    let key_press = |key: Key, modifiers: egui::Modifiers| egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    };

    // 1. Bare Key::S without modifiers is rejected with guidance message; stays in recording mode.
    app.recording_hotkey = Some(HotkeySlot::ToggleWindow);
    let mut events = vec![key_press(Key::S, egui::Modifiers::NONE)];
    app.handle_hotkey_recording_input(&mut events);
    assert!(events.is_empty());
    assert_eq!(app.recording_hotkey, Some(HotkeySlot::ToggleWindow));
    assert_eq!(app.config.toggle_window_hotkey, HotkeyBinding::default());
    assert!(
        app.hotkey_record_hint
            .as_ref()
            .is_some_and(|(slot, msg)| *slot == HotkeySlot::ToggleWindow
                && msg.contains("Ctrl / Alt / Shift"))
    );

    // 2. Alt + Shift + Key::S records HotkeyBinding { enabled: true, alt: true, shift: true, vk: Some(0x53), .. }.
    let alt_shift = egui::Modifiers {
        alt: true,
        shift: true,
        ..egui::Modifiers::NONE
    };
    let mut events = vec![key_press(Key::S, alt_shift)];
    app.handle_hotkey_recording_input(&mut events);
    assert_eq!(app.recording_hotkey, None);
    assert!(app.hotkey_record_hint.is_none());
    assert_eq!(
        app.config.toggle_window_hotkey,
        HotkeyBinding {
            enabled: true,
            ctrl: false,
            alt: true,
            shift: true,
            win: false,
            vk: Some(0x53),
        }
    );
    assert_eq!(
        app.config.toggle_window_hotkey.format_display(),
        "Alt + Shift + S"
    );

    // 3. Duplicate combo against the other slot is rejected and stays in recording mode.
    app.recording_hotkey = Some(HotkeySlot::OcrCapture);
    let mut events = vec![key_press(Key::S, alt_shift)];
    app.handle_hotkey_recording_input(&mut events);
    assert_eq!(app.recording_hotkey, Some(HotkeySlot::OcrCapture));
    assert_eq!(app.config.ocr_capture_hotkey, HotkeyBinding::default());
    assert!(
        app.hotkey_record_hint
            .as_ref()
            .is_some_and(|(slot, msg)| *slot == HotkeySlot::OcrCapture && msg.contains("同じ"))
    );

    // 4. Key::Escape cancels recording without mutating existing binding.
    app.recording_hotkey = Some(HotkeySlot::ToggleWindow);
    let mut events = vec![key_press(Key::Escape, egui::Modifiers::NONE)];
    app.handle_hotkey_recording_input(&mut events);
    assert_eq!(app.recording_hotkey, None);
    assert_eq!(
        app.config.toggle_window_hotkey.format_display(),
        "Alt + Shift + S"
    );

    // 5. Key::Backspace without modifiers clears assigned binding back to 未設定.
    app.recording_hotkey = Some(HotkeySlot::ToggleWindow);
    let mut events = vec![key_press(Key::Backspace, egui::Modifiers::NONE)];
    app.handle_hotkey_recording_input(&mut events);
    assert_eq!(app.recording_hotkey, None);
    assert_eq!(app.config.toggle_window_hotkey, HotkeyBinding::default());
    assert_eq!(app.config.toggle_window_hotkey.format_display(), "未設定");
}

#[test]
fn close_to_tray_intercepts_window_close_and_wake_resyncs_visibility() {
    let ctx = egui::Context::default();
    let cred_store: Arc<dyn CredentialStore> =
        Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));
    let mut app = TranslatorApp::new(
        &ctx,
        AppConfig::default(),
        None,
        None,
        cred_store,
        None,
        None,
    );
    assert!(app.config.close_to_tray);

    let mut frame = eframe::Frame::_new_kittest();

    // Simulate user clicking window 'X' (`ViewportEvent::Close`) while `close_to_tray == true`
    let mut close_input = egui::RawInput::default();
    close_input
        .viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .events
        .push(egui::ViewportEvent::Close);

    let close_output = ctx.run(close_input, |ctx| {
        eframe::App::update(&mut app, ctx, &mut frame);
    });
    let root_cmds = &close_output.viewport_output[&egui::ViewportId::ROOT].commands;
    assert!(root_cmds.contains(&egui::ViewportCommand::CancelClose));
    assert!(root_cmds.contains(&egui::ViewportCommand::Visible(false)));
    assert!(app.window_hidden.load(Ordering::SeqCst));

    // Simulate waking window from tray/hotkey: must re-sync Visible(true), Minimized(false), and Focus
    let wake_output = ctx.run(egui::RawInput::default(), |ctx| {
        app.emit_wake_and_focus_viewport_cmds(ctx);
    });
    let wake_cmds = &wake_output.viewport_output[&egui::ViewportId::ROOT].commands;
    assert!(wake_cmds.contains(&egui::ViewportCommand::Visible(true)));
    assert!(wake_cmds.contains(&egui::ViewportCommand::Minimized(false)));
    assert!(wake_cmds.contains(&egui::ViewportCommand::Focus));
    assert!(!app.window_hidden.load(Ordering::SeqCst));

    // When `close_to_tray == false`, clicking 'X' must NOT emit `CancelClose`
    app.config.close_to_tray = false;
    let mut direct_exit_input = egui::RawInput::default();
    direct_exit_input
        .viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .events
        .push(egui::ViewportEvent::Close);
    let exit_output = ctx.run(direct_exit_input, |ctx| {
        eframe::App::update(&mut app, ctx, &mut frame);
    });
    let exit_cmds = &exit_output.viewport_output[&egui::ViewportId::ROOT].commands;
    assert!(!exit_cmds.contains(&egui::ViewportCommand::CancelClose));
}

#[test]
fn ocr_result_replaces_input_text_and_respects_ocr_auto_translate_flag() {
    let ctx = egui::Context::default();
    let (worker_tx, worker_cmd_rx) = mpsc::channel();
    let (_worker_evt_tx, worker_rx) = mpsc::channel();
    let (_capture_tx, capture_rx) = mpsc::channel();
    let (ocr_tx, _ocr_cmd_rx) = mpsc::channel();
    let (ocr_evt_tx, ocr_rx) = mpsc::channel();
    let cred_store: Arc<dyn CredentialStore> =
        Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));

    let cfg = AppConfig::default();
    assert!(!cfg.ocr_auto_translate);

    let mut app = TranslatorApp {
        endpoint_draft: cfg.azure_endpoint.clone(),
        region_draft: cfg.azure_region.clone(),
        config: cfg,
        config_store: None,
        quota_store: None,
        fallback_quota: QuotaUsage::default(),
        cred_store,
        loaded_system_fonts: HashMap::new(),
        loaded_cjk_fallback_fonts: Vec::new(),
        applied_font_key: Some(("Yu Gothic UI".to_string(), false, UiLocale::Ja)),
        applied_theme_key: None,
        source_lang: AUTO_LANG_CODE.to_string(),
        target_lang: "ja".to_string(),
        query_mode: QueryMode::Auto,
        input_text: "Previous text that must be overwritten".to_string(),
        ime_preedit_active: false,
        suppress_ime_enter_until_release: false,
        result_view: ResultView::Empty,
        history_log: HistoryLog::new(),
        hide_source_text: false,
        list_edit_mode: false,
        pending_replace_entry_id: None,
        in_flight_replace_entry_id: None,
        last_deleted_entry: None,
        drag_ghost_anchor: None,
        scroll_history_to_bottom: false,
        latched_context_words: HashMap::new(),
        copy_feedback: None,
        worker_tx,
        worker_rx,
        next_request_id: 1,
        active_query_id: None,
        active_conn_test_id: None,
        show_settings_modal: false,
        settings_viewport_open_initial_size: DEFAULT_SETTINGS_WINDOW_SIZE,
        pending_focus_settings_viewport: false,
        active_settings_tab: SettingsTab::AppearanceTray,
        settings_lang_search_query: String::new(),
        settings_selected_priority_lang: None,
        settings_selected_available_lang: None,
        last_toolbar_metrics: TestToolbarMetrics::default(),
        api_key_draft: String::new(),
        show_api_key: false,
        has_saved_api_key: true,
        manual_quota_draft: "0".to_string(),
        confirm_quota_reset: false,
        status_message: String::new(),
        status_is_error: false,
        pending_programmatic_resize_frames: 0,
        tray_handle: None,
        window_hidden: Arc::new(AtomicBool::new(true)),
        exit_requested: false,
        recording_hotkey: None,
        hotkey_record_hint: None,
        toggle_hotkey_status: HotkeyRegStatus::Disabled,
        ocr_hotkey_status: HotkeyRegStatus::Disabled,
        capture_ctrl: None,
        capture_rx,
        ocr_tx,
        ocr_evt_tx,
        ocr_rx,
        ocr_in_flight: false,
        ocr_models_dir: PathBuf::from("models"),
        ocr_manifest: crate::ocr::manifest::builtin_models_manifest(),
        installed_ocr_models: Vec::new(),
        active_ocr_model_id_shared: Arc::new(Mutex::new("en-ocrs".to_string())),
        ocr_manifest_url_draft: String::new(),
        ocr_manifest_fetch_in_flight: false,
        active_ocr_download: None,
        ctrl_v_down_latched: false,
    };

    // 1. Non-empty OCR text replaces existing `input_text` (3-A), wakes viewport, and stops
    // without dispatching any Azure API worker command when `ocr_auto_translate == false` (5-B).
    let out1 = ctx.run(egui::RawInput::default(), |ctx| {
        app.apply_ocr_inference_result(
            ctx,
            OcrSourceKind::TrayMenu,
            Ok("Recognized English paragraph from screen.".to_string()),
        );
    });
    assert_eq!(app.input_text, "Recognized English paragraph from screen.");
    assert!(!app.window_hidden.load(Ordering::SeqCst));
    let root_cmds = &out1.viewport_output[&egui::ViewportId::ROOT].commands;
    assert!(root_cmds.contains(&egui::ViewportCommand::Visible(true)));
    assert!(root_cmds.contains(&egui::ViewportCommand::Focus));
    assert!(
        worker_cmd_rx.try_recv().is_err(),
        "ocr_auto_translate == false must dispatch zero Azure API requests (0 F0 chars)"
    );
    assert!(!app.status_is_error);
    assert!(app.status_message.contains("OCR完了"));

    // 2. Empty/whitespace OCR result leaves existing `input_text` untouched and consumes 0 F0 quota.
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        app.apply_ocr_inference_result(ctx, OcrSourceKind::TrayMenu, Ok("   \n\t  ".to_string()));
    });
    assert_eq!(app.input_text, "Recognized English paragraph from screen.");
    assert!(worker_cmd_rx.try_recv().is_err());
    assert!(!app.status_is_error);
    assert_eq!(
        app.status_message,
        "画像内にテキストが検出されませんでした。"
    );

    // 3. When `ocr_auto_translate == true`, non-empty OCR text overwrites `input_text` and dispatches query.
    app.config.ocr_auto_translate = true;
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        app.apply_ocr_inference_result(
            ctx,
            OcrSourceKind::GlobalHotkey,
            Ok("Auto translate this sentence.".to_string()),
        );
    });
    assert_eq!(app.input_text, "Auto translate this sentence.");
    match worker_cmd_rx.try_recv() {
        Ok(WorkerCommand::ExecuteQuery { input_text, .. }) => {
            assert_eq!(input_text, "Auto translate this sentence.");
        }
        other => panic!(
            "Expected ExecuteQuery worker command, got {}",
            other.is_ok()
        ),
    }
}

#[test]
fn startup_without_api_key_does_not_force_settings_modal_and_ocr_only_clears_gear_attention() {
    let ctx = egui::Context::default();

    // 1. No saved API key + default config (`ocr_only_mode == false`):
    // Settings modal stays closed (`false`), status guides user, and gear shows attention badge.
    let empty_store_1: Arc<dyn CredentialStore> =
        Arc::new(crate::credentials::InMemoryCredStore::new());
    let mut app_default = TranslatorApp::new(
        &ctx,
        AppConfig::default(),
        None,
        None,
        empty_store_1,
        None,
        None,
    );
    assert!(!app_default.has_saved_api_key);
    assert!(!app_default.show_settings_modal);
    assert_eq!(
        app_default.status_message,
        "APIキー未設定（設定から登録、または「OCRのみ」で利用可能）"
    );
    assert!(app_default.settings_gear_needs_attention());

    // Enabling `ocr_only_mode` dynamically suppresses the Settings gear warning badge.
    app_default.config.ocr_only_mode = true;
    assert!(!app_default.settings_gear_needs_attention());

    // 2. No saved API key + `ocr_only_mode == true` at startup:
    let empty_store_2: Arc<dyn CredentialStore> =
        Arc::new(crate::credentials::InMemoryCredStore::new());
    let app_ocr_only = TranslatorApp::new(
        &ctx,
        AppConfig {
            ocr_only_mode: true,
            ..AppConfig::default()
        },
        None,
        None,
        empty_store_2,
        None,
        None,
    );
    assert!(!app_ocr_only.show_settings_modal);
    assert!(!app_ocr_only.settings_gear_needs_attention());
    assert_eq!(
        app_ocr_only.status_message,
        "OCRのみモード（ローカル抽出・API消費なし）"
    );

    // 3. No saved API key + `ocr_only_mode == false` + `ocr_auto_translate == true` + `ocr_auto_copy == true`:
    // OCR completion must NOT force `show_settings_modal = true`, still copies text, and skips auto-translate cleanly.
    app_default.config.ocr_only_mode = false;
    app_default.config.ocr_auto_translate = true;
    app_default.config.ocr_auto_copy = true;
    let out = ctx.run(egui::RawInput::default(), |ctx| {
        app_default.apply_ocr_inference_result(
            ctx,
            OcrSourceKind::GlobalHotkey,
            Ok("No-key extracted sentence.".to_string()),
        );
    });
    assert!(!app_default.show_settings_modal);
    assert_eq!(app_default.input_text, "No-key extracted sentence.");
    assert!(
        out.platform_output
            .commands
            .contains(&egui::OutputCommand::CopyText(
                "No-key extracted sentence.".to_string()
            ))
    );
    assert_eq!(
        app_default.status_message,
        "OCR抽出完了（APIキー未設定のため自動翻訳をスキップしました）・コピー済"
    );
}

#[test]
fn ocr_auto_copy_and_ocr_only_mode_populate_clipboard_and_history_without_azure_calls() {
    let ctx = egui::Context::default();
    let (worker_tx, worker_cmd_rx) = mpsc::channel();
    let (_worker_evt_tx, worker_rx) = mpsc::channel();
    let (_capture_tx, capture_rx) = mpsc::channel();
    let (ocr_tx, _ocr_cmd_rx) = mpsc::channel();
    let (ocr_evt_tx, ocr_rx) = mpsc::channel();
    let cred_store: Arc<dyn CredentialStore> =
        Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));

    let cfg = AppConfig {
        ocr_auto_copy: true,
        ocr_only_mode: true,
        ocr_auto_translate: true,
        history_retain_mode: true,
        ..AppConfig::default()
    };

    let mut app = TranslatorApp {
        endpoint_draft: cfg.azure_endpoint.clone(),
        region_draft: cfg.azure_region.clone(),
        config: cfg,
        config_store: None,
        quota_store: None,
        fallback_quota: QuotaUsage::default(),
        cred_store,
        loaded_system_fonts: HashMap::new(),
        loaded_cjk_fallback_fonts: Vec::new(),
        applied_font_key: Some(("Yu Gothic UI".to_string(), false, UiLocale::Ja)),
        applied_theme_key: None,
        source_lang: AUTO_LANG_CODE.to_string(),
        target_lang: "ja".to_string(),
        query_mode: QueryMode::Auto,
        input_text: String::new(),
        ime_preedit_active: false,
        suppress_ime_enter_until_release: false,
        result_view: ResultView::Empty,
        history_log: HistoryLog::new(),
        hide_source_text: false,
        list_edit_mode: false,
        pending_replace_entry_id: None,
        in_flight_replace_entry_id: None,
        last_deleted_entry: None,
        drag_ghost_anchor: None,
        scroll_history_to_bottom: false,
        latched_context_words: HashMap::new(),
        copy_feedback: None,
        worker_tx,
        worker_rx,
        next_request_id: 1,
        active_query_id: None,
        active_conn_test_id: None,
        show_settings_modal: false,
        settings_viewport_open_initial_size: DEFAULT_SETTINGS_WINDOW_SIZE,
        pending_focus_settings_viewport: false,
        active_settings_tab: SettingsTab::AppearanceTray,
        settings_lang_search_query: String::new(),
        settings_selected_priority_lang: None,
        settings_selected_available_lang: None,
        last_toolbar_metrics: TestToolbarMetrics::default(),
        api_key_draft: String::new(),
        show_api_key: false,
        has_saved_api_key: true,
        manual_quota_draft: "0".to_string(),
        confirm_quota_reset: false,
        status_message: String::new(),
        status_is_error: false,
        pending_programmatic_resize_frames: 0,
        tray_handle: None,
        window_hidden: Arc::new(AtomicBool::new(false)),
        exit_requested: false,
        recording_hotkey: None,
        hotkey_record_hint: None,
        toggle_hotkey_status: HotkeyRegStatus::Disabled,
        ocr_hotkey_status: HotkeyRegStatus::Disabled,
        capture_ctrl: None,
        capture_rx,
        ocr_tx,
        ocr_evt_tx,
        ocr_rx,
        ocr_in_flight: false,
        ocr_models_dir: PathBuf::from("models"),
        ocr_manifest: crate::ocr::manifest::builtin_models_manifest(),
        installed_ocr_models: Vec::new(),
        active_ocr_model_id_shared: Arc::new(Mutex::new("en-ocrs".to_string())),
        ocr_manifest_url_draft: String::new(),
        ocr_manifest_fetch_in_flight: false,
        active_ocr_download: None,
        ctrl_v_down_latched: false,
    };

    let out1 = ctx.run(egui::RawInput::default(), |ctx| {
        app.apply_ocr_inference_result(
            ctx,
            OcrSourceKind::TrayMenu,
            Ok("First OCR paragraph.".to_string()),
        );
    });
    assert_eq!(app.input_text, "First OCR paragraph.");
    assert!(
        out1.platform_output
            .commands
            .contains(&egui::OutputCommand::CopyText(
                "First OCR paragraph.".to_string()
            ))
    );
    assert!(!app.show_settings_modal);
    assert!(worker_cmd_rx.try_recv().is_err());
    assert_eq!(app.history_log.len(), 1);
    assert!(app.scroll_history_to_bottom);
    assert!(matches!(
        &app.result_view,
        ResultView::OcrOnly { extracted_text, source }
            if extracted_text == "First OCR paragraph."
                && *source == OcrSourceKind::TrayMenu
                && source.label(UiLocale::Ja) == "トレイメニュー"
                && source.label(UiLocale::En) == "Tray Menu"
    ));

    let out2 = ctx.run(egui::RawInput::default(), |ctx| {
        app.apply_ocr_inference_result(
            ctx,
            OcrSourceKind::GlobalHotkey,
            Ok("Second OCR paragraph.".to_string()),
        );
    });
    assert_eq!(app.input_text, "Second OCR paragraph.");
    assert!(
        out2.platform_output
            .commands
            .contains(&egui::OutputCommand::CopyText(
                "Second OCR paragraph.".to_string()
            ))
    );
    assert!(worker_cmd_rx.try_recv().is_err());
    assert_eq!(app.history_log.len(), 2);
    assert_eq!(
        app.history_log.format_all_for_copy(false),
        "First OCR paragraph.\n\nSecond OCR paragraph."
    );

    // Direct query invocation is also suppressed while `ocr_only_mode == true`.
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        app.start_query(ctx, false);
    });
    assert!(worker_cmd_rx.try_recv().is_err());
}

#[test]
fn history_retain_mode_renders_multiple_entries_with_hide_source_and_zero_id_collisions() {
    let ctx = egui::Context::default();
    ctx.options_mut(|o| o.warn_on_id_clash = true);

    let cred_store: Arc<dyn CredentialStore> =
        Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));
    let mut app = TranslatorApp::new(
        &ctx,
        AppConfig {
            split_orientation: SplitOrientation::TopBottom,
            ..AppConfig::default()
        },
        None,
        None,
        cred_store,
        None,
        None,
    );

    // Seed active One-Shot Translation into empty `history_log` on `false -> true` retain toggle.
    app.result_view = ResultView::Translation {
        source_lang_badge: "EN".to_string(),
        target_lang: "JA".to_string(),
        cards: vec![SentenceCard {
            index: 0,
            source_text: "First source sentence.".to_string(),
            translated_text: "1番目の訳文。".to_string(),
        }],
        fallback_from_dictionary: false,
    };
    app.set_history_retain_mode(true);
    assert!(app.config.history_retain_mode);
    assert_eq!(app.history_log.len(), 1);
    let id1 = app.history_log.entries()[0].id;

    // Append a second Translation entry (also having `card.index == 0`), an OcrOnly entry, and a DictionarySummary entry.
    let id2 = app.history_log.push(HistoryEntryKind::Translation {
        source_lang_badge: "EN".to_string(),
        target_lang: "JA".to_string(),
        cards: vec![SentenceCard {
            index: 0,
            source_text: "Second source sentence.".to_string(),
            translated_text: "2番目の訳文。".to_string(),
        }],
        fallback_from_dictionary: false,
    });
    let id3 = app.history_log.push(HistoryEntryKind::OcrOnly {
        extracted_text: "Raw OCR line stays visible.".to_string(),
        source: OcrSourceKind::GlobalHotkey,
    });
    let id4 = app.history_log.push(HistoryEntryKind::DictionarySummary {
        source_lang_badge: "EN".to_string(),
        target_lang: "JA".to_string(),
        headword: "override".to_string(),
        groups: vec![DictionarySummaryGroup {
            pos_label: "NOUN".to_string(),
            terms: vec!["上書き".to_string()],
        }],
    });
    assert_eq!([id1, id2, id3, id4], [1, 2, 3, 4]);
    app.scroll_history_to_bottom = true;

    // Verify compact minimum viewport width (480.0 x 360.0 in TopBottom orientation) renders full App cleanly.
    let mut frame = eframe::Frame::_new_kittest();
    let min_viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(MIN_WINDOW_WIDTH, 360.0));
    for hide_src in [false, true] {
        app.hide_source_text = hide_src;
        for _ in 0..2 {
            let raw = egui::RawInput {
                screen_rect: Some(min_viewport),
                ..Default::default()
            };
            let _ = ctx.run(raw, |ctx| {
                eframe::App::update(&mut app, ctx, &mut frame);
            });
        }
    }
    assert!(!app.scroll_history_to_bottom);

    // Render all 4 entries directly to measure heights across `hide_source_text = false` vs `true`
    // and verify primary clicks hit Entry #2's copy button (`card.index == 0`) with zero ID collision against Entry #1 (`card.index == 0`).
    let test_rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(MIN_WINDOW_WIDTH, 720.0));
    let mut latched = HashMap::new();

    let mut run_entries_pass = |hide_source: bool, events: Vec<egui::Event>| {
        let mut trans1_h = 0.0_f32;
        let mut trans2_copy_rect = Rect::NOTHING;
        let mut ocr_h = 0.0_f32;
        let mut dict_h = 0.0_f32;
        let mut copy_feedback = None;
        let mut deferred = None;
        let mut status = None;

        let out = ctx.run(
            egui::RawInput {
                screen_rect: Some(test_rect),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let ptr = ctx
                        .input(|i| i.pointer.interact_pos().or_else(|| i.pointer.hover_pos()));
                    for entry in app.history_log.entries() {
                        let row_resp = ui.push_id(("history_entry", entry.id), |ui| {
                            match &entry.kind {
                                HistoryEntryKind::Translation { cards, .. } => {
                                    let r = render_sentence_card(
                                        ui,
                                        ctx,
                                        &cards[0],
                                        Some(entry.id),
                                        hide_source,
                                        true,
                                        false,
                                        15.0,
                                        ptr,
                                        &mut latched,
                                        &mut copy_feedback,
                                        &mut deferred,
                                        &mut status,
                                    );
                                    if entry.id == id2 {
                                        trans2_copy_rect = r.rect;
                                    }
                                }
                                HistoryEntryKind::OcrOnly {
                                    extracted_text,
                                    source,
                                } => {
                                    let _ = render_ocr_only_card(
                                        ui,
                                        ctx,
                                        extracted_text,
                                        *source,
                                        Some(entry.id),
                                        true,
                                        false,
                                        15.0,
                                        &mut copy_feedback,
                                        &mut deferred,
                                        &mut status,
                                    );
                                }
                                HistoryEntryKind::DictionarySummary {
                                    source_lang_badge,
                                    target_lang,
                                    headword,
                                    groups,
                                } => {
                                    let _ = render_dictionary_summary_card(
                                        ui,
                                        ctx,
                                        entry,
                                        source_lang_badge,
                                        target_lang,
                                        headword,
                                        groups,
                                        true,
                                        false,
                                        15.0,
                                        &mut copy_feedback,
                                        &mut status,
                                    );
                                }
                            }
                        });
                        if entry.id == id1 {
                            trans1_h = row_resp.response.rect.height();
                        } else if entry.id == id3 {
                            ocr_h = row_resp.response.rect.height();
                        } else if entry.id == id4 {
                            dict_h = row_resp.response.rect.height();
                        }
                    }
                });
            },
        );
        (
            trans1_h,
            trans2_copy_rect,
            ocr_h,
            dict_h,
            copy_feedback,
            out,
        )
    };

    let (t1_full_h, _, ocr_full_h, dict_full_h, _, _) =
        run_entries_pass(false, Vec::new());
    let (t1_hidden_h, _, ocr_hidden_h, dict_hidden_h, _, _) =
        run_entries_pass(true, Vec::new());

    assert!(
        t1_hidden_h < t1_full_h - 8.0,
        "Translation card should shrink when hide_source_text=true ({t1_hidden_h} vs {t1_full_h})"
    );
    assert!(
        (ocr_hidden_h - ocr_full_h).abs() < 0.5,
        "OcrOnly card must remain visible when hide_source_text=true"
    );
    assert!(
        (dict_hidden_h - dict_full_h).abs() < 0.5,
        "DictionarySummary card must remain visible when hide_source_text=true"
    );

    // Re-establish `hide_source = false` widget rects in egui memory, then click Entry #2's
    // SentenceCard(index=0) copy button -> must copy Entry #2 (NOT Entry #1).
    let (_, copy2_rect, _, _, _, _) = run_entries_pass(false, Vec::new());
    let target = copy2_rect.center();
    let _ = run_entries_pass(
        false,
        vec![
            egui::Event::PointerMoved(target),
            egui::Event::PointerButton {
                pos: target,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
        ],
    );
    let (_, _, _, _, feedback, release_out) = run_entries_pass(
        false,
        vec![
            egui::Event::PointerMoved(target),
            egui::Event::PointerButton {
                pos: target,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            },
        ],
    );
    assert_eq!(feedback, Some(CopyTargetId::HistorySentenceCard(id2, 0)));
    assert!(
        release_out
            .platform_output
            .commands
            .contains(&egui::OutputCommand::CopyText("2番目の訳文。".to_string()))
    );

    // Clear-All empties `history_log` and resets `result_view` to `Empty`.
    app.clear_all_outputs();
    assert!(app.history_log.is_empty());
    assert!(matches!(app.result_view, ResultView::Empty));
    assert_eq!(app.status_message, "出力履歴をクリアしました。");
}

fn read_test_result_pane_metrics(ctx: &egui::Context) -> TestResultPaneMetrics {
    ctx.data(|d| {
        d.get_temp::<TestResultPaneMetrics>(Id::new("test_result_pane_metrics"))
            .unwrap_or_default()
    })
}

#[test]
fn list_edit_mode_toggle_visibility_and_auto_reset_lifecycle() {
    let ctx = egui::Context::default();
    ctx.options_mut(|o| o.warn_on_id_clash = true);

    let cred_store: Arc<dyn CredentialStore> =
        Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));
    let mut app = TranslatorApp::new(
        &ctx,
        AppConfig {
            split_orientation: SplitOrientation::TopBottom,
            history_retain_mode: false,
            ..AppConfig::default()
        },
        None,
        None,
        cred_store,
        None,
        None,
    );

    let mut frame = eframe::Frame::_new_kittest();
    let min_viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(MIN_WINDOW_WIDTH, 360.0));
    let mut run_app_pass = |app: &mut TranslatorApp, events: Vec<egui::Event>| {
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(min_viewport),
                events,
                ..Default::default()
            },
            |ctx| {
                eframe::App::update(app, ctx, &mut frame);
            },
        );
        read_test_result_pane_metrics(&ctx)
    };

    // 1. When `history_retain_mode == false`, `"編集"` pill is completely absent.
    let _ = run_app_pass(&mut app, Vec::new());
    let m_no_retain = run_app_pass(&mut app, Vec::new());
    assert!(
        m_no_retain.edit_pill_rect.is_none(),
        "Edit pill must be hidden when history_retain_mode == false"
    );

    // 2. Enable `history_retain_mode = true` and populate entries: `"編集"` pill appears and
    // fits cleanly on a single row within the 520.0 px minimum viewport width without overlap.
    app.set_history_retain_mode(true);
    let id1 = app.history_log.push(HistoryEntryKind::OcrOnly {
        extracted_text: "Sample row 1".to_string(),
        source: OcrSourceKind::GlobalHotkey,
    });
    let _ = run_app_pass(&mut app, Vec::new());
    let m_retain = run_app_pass(&mut app, Vec::new());
    let edit_rect = m_retain
        .edit_pill_rect
        .expect("Edit pill must appear when history_retain_mode == true");

    assert!(m_retain.retain_pill_rect.min.x >= 0.0);
    assert!(m_retain.retain_pill_rect.max.x <= m_retain.hide_source_pill_rect.min.x + 0.5);
    assert!(m_retain.hide_source_pill_rect.max.x <= edit_rect.min.x + 0.5);
    assert!(
        edit_rect.max.x < m_retain.copy_all_rect.min.x,
        "Edit pill ({edit_rect:?}) overlapped Copy-All ({:?}) at 520px width",
        m_retain.copy_all_rect
    );
    assert!(m_retain.copy_all_rect.max.x <= m_retain.clear_all_rect.min.x + 0.5);
    assert!(
        m_retain.clear_all_rect.max.x <= MIN_WINDOW_WIDTH,
        "Clear-All overflowed 520px viewport: {:?}",
        m_retain.clear_all_rect
    );
    assert!((edit_rect.center().y - m_retain.retain_pill_rect.center().y).abs() < 0.5);
    assert!((edit_rect.center().y - m_retain.clear_all_rect.center().y).abs() < 0.5);

    // 3. Click `"編集"` pill on -> verify session-only (zero persistence in serialized AppConfig).
    let edit_center = edit_rect.center();
    let _ = run_app_pass(
        &mut app,
        vec![
            egui::Event::PointerMoved(edit_center),
            egui::Event::PointerButton {
                pos: edit_center,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
        ],
    );
    let _ = run_app_pass(
        &mut app,
        vec![
            egui::Event::PointerMoved(edit_center),
            egui::Event::PointerButton {
                pos: edit_center,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            },
        ],
    );
    assert!(app.list_edit_mode);
    app.toggle_redo_history_entry(&ctx, id1);
    assert_eq!(app.pending_replace_entry_id, Some(id1));

    let serialized_cfg =
        serde_json::to_string(&app.config).expect("AppConfig serialization must succeed");
    assert!(!serialized_cfg.contains("list_edit_mode"));
    assert!(!serialized_cfg.contains("pending_replace"));

    // 4. Escape key cancels `pending_replace_entry_id` without exiting `list_edit_mode`.
    let _ = run_app_pass(
        &mut app,
        vec![egui::Event::Key {
            key: Key::Escape,
            physical_key: Some(Key::Escape),
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }],
    );
    assert!(app.list_edit_mode);
    assert_eq!(app.pending_replace_entry_id, None);
    assert_eq!(app.status_message, "ロウの差し替え待機を解除しました。");

    // 5. Toggling `"編集"` off resets `list_edit_mode` and `pending_replace_entry_id`.
    app.toggle_redo_history_entry(&ctx, id1);
    assert_eq!(app.pending_replace_entry_id, Some(id1));
    app.set_list_edit_mode(false);
    assert!(!app.list_edit_mode);
    assert_eq!(app.pending_replace_entry_id, None);

    // 6. Toggling `"履歴保持"` off resets `list_edit_mode` and `pending_replace_entry_id`.
    app.set_list_edit_mode(true);
    app.toggle_redo_history_entry(&ctx, id1);
    assert!(app.list_edit_mode);
    assert_eq!(app.pending_replace_entry_id, Some(id1));
    app.set_history_retain_mode(false);
    assert!(!app.list_edit_mode);
    assert_eq!(app.pending_replace_entry_id, None);

    // 7. Clicking Clear-All (`clear_all_outputs`) resets `list_edit_mode` and `pending_replace_entry_id`.
    app.set_history_retain_mode(true);
    app.set_list_edit_mode(true);
    app.toggle_redo_history_entry(&ctx, id1);
    app.clear_all_outputs();
    assert!(!app.list_edit_mode);
    assert_eq!(app.pending_replace_entry_id, None);
    assert!(app.history_log.is_empty());
}

#[test]
fn list_edit_mode_delete_and_in_place_redo_via_ocr_only_and_re_ocr() {
    let ctx = egui::Context::default();
    ctx.options_mut(|o| o.warn_on_id_clash = true);

    let (worker_tx, worker_cmd_rx) = mpsc::channel();
    let (_worker_evt_tx, worker_rx) = mpsc::channel();
    let (_capture_tx, capture_rx) = mpsc::channel();
    let (ocr_tx, _ocr_cmd_rx) = mpsc::channel();
    let (ocr_evt_tx, ocr_rx) = mpsc::channel();
    let cred_store: Arc<dyn CredentialStore> =
        Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));

    let cfg = AppConfig {
        split_orientation: SplitOrientation::TopBottom,
        ocr_only_mode: true,
        history_retain_mode: true,
        ..AppConfig::default()
    };

    let mut app = TranslatorApp {
        endpoint_draft: cfg.azure_endpoint.clone(),
        region_draft: cfg.azure_region.clone(),
        config: cfg,
        config_store: None,
        quota_store: None,
        fallback_quota: QuotaUsage::default(),
        cred_store,
        loaded_system_fonts: HashMap::new(),
        loaded_cjk_fallback_fonts: Vec::new(),
        applied_font_key: Some(("Yu Gothic UI".to_string(), false, UiLocale::Ja)),
        applied_theme_key: None,
        source_lang: AUTO_LANG_CODE.to_string(),
        target_lang: "ja".to_string(),
        query_mode: QueryMode::Auto,
        input_text: String::new(),
        ime_preedit_active: false,
        suppress_ime_enter_until_release: false,
        result_view: ResultView::Empty,
        history_log: HistoryLog::new(),
        hide_source_text: false,
        list_edit_mode: true,
        pending_replace_entry_id: None,
        in_flight_replace_entry_id: None,
        last_deleted_entry: None,
        drag_ghost_anchor: None,
        scroll_history_to_bottom: false,
        latched_context_words: HashMap::new(),
        copy_feedback: None,
        worker_tx,
        worker_rx,
        next_request_id: 1,
        active_query_id: None,
        active_conn_test_id: None,
        show_settings_modal: false,
        settings_viewport_open_initial_size: DEFAULT_SETTINGS_WINDOW_SIZE,
        pending_focus_settings_viewport: false,
        active_settings_tab: SettingsTab::AppearanceTray,
        settings_lang_search_query: String::new(),
        settings_selected_priority_lang: None,
        settings_selected_available_lang: None,
        last_toolbar_metrics: TestToolbarMetrics::default(),
        api_key_draft: String::new(),
        show_api_key: false,
        has_saved_api_key: true,
        manual_quota_draft: "0".to_string(),
        confirm_quota_reset: false,
        status_message: String::new(),
        status_is_error: false,
        pending_programmatic_resize_frames: 0,
        tray_handle: None,
        window_hidden: Arc::new(AtomicBool::new(false)),
        exit_requested: false,
        recording_hotkey: None,
        hotkey_record_hint: None,
        toggle_hotkey_status: HotkeyRegStatus::Disabled,
        ocr_hotkey_status: HotkeyRegStatus::Disabled,
        capture_ctrl: None,
        capture_rx,
        ocr_tx,
        ocr_evt_tx,
        ocr_rx,
        ocr_in_flight: false,
        ocr_models_dir: PathBuf::from("models"),
        ocr_manifest: crate::ocr::manifest::builtin_models_manifest(),
        installed_ocr_models: Vec::new(),
        active_ocr_model_id_shared: Arc::new(Mutex::new("en-ocrs".to_string())),
        ocr_manifest_url_draft: String::new(),
        ocr_manifest_fetch_in_flight: false,
        active_ocr_download: None,
        ctrl_v_down_latched: false,
    };

    let id1 = app.history_log.push(HistoryEntryKind::OcrOnly {
        extracted_text: "Row 1 text".to_string(),
        source: OcrSourceKind::GlobalHotkey,
    });
    let id2 = app.history_log.push(HistoryEntryKind::OcrOnly {
        extracted_text: "Row 2 typo".to_string(),
        source: OcrSourceKind::GlobalHotkey,
    });
    let id3 = app.history_log.push(HistoryEntryKind::OcrOnly {
        extracted_text: "Row 3 text".to_string(),
        source: OcrSourceKind::GlobalHotkey,
    });

    let mut frame = eframe::Frame::_new_kittest();
    let viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(480.0, 640.0));
    let mut run_pass = |app: &mut TranslatorApp, events: Vec<egui::Event>| {
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(viewport),
                events,
                ..Default::default()
            },
            |ctx| {
                eframe::App::update(app, ctx, &mut frame);
            },
        );
        read_test_result_pane_metrics(&ctx)
    };

    // 1. Click Redo button on `row2` -> loads `row2` text into `input_text` and arms `id2`.
    let metrics = run_pass(&mut app, Vec::new());
    assert_eq!(metrics.editable_rows.len(), 3);
    let redo2_center = metrics.editable_rows[1].redo_rect.center();
    let _ = run_pass(
        &mut app,
        vec![
            egui::Event::PointerMoved(redo2_center),
            egui::Event::PointerButton {
                pos: redo2_center,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
        ],
    );
    let _ = run_pass(
        &mut app,
        vec![
            egui::Event::PointerMoved(redo2_center),
            egui::Event::PointerButton {
                pos: redo2_center,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            },
        ],
    );
    assert_eq!(app.pending_replace_entry_id, Some(id2));
    assert_eq!(app.input_text, "Row 2 typo");

    // 2. Edit text and commit via `Ctrl+Enter` in `OCRのみ` mode -> zero Azure API calls,
    // preserves `[id1, id2, id3]` order and `id2`, and does not scroll to bottom.
    app.input_text = "Row 2 fixed locally".to_string();
    let _ = run_pass(&mut app, Vec::new());
    let _ = run_pass(
        &mut app,
        vec![enter_key_event(Modifiers::CTRL)],
    );
    assert_eq!(app.pending_replace_entry_id, None);
    assert!(!app.scroll_history_to_bottom);
    assert!(
        worker_cmd_rx.try_recv().is_err(),
        "OCR-only in-place text commit must dispatch zero Azure worker commands"
    );
    assert_eq!(
        app.history_log
            .entries()
            .iter()
            .map(|e| (e.id, extract_entry_redo_input_text(e)))
            .collect::<Vec<_>>(),
        vec![
            (id1, "Row 1 text".to_string()),
            (id2, "Row 2 fixed locally".to_string()),
            (id3, "Row 3 text".to_string()),
        ]
    );

    // 3. Re-arm Redo on `row2` and apply a re-OCR capture result -> overwrites `row2` in place
    // without growing `history_log` to 4 entries.
    app.toggle_redo_history_entry(&ctx, id2);
    assert_eq!(app.pending_replace_entry_id, Some(id2));
    assert_eq!(app.input_text, "Row 2 fixed locally");

    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        app.apply_ocr_inference_result(
            ctx,
            OcrSourceKind::InputPaneButton,
            Ok("Row 2 re-captured OCR".to_string()),
        );
    });
    assert_eq!(app.pending_replace_entry_id, None);
    assert!(!app.scroll_history_to_bottom);
    assert!(worker_cmd_rx.try_recv().is_err());
    assert_eq!(app.history_log.len(), 3);
    assert_eq!(
        app.history_log
            .entries()
            .iter()
            .map(|e| (e.id, extract_entry_redo_input_text(e)))
            .collect::<Vec<_>>(),
        vec![
            (id1, "Row 1 text".to_string()),
            (id2, "Row 2 re-captured OCR".to_string()),
            (id3, "Row 3 text".to_string()),
        ]
    );

    // 4. Delete `row1` via clicking its `×` delete button -> leaves `[id2, id3]`.
    let metrics_before_del = run_pass(&mut app, Vec::new());
    let del1_center = metrics_before_del.editable_rows[0].delete_rect.center();
    let _ = run_pass(
        &mut app,
        vec![
            egui::Event::PointerMoved(del1_center),
            egui::Event::PointerButton {
                pos: del1_center,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
        ],
    );
    let _ = run_pass(
        &mut app,
        vec![
            egui::Event::PointerMoved(del1_center),
            egui::Event::PointerButton {
                pos: del1_center,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            },
        ],
    );
    assert_eq!(
        app.history_log
            .entries()
            .iter()
            .map(|e| (e.id, extract_entry_redo_input_text(e)))
            .collect::<Vec<_>>(),
        vec![
            (id2, "Row 2 re-captured OCR".to_string()),
            (id3, "Row 3 text".to_string()),
        ]
    );
}

#[test]
fn list_edit_mode_in_place_redo_via_azure_translation_and_error_recovery() {
    let ctx = egui::Context::default();
    let (worker_tx, worker_cmd_rx) = mpsc::channel();
    let (worker_evt_tx, worker_rx) = mpsc::channel();
    let (_capture_tx, capture_rx) = mpsc::channel();
    let (ocr_tx, _ocr_cmd_rx) = mpsc::channel();
    let (ocr_evt_tx, ocr_rx) = mpsc::channel();
    let cred_store: Arc<dyn CredentialStore> =
        Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));

    let cfg = AppConfig {
        ocr_only_mode: false,
        history_retain_mode: true,
        ..AppConfig::default()
    };

    let mut app = TranslatorApp {
        endpoint_draft: cfg.azure_endpoint.clone(),
        region_draft: cfg.azure_region.clone(),
        config: cfg,
        config_store: None,
        quota_store: None,
        fallback_quota: QuotaUsage::default(),
        cred_store,
        loaded_system_fonts: HashMap::new(),
        loaded_cjk_fallback_fonts: Vec::new(),
        applied_font_key: Some(("Yu Gothic UI".to_string(), false, UiLocale::Ja)),
        applied_theme_key: None,
        source_lang: AUTO_LANG_CODE.to_string(),
        target_lang: "ja".to_string(),
        query_mode: QueryMode::Auto,
        input_text: String::new(),
        ime_preedit_active: false,
        suppress_ime_enter_until_release: false,
        result_view: ResultView::Empty,
        history_log: HistoryLog::new(),
        hide_source_text: false,
        list_edit_mode: true,
        pending_replace_entry_id: None,
        in_flight_replace_entry_id: None,
        last_deleted_entry: None,
        drag_ghost_anchor: None,
        scroll_history_to_bottom: false,
        latched_context_words: HashMap::new(),
        copy_feedback: None,
        worker_tx,
        worker_rx,
        next_request_id: 1,
        active_query_id: None,
        active_conn_test_id: None,
        show_settings_modal: false,
        settings_viewport_open_initial_size: DEFAULT_SETTINGS_WINDOW_SIZE,
        pending_focus_settings_viewport: false,
        active_settings_tab: SettingsTab::AppearanceTray,
        settings_lang_search_query: String::new(),
        settings_selected_priority_lang: None,
        settings_selected_available_lang: None,
        last_toolbar_metrics: TestToolbarMetrics::default(),
        api_key_draft: String::new(),
        show_api_key: false,
        has_saved_api_key: true,
        manual_quota_draft: "0".to_string(),
        confirm_quota_reset: false,
        status_message: String::new(),
        status_is_error: false,
        pending_programmatic_resize_frames: 0,
        tray_handle: None,
        window_hidden: Arc::new(AtomicBool::new(false)),
        exit_requested: false,
        recording_hotkey: None,
        hotkey_record_hint: None,
        toggle_hotkey_status: HotkeyRegStatus::Disabled,
        ocr_hotkey_status: HotkeyRegStatus::Disabled,
        capture_ctrl: None,
        capture_rx,
        ocr_tx,
        ocr_evt_tx,
        ocr_rx,
        ocr_in_flight: false,
        ocr_models_dir: PathBuf::from("models"),
        ocr_manifest: crate::ocr::manifest::builtin_models_manifest(),
        installed_ocr_models: Vec::new(),
        active_ocr_model_id_shared: Arc::new(Mutex::new("en-ocrs".to_string())),
        ocr_manifest_url_draft: String::new(),
        ocr_manifest_fetch_in_flight: false,
        active_ocr_download: None,
        ctrl_v_down_latched: false,
    };

    let make_trans = |src: &str, tgt: &str| HistoryEntryKind::Translation {
        source_lang_badge: "EN".to_string(),
        target_lang: "JA".to_string(),
        cards: vec![SentenceCard {
            index: 0,
            source_text: src.to_string(),
            translated_text: tgt.to_string(),
        }],
        fallback_from_dictionary: false,
    };

    let id1 = app.history_log.push(make_trans("First sentence.", "1文目。"));
    let id2 = app
        .history_log
        .push(make_trans("Mispelled second sentence.", "誤字の2文目。"));
    let id3 = app.history_log.push(make_trans("Third sentence.", "3文目。"));

    // 1. Arm Redo on middle row `id2` and dispatch primary Azure query.
    app.toggle_redo_history_entry(&ctx, id2);
    assert_eq!(app.pending_replace_entry_id, Some(id2));
    assert_eq!(app.input_text, "Mispelled second sentence.");

    app.input_text = "Corrected second sentence with fixed spelling.".to_string();
    app.start_query(&ctx, false);
    assert_eq!(app.pending_replace_entry_id, None);
    assert_eq!(app.in_flight_replace_entry_id, Some(id2));

    let req1 = match worker_cmd_rx.try_recv() {
        Ok(WorkerCommand::ExecuteQuery {
            request_id,
            input_text,
            ..
        }) => {
            assert_eq!(input_text, "Corrected second sentence with fixed spelling.");
            request_id
        }
        other => panic!("Expected first ExecuteQuery, got {}", other.is_ok()),
    };

    // 2. Simulate transient `QueryFailed` -> `pending_replace_entry_id` must be restored to `Some(id2)`!
    worker_evt_tx
        .send(WorkerEvent::QueryFailed {
            request_id: req1,
            error_message: "Simulated transient timeout".to_string(),
            outcomes: Vec::new(),
        })
        .expect("send QueryFailed");
    app.poll_worker_events();
    assert_eq!(app.active_query_id, None);
    assert_eq!(app.in_flight_replace_entry_id, None);
    assert_eq!(
        app.pending_replace_entry_id,
        Some(id2),
        "Armed replacement slot must be restored on QueryFailed"
    );
    assert_eq!(app.history_log.len(), 3);

    // 3. Retry primary query and simulate `TranslationDone` -> overwrites `id2` at index `1`
    // without appending to index `3` or scrolling to bottom.
    app.start_query(&ctx, false);
    let req2 = match worker_cmd_rx.try_recv() {
        Ok(WorkerCommand::ExecuteQuery { request_id, .. }) => request_id,
        other => panic!("Expected retry ExecuteQuery, got {}", other.is_ok()),
    };
    assert_eq!(app.pending_replace_entry_id, None);
    assert_eq!(app.in_flight_replace_entry_id, Some(id2));

    worker_evt_tx
        .send(WorkerEvent::TranslationDone {
            request_id: req2,
            source_lang_badge: "EN".to_string(),
            target_lang: "JA".to_string(),
            cards: vec![SentenceCard {
                index: 0,
                source_text: "Corrected second sentence with fixed spelling.".to_string(),
                translated_text: "修正された2文目。".to_string(),
            }],
            fallback_from_dictionary: false,
            outcomes: Vec::new(),
        })
        .expect("send TranslationDone");
    app.poll_worker_events();

    assert_eq!(app.pending_replace_entry_id, None);
    assert_eq!(app.in_flight_replace_entry_id, None);
    assert!(!app.scroll_history_to_bottom);
    assert_eq!(app.history_log.len(), 3);
    assert_eq!(
        app.history_log
            .entries()
            .iter()
            .map(|e| (e.id, format_entry_primary_text(e)))
            .collect::<Vec<_>>(),
        vec![
            (id1, "1文目。".to_string()),
            (id2, "修正された2文目。".to_string()),
            (id3, "3文目。".to_string()),
        ]
    );
    assert_eq!(
        app.status_message,
        "選択中の履歴ロウを再翻訳して上書きしました。"
    );
}

#[test]
fn list_edit_mode_drag_grip_reorders_rows_via_egui_dnd() {
    let ctx = egui::Context::default();
    ctx.options_mut(|o| o.warn_on_id_clash = true);

    let cred_store: Arc<dyn CredentialStore> =
        Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));
    let mut app = TranslatorApp::new(
        &ctx,
        AppConfig {
            split_orientation: SplitOrientation::TopBottom,
            history_retain_mode: true,
            ..AppConfig::default()
        },
        None,
        None,
        cred_store,
        None,
        None,
    );
    app.set_list_edit_mode(true);

    let id1 = app.history_log.push(HistoryEntryKind::OcrOnly {
        extracted_text: "First bubble".to_string(),
        source: OcrSourceKind::GlobalHotkey,
    });
    let id2 = app.history_log.push(HistoryEntryKind::OcrOnly {
        extracted_text: "Second bubble".to_string(),
        source: OcrSourceKind::GlobalHotkey,
    });
    let id3 = app.history_log.push(HistoryEntryKind::OcrOnly {
        extracted_text: "Third bubble".to_string(),
        source: OcrSourceKind::GlobalHotkey,
    });
    assert_eq!([id1, id2, id3], [1, 2, 3]);

    let mut frame = eframe::Frame::_new_kittest();
    let viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(480.0, 640.0));
    let mut run_pass = |app: &mut TranslatorApp, events: Vec<egui::Event>| {
        let mut active_payload = None;
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(viewport),
                events,
                ..Default::default()
            },
            |ctx| {
                eframe::App::update(app, ctx, &mut frame);
                active_payload =
                    egui::DragAndDrop::payload::<DraggedHistoryRow>(ctx).map(|p| *p);
            },
        );
        (read_test_result_pane_metrics(&ctx), active_payload)
    };

    // Pass 1: Establish initial widget rects for all 3 editable rows.
    let _ = run_pass(&mut app, Vec::new());
    let (initial_metrics, _) = run_pass(&mut app, Vec::new());
    assert_eq!(initial_metrics.editable_rows.len(), 3);
    assert_eq!(
        initial_metrics
            .editable_rows
            .iter()
            .map(|r| r.entry_id)
            .collect::<Vec<_>>(),
        vec![id1, id2, id3]
    );

    let grip0 = initial_metrics.editable_rows[0].grip_rect.center();
    let below_row2 = Pos2::new(
        grip0.x,
        initial_metrics.editable_rows[2].outer_rect.center().y + 16.0,
    );

    // Pass 2: Move pointer onto row 0's drag grip handle and press Primary button.
    let _ = run_pass(
        &mut app,
        vec![
            egui::Event::PointerMoved(grip0),
            egui::Event::PointerButton {
                pos: grip0,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
        ],
    );

    // Pass 3: Drag pointer below row 2's midpoint -> `DraggedHistoryRow(id1)` payload is active.
    let (_, mid_drag_payload) =
        run_pass(&mut app, vec![egui::Event::PointerMoved(below_row2)]);
    assert_eq!(mid_drag_payload, Some(DraggedHistoryRow(id1)));

    // Pass 4: Release Primary button below row 2 -> row 0 moves to bottom (`[id2, id3, id1]`).
    let _ = run_pass(
        &mut app,
        vec![
            egui::Event::PointerMoved(below_row2),
            egui::Event::PointerButton {
                pos: below_row2,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            },
        ],
    );

    assert_eq!(
        app.history_log
            .entries()
            .iter()
            .map(|e| e.id)
            .collect::<Vec<_>>(),
        vec![id2, id3, id1]
    );
    assert_eq!(app.status_message, "履歴ロウの順番を入れ替えました。");
}

#[test]
fn list_edit_mode_delete_undo_bar_restores_middle_and_last_row_and_clears_on_scope_exit() {
    let ctx = egui::Context::default();
    ctx.options_mut(|o| o.warn_on_id_clash = true);

    let cred_store: Arc<dyn CredentialStore> =
        Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));
    let mut app = TranslatorApp::new(
        &ctx,
        AppConfig {
            split_orientation: SplitOrientation::TopBottom,
            history_retain_mode: true,
            ..AppConfig::default()
        },
        None,
        None,
        cred_store,
        None,
        None,
    );
    app.set_list_edit_mode(true);

    let id1 = app.history_log.push(HistoryEntryKind::OcrOnly {
        extracted_text: "Row 1".to_string(),
        source: OcrSourceKind::GlobalHotkey,
    });
    let id2 = app.history_log.push(HistoryEntryKind::OcrOnly {
        extracted_text: "Row 2".to_string(),
        source: OcrSourceKind::GlobalHotkey,
    });
    let id3 = app.history_log.push(HistoryEntryKind::OcrOnly {
        extracted_text: "Row 3".to_string(),
        source: OcrSourceKind::GlobalHotkey,
    });

    let mut frame = eframe::Frame::_new_kittest();
    let min_viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(MIN_WINDOW_WIDTH, 360.0));
    let mut run_pass = |app: &mut TranslatorApp, events: Vec<egui::Event>| {
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(min_viewport),
                events,
                ..Default::default()
            },
            |ctx| {
                eframe::App::update(app, ctx, &mut frame);
            },
        );
        read_test_result_pane_metrics(&ctx)
    };

    // 1. Delete middle row `id2` -> Undo bar renders cleanly on 1 horizontal line inside 480.0 px width.
    app.delete_history_entry(id2);
    assert!(app.last_deleted_entry.is_some());
    assert_eq!(
        app.history_log.entries().iter().map(|e| e.id).collect::<Vec<_>>(),
        vec![id1, id3]
    );

    let _ = run_pass(&mut app, Vec::new());
    let bar_metrics = run_pass(&mut app, Vec::new());
    let bar_rect = bar_metrics
        .undo_bar_rect
        .expect("Undo bar must render after single-row deletion");
    let restore_rect = bar_metrics
        .undo_restore_btn_rect
        .expect("Restore button must render in Undo bar");
    let dismiss_rect = bar_metrics
        .undo_dismiss_btn_rect
        .expect("Dismiss button must render in Undo bar");

    assert!(bar_rect.min.x >= 0.0 && bar_rect.max.x <= MIN_WINDOW_WIDTH);
    assert!(
        bar_rect.height() <= 38.0,
        "Undo bar wrapped onto multiple lines at 480px width: {bar_rect:?}"
    );
    assert!(restore_rect.max.x < dismiss_rect.min.x);
    assert!(dismiss_rect.max.x <= bar_rect.max.x);
    assert!((restore_rect.center().y - dismiss_rect.center().y).abs() < 0.5);

    let serialized_cfg =
        serde_json::to_string(&app.config).expect("AppConfig serialization must succeed");
    assert!(!serialized_cfg.contains("last_deleted"));

    // Click `"元に戻す"` -> restores `id2` back to index `1` with its original `HistoryEntryId`.
    let restore_center = restore_rect.center();
    let _ = run_pass(
        &mut app,
        vec![
            egui::Event::PointerMoved(restore_center),
            egui::Event::PointerButton {
                pos: restore_center,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
        ],
    );
    let _ = run_pass(
        &mut app,
        vec![
            egui::Event::PointerMoved(restore_center),
            egui::Event::PointerButton {
                pos: restore_center,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            },
        ],
    );
    assert!(app.last_deleted_entry.is_none());
    assert!(!app.scroll_history_to_bottom);
    assert_eq!(
        app.history_log.entries().iter().map(|e| e.id).collect::<Vec<_>>(),
        vec![id1, id2, id3]
    );

    // 2. Deleting the sole remaining row in a 1-entry list still renders the Undo bar while
    // `history_log.is_empty()`, and clicking `"元に戻す"` restores that sole row.
    assert!(app.history_log.remove_by_id(id2));
    assert!(app.history_log.remove_by_id(id3));
    assert_eq!(app.history_log.len(), 1);

    app.delete_history_entry(id1);
    assert!(app.history_log.is_empty());
    assert!(matches!(app.result_view, ResultView::Empty));

    let _ = run_pass(&mut app, Vec::new());
    let empty_metrics = run_pass(&mut app, Vec::new());
    let sole_restore_center = empty_metrics
        .undo_restore_btn_rect
        .expect("Undo bar must remain visible after deleting sole row")
        .center();
    let _ = run_pass(
        &mut app,
        vec![
            egui::Event::PointerMoved(sole_restore_center),
            egui::Event::PointerButton {
                pos: sole_restore_center,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
        ],
    );
    let _ = run_pass(
        &mut app,
        vec![
            egui::Event::PointerMoved(sole_restore_center),
            egui::Event::PointerButton {
                pos: sole_restore_center,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            },
        ],
    );
    assert_eq!(app.history_log.len(), 1);
    assert_eq!(app.history_log.entries()[0].id, id1);
    assert!(!matches!(app.result_view, ResultView::Empty));

    // 3. Dismiss `×` button clears `last_deleted_entry` while staying in `list_edit_mode`.
    app.delete_history_entry(id1);
    assert!(app.last_deleted_entry.is_some());
    let _ = run_pass(&mut app, Vec::new());
    let dismiss_center = run_pass(&mut app, Vec::new())
        .undo_dismiss_btn_rect
        .expect("Dismiss button present")
        .center();
    let _ = run_pass(
        &mut app,
        vec![
            egui::Event::PointerMoved(dismiss_center),
            egui::Event::PointerButton {
                pos: dismiss_center,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
        ],
    );
    let _ = run_pass(
        &mut app,
        vec![
            egui::Event::PointerMoved(dismiss_center),
            egui::Event::PointerButton {
                pos: dismiss_center,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            },
        ],
    );
    assert!(app.list_edit_mode);
    assert!(app.last_deleted_entry.is_none());

    // 4. Automatic discard hooks on `set_list_edit_mode(false)`, `set_history_retain_mode(false)`, and `clear_all_outputs()`.
    let id_a = app.history_log.push(HistoryEntryKind::OcrOnly {
        extracted_text: "Temp A".to_string(),
        source: OcrSourceKind::ManualEdit,
    });
    app.delete_history_entry(id_a);
    assert!(app.last_deleted_entry.is_some());
    app.set_list_edit_mode(false);
    assert!(app.last_deleted_entry.is_none());

    app.set_list_edit_mode(true);
    let id_b = app.history_log.push(HistoryEntryKind::OcrOnly {
        extracted_text: "Temp B".to_string(),
        source: OcrSourceKind::ManualEdit,
    });
    app.delete_history_entry(id_b);
    assert!(app.last_deleted_entry.is_some());
    app.set_history_retain_mode(false);
    assert!(app.last_deleted_entry.is_none());

    app.set_history_retain_mode(true);
    app.set_list_edit_mode(true);
    let id_c = app.history_log.push(HistoryEntryKind::OcrOnly {
        extracted_text: "Temp C".to_string(),
        source: OcrSourceKind::ManualEdit,
    });
    app.delete_history_entry(id_c);
    assert!(app.last_deleted_entry.is_some());
    app.clear_all_outputs();
    assert!(app.last_deleted_entry.is_none());
}

#[test]
fn list_edit_mode_ctrl_z_restores_deleted_row_only_when_text_input_unfocused() {
    let ctx = egui::Context::default();
    let cred_store: Arc<dyn CredentialStore> =
        Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));
    let mut app = TranslatorApp::new(
        &ctx,
        AppConfig {
            split_orientation: SplitOrientation::TopBottom,
            history_retain_mode: true,
            ..AppConfig::default()
        },
        None,
        None,
        cred_store,
        None,
        None,
    );
    app.set_list_edit_mode(true);

    let id1 = app.history_log.push(HistoryEntryKind::OcrOnly {
        extracted_text: "First row".to_string(),
        source: OcrSourceKind::GlobalHotkey,
    });
    let id2 = app.history_log.push(HistoryEntryKind::OcrOnly {
        extracted_text: "Second row".to_string(),
        source: OcrSourceKind::GlobalHotkey,
    });
    app.delete_history_entry(id1);
    assert!(app.last_deleted_entry.is_some());
    assert_eq!(app.history_log.len(), 1);

    let mut frame = eframe::Frame::_new_kittest();
    let viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(480.0, 480.0));
    let ctrl_z_press = || egui::Event::Key {
        key: Key::Z,
        physical_key: Some(Key::Z),
        pressed: true,
        repeat: false,
        modifiers: Modifiers::CTRL,
    };
    let mut run_pass = |app: &mut TranslatorApp, events: Vec<egui::Event>| {
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(viewport),
                events,
                ..Default::default()
            },
            |ctx| {
                eframe::App::update(app, ctx, &mut frame);
            },
        );
    };

    // 1. Focus `INPUT_TEXT_EDIT_ID` -> `Ctrl+Z` must NOT hijack text undo or trigger row restoration.
    let input_id = Id::new(INPUT_TEXT_EDIT_ID);
    run_pass(&mut app, Vec::new());
    ctx.memory_mut(|m| m.request_focus(input_id));
    run_pass(&mut app, Vec::new());
    assert!(ctx.memory(|m| m.has_focus(input_id)));
    assert!(ctx.wants_keyboard_input());

    run_pass(&mut app, vec![ctrl_z_press()]);
    assert!(
        app.last_deleted_entry.is_some(),
        "Ctrl+Z while TextEdit is focused must not consume deleted row undo"
    );
    assert_eq!(
        app.history_log.entries().iter().map(|e| e.id).collect::<Vec<_>>(),
        vec![id2]
    );

    // 2. Unfocus `INPUT_TEXT_EDIT_ID` -> `Ctrl+Z` restores `id1` back to index `0`.
    ctx.memory_mut(|m| m.surrender_focus(input_id));
    run_pass(&mut app, Vec::new());
    assert!(!ctx.memory(|m| m.has_focus(input_id)));
    assert!(!ctx.wants_keyboard_input());

    run_pass(&mut app, vec![ctrl_z_press()]);
    assert!(app.last_deleted_entry.is_none());
    assert_eq!(
        app.history_log.entries().iter().map(|e| e.id).collect::<Vec<_>>(),
        vec![id1, id2]
    );
    assert_eq!(
        app.status_message,
        "削除した履歴ロウを元の位置に復元しました。"
    );
}

#[test]
fn list_edit_mode_active_drag_renders_non_interactable_translucent_ghost_with_clamped_preview()
{
    let ctx = egui::Context::default();
    ctx.options_mut(|o| o.warn_on_id_clash = true);

    let cred_store: Arc<dyn CredentialStore> =
        Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));
    let mut app = TranslatorApp::new(
        &ctx,
        AppConfig {
            split_orientation: SplitOrientation::TopBottom,
            history_retain_mode: true,
            ..AppConfig::default()
        },
        None,
        None,
        cred_store,
        None,
        None,
    );
    app.set_list_edit_mode(true);

    let nine_lines = (1..=9)
        .map(|n| format!("Paragraph line #{n} inside tall speech bubble capture."))
        .collect::<Vec<_>>()
        .join("\n");
    let id1 = app.history_log.push(HistoryEntryKind::OcrOnly {
        extracted_text: nine_lines,
        source: OcrSourceKind::GlobalHotkey,
    });
    let id2 = app.history_log.push(HistoryEntryKind::OcrOnly {
        extracted_text: "Short row 2".to_string(),
        source: OcrSourceKind::GlobalHotkey,
    });
    let id3 = app.history_log.push(HistoryEntryKind::OcrOnly {
        extracted_text: "Short row 3".to_string(),
        source: OcrSourceKind::GlobalHotkey,
    });

    let mut frame = eframe::Frame::_new_kittest();
    let viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(480.0, 760.0));
    let mut run_pass = |app: &mut TranslatorApp, events: Vec<egui::Event>| {
        let mut hit_layer_at_ptr = None;
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(viewport),
                events,
                ..Default::default()
            },
            |ctx| {
                eframe::App::update(app, ctx, &mut frame);
                if let Some(pos) = ctx.input(|i| i.pointer.latest_pos()) {
                    hit_layer_at_ptr = ctx.layer_id_at(pos);
                }
            },
        );
        (read_test_result_pane_metrics(&ctx), hit_layer_at_ptr)
    };

    // Pass 1: Establish initial layout and measure tall un-clamped 9-line row 0.
    let _ = run_pass(&mut app, Vec::new());
    let (initial_metrics, _) = run_pass(&mut app, Vec::new());
    assert!(initial_metrics.drag_ghost_rect.is_none());
    let row0_outer = initial_metrics.editable_rows[0].outer_rect;
    assert!(
        row0_outer.height() > 150.0,
        "Expected tall 9-line source row, got {row0_outer:?}"
    );

    let grip0 = initial_metrics.editable_rows[0].grip_rect.center();
    let below_row2 = Pos2::new(
        grip0.x,
        initial_metrics.editable_rows[2].outer_rect.center().y + 18.0,
    );

    // Pass 2: Press Primary button on row 0's grip handle.
    let _ = run_pass(
        &mut app,
        vec![
            egui::Event::PointerMoved(grip0),
            egui::Event::PointerButton {
                pos: grip0,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
        ],
    );

    // Pass 3: Drag below row 2 while `primary_down` is true -> floating ghost card renders
    // with matching width, 3-line clamped compact height, and `.interactable(false)` hit-testing.
    let (drag_metrics, hit_layer) =
        run_pass(&mut app, vec![egui::Event::PointerMoved(below_row2)]);
    let ghost_rect = drag_metrics
        .drag_ghost_rect
        .expect("Floating drag ghost card must render during active drag");

    assert!(
        (ghost_rect.width() - row0_outer.width()).abs() < 2.0,
        "Ghost width ({}) must match source row width ({})",
        ghost_rect.width(),
        row0_outer.width()
    );
    assert!(
        ghost_rect.height() < 115.0 && ghost_rect.height() < row0_outer.height() * 0.65,
        "Ghost height ({}) must be clamped to 3-line preview vs tall row ({})",
        ghost_rect.height(),
        row0_outer.height()
    );
    assert_ne!(
        hit_layer.map(|l| l.id),
        Some(Id::new("history_dnd_floating_ghost_card")),
        "Non-interactable floating ghost must never intercept pointer hit-testing"
    );

    // Pass 4: Release Primary button -> ghost disappears and drop reordering completes cleanly.
    let (post_drop_metrics, _) = run_pass(
        &mut app,
        vec![
            egui::Event::PointerMoved(below_row2),
            egui::Event::PointerButton {
                pos: below_row2,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            },
        ],
    );
    assert!(post_drop_metrics.drag_ghost_rect.is_none());
    assert!(app.drag_ghost_anchor.is_none());
    assert_eq!(
        app.history_log.entries().iter().map(|e| e.id).collect::<Vec<_>>(),
        vec![id2, id3, id1]
    );
}

#[test]
fn input_header_ocr_model_selector_fits_420px_and_switches_installed_models() {
    use crate::ocr::manifest::{
        MANIFEST_CACHE_FILENAME, ModelFileRole, ModelFileSpec, OcrEngineType,
    };
    use crate::ocr::storage::{
        InstalledFileRecord, InstalledModelConfig, MODEL_CONFIG_FILENAME,
    };
    use std::sync::atomic::AtomicU64;

    static APP_OCR_UI_COUNTER: AtomicU64 = AtomicU64::new(0);
    let test_id = APP_OCR_UI_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp_root = std::env::temp_dir().join(format!(
        "azure_translator_tool_app_ocr_selector_{}_{}",
        std::process::id(),
        test_id
    ));
    let _ = fs::remove_dir_all(&temp_root);
    fs::create_dir_all(&temp_root).unwrap();

    struct CleanupDir(PathBuf);
    impl Drop for CleanupDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = CleanupDir(temp_root.clone());

    let models_dir = temp_root.join("models");
    fs::create_dir_all(&models_dir).unwrap();

    // Seed cached remote manifest with a 2nd compatible `ocrs` profile + 1 unsupported `paddle_ctc` profile.
    let cached_manifest = ModelsManifest {
        schema_version: 1,
        models: vec![
            OcrModelCatalogEntry {
                id: "en-fast-ocrs".to_string(),
                display_name: "英語OCR (軽量プロファイル)".to_string(),
                short_label: "英語(軽量)".to_string(),
                description: "テスト用第2プロファイル".to_string(),
                version: "1.0.0".to_string(),
                min_app_version: "0.1.0".to_string(),
                engine_type: OcrEngineType::Ocrs,
                files: vec![
                    ModelFileSpec {
                        role: ModelFileRole::DetectionOnnx,
                        filename: "det.onnx".to_string(),
                        url: "https://example.com/det.onnx".to_string(),
                        min_bytes: 16,
                        approx_bytes: 32,
                        sha256: None,
                    },
                    ModelFileSpec {
                        role: ModelFileRole::RecognitionOnnx,
                        filename: "rec.onnx".to_string(),
                        url: "https://example.com/rec.onnx".to_string(),
                        min_bytes: 16,
                        approx_bytes: 32,
                        sha256: None,
                    },
                ],
                ..OcrModelCatalogEntry::default()
            },
            OcrModelCatalogEntry {
                id: "ja-uninstalled-paddle".to_string(),
                display_name: "日本語・英語 (未導入・Phase4)".to_string(),
                short_label: "日英(標準)".to_string(),
                description: "Phase 4 placeholder".to_string(),
                version: "1.0.0".to_string(),
                min_app_version: "0.2.0".to_string(),
                engine_type: OcrEngineType::PaddleCtc,
                files: vec![ModelFileSpec {
                    role: ModelFileRole::RecognitionOnnx,
                    filename: "rec.onnx".to_string(),
                    url: "https://example.com/ja_rec.onnx".to_string(),
                    min_bytes: 16,
                    approx_bytes: 32,
                    sha256: None,
                }],
                ..OcrModelCatalogEntry::default()
            },
        ],
    };
    fs::write(
        models_dir.join(MANIFEST_CACHE_FILENAME),
        serde_json::to_string_pretty(&cached_manifest).unwrap(),
    )
    .unwrap();

    // Install both `"en-ocrs"` and `"en-fast-ocrs"` on disk (leaving `"ja-uninstalled-paddle"` uninstalled).
    let en_dir = models_dir.join("en-ocrs");
    fs::create_dir_all(&en_dir).unwrap();
    let det_path_1 = en_dir.join("text-detection.onnx");
    let rec_path_1 = en_dir.join("text-recognition.onnx");
    fs::File::create(&det_path_1)
        .unwrap()
        .set_len(1_000_064)
        .unwrap();
    fs::File::create(&rec_path_1)
        .unwrap()
        .set_len(5_000_064)
        .unwrap();
    let en_cfg = InstalledModelConfig::from_catalog_entry(
        &crate::ocr::manifest::builtin_en_ocrs_entry(),
        vec![
            InstalledFileRecord {
                role: ModelFileRole::DetectionOnnx,
                filename: "text-detection.onnx".to_string(),
                bytes: 1_000_064,
                sha256: None,
            },
            InstalledFileRecord {
                role: ModelFileRole::RecognitionOnnx,
                filename: "text-recognition.onnx".to_string(),
                bytes: 5_000_064,
                sha256: None,
            },
        ],
    );
    fs::write(
        en_dir.join(MODEL_CONFIG_FILENAME),
        serde_json::to_string_pretty(&en_cfg).unwrap(),
    )
    .unwrap();

    let fast_dir = models_dir.join("en-fast-ocrs");
    fs::create_dir_all(&fast_dir).unwrap();
    fs::write(fast_dir.join("det.onnx"), [0xAA_u8; 64]).unwrap();
    fs::write(fast_dir.join("rec.onnx"), [0xBB_u8; 64]).unwrap();
    let fast_cfg = InstalledModelConfig::from_catalog_entry(
        &cached_manifest.models[0],
        vec![
            InstalledFileRecord {
                role: ModelFileRole::DetectionOnnx,
                filename: "det.onnx".to_string(),
                bytes: 64,
                sha256: None,
            },
            InstalledFileRecord {
                role: ModelFileRole::RecognitionOnnx,
                filename: "rec.onnx".to_string(),
                bytes: 64,
                sha256: None,
            },
        ],
    );
    fs::write(
        fast_dir.join(MODEL_CONFIG_FILENAME),
        serde_json::to_string_pretty(&fast_cfg).unwrap(),
    )
    .unwrap();

    let store = ConfigStore::with_dir(temp_root.clone()).unwrap();
    let ctx = egui::Context::default();
    ctx.options_mut(|o| o.warn_on_id_clash = true);
    let cred_store: Arc<dyn CredentialStore> =
        Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));

    let mut app = TranslatorApp::new(
        &ctx,
        AppConfig {
            split_orientation: SplitOrientation::TopBottom,
            font_size: 22.0, // Test even at maximum 22.0 px user body font size!
            ..AppConfig::default()
        },
        Some(store.clone()),
        None,
        cred_store,
        None,
        None,
    );

    // Only the 2 installed compatible models appear in `installed_ocr_models` (dropdown & tray source).
    let installed_ids: Vec<&str> = app
        .installed_ocr_models
        .iter()
        .map(|m| m.config.id.as_str())
        .collect();
    assert_eq!(installed_ids, vec!["en-ocrs", "en-fast-ocrs"]);
    assert_eq!(app.config.active_ocr_model_id, "en-ocrs");

    let mut frame = eframe::Frame::_new_kittest();
    let min_viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(MIN_WINDOW_WIDTH, 360.0));
    let mut run_pass = |app: &mut TranslatorApp, events: Vec<egui::Event>| {
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(min_viewport),
                events,
                ..Default::default()
            },
            |ctx| {
                eframe::App::update(app, ctx, &mut frame);
            },
        );
        ctx.data(|d| {
            d.get_temp::<TestInputPaneMetrics>(Id::new("test_input_pane_metrics"))
                .unwrap_or_default()
        })
    };

    let _ = run_pass(&mut app, Vec::new());
    let m = run_pass(&mut app, Vec::new());

    let ordered_rects = [
        ("input_label", m.input_label_rect),
        ("char_count", m.char_count_rect),
        ("ocr_only_pill", m.ocr_only_pill_rect),
        ("play_btn", m.play_btn_rect),
        ("enter_toggle", m.enter_toggle_rect),
        ("ocr_model_combo", m.ocr_model_combo_rect),
        ("ocr_viewfinder", m.ocr_viewfinder_rect),
        ("trash_clear", m.trash_clear_rect),
    ];

    let ref_center_y = m.ocr_viewfinder_rect.center().y;
    for (name, r) in ordered_rects {
        assert!(
            r.width() > 8.0 && r.height() > 10.0,
            "Expected valid Input-pane header rect for {name}, got {r:?}"
        );
        assert!(
            r.min.x >= 0.0 && r.max.x <= MIN_WINDOW_WIDTH,
            "Input-pane header widget {name} ({r:?}) overflowed [0.0, 480.0] viewport"
        );
        assert!(
            (r.center().y - ref_center_y).abs() < 1.5,
            "Input-pane header widget {name} ({r:?}) wrapped off single row (ref_y={ref_center_y})"
        );
    }

    for pair in ordered_rects.windows(2) {
        let (left_name, left_r) = pair[0];
        let (right_name, right_r) = pair[1];
        assert!(
            left_r.max.x <= right_r.min.x + 0.5,
            "Input-pane header widgets {left_name} ({left_r:?}) and {right_name} ({right_r:?}) overlapped at 420px width"
        );
    }

    // Open the OCR model ComboBox via pointer click and confirm clean rendering without ID clashes.
    let combo_center = m.ocr_model_combo_rect.center();
    let _ = run_pass(
        &mut app,
        vec![
            egui::Event::PointerMoved(combo_center),
            egui::Event::PointerButton {
                pos: combo_center,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
        ],
    );
    let _ = run_pass(
        &mut app,
        vec![
            egui::Event::PointerMoved(combo_center),
            egui::Event::PointerButton {
                pos: combo_center,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            },
        ],
    );
    let _ = run_pass(&mut app, Vec::new());

    // Switch active installed model -> updates config, persisted config.json, and shared active-model state.
    assert!(app.select_active_ocr_model("en-fast-ocrs"));
    assert_eq!(app.config.active_ocr_model_id, "en-fast-ocrs");
    assert_eq!(
        *app.active_ocr_model_id_shared.lock().unwrap(),
        "en-fast-ocrs"
    );
    assert_eq!(store.load().unwrap().active_ocr_model_id, "en-fast-ocrs");

    // Attempting to select an uninstalled/unsupported model ID is safely rejected.
    assert!(!app.select_active_ocr_model("ja-uninstalled-paddle"));
    assert_eq!(app.config.active_ocr_model_id, "en-fast-ocrs");

    // Verify tray snapshot builder reflects switched model and installed list.
    let mut snap = crate::tray::TraySharedSnapshot::from_config(&app.config);
    snap.installed_ocr_models = app
        .installed_ocr_models
        .iter()
        .map(|m| (m.config.id.clone(), m.config.display_name.clone()))
        .collect();
    assert_eq!(snap.active_ocr_model_id, "en-fast-ocrs");
    assert_eq!(snap.installed_ocr_models.len(), 2);
}

#[test]
fn pair_lock_lifecycle_resets_unlocked_on_tray_and_exit_without_config_leak_and_preserves_ocr_evacuation()
{
    use std::sync::atomic::AtomicU64;

    static LOCK_TEST_COUNTER: AtomicU64 = AtomicU64::new(0);
    let test_id = LOCK_TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp_dir = std::env::temp_dir().join(format!(
        "azure_translator_tool_pair_lock_lifecycle_{}_{}",
        std::process::id(),
        test_id
    ));
    let _ = fs::remove_dir_all(&temp_dir);
    fs::create_dir_all(&temp_dir).unwrap();
    struct CleanupDir(PathBuf);
    impl Drop for CleanupDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = CleanupDir(temp_dir.clone());

    let store = ConfigStore::with_dir(temp_dir).unwrap();
    let ctx = egui::Context::default();
    let cred_store: Arc<dyn CredentialStore> =
        Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));

    let mut app = TranslatorApp::new(
        &ctx,
        AppConfig {
            ui_language: "ja".to_string(),
            pair_locked: false,
            ..AppConfig::default()
        },
        Some(store.clone()),
        None,
        Arc::clone(&cred_store),
        None,
        None,
    );
    assert_eq!(app.source_lang, "auto");
    assert_eq!(app.target_lang, "ja");

    // 1. Unlocked session: user temporarily selects `zh-Hans -> fr`, then saves an unrelated setting
    // (e.g. toggling `dark_mode`). Active session pair stays `zh-Hans -> fr`, while `config.json` stays `auto -> ja`!
    app.source_lang = "zh-Hans".to_string();
    app.target_lang = "fr".to_string();
    app.config.dark_mode = false;
    app.save_config();
    assert_eq!(app.source_lang, "zh-Hans");
    assert_eq!(app.target_lang, "fr");
    let disk_cfg = store.load().unwrap();
    assert!(!disk_cfg.pair_locked);
    assert_eq!(disk_cfg.source_lang, "auto");
    assert_eq!(disk_cfg.target_lang, "ja");

    // 2. Temporary OCR screen-capture evacuation (`window_hidden = true` + canceled/completed capture)
    // does NOT call `hide_window_to_tray` and preserves the unlocked `zh-Hans -> fr` selection!
    app.window_hidden.store(true, Ordering::SeqCst);
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        app.apply_ocr_inference_result(ctx, OcrSourceKind::InputPaneButton, Ok("手紙".to_string()));
    });
    assert_eq!(app.source_lang, "zh-Hans");
    assert_eq!(app.target_lang, "fr");

    // 3. `hide_window_to_tray` resets unlocked `[source_lang, target_lang]` back to `["auto", "ja"]`.
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        app.hide_window_to_tray(ctx);
    });
    assert_eq!(app.source_lang, "auto");
    assert_eq!(app.target_lang, "ja");

    // 4. `on_exit` also resets unlocked pair before writing `config.json`.
    app.source_lang = "de".to_string();
    app.target_lang = "en".to_string();
    eframe::App::on_exit(&mut app, None);
    assert_eq!(app.source_lang, "auto");
    assert_eq!(app.target_lang, "ja");
    let disk_after_exit = store.load().unwrap();
    assert_eq!(disk_after_exit.source_lang, "auto");
    assert_eq!(disk_after_exit.target_lang, "ja");

    // 5. Locked (`pair_locked == true`): preserves custom pair across `hide_window_to_tray`, `on_exit`, and cold startup!
    app.config.pair_locked = true;
    app.source_lang = "fr".to_string();
    app.target_lang = "en".to_string();
    app.save_config();
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        app.hide_window_to_tray(ctx);
    });
    assert_eq!(app.source_lang, "fr");
    assert_eq!(app.target_lang, "en");
    eframe::App::on_exit(&mut app, None);

    let reloaded_cfg = store.load().unwrap();
    assert!(reloaded_cfg.pair_locked);
    assert_eq!(reloaded_cfg.source_lang, "fr");
    assert_eq!(reloaded_cfg.target_lang, "en");

    let cold_app = TranslatorApp::new(&ctx, reloaded_cfg, None, None, cred_store, None, None);
    assert_eq!(cold_app.source_lang, "fr");
    assert_eq!(cold_app.target_lang, "en");
}

#[test]
fn toolbar_and_output_bar_combos_stay_bounded_at_520px_and_22px_font_and_mode_popup_switches() {
    let ctx = egui::Context::default();
    ctx.options_mut(|o| o.warn_on_id_clash = true);

    let cred_store: Arc<dyn CredentialStore> =
        Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));
    let mut app = TranslatorApp::new(
        &ctx,
        AppConfig {
            split_orientation: SplitOrientation::TopBottom,
            history_retain_mode: true,
            font_size: 22.0, // Max user body font size!
            ..AppConfig::default()
        },
        None,
        None,
        cred_store,
        None,
        None,
    );
    // Use long display names to verify truncation & width capping
    app.source_lang = "iu-Latn".to_string();
    app.target_lang = "sr-Cyrl".to_string();
    app.history_log.push(HistoryEntryKind::OcrOnly {
        extracted_text: "Row 1".to_string(),
        source: OcrSourceKind::GlobalHotkey,
    });

    let mut frame = eframe::Frame::_new_kittest();
    let min_viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(MIN_WINDOW_WIDTH, 360.0));
    let mut run_pass = |app: &mut TranslatorApp, events: Vec<egui::Event>| {
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(min_viewport),
                events,
                ..Default::default()
            },
            |ctx| {
                eframe::App::update(app, ctx, &mut frame);
            },
        );
        let tb = app.last_toolbar_metrics;
        let rp = read_test_result_pane_metrics(&ctx);
        (tb, rp)
    };

    let _ = run_pass(&mut app, Vec::new());
    let (tb, rp) = run_pass(&mut app, Vec::new());

    // 1. In `SplitOrientation::TopBottom` at 520.0 px minimum width and 22.0 px body font:
    //    `QueryModeIcon` and `PairLock` stay fixed in the top toolbar while the language pair
    //    renders inline inside the SINGLE 26.0 px middle output control bar row!
    assert!((tb.row_rect.height() - 28.0).abs() < 0.5);
    assert!(
        !tb.has_language_pair,
        "Top toolbar must NOT render language pair controls in SplitOrientation::TopBottom"
    );
    for (name, r) in [
        ("query_mode", tb.query_mode_rect),
        ("pair_lock", tb.pair_lock_rect),
    ] {
        assert!(
            r.min.x >= 0.0 && r.max.x <= MIN_WINDOW_WIDTH && (r.height() - 28.0).abs() < 1.0,
            "Toolbar widget {name} out of bounds at 520px: {r:?}"
        );
    }
    assert!(tb.query_mode_rect.max.x <= tb.pair_lock_rect.min.x + 0.5);
    assert!(
        (tb.pair_lock_rect.right() - tb.left_cluster_right_x).abs() < 0.5,
        "left_cluster_right_x must match PairLock right edge"
    );
    assert!(
        tb.left_cluster_right_x <= tb.right_cluster_left_x - 6.0,
        "Top toolbar fixed clusters collided at 520px: left_right={} vs right_left={}",
        tb.left_cluster_right_x,
        tb.right_cluster_left_x
    );

    assert!(
        rp.has_middle_language_bar,
        "Result pane MUST render inline centered middle language pair in SplitOrientation::TopBottom"
    );
    let edit_rect = rp.edit_pill_rect.expect("Edit icon visible in retain mode");
    for (name, r) in [
        ("retain_icon", rp.retain_pill_rect),
        ("hide_source_icon", rp.hide_source_pill_rect),
        ("edit_icon", edit_rect),
    ] {
        assert!(
            (r.width() - 30.0).abs() < 1e-3 && (r.height() - 26.0).abs() < 1e-3,
            "Expected fixed 30.0x26.0 output bar toggle icon for {name}, got {r:?}"
        );
    }
    assert!(
        rp.middle_source_combo_rect.width() >= 130.0
            && rp.middle_target_combo_rect.width() >= 130.0
            && (rp.middle_source_combo_rect.width() - rp.middle_target_combo_rect.width()).abs()
                < 0.5,
        "Inline middle language dropdowns must stay >= 130.0px (133.0px) at 520px & 22px font with 3 left icons: {:?} / {:?}",
        rp.middle_source_combo_rect,
        rp.middle_target_combo_rect
    );
    assert!(
        (rp.middle_swap_btn_rect.width() - 28.0).abs() < 0.5
            && (rp.middle_swap_btn_rect.height() - 26.0).abs() < 0.5,
        "Middle swap button must be 28x26: {:?}",
        rp.middle_swap_btn_rect
    );

    // 2. Single-row co-location & >= 5.5 px clearance across all 8 widgets on the 26.0 px middle bar!
    let ref_top = rp.retain_pill_rect.top();
    let ref_bot = rp.retain_pill_rect.bottom();
    let single_row_ordered = [
        ("retain_icon", rp.retain_pill_rect),
        ("hide_source_icon", rp.hide_source_pill_rect),
        ("edit_icon", edit_rect),
        ("middle_source_combo", rp.middle_source_combo_rect),
        ("middle_swap_btn", rp.middle_swap_btn_rect),
        ("middle_target_combo", rp.middle_target_combo_rect),
        ("copy_all", rp.copy_all_rect),
        ("clear_all", rp.clear_all_rect),
    ];
    for (name, r) in single_row_ordered {
        assert!(
            r.min.x >= 0.0 && r.max.x <= MIN_WINDOW_WIDTH,
            "Middle output bar widget {name} out of horizontal bounds at 520px: {r:?}"
        );
        assert!(
            (r.top() - ref_top).abs() <= 1.0
                && (r.bottom() - ref_bot).abs() <= 1.0
                && (r.height() - 26.0).abs() <= 1.0,
            "Single-row co-location violated for {name} ({r:?}) vs retain_icon ({:?})",
            rp.retain_pill_rect
        );
    }
    for pair in single_row_ordered.windows(2) {
        assert!(
            pair[0].1.max.x <= pair[1].1.min.x + 0.5,
            "Single-row output bar widgets {} ({:?}) and {} ({:?}) collided at 520px",
            pair[0].0,
            pair[0].1,
            pair[1].0,
            pair[1].1
        );
    }
    assert!(
        rp.middle_source_combo_rect.left() >= edit_rect.right() + 5.5,
        "Expected >= 5.5px bumper clearance between edit_icon ({edit_rect:?}) and middle_source_combo ({:?})",
        rp.middle_source_combo_rect
    );
    assert!(
        rp.middle_target_combo_rect.right() <= rp.copy_all_rect.left() - 5.5,
        "Expected >= 5.5px bumper clearance between middle_target_combo ({:?}) and copy_all ({:?})",
        rp.middle_target_combo_rect,
        rp.copy_all_rect
    );

    // 3. Click QueryMode icon button (fixed in top toolbar) to open popup menu, then click 2nd row (`SentenceOnly`)!
    assert_eq!(app.query_mode, QueryMode::Auto);
    let mode_center = tb.query_mode_rect.center();
    let _ = run_pass(
        &mut app,
        vec![
            egui::Event::PointerMoved(mode_center),
            egui::Event::PointerButton {
                pos: mode_center,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
        ],
    );
    let _ = run_pass(
        &mut app,
        vec![
            egui::Event::PointerMoved(mode_center),
            egui::Event::PointerButton {
                pos: mode_center,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            },
        ],
    );
    let _ = run_pass(&mut app, Vec::new());

    // Row 2 (`QueryMode::SentenceOnly`) sits inside the popup below `tb.query_mode_rect.left_bottom()`
    let row2_pos = Pos2::new(
        tb.query_mode_rect.min.x + 60.0,
        tb.query_mode_rect.max.y + 8.0 + 28.0 + 3.0 + 14.0,
    );
    let _ = run_pass(
        &mut app,
        vec![
            egui::Event::PointerMoved(row2_pos),
            egui::Event::PointerButton {
                pos: row2_pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
        ],
    );
    let _ = run_pass(
        &mut app,
        vec![
            egui::Event::PointerMoved(row2_pos),
            egui::Event::PointerButton {
                pos: row2_pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            },
        ],
    );
    assert_eq!(app.query_mode, QueryMode::SentenceOnly);

    // 4. Verify `LeftRight` split at 520.0 px minimum width renders language pair ONLY in top toolbar without overlap!
    app.config.split_orientation = SplitOrientation::LeftRight;
    app.set_history_retain_mode(false);
    let _ = run_pass(&mut app, Vec::new());
    let (tb_lr, rp_lr) = run_pass(&mut app, Vec::new());
    assert!(tb_lr.has_language_pair);
    assert!(!rp_lr.has_middle_language_bar);
    assert!(tb_lr.source_combo_rect.left() >= tb_lr.left_cluster_right_x + 5.5);
    assert!(tb_lr.source_combo_rect.max.x <= tb_lr.swap_btn_rect.min.x - 3.5);
    assert!(tb_lr.swap_btn_rect.max.x <= tb_lr.target_combo_rect.min.x - 3.5);
    assert!(tb_lr.target_combo_rect.right() <= tb_lr.right_cluster_left_x - 5.5);
    assert!(rp_lr.clear_all_rect.max.x <= MIN_WINDOW_WIDTH);
}

#[test]
fn orientation_adaptive_language_bar_tracks_lr_splitter_clamps_bumpers_and_moves_to_tb_middle_row()
{
    use std::sync::atomic::AtomicU64;

    static TOOLBAR_SPLIT_TEST_COUNTER: AtomicU64 = AtomicU64::new(0);
    let test_id = TOOLBAR_SPLIT_TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp_dir = std::env::temp_dir().join(format!(
        "azure_translator_tool_toolbar_splitter_follow_{}_{}",
        std::process::id(),
        test_id
    ));
    let _ = fs::remove_dir_all(&temp_dir);
    fs::create_dir_all(&temp_dir).unwrap();
    struct CleanupDir(PathBuf);
    impl Drop for CleanupDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = CleanupDir(temp_dir.clone());

    let store = ConfigStore::with_dir(temp_dir).unwrap();
    let ctx = egui::Context::default();
    ctx.options_mut(|o| o.warn_on_id_clash = true);
    let cred_store: Arc<dyn CredentialStore> =
        Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));

    let mut app = TranslatorApp::new(
        &ctx,
        AppConfig {
            split_orientation: SplitOrientation::LeftRight,
            lr_split_ratio: 0.50,
            font_size: 22.0,
            ..AppConfig::default()
        },
        Some(store.clone()),
        None,
        cred_store,
        None,
        None,
    );

    let mut frame = eframe::Frame::_new_kittest();
    let mut measure_at = |app: &mut TranslatorApp, width: f32, height: f32| {
        let viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(width, height));
        for _ in 0..2 {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(viewport),
                    ..Default::default()
                },
                |ctx| {
                    eframe::App::update(app, ctx, &mut frame);
                },
            );
        }
        (app.last_toolbar_metrics, read_test_result_pane_metrics(&ctx))
    };

    // Exact CentralPanel vertical splitter center X at window width W (`Margin::same(8)` -> 16.0 px total horizontal margin)
    let expected_central_splitter_x = |window_w: f32, ratio: f32| -> f32 {
        let central_inner_w = (window_w - 16.0 - SPLITTER_THICKNESS).max(20.0);
        let left_w = (central_inner_w * ratio).round();
        8.0 + left_w + SPLITTER_THICKNESS * 0.5
    };

    // 1. LeftRight at 1060.0 px (lr_split_ratio = 0.50): language pair renders ONLY in top toolbar,
    //    swap button center matches 530.0 px within <= 1.0 px, both combos 140.0 px!
    app.config.split_orientation = SplitOrientation::LeftRight;
    app.config.lr_split_ratio = 0.50;
    let (tb_50, rp_50) = measure_at(&mut app, 1060.0, 660.0);
    assert!(tb_50.has_language_pair);
    assert!(!rp_50.has_middle_language_bar);
    assert!((expected_central_splitter_x(1060.0, 0.50) - 530.0).abs() < 1e-3);
    assert!(
        (tb_50.swap_btn_rect.width() - 28.0).abs() < 0.5
            && (tb_50.swap_btn_rect.height() - 28.0).abs() < 0.5,
        "Expected 28x28 swap button in LeftRight top toolbar, got {:?}",
        tb_50.swap_btn_rect
    );
    assert!(
        (tb_50.swap_btn_rect.center().x - 530.0).abs() <= 1.0,
        "Expected swap button center X ~ 530.0 at 50:50, got {}",
        tb_50.swap_btn_rect.center().x
    );
    assert!(
        (tb_50.source_combo_rect.width() - 140.0).abs() < 0.5
            && (tb_50.target_combo_rect.width() - 140.0).abs() < 0.5,
        "Expected symmetric 140.0px dropdowns at 1060px, got {:?} and {:?}",
        tb_50.source_combo_rect,
        tb_50.target_combo_rect
    );

    // 2. LeftRight smooth tracking at 1060.0 px across lr_split_ratio = 0.45 and 0.60
    for ratio in [0.45_f32, 0.60_f32] {
        app.config.lr_split_ratio = ratio;
        let (tb, rp) = measure_at(&mut app, 1060.0, 660.0);
        let expected_x = expected_central_splitter_x(1060.0, ratio);
        assert!(tb.has_language_pair && !rp.has_middle_language_bar);
        assert!(
            (tb.swap_btn_rect.center().x - expected_x).abs() <= 1.0,
            "Swap button center X ({}) failed to track splitter center X ({expected_x}) at ratio={ratio}",
            tb.swap_btn_rect.center().x
        );
        assert!((tb.source_combo_rect.width() - 140.0).abs() < 0.5);
        assert!((tb.target_combo_rect.width() - 140.0).abs() < 0.5);
        assert!(tb.source_combo_rect.left() >= tb.left_cluster_right_x + 5.5);
        assert!(tb.target_combo_rect.right() <= tb.right_cluster_left_x - 5.5);
    }

    // 3. LeftRight bumper-stop clamping at 1060.0 px (lr_split_ratio = 0.20 and 0.80):
    //    stops cleanly at 6.0 px cluster buffer WITHOUT squishing either 140.0 px dropdown!
    app.config.lr_split_ratio = 0.20;
    let (tb_20, _) = measure_at(&mut app, 1060.0, 660.0);
    assert!(
        tb_20.source_combo_rect.left() >= tb_20.left_cluster_right_x + 5.5,
        "Left bumper stop violated at ratio=0.20: source_left={} vs cluster_right={}",
        tb_20.source_combo_rect.left(),
        tb_20.left_cluster_right_x
    );
    assert!(
        (tb_20.source_combo_rect.left() - (tb_20.left_cluster_right_x + 6.0)).abs() <= 1.0,
        "Expected flush left bumper stop at left_cluster_right_x + 6.0"
    );
    assert!(
        (tb_20.source_combo_rect.width() - 140.0).abs() < 0.5
            && (tb_20.target_combo_rect.width() - 140.0).abs() < 0.5,
        "Bumper stop at ratio=0.20 must never shrink dropdown widths: {:?} / {:?}",
        tb_20.source_combo_rect,
        tb_20.target_combo_rect
    );

    app.config.lr_split_ratio = 0.80;
    let (tb_80, _) = measure_at(&mut app, 1060.0, 660.0);
    assert!(
        tb_80.target_combo_rect.right() <= tb_80.right_cluster_left_x - 5.5,
        "Right bumper stop violated at ratio=0.80: target_right={} vs cluster_left={}",
        tb_80.target_combo_rect.right(),
        tb_80.right_cluster_left_x
    );
    assert!(
        (tb_80.target_combo_rect.right() - (tb_80.right_cluster_left_x - 6.0)).abs() <= 1.0,
        "Expected flush right bumper stop at right_cluster_left_x - 6.0"
    );
    assert!(
        (tb_80.source_combo_rect.width() - 140.0).abs() < 0.5
            && (tb_80.target_combo_rect.width() - 140.0).abs() < 0.5,
        "Bumper stop at ratio=0.80 must never shrink dropdown widths: {:?} / {:?}",
        tb_80.source_combo_rect,
        tb_80.target_combo_rect
    );

    // 4. TopBottom single-row co-located middle bar at 540.0 px default TB width (both 2-icon and 3-icon left cluster)
    //    and 520.0 px MIN_WINDOW_WIDTH (font_size = 22.0 px, 3 left icons):
    app.config.split_orientation = SplitOrientation::TopBottom;
    app.set_history_retain_mode(false);
    let (tb_540_2icons, rp_540_2icons) = measure_at(&mut app, 540.0, 660.0);
    assert!(!tb_540_2icons.has_language_pair);
    assert!(rp_540_2icons.has_middle_language_bar);
    assert!(rp_540_2icons.edit_pill_rect.is_none());
    assert!(
        (rp_540_2icons.middle_source_combo_rect.width() - 140.0).abs() < 0.5
            && (rp_540_2icons.middle_target_combo_rect.width() - 140.0).abs() < 0.5,
        "At 540px (2 left icons), both dropdowns must equal 140.0px: {:?} / {:?}",
        rp_540_2icons.middle_source_combo_rect,
        rp_540_2icons.middle_target_combo_rect
    );
    assert!(
        (rp_540_2icons.middle_swap_btn_rect.center().x - 270.0).abs() <= 1.0,
        "At 540px (2 left icons), swap button center X ({}) must be centered at 270.0",
        rp_540_2icons.middle_swap_btn_rect.center().x
    );

    // Enable `history_retain_mode = true` (showing 3rd `編集` icon + 12 history entries) at 540.0 px:
    // dropdowns MUST stay 140.0 px AND swap button center X MUST NOT shift horizontally!
    app.set_history_retain_mode(true);
    for idx in 0..12 {
        app.history_log.push(HistoryEntryKind::OcrOnly {
            extracted_text: format!("Entry #{idx}"),
            source: OcrSourceKind::GlobalHotkey,
        });
    }
    let (tb_540_3icons, rp_540_3icons) = measure_at(&mut app, 540.0, 660.0);
    assert!(!tb_540_3icons.has_language_pair);
    assert!(rp_540_3icons.has_middle_language_bar);
    let edit_540 = rp_540_3icons
        .edit_pill_rect
        .expect("3rd edit icon visible when history_retain_mode == true");
    assert!((rp_540_3icons.retain_pill_rect.width() - 30.0).abs() < 1e-3);
    assert!(
        (rp_540_3icons.middle_source_combo_rect.width() - 140.0).abs() < 0.5
            && (rp_540_3icons.middle_target_combo_rect.width() - 140.0).abs() < 0.5,
        "At 540px (3 left icons + 12 entries), both dropdowns must still equal 140.0px: {:?} / {:?}",
        rp_540_3icons.middle_source_combo_rect,
        rp_540_3icons.middle_target_combo_rect
    );
    assert!(
        (rp_540_3icons.middle_swap_btn_rect.center().x - 270.0).abs() <= 1.0
            && (rp_540_3icons.middle_swap_btn_rect.center().x
                - rp_540_2icons.middle_swap_btn_rect.center().x)
                .abs()
                <= 0.5,
        "Toggling 編集 icon at 540px must NOT shift inline language selectors horizontally: 2icons={} vs 3icons={}",
        rp_540_2icons.middle_swap_btn_rect.center().x,
        rp_540_3icons.middle_swap_btn_rect.center().x
    );
    assert!(rp_540_3icons.middle_source_combo_rect.left() >= edit_540.right() + 5.5);
    assert!(
        rp_540_3icons.middle_target_combo_rect.right() <= rp_540_3icons.copy_all_rect.left() - 5.5
    );

    // Verify single-row 26.0 px Y co-location across all left icons, inline language controls, and right buttons
    for rp in [&rp_540_2icons, &rp_540_3icons] {
        let top_y = rp.retain_pill_rect.top();
        let bot_y = rp.retain_pill_rect.bottom();
        assert!((rp.retain_pill_rect.height() - 26.0).abs() <= 1.0);
        for (name, r) in [
            ("middle_source_combo", rp.middle_source_combo_rect),
            ("middle_swap_btn", rp.middle_swap_btn_rect),
            ("middle_target_combo", rp.middle_target_combo_rect),
            ("retain_toggle", rp.retain_pill_rect),
            ("hide_source_toggle", rp.hide_source_pill_rect),
            ("clear_btn", rp.clear_all_rect),
        ] {
            assert!(
                (r.top() - top_y).abs() <= 1.0
                    && (r.bottom() - bot_y).abs() <= 1.0
                    && (r.height() - 26.0).abs() <= 1.0,
                "Expected single-row 26px co-location for {name} ({r:?}), top_y={top_y}, bot_y={bot_y}"
            );
        }
    }

    // Verify MIN_WINDOW_WIDTH = 520.0 px with 3 left icons and font_size = 22.0 px
    let (tb_520, rp_520) = measure_at(&mut app, MIN_WINDOW_WIDTH, 660.0);
    assert!(!tb_520.has_language_pair && rp_520.has_middle_language_bar);
    let edit_520 = rp_520.edit_pill_rect.expect("3rd edit icon visible at 520px");
    assert!(rp_520.middle_source_combo_rect.left() >= edit_520.right() + 5.5);
    assert!(rp_520.middle_target_combo_rect.right() <= rp_520.copy_all_rect.left() - 5.5);
    assert!(
        rp_520.middle_source_combo_rect.width() >= 130.0
            && rp_520.middle_target_combo_rect.width() >= 130.0,
        "At 520px with 3 left icons, dropdown widths must remain >= 130.0px: {:?} / {:?}",
        rp_520.middle_source_combo_rect,
        rp_520.middle_target_combo_rect
    );
    assert!((rp_520.middle_swap_btn_rect.top() - rp_520.retain_pill_rect.top()).abs() <= 1.0);
    assert!(
        (rp_520.middle_swap_btn_rect.bottom() - rp_520.retain_pill_rect.bottom()).abs() <= 1.0
    );

    app.clear_all_outputs();
    app.set_history_retain_mode(false);

    // 5. Enable PairLock via top toolbar in TopBottom mode, then open `"middle_bar_target_lang"` popup
    //    via click and select item #2 (`"en"`, 1st priority target language when ui_language=="ja")!
    let (tb_click, rp_click) = measure_at(&mut app, 540.0, 660.0);
    let viewport_540 = Rect::from_min_size(Pos2::ZERO, egui::vec2(540.0, 660.0));
    let click_in_app = |app: &mut TranslatorApp, pos: Pos2, frame: &mut eframe::Frame| {
        for pressed in [true, false] {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(viewport_540),
                    events: vec![
                        egui::Event::PointerMoved(pos),
                        egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        },
                    ],
                    ..Default::default()
                },
                |ctx| {
                    eframe::App::update(app, ctx, frame);
                },
            );
        }
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(viewport_540),
                ..Default::default()
            },
            |ctx| {
                eframe::App::update(app, ctx, frame);
            },
        );
    };

    assert!(!app.config.pair_locked);
    click_in_app(&mut app, tb_click.pair_lock_rect.center(), &mut frame);
    assert!(app.config.pair_locked);

    click_in_app(&mut app, rp_click.middle_target_combo_rect.center(), &mut frame);
    let en_item_rect = read_test_result_pane_metrics(&ctx).middle_target_first_priority_item_rect;
    assert!(
        en_item_rect.width() > 40.0 && en_item_rect.height() > 16.0,
        "Expected middle_bar_target_lang popup first priority item rect, got {en_item_rect:?}"
    );
    click_in_app(&mut app, en_item_rect.center(), &mut frame);
    assert_eq!(app.target_lang, "en");
    assert_eq!(store.load().unwrap().target_lang, "en");
}

#[test]
fn smart_language_swap_button_operates_across_states_orientations_lock_modes_and_settings_partner()
{
    use std::sync::atomic::AtomicU64;

    static SMART_SWAP_TEST_COUNTER: AtomicU64 = AtomicU64::new(0);
    let test_id = SMART_SWAP_TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp_dir = std::env::temp_dir().join(format!(
        "azure_translator_tool_smart_swap_{}_{}",
        std::process::id(),
        test_id
    ));
    let _ = fs::remove_dir_all(&temp_dir);
    fs::create_dir_all(&temp_dir).unwrap();
    struct CleanupDir(PathBuf);
    impl Drop for CleanupDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = CleanupDir(temp_dir.clone());

    let store = ConfigStore::with_dir(temp_dir).unwrap();
    let ctx = egui::Context::default();
    ctx.options_mut(|o| o.warn_on_id_clash = true);
    let cred_store: Arc<dyn CredentialStore> =
        Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));

    let mut app = TranslatorApp::new(
        &ctx,
        AppConfig {
            ui_language: "ja".to_string(),
            fallback_target_lang: "en".to_string(),
            pair_locked: false,
            split_orientation: SplitOrientation::LeftRight,
            ..AppConfig::default()
        },
        Some(store.clone()),
        None,
        Arc::clone(&cred_store),
        None,
        None,
    );
    app.input_text = "手紙".to_string();

    let mut frame = eframe::Frame::_new_kittest();
    let click_at = |app: &mut TranslatorApp,
                    viewport: Rect,
                    pos: Pos2,
                    frame: &mut eframe::Frame| {
        for pressed in [true, false] {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(viewport),
                    events: vec![
                        egui::Event::PointerMoved(pos),
                        egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        },
                    ],
                    ..Default::default()
                },
                |ctx| {
                    eframe::App::update(app, ctx, frame);
                },
            );
        }
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(viewport),
                ..Default::default()
            },
            |ctx| {
                eframe::App::update(app, ctx, frame);
            },
        );
    };

    let lr_viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(1060.0, 660.0));
    for _ in 0..2 {
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(lr_viewport),
                ..Default::default()
            },
            |ctx| {
                eframe::App::update(&mut app, ctx, &mut frame);
            },
        );
    }

    // 1. `[auto, ja]` (default `fallback_target_lang = "en"`) -> click `[⇄]` in LeftRight top toolbar -> `[ja, en]` -> click `[⇄]` -> `[en, ja]`
    assert_eq!(
        app.swap_button_tooltip(),
        "翻訳方向を入れ替え（日本語 → 英語 に切替）"
    );
    let lr_swap_pos = app.last_toolbar_metrics.swap_btn_rect.center();
    click_at(&mut app, lr_viewport, lr_swap_pos, &mut frame);
    assert_eq!((app.source_lang.as_str(), app.target_lang.as_str()), ("ja", "en"));
    assert_eq!(
        app.swap_button_tooltip(),
        "翻訳方向を入れ替え（英語 → 日本語 に切替）"
    );
    // Input text is untouched and NO automatic API call is dispatched!
    assert_eq!(app.input_text, "手紙");
    assert_eq!(app.active_query_id, None);
    assert_eq!(app.current_quota_usage().used_chars, 0);
    // Unlocked swap NEVER leaks to config.json!
    let disk_unlocked = store.load().unwrap();
    assert_eq!(
        (disk_unlocked.source_lang.as_str(), disk_unlocked.target_lang.as_str()),
        ("auto", "ja")
    );

    click_at(&mut app, lr_viewport, lr_swap_pos, &mut frame);
    assert_eq!((app.source_lang.as_str(), app.target_lang.as_str()), ("en", "ja"));
    assert_eq!(
        app.swap_button_tooltip(),
        "翻訳方向を入れ替え（日本語 → 英語 に切替）"
    );

    // 2. `hide_window_to_tray` resets unlocked swapped pair cleanly back to `["auto", "ja"]`.
    let _ = ctx.run(
        egui::RawInput {
            screen_rect: Some(lr_viewport),
            ..Default::default()
        },
        |ctx| {
            app.hide_window_to_tray(ctx);
        },
    );
    assert_eq!((app.source_lang.as_str(), app.target_lang.as_str()), ("auto", "ja"));
    app.window_hidden.store(false, Ordering::SeqCst);

    // 3. `[auto, fr]` (`target_lang != ui_language`) -> click `[⇄]` -> `[fr, ja]`.
    app.source_lang = "auto".to_string();
    app.target_lang = "fr".to_string();
    let _ = ctx.run(
        egui::RawInput {
            screen_rect: Some(lr_viewport),
            ..Default::default()
        },
        |ctx| {
            eframe::App::update(&mut app, ctx, &mut frame);
        },
    );
    assert_eq!(
        app.swap_button_tooltip(),
        "翻訳方向を入れ替え（フランス語 → 日本語 に切替）"
    );
    let lr_swap_pos = app.last_toolbar_metrics.swap_btn_rect.center();
    click_at(&mut app, lr_viewport, lr_swap_pos, &mut frame);
    assert_eq!((app.source_lang.as_str(), app.target_lang.as_str()), ("fr", "ja"));
    assert_eq!(app.input_text, "手紙");
    assert_eq!(app.active_query_id, None);

    // 4. Switch to `SplitOrientation::TopBottom` (`520.0` px minimum width):
    //    - Verify `[de, en] -> [en, de]` via real click on middle row `[⇄]`.
    //    - Verify Settings `"自動時の入れ替え先言語"` (`fallback_target_lang = "es"`) + `PairLock = true`
    //      swaps `[auto, ja] -> [ja, es]` and persists immediately to `config.json`!
    app.config.split_orientation = SplitOrientation::TopBottom;
    app.source_lang = "de".to_string();
    app.target_lang = "en".to_string();
    let tb_viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(MIN_WINDOW_WIDTH, 660.0));
    for _ in 0..2 {
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(tb_viewport),
                ..Default::default()
            },
            |ctx| {
                eframe::App::update(&mut app, ctx, &mut frame);
            },
        );
    }
    assert_eq!(
        app.swap_button_tooltip(),
        "翻訳方向を入れ替え（英語 → ドイツ語 に切替）"
    );
    let tb_swap_pos = read_test_result_pane_metrics(&ctx).middle_swap_btn_rect.center();
    click_at(&mut app, tb_viewport, tb_swap_pos, &mut frame);
    assert_eq!((app.source_lang.as_str(), app.target_lang.as_str()), ("en", "de"));

    app.config.fallback_target_lang = "es".to_string();
    app.config.pair_locked = true;
    app.source_lang = "auto".to_string();
    app.target_lang = "ja".to_string();
    app.save_config();
    assert_eq!(
        app.swap_button_tooltip(),
        "翻訳方向を入れ替え（日本語 → スペイン語 に切替）"
    );
    click_at(&mut app, tb_viewport, tb_swap_pos, &mut frame);
    assert_eq!((app.source_lang.as_str(), app.target_lang.as_str()), ("ja", "es"));

    let disk_locked = store.load().unwrap();
    assert!(disk_locked.pair_locked);
    assert_eq!(
        (disk_locked.source_lang.as_str(), disk_locked.target_lang.as_str()),
        ("ja", "es")
    );
    assert_eq!(app.input_text, "手紙");
    assert_eq!(app.active_query_id, None);
}

#[test]
fn dictionary_with_fallback_recovers_from_http_400_unsupported_pair_with_zero_double_billing() {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;

    let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback mock server");
    let addr = listener.local_addr().unwrap();

    // Serve 3 sequential HTTP requests:
    //   1) POST /dictionary/lookup -> HTTP 400 (unsupported language pair in Auto mode)
    //   2) POST /translate         -> HTTP 200 (automatic fallback translation)
    //   3) POST /dictionary/lookup -> HTTP 400 (DictionaryOnly mode -> clear user error)
    let server_handle = thread::spawn(move || {
        let mut seen_paths = Vec::with_capacity(3);
        for step in 0..3 {
            let (mut stream, _) = listener.accept().expect("accept request");
            let mut buf = [0_u8; 4096];
            let n = stream.read(&mut buf).unwrap_or(0);
            let req_head = String::from_utf8_lossy(&buf[..n]);
            let first_line = req_head.lines().next().unwrap_or_default().to_string();
            seen_paths.push(first_line);

            let (status_line, body) = match step {
                0 | 2 => (
                    "HTTP/1.1 400 Bad Request",
                    r#"{"error":{"code":400005,"message":"The language pair is not valid for dictionary lookup."}}"#,
                ),
                1 => (
                    "HTTP/1.1 200 OK",
                    r#"[{"translations":[{"text":"bread","to":"en","sentLen":{"srcSentLen":[4],"transSentLen":[5]}}]}]"#,
                ),
                _ => unreachable!(),
            };
            let resp = format!(
                "{status_line}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(resp.as_bytes()).unwrap();
            let _ = stream.flush();
        }
        seen_paths
    });

    let client = crate::azure::AzureClient::new().unwrap();
    let auth = crate::azure::AzureAuth::new(format!("http://{addr}"), "", "mock-secret-key");

    // 1. QueryMode::Auto (`DictionaryWithFallback`): HTTP 400 on `/dictionary/lookup` falls back to `/translate`!
    let auto_routing = crate::routing::RoutingParams {
        source_lang: "iu-Latn".to_string(),
        target_lang: "en".to_string(),
        mode: QueryMode::Auto,
    };
    let evt_auto = execute_query_on_worker(
        &client,
        1,
        &auth,
        "pain",
        &auto_routing,
        0,
        2_000_000,
        true,
    );

    let mut usage = QuotaUsage::default();
    match evt_auto {
        WorkerEvent::TranslationDone {
            source_lang_badge,
            target_lang,
            cards,
            fallback_from_dictionary,
            outcomes,
            ..
        } => {
            assert!(fallback_from_dictionary);
            assert_eq!(source_lang_badge, "iu-Latn");
            assert_eq!(target_lang, "en");
            assert_eq!(cards.len(), 1);
            assert_eq!(cards[0].translated_text, "bread");
            assert_eq!(outcomes.len(), 2);
            for o in &outcomes {
                usage.apply_outcome("2026-12", "2026-12-24T00:00:00Z", *o);
            }
        }
        other => panic!("Expected TranslationDone fallback after HTTP 400, got empty/error: {}", matches!(other, WorkerEvent::QueryFailed { .. })),
    }
    // Verify ZERO double-billing: HTTP 400 dictionary lookup billed 0 chars / 0 requests;
    // only the HTTP 200 `/translate` call ("pain" = 4 chars, 1 request) was billed!
    assert_eq!(usage.used_chars, 4);
    assert_eq!(usage.request_count, 1);

    // 2. QueryMode::DictionaryOnly: HTTP 400 returns a clear unsupported-pair error and bills 0 chars.
    let dict_only_routing = crate::routing::RoutingParams {
        mode: QueryMode::DictionaryOnly,
        ..auto_routing
    };
    let evt_dict_only = execute_query_on_worker(
        &client,
        2,
        &auth,
        "pain",
        &dict_only_routing,
        usage.used_chars,
        2_000_000,
        true,
    );
    match evt_dict_only {
        WorkerEvent::QueryFailed {
            error_message,
            outcomes,
            ..
        } => {
            assert!(error_message.contains("二言語辞書に対応していません"));
            for o in &outcomes {
                usage.apply_outcome("2026-12", "2026-12-24T00:00:00Z", *o);
            }
        }
        _ => panic!("Expected QueryFailed in DictionaryOnly on HTTP 400"),
    }
    assert_eq!(usage.used_chars, 4);
    assert_eq!(usage.request_count, 1);

    let seen_paths = server_handle.join().unwrap();
    assert!(seen_paths[0].contains("/dictionary/lookup"));
    assert!(seen_paths[1].contains("/translate"));
    assert!(seen_paths[2].contains("/dictionary/lookup"));
}

#[test]
fn settings_language_management_persists_fallback_and_priority_lists_without_transient_leak() {
    use crate::languages::build_target_dropdown_groups;
    use crate::routing::{ExecutionPlan, InitialRoute, RoutingParams, plan_request};
    use std::sync::atomic::AtomicU64;

    static SETTINGS_LANG_TEST_COUNTER: AtomicU64 = AtomicU64::new(0);
    let test_id = SETTINGS_LANG_TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp_dir = std::env::temp_dir().join(format!(
        "azure_translator_tool_settings_lang_mgmt_{}_{}",
        std::process::id(),
        test_id
    ));
    let _ = fs::remove_dir_all(&temp_dir);
    fs::create_dir_all(&temp_dir).unwrap();
    struct CleanupDir(PathBuf);
    impl Drop for CleanupDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = CleanupDir(temp_dir.clone());

    let store = ConfigStore::with_dir(temp_dir).unwrap();
    let ctx = egui::Context::default();
    ctx.options_mut(|o| o.warn_on_id_clash = true);
    let cred_store: Arc<dyn CredentialStore> =
        Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));

    let mut app = TranslatorApp::new(
        &ctx,
        AppConfig {
            ui_language: "ja".to_string(),
            pair_locked: false,
            ..AppConfig::default()
        },
        Some(store.clone()),
        None,
        Arc::clone(&cred_store),
        None,
        None,
    );

    // Temporarily pick a custom unlocked pair in this open session (`fr -> de`) and verify
    // that editing & saving Settings NEVER overwrites the active session's `[source_lang, target_lang]`.
    app.source_lang = "fr".to_string();
    app.target_lang = "de".to_string();

    // 1. Update `fallback_target_lang` ("自動時の入れ替え先言語") to `"es"`:
    //    persists `"es"` to config.json, updates `resolve_auto_swap_partner_lang()`, leaves unlocked `[fr, de]`
    //    untouched, and NEVER implicitly folds back `[Auto -> ja]` queries!
    app.config.fallback_target_lang = "es".to_string();
    app.save_config();
    assert_eq!(app.source_lang, "fr");
    assert_eq!(app.target_lang, "de");
    assert_eq!(app.resolve_auto_swap_partner_lang(), "es");
    let disk_es = store.load().unwrap();
    assert_eq!(disk_es.fallback_target_lang, "es");
    assert_eq!(disk_es.source_lang, "auto");
    assert_eq!(disk_es.target_lang, "ja");

    let params_auto_ja = RoutingParams {
        source_lang: "auto".to_string(),
        target_lang: "ja".to_string(),
        mode: QueryMode::Auto,
    };
    assert_eq!(
        plan_request("おつかれ", &params_auto_ja),
        InitialRoute::Ready(ExecutionPlan::Translate {
            from: Some("ja".to_string()),
            to: "ja".to_string(),
        })
    );

    // Legacy `"none"` or equal-to-`ui_language` normalizes deterministically to `"en"` on save!
    app.config.fallback_target_lang = "none".to_string();
    app.save_config();
    assert_eq!(app.source_lang, "fr");
    assert_eq!(app.target_lang, "de");
    assert_eq!(app.config.fallback_target_lang, "en");
    assert_eq!(store.load().unwrap().fallback_target_lang, "en");

    // 2. Add `"sv"`, reorder Up / Down, and verify live reflection in Source & Target dropdown groups.
    assert!(!app.settings_restore_default_priority_languages());
    app.settings_lang_search_query = "スウェ".to_string();
    app.settings_selected_available_lang = Some("sv".to_string());
    assert!(app.settings_add_priority_language("sv"));
    assert!(!app.settings_add_priority_language("SV")); // duplicate rejected
    assert_eq!(app.config.priority_languages.len(), 11);
    assert_eq!(app.config.priority_languages.last().unwrap(), "sv");
    assert_eq!(app.settings_selected_priority_lang.as_deref(), Some("sv"));
    assert_eq!(app.settings_selected_available_lang, None);

    // Move `"sv"` up twice (`index 10 -> 9 -> 8`), then down once (`index 8 -> 9`)
    assert!(!app.settings_move_priority_language_down()); // already at bottom
    assert!(app.settings_move_priority_language_up());
    assert!(app.settings_move_priority_language_up());
    assert_eq!(app.config.priority_languages[8], "sv");
    assert!(app.settings_move_priority_language_down());
    assert_eq!(app.config.priority_languages[9], "sv");
    assert_eq!(store.load().unwrap().priority_languages[9], "sv");

    let (src_prio, src_rem) =
        build_source_dropdown_groups(&app.config.priority_languages, &app.config.ui_language);
    assert_eq!(src_prio.len(), 11);
    assert_eq!(src_prio[9].code, "sv");
    assert!(!src_rem.iter().any(|l| l.code == "sv"));

    let (top_tgt, tgt_prio, tgt_rem) =
        build_target_dropdown_groups(&app.config.ui_language, &app.config.priority_languages);
    assert_eq!(top_tgt.code, "ja");
    assert_eq!(tgt_prio.len(), 10); // excludes `ja`
    assert!(tgt_prio.iter().any(|l| l.code == "sv"));
    assert!(!tgt_rem.iter().any(|l| l.code == "sv"));

    // Verify transient editor fields NEVER leak into serialized `config.json`.
    let raw_json = fs::read_to_string(store.config_path()).unwrap();
    assert!(!raw_json.contains("settings_lang_search"));
    assert!(!raw_json.contains("selected_priority"));
    assert!(!raw_json.contains("selected_available"));
    assert!(!raw_json.contains("スウェ"));
    assert!(!raw_json.contains("active_settings_tab"));
    assert!(!raw_json.contains("SettingsTab"));

    // 3. Remove all priority languages down to `[]` -> confirm `[]` persists on reload without resetting!
    while let Some(first_code) = app.config.priority_languages.first().cloned() {
        assert!(app.settings_remove_priority_language(&first_code));
    }
    assert!(app.config.priority_languages.is_empty());
    assert_eq!(app.settings_selected_priority_lang, None);

    let reloaded_empty = store.load().unwrap();
    assert!(
        reloaded_empty.priority_languages.is_empty(),
        "Cleared priority_languages ([]) must persist empty without resetting to defaults"
    );
    let (empty_src_prio, empty_src_rem) = build_source_dropdown_groups(
        &reloaded_empty.priority_languages,
        &reloaded_empty.ui_language,
    );
    assert!(empty_src_prio.is_empty());
    assert_eq!(
        empty_src_rem.len(),
        crate::languages::SUPPORTED_LANGUAGES.len()
    );

    // 4. Drive real `egui` UI interactions in the Settings modal:
    //    - Render empty `priority_languages` (`"（上位表示なし）"`) + unmatched query (`"（該当する言語がありません）"`).
    //    - Click `"×"` clear button -> clears `settings_lang_search_query`.
    //    - Click `"← 追加"` button -> adds selected available language `"sv"`.
    //    - Click `"初期値に戻す"` button -> restores `DEFAULT_PRIORITY_LANGS` and persists!
    app.open_settings_modal(Some(SettingsTab::TranslationLanguage));
    app.settings_lang_search_query = "zzzz_no_match".to_string();
    let screen_rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(960.0, 1480.0));
    let run_ui_frame = |app: &mut TranslatorApp, events: Vec<egui::Event>| {
        let mut metrics = SettingsModalLayoutMetrics::default();
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(screen_rect),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.set_min_width(520.0);
                    ui.set_max_width(520.0);
                    metrics = app.render_settings_modal_contents(ctx, ui);
                });
            },
        );
        metrics
    };
    let click_at = |app: &mut TranslatorApp, pos: Pos2| {
        let _ = run_ui_frame(
            app,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
        run_ui_frame(
            app,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                },
            ],
        )
    };

    let _ = run_ui_frame(&mut app, Vec::new());
    let m_empty = run_ui_frame(&mut app, Vec::new());
    let clear_pos = m_empty.lang_search_clear_btn_rect.center();
    let _ = click_at(&mut app, clear_pos);
    assert!(
        app.settings_lang_search_query.is_empty(),
        "Clicking × clear button must empty settings_lang_search_query"
    );

    app.settings_selected_available_lang = Some("sv".to_string());
    let m_ready_add = run_ui_frame(&mut app, Vec::new());
    let _ = click_at(&mut app, m_ready_add.add_lang_btn_rect.center());
    assert_eq!(app.config.priority_languages, vec!["sv".to_string()]);
    assert_eq!(store.load().unwrap().priority_languages, vec!["sv".to_string()]);

    let m_ready_restore = run_ui_frame(&mut app, Vec::new());
    let _ = click_at(&mut app, m_ready_restore.restore_defaults_btn_rect.center());
    let expected_defaults: Vec<String> = DEFAULT_PRIORITY_LANGS
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    assert_eq!(app.config.priority_languages, expected_defaults);
    assert_eq!(store.load().unwrap().priority_languages, expected_defaults);
    let post_ui_json = fs::read_to_string(store.config_path()).unwrap();
    assert!(!post_ui_json.contains("active_settings_tab"));
    assert!(!post_ui_json.contains("SettingsTab"));
    assert_eq!(app.source_lang, "fr");
    assert_eq!(app.target_lang, "de");
}

#[test]
fn settings_modal_window_and_priority_action_buttons_operate_through_egui_frames() {
    let ctx = egui::Context::default();
    ctx.options_mut(|o| o.warn_on_id_clash = true);
    let cred_store: Arc<dyn CredentialStore> =
        Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));

    let mut app = TranslatorApp::new(
        &ctx,
        AppConfig {
            priority_languages: vec!["en".to_string(), "ja".to_string(), "fr".to_string()],
            ..AppConfig::default()
        },
        None,
        None,
        cred_store,
        None,
        None,
    );
    app.open_settings_modal(Some(SettingsTab::AppearanceTray));

    let screen_rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(1024.0, 1200.0));

    // Verify full `render_settings_modal` (`egui::Window::new("設定")`) renders cleanly across all 4 tabs without ID clash.
    for tab in SettingsTab::ALL {
        app.switch_settings_tab(tab);
        for _ in 0..2 {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen_rect),
                    ..Default::default()
                },
                |ctx| {
                    app.render_settings_modal(ctx);
                },
            );
        }
    }
    assert!(app.show_settings_modal);

    // Exercise switching to `SettingsTab::TranslationLanguage` via pointer click on `tab_rects[1]`,
    // then `[↑ 上へ]`, `[↓ 下へ]`, and `[除外 →]` buttons via real pointer clicks at 580.0 px default width.
    let ctx_contents = egui::Context::default();
    ctx_contents.options_mut(|o| o.warn_on_id_clash = true);
    let run_frame = |app: &mut TranslatorApp, events: Vec<egui::Event>| {
        let mut metrics = SettingsModalLayoutMetrics::default();
        let _ = ctx_contents.run(
            egui::RawInput {
                screen_rect: Some(screen_rect),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.set_min_width(580.0);
                    ui.set_max_width(580.0);
                    metrics = app.render_settings_modal_contents(ctx, ui);
                });
            },
        );
        metrics
    };
    let click_btn = |app: &mut TranslatorApp, pos: Pos2| {
        let _ = run_frame(
            app,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
        let _ = run_frame(
            app,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
        run_frame(app, Vec::new())
    };

    app.switch_settings_tab(SettingsTab::AppearanceTray);
    app.settings_selected_priority_lang = Some("fr".to_string());
    let _ = run_frame(&mut app, Vec::new());
    let m_tab0 = run_frame(&mut app, Vec::new());
    assert_eq!(m_tab0.tab_rects.len(), 4);

    // Click tab #2 (`SettingsTab::TranslationLanguage`)
    let m0 = click_btn(&mut app, m_tab0.tab_rects[1].center());
    assert_eq!(app.active_settings_tab, SettingsTab::TranslationLanguage);

    // Click `[↑ 上へ]` -> `["en", "fr", "ja"]`
    let m1 = click_btn(&mut app, m0.move_up_btn_rect.center());
    assert_eq!(
        app.config.priority_languages,
        vec!["en".to_string(), "fr".to_string(), "ja".to_string()]
    );

    // Click `[↓ 下へ]` -> `["en", "ja", "fr"]`
    let m2 = click_btn(&mut app, m1.move_down_btn_rect.center());
    assert_eq!(
        app.config.priority_languages,
        vec!["en".to_string(), "ja".to_string(), "fr".to_string()]
    );

    // Click `[除外 →]` -> removes `"fr"`, leaving `["en", "ja"]` and highlighting `"fr"` in available list
    let _ = click_btn(&mut app, m2.remove_lang_btn_rect.center());
    assert_eq!(
        app.config.priority_languages,
        vec!["en".to_string(), "ja".to_string()]
    );
    assert_eq!(app.settings_selected_priority_lang.as_deref(), Some("ja"));
    assert_eq!(app.settings_selected_available_lang.as_deref(), Some("fr"));
}

#[test]
fn settings_tabs_maintain_uniform_window_height_and_fit_min_viewport() {
    let win_id = Id::new(settings_modal::SETTINGS_MODAL_WINDOW_ID);

    for (vp_w, vp_h) in [(1060.0_f32, 660.0_f32), (520.0_f32, 360.0_f32)] {
        let ctx = egui::Context::default();
        ctx.options_mut(|o| o.warn_on_id_clash = true);
        let cred_store: Arc<dyn CredentialStore> =
            Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));
        let mut app = TranslatorApp::new(
            &ctx,
            AppConfig::default(),
            None,
            None,
            cred_store,
            None,
            None,
        );
        app.open_settings_modal(Some(SettingsTab::AppearanceTray));

        let screen_rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(vp_w, vp_h));
        let mut tab_window_rects = Vec::with_capacity(4);

        for tab in SettingsTab::ALL {
            app.switch_settings_tab(tab);
            for _ in 0..3 {
                let _ = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(screen_rect),
                        ..Default::default()
                    },
                    |ctx| {
                        app.render_settings_modal(ctx);
                    },
                );
            }
            let win_rect = ctx
                .memory(|m| m.area_rect(win_id))
                .expect("Expected settings_modal_window Area rect");
            tab_window_rects.push((tab, win_rect));
        }

        let base_h = tab_window_rects[0].1.height();
        for &(tab, rect) in &tab_window_rects {
            assert!(
                (rect.height() - base_h).abs() <= 1.0,
                "Settings window outer height jumped on {tab:?} at viewport {vp_w}x{vp_h}: {tab_window_rects:?}"
            );
            if (vp_h - 360.0).abs() < f32::EPSILON {
                assert!(
                    rect.height() <= 360.0,
                    "Settings window outer height ({}) exceeded 360.0px min viewport on {tab:?}: {rect:?}",
                    rect.height()
                );
                assert!(
                    rect.bottom() <= 360.5,
                    "Settings window bottom ({}) clipped below 360.0px min viewport on {tab:?}: {rect:?}",
                    rect.bottom()
                );
            }
        }
    }

    // Also verify shrinking an already-open Settings window in the same egui::Context from 1060x660 -> 520x360 clamps cleanly.
    let ctx_live = egui::Context::default();
    ctx_live.options_mut(|o| o.warn_on_id_clash = true);
    let cred_store: Arc<dyn CredentialStore> =
        Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));
    let mut app_live = TranslatorApp::new(
        &ctx_live,
        AppConfig::default(),
        None,
        None,
        cred_store,
        None,
        None,
    );
    app_live.open_settings_modal(Some(SettingsTab::Ocr));
    let std_screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(1060.0, 660.0));
    let min_screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(520.0, 360.0));
    for _ in 0..3 {
        let _ = ctx_live.run(
            egui::RawInput {
                screen_rect: Some(std_screen),
                ..Default::default()
            },
            |ctx| app_live.render_settings_modal(ctx),
        );
    }
    for _ in 0..3 {
        let _ = ctx_live.run(
            egui::RawInput {
                screen_rect: Some(min_screen),
                ..Default::default()
            },
            |ctx| app_live.render_settings_modal(ctx),
        );
    }
    let shrunk_rect = ctx_live.memory(|m| m.area_rect(win_id)).unwrap();
    assert!(
        shrunk_rect.height() <= 360.0 && shrunk_rect.bottom() <= 360.5,
        "Live-shrunk Settings window overflowed 360px min viewport: {shrunk_rect:?}"
    );
}

#[test]
fn settings_tab_switch_and_close_clean_up_transient_states_and_flush_drafts() {
    use std::sync::atomic::AtomicU64;

    static SETTINGS_CLEANUP_COUNTER: AtomicU64 = AtomicU64::new(0);
    let test_id = SETTINGS_CLEANUP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp_dir = std::env::temp_dir().join(format!(
        "azure_translator_tool_settings_tab_cleanup_{}_{}",
        std::process::id(),
        test_id
    ));
    let _ = fs::remove_dir_all(&temp_dir);
    fs::create_dir_all(&temp_dir).unwrap();
    struct CleanupDir(PathBuf);
    impl Drop for CleanupDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = CleanupDir(temp_dir.clone());

    let store = ConfigStore::with_dir(temp_dir).unwrap();
    let ctx = egui::Context::default();
    ctx.options_mut(|o| o.warn_on_id_clash = true);
    let cred_store: Arc<dyn CredentialStore> =
        Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));
    let mut app = TranslatorApp::new(
        &ctx,
        AppConfig::default(),
        Some(store.clone()),
        None,
        cred_store,
        None,
        None,
    );

    // 1. Open on AppearanceTray, arm hotkey recording + hint, then switch to ApiQuota:
    //    must cancel recording_hotkey and hotkey_record_hint so Event::Text is no longer swallowed.
    app.open_settings_modal(Some(SettingsTab::AppearanceTray));
    app.recording_hotkey = Some(HotkeySlot::ToggleWindow);
    app.hotkey_record_hint = Some((
        HotkeySlot::ToggleWindow,
        "Ctrl / Alt / Shift のいずれかと組み合わせて押してください".to_string(),
    ));
    app.switch_settings_tab(SettingsTab::ApiQuota);
    assert_eq!(app.active_settings_tab, SettingsTab::ApiQuota);
    assert_eq!(app.recording_hotkey, None);
    assert_eq!(app.hotkey_record_hint, None);

    let mut frame = eframe::Frame::_new_kittest();
    let screen_rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(1060.0, 660.0));
    let _ = ctx.run(
        egui::RawInput {
            screen_rect: Some(screen_rect),
            ..Default::default()
        },
        |ctx| {
            ctx.memory_mut(|m| m.request_focus(Id::new(INPUT_TEXT_EDIT_ID)));
            eframe::App::update(&mut app, ctx, &mut frame);
        },
    );
    let _ = ctx.run(
        egui::RawInput {
            screen_rect: Some(screen_rect),
            events: vec![egui::Event::Text("typed-after-switch".to_string())],
            ..Default::default()
        },
        |ctx| {
            eframe::App::update(&mut app, ctx, &mut frame);
        },
    );
    assert_eq!(
        app.input_text, "typed-after-switch",
        "Event::Text must not be swallowed after switching away from AppearanceTray"
    );

    // 2. On ApiQuota, edit endpoint_draft & region_draft without blurring TextEdit, populate api_key_draft,
    //    unmask show_api_key, and arm confirm_quota_reset -> switch to Ocr:
    app.endpoint_draft = "  https://custom.translator.azure.cn/  ".to_string();
    app.region_draft = "  eastasia  ".to_string();
    app.api_key_draft = "draft-secret-123".to_string();
    app.show_api_key = true;
    app.confirm_quota_reset = true;

    app.switch_settings_tab(SettingsTab::Ocr);
    assert_eq!(app.active_settings_tab, SettingsTab::Ocr);
    assert_eq!(
        app.config.azure_endpoint,
        "https://custom.translator.azure.cn"
    );
    assert_eq!(app.config.azure_region, "eastasia");
    assert_eq!(app.endpoint_draft, "https://custom.translator.azure.cn");
    assert_eq!(app.region_draft, "eastasia");
    assert!(!app.confirm_quota_reset);
    assert!(!app.show_api_key);
    assert_eq!(
        app.api_key_draft, "draft-secret-123",
        "Unsaved api_key_draft must be preserved across tab switches"
    );

    let disk_after_api = store.load().unwrap();
    assert_eq!(
        disk_after_api.azure_endpoint,
        "https://custom.translator.azure.cn"
    );
    assert_eq!(disk_after_api.azure_region, "eastasia");
    let raw_json = fs::read_to_string(store.config_path()).unwrap();
    assert!(
        !raw_json.contains("draft-secret-123"),
        "Secret api_key_draft must NEVER appear in config.json"
    );
    assert!(!raw_json.contains("active_settings_tab"));

    // 3. On Ocr, edit ocr_manifest_url_draft and call close_settings_modal():
    //    must flush and save ocr_manifest_url while remembering active_settings_tab == SettingsTab::Ocr.
    app.ocr_manifest_url_draft = "  https://example.com/models_manifest.json  ".to_string();
    app.close_settings_modal();
    assert!(!app.show_settings_modal);
    assert_eq!(app.active_settings_tab, SettingsTab::Ocr);
    assert_eq!(
        app.config.ocr_manifest_url,
        "https://example.com/models_manifest.json"
    );
    assert_eq!(
        store.load().unwrap().ocr_manifest_url,
        "https://example.com/models_manifest.json"
    );

    // 4. Hiding to tray and on_exit also flush pending drafts and disarm transient states.
    app.open_settings_modal(Some(SettingsTab::ApiQuota));
    app.region_draft = "  japaneast  ".to_string();
    app.confirm_quota_reset = true;
    app.show_api_key = true;
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        app.hide_window_to_tray(ctx);
    });
    assert_eq!(store.load().unwrap().azure_region, "japaneast");
    assert!(!app.confirm_quota_reset);
    assert!(!app.show_api_key);

    app.endpoint_draft = "   ".to_string(); // empty falls back to default Azure endpoint
    eframe::App::on_exit(&mut app, None);
    assert_eq!(
        store.load().unwrap().azure_endpoint,
        AppConfig::default().azure_endpoint
    );
}

#[test]
fn settings_contextual_deeplinks_session_memory_and_tab_indicators() {
    use crate::tray::TrayEvent;

    let ctx = egui::Context::default();
    ctx.options_mut(|o| o.warn_on_id_clash = true);
    let cred_store_impl = Arc::new(crate::credentials::InMemoryCredStore::new());
    let cred_store: Arc<dyn CredentialStore> = cred_store_impl.clone();

    // 1. Cold startup without saved API key keeps modal closed and active tab on AppearanceTray.
    let mut app = TranslatorApp::new(
        &ctx,
        AppConfig::default(),
        None,
        None,
        Arc::clone(&cred_store),
        None,
        None,
    );
    assert!(!app.show_settings_modal);
    assert_eq!(app.active_settings_tab, SettingsTab::AppearanceTray);
    assert!(app.settings_gear_needs_attention());

    let mut frame = eframe::Frame::_new_kittest();
    let screen_rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(1060.0, 660.0));
    let run_app_pass =
        |app: &mut TranslatorApp, frame: &mut eframe::Frame, events: Vec<egui::Event>| {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen_rect),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    eframe::App::update(app, ctx, frame);
                },
            );
        };
    let click_in_app = |app: &mut TranslatorApp, frame: &mut eframe::Frame, pos: Pos2| {
        run_app_pass(
            app,
            frame,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
        run_app_pass(
            app,
            frame,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
    };

    let measure_modal_metrics = |app: &mut TranslatorApp| -> SettingsModalLayoutMetrics {
        let m_ctx = egui::Context::default();
        m_ctx.options_mut(|o| o.warn_on_id_clash = true);
        let mut out_m = SettingsModalLayoutMetrics::default();
        let _ = m_ctx.run(
            egui::RawInput {
                screen_rect: Some(screen_rect),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.set_min_width(580.0);
                    ui.set_max_width(580.0);
                    out_m = app.render_settings_modal_contents(ctx, ui);
                });
            },
        );
        out_m
    };

    // 2. Toolbar gear click while attention is needed (`!has_saved_api_key && !ocr_only_mode`)
    //    routes directly to `SettingsTab::ApiQuota` and renders `api_tab_has_attention_dot == true`.
    run_app_pass(&mut app, &mut frame, Vec::new());
    let gear_pos = app.last_toolbar_metrics.settings_gear_rect.center();
    click_in_app(&mut app, &mut frame, gear_pos);
    assert!(app.show_settings_modal);
    assert_eq!(app.active_settings_tab, SettingsTab::ApiQuota);
    assert!(measure_modal_metrics(&mut app).api_tab_has_attention_dot);

    // Enabling `ocr_only_mode` clears `api_tab_has_attention_dot`.
    app.config.ocr_only_mode = true;
    assert!(!measure_modal_metrics(&mut app).api_tab_has_attention_dot);

    // Saving an API key with `ocr_only_mode = false` also clears `api_tab_has_attention_dot`
    // and lets toolbar gear remember the last selected tab in the session.
    app.config.ocr_only_mode = false;
    cred_store.set_api_key("saved-dpapi-key").unwrap();
    app.has_saved_api_key = true;
    assert!(!app.settings_gear_needs_attention());
    assert!(!measure_modal_metrics(&mut app).api_tab_has_attention_dot);

    app.switch_settings_tab(SettingsTab::TranslationLanguage);
    click_in_app(&mut app, &mut frame, gear_pos); // toggle closed
    assert!(!app.show_settings_modal);
    assert_eq!(app.active_settings_tab, SettingsTab::TranslationLanguage);
    click_in_app(&mut app, &mut frame, gear_pos); // toggle open -> restores session tab
    assert!(app.show_settings_modal);
    assert_eq!(app.active_settings_tab, SettingsTab::TranslationLanguage);

    // 3. `resolve_auth_for_request` (missing key) routes to `SettingsTab::ApiQuota`.
    app.close_settings_modal();
    cred_store.delete_api_key().unwrap();
    app.has_saved_api_key = false;
    assert!(app.resolve_auth_for_request(false).is_none());
    assert!(app.show_settings_modal);
    assert_eq!(app.active_settings_tab, SettingsTab::ApiQuota);
    assert!(app.status_is_error);

    // Restore key so toolbar attention doesn't interfere with subsequent session-memory checks.
    cred_store.set_api_key("saved-dpapi-key").unwrap();
    app.has_saved_api_key = true;

    // 4. `prompt_missing_ocr_models` routes to `SettingsTab::Ocr`.
    app.switch_settings_tab(SettingsTab::AppearanceTray);
    app.close_settings_modal();
    app.prompt_missing_ocr_models();
    assert!(app.show_settings_modal);
    assert_eq!(app.active_settings_tab, SettingsTab::Ocr);

    // 5. Input Pane OCR model dropdown ("モデルを入手 (設定を開く)...") routes to `SettingsTab::Ocr`.
    app.switch_settings_tab(SettingsTab::TranslationLanguage);
    app.close_settings_modal();
    app.installed_ocr_models.clear();
    run_app_pass(&mut app, &mut frame, Vec::new());
    let input_m1: TestInputPaneMetrics = ctx
        .data(|d| d.get_temp(Id::new("test_input_pane_metrics")))
        .unwrap();
    click_in_app(&mut app, &mut frame, input_m1.ocr_model_combo_rect.center());
    run_app_pass(&mut app, &mut frame, Vec::new());
    let input_m2: TestInputPaneMetrics = ctx
        .data(|d| d.get_temp(Id::new("test_input_pane_metrics")))
        .unwrap();
    assert!(input_m2.ocr_model_manager_btn_rect.width() > 20.0);
    click_in_app(
        &mut app,
        &mut frame,
        input_m2.ocr_model_manager_btn_rect.center(),
    );
    assert!(app.show_settings_modal);
    assert_eq!(app.active_settings_tab, SettingsTab::Ocr);

    // 6. `TrayEvent::OpenSettings` preserves session-remembered tab, while `TrayEvent::OpenOcrSettings` routes to `SettingsTab::Ocr`.
    app.switch_settings_tab(SettingsTab::TranslationLanguage);
    app.close_settings_modal();
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        app.handle_tray_event(ctx, TrayEvent::OpenSettings);
    });
    assert!(app.show_settings_modal);
    assert_eq!(app.active_settings_tab, SettingsTab::TranslationLanguage);

    app.close_settings_modal();
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        app.handle_tray_event(ctx, TrayEvent::OpenOcrSettings);
    });
    assert!(app.show_settings_modal);
    assert_eq!(app.active_settings_tab, SettingsTab::Ocr);

    // 7. `ocr_tab_has_activity_spinner` reflects `active_ocr_download.is_some() || ocr_manifest_fetch_in_flight`.
    assert!(!measure_modal_metrics(&mut app).ocr_tab_has_activity_spinner);
    app.ocr_manifest_fetch_in_flight = true;
    assert!(measure_modal_metrics(&mut app).ocr_tab_has_activity_spinner);
    app.ocr_manifest_fetch_in_flight = false;
    app.active_ocr_download = Some(ActiveOcrDownloadState {
        model_id: "en-ocrs".to_string(),
        display_name: "English OCR".to_string(),
        file_index: 1,
        file_count: 2,
        filename: "text-detection.rten".to_string(),
        downloaded_bytes: 512 * 1024,
        total_bytes: Some(1024 * 1024),
        cancel_flag: Arc::new(AtomicBool::new(false)),
    });
    assert!(measure_modal_metrics(&mut app).ocr_tab_has_activity_spinner);
}

#[test]
fn output_bar_toggle_icons_preserve_fixed_30x26_width_across_entry_counts_and_format_tooltips() {
    // 1. Verify exact tooltip formatting for `履歴保持`, `原文非表示`, and `編集`
    let tip_retain_off = result_pane::format_history_retain_tooltip(false, 12);
    assert!(tip_retain_off.starts_with("履歴保持: オフ\n"));
    assert!(!tip_retain_off.contains("12 件"));

    let tip_retain_on_0 = result_pane::format_history_retain_tooltip(true, 0);
    assert!(tip_retain_on_0.starts_with("履歴保持: オン（現在 0 件）\n"));

    let tip_retain_on_12 = result_pane::format_history_retain_tooltip(true, 12);
    assert!(
        tip_retain_on_12.contains("履歴保持: オン（現在 12 件）"),
        "Expected exact entry count in active retain tooltip, got: {tip_retain_on_12}"
    );

    assert!(result_pane::hide_source_text_tooltip(false).starts_with("原文非表示: オフ"));
    assert!(result_pane::hide_source_text_tooltip(true).starts_with("原文非表示: オン"));
    assert!(result_pane::history_list_edit_tooltip(false).starts_with("履歴リスト編集: オフ"));
    assert!(result_pane::history_list_edit_tooltip(true).starts_with("履歴リスト編集: オン"));

    // 2. Verify fixed 30.0 x 26.0 left icon widths across 0 vs 12 history entries and zero collision
    //    even in a narrow LeftRight split pane (`MIN_WINDOW_WIDTH = 520.0`, `lr_split_ratio = 0.60`, 3 left icons)!
    let ctx = egui::Context::default();
    ctx.options_mut(|o| o.warn_on_id_clash = true);
    let cred_store: Arc<dyn CredentialStore> =
        Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));
    let mut app = TranslatorApp::new(
        &ctx,
        AppConfig {
            split_orientation: SplitOrientation::LeftRight,
            lr_split_ratio: 0.60,
            history_retain_mode: true,
            font_size: 22.0,
            ..AppConfig::default()
        },
        None,
        None,
        cred_store,
        None,
        None,
    );

    let mut frame = eframe::Frame::_new_kittest();
    let narrow_lr_viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(MIN_WINDOW_WIDTH, 420.0));
    let mut measure_rp = |app: &mut TranslatorApp| {
        for _ in 0..2 {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(narrow_lr_viewport),
                    ..Default::default()
                },
                |ctx| {
                    eframe::App::update(app, ctx, &mut frame);
                },
            );
        }
        read_test_result_pane_metrics(&ctx)
    };

    // 0 entries
    assert_eq!(app.history_log.len(), 0);
    let rp_0 = measure_rp(&mut app);
    assert!(!rp_0.has_middle_language_bar);
    assert!(
        (rp_0.retain_pill_rect.width() - 30.0).abs() < 1e-3
            && (rp_0.retain_pill_rect.height() - 26.0).abs() < 1e-3
    );

    // 12 entries -> `retain_pill_rect.width()` MUST remain strictly 30.0 px with zero collision in narrow LR pane!
    for i in 0..12 {
        app.history_log.push(HistoryEntryKind::OcrOnly {
            extracted_text: format!("History item #{i}"),
            source: OcrSourceKind::GlobalHotkey,
        });
    }
    assert_eq!(app.history_log.len(), 12);
    let rp_12 = measure_rp(&mut app);
    assert!(!rp_12.has_middle_language_bar);
    let edit_lr = rp_12
        .edit_pill_rect
        .expect("Edit icon visible in LeftRight retain mode");
    for (name, r) in [
        ("retain_icon", rp_12.retain_pill_rect),
        ("hide_source_icon", rp_12.hide_source_pill_rect),
        ("edit_icon", edit_lr),
        ("clear_icon", rp_12.clear_all_rect),
    ] {
        assert!(
            (r.width() - 30.0).abs() < 1e-3 && (r.height() - 26.0).abs() < 1e-3,
            "Expected exact 30.0x26.0 icon rect for {name} in LeftRight mode, got {r:?}"
        );
    }
    assert!(
        (rp_12.copy_all_rect.width() - 58.0).abs() < 1e-3
            && (rp_12.copy_all_rect.height() - 26.0).abs() < 1e-3
    );
    assert!(rp_12.retain_pill_rect.right() <= rp_12.hide_source_pill_rect.left() + 0.5);
    assert!(rp_12.hide_source_pill_rect.right() <= edit_lr.left() + 0.5);
    assert!(
        edit_lr.right() <= rp_12.copy_all_rect.left() - 3.5,
        "Left icon cluster ({edit_lr:?}) collided with right action cluster ({:?}) in narrow LeftRight pane",
        rp_12.copy_all_rect
    );
    assert!(rp_12.copy_all_rect.right() <= rp_12.clear_all_rect.left() + 0.5);

    // Click `原文非表示` icon button via pointer events -> toggles `app.hide_source_text` cleanly!
    assert!(!app.hide_source_text);
    let hide_pos = rp_12.hide_source_pill_rect.center();
    for pressed in [true, false] {
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(narrow_lr_viewport),
                events: vec![
                    egui::Event::PointerMoved(hide_pos),
                    egui::Event::PointerButton {
                        pos: hide_pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ],
                ..Default::default()
            },
            |ctx| {
                eframe::App::update(&mut app, ctx, &mut frame);
            },
        );
    }
    assert!(app.hide_source_text);
}

fn collect_painted_texts(shapes: &[egui::epaint::ClippedShape], out: &mut Vec<String>) {
    fn walk_shape(shape: &egui::epaint::Shape, out: &mut Vec<String>) {
        match shape {
            egui::epaint::Shape::Text(text_shape) => {
                out.push(text_shape.galley.job.text.clone());
            }
            egui::epaint::Shape::Vec(nested) => {
                for s in nested {
                    walk_shape(s, out);
                }
            }
            _ => {}
        }
    }

    for clipped in shapes {
        walk_shape(&clipped.shape, out);
    }
}

#[test]
fn app_language_startup_self_healing_syncs_ui_language_and_swap_partner_with_corrupted_file_safety()
{
    use std::sync::atomic::AtomicU64;

    static HEAL_TEST_COUNTER: AtomicU64 = AtomicU64::new(0);
    let test_id = HEAL_TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp_dir = std::env::temp_dir().join(format!(
        "azure_translator_tool_i18n_self_heal_{}_{}",
        std::process::id(),
        test_id
    ));
    let _ = fs::remove_dir_all(&temp_dir);
    fs::create_dir_all(&temp_dir).unwrap();
    struct CleanupDir(PathBuf);
    impl Drop for CleanupDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = CleanupDir(temp_dir.clone());

    let store = ConfigStore::with_dir(temp_dir).unwrap();
    fs::write(
        store.config_path(),
        r#"{"app_language": "en", "ui_language": "ja", "fallback_target_lang": "en"}"#,
    )
    .unwrap();
    let loaded_unhealed = store.load().unwrap();
    assert_eq!(loaded_unhealed.app_language, UiLocale::En);
    assert_eq!(loaded_unhealed.ui_language, "ja");
    assert_eq!(loaded_unhealed.fallback_target_lang, "en");

    let ctx = egui::Context::default();
    let cred_store: Arc<dyn CredentialStore> =
        Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));

    let mut app = TranslatorApp::new(
        &ctx,
        loaded_unhealed,
        Some(store.clone()),
        None,
        Arc::clone(&cred_store),
        None,
        None,
    );

    // Startup self-heals `ui_language` -> `"en"`, `fallback_target_lang` -> `"ja"`,
    // unlocked live pair -> `"auto" -> "en"`, and persists the healed config to disk.
    assert_eq!(app.config.app_language, UiLocale::En);
    assert_eq!(app.config.ui_language, "en");
    assert_eq!(app.config.fallback_target_lang, "ja");
    assert_eq!(app.source_lang, "auto");
    assert_eq!(app.target_lang, "en");
    assert_eq!(
        app.status_message,
        "Ready (Azure Translator v3.0 / Windows Credential Manager linked)"
    );
    assert_eq!(
        app.swap_button_tooltip(),
        "Swap direction (switch to English → Japanese)"
    );

    let healed_disk = store.load().unwrap();
    assert_eq!(healed_disk.app_language, UiLocale::En);
    assert_eq!(healed_disk.ui_language, "en");
    assert_eq!(healed_disk.fallback_target_lang, "ja");
    assert_eq!(healed_disk.target_lang, "en");

    // Swapping `[auto, en]` transitions to `[en, ja]`, and hiding to tray resets to `["auto", "en"]`.
    app.swap_translation_languages();
    assert_eq!(
        (app.source_lang.as_str(), app.target_lang.as_str()),
        ("en", "ja")
    );
    assert_eq!(
        app.swap_button_tooltip(),
        "Swap direction (switch to Japanese → English)"
    );
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        app.hide_window_to_tray(ctx);
    });
    assert_eq!(
        (app.source_lang.as_str(), app.target_lang.as_str()),
        ("auto", "en")
    );

    // Corrupted-file safety: when `startup_warning.is_some()`, `TranslatorApp::new` heals in-memory
    // state without overwriting the raw file on disk.
    let raw_corrupt_sentinel = "{ broken json sentinel";
    fs::write(store.config_path(), raw_corrupt_sentinel).unwrap();
    let warn_app = TranslatorApp::new(
        &ctx,
        AppConfig {
            app_language: UiLocale::En,
            ui_language: "ja".to_string(),
            fallback_target_lang: "en".to_string(),
            ..AppConfig::default()
        },
        Some(store.clone()),
        None,
        cred_store,
        Some("Corrupt config warning".to_string()),
        None,
    );
    assert_eq!(warn_app.config.ui_language, "en");
    assert_eq!(warn_app.config.fallback_target_lang, "ja");
    assert_eq!(
        fs::read_to_string(store.config_path()).unwrap(),
        raw_corrupt_sentinel
    );
}

#[test]
fn apply_app_language_change_syncs_unlocked_pair_swap_partner_and_priority_dropdowns() {
    use crate::languages::{build_target_dropdown_groups_locale, language_display_name_locale};
    use std::sync::atomic::AtomicU64;

    static SYNC_UNLOCKED_COUNTER: AtomicU64 = AtomicU64::new(0);
    let test_id = SYNC_UNLOCKED_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp_dir = std::env::temp_dir().join(format!(
        "azure_translator_tool_i18n_sync_unlocked_{}_{}",
        std::process::id(),
        test_id
    ));
    let _ = fs::remove_dir_all(&temp_dir);
    fs::create_dir_all(&temp_dir).unwrap();
    struct CleanupDir(PathBuf);
    impl Drop for CleanupDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = CleanupDir(temp_dir.clone());

    let store = ConfigStore::with_dir(temp_dir).unwrap();
    let ctx = egui::Context::default();
    let cred_store: Arc<dyn CredentialStore> =
        Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));

    let mut app = TranslatorApp::new(
        &ctx,
        AppConfig {
            app_language: UiLocale::Ja,
            pair_locked: false,
            ..AppConfig::default()
        },
        Some(store.clone()),
        None,
        cred_store,
        None,
        None,
    );
    assert_eq!(app.config.ui_language, "ja");
    assert_eq!(app.config.fallback_target_lang, "en");
    assert_eq!(app.source_lang, "auto");
    assert_eq!(app.target_lang, "ja");

    // 1. Switch Ja -> En while unlocked: syncs `ui_language = "en"`, `fallback_target_lang = "ja"`,
    //    and live unlocked pair `"auto" -> "en"`.
    app.source_lang = "fr".to_string();
    app.target_lang = "de".to_string();
    app.apply_app_language_change(UiLocale::En);
    assert_eq!(app.config.app_language, UiLocale::En);
    assert_eq!(app.config.ui_language, "en");
    assert_eq!(app.config.fallback_target_lang, "ja");
    assert_eq!(app.source_lang, "auto");
    assert_eq!(app.target_lang, "en");
    assert_eq!(app.status_message, "App language switched to English.");

    let disk_en = store.load().unwrap();
    assert_eq!(disk_en.app_language, UiLocale::En);
    assert_eq!(disk_en.ui_language, "en");
    assert_eq!(disk_en.fallback_target_lang, "ja");
    assert_eq!(disk_en.target_lang, "en");

    // Verify `"ja"` (`"Japanese"`) is in `priority_group` (and absent from `remaining_group`
    // without duplicates) while `"en"` is excluded from both `priority_group` and `remaining_group`.
    let (top_en, prio_en, rem_en) = build_target_dropdown_groups_locale(
        &app.config.ui_language,
        &app.config.priority_languages,
        UiLocale::En,
    );
    assert_eq!(top_en.code, "en");
    assert_eq!(
        language_display_name_locale(top_en.code, UiLocale::En),
        "English"
    );
    assert_eq!(
        prio_en.iter().filter(|l| l.code == "ja").count(),
        1,
        "Expected 'ja' ('Japanese') once in upper priority_group"
    );
    assert!(!rem_en.iter().any(|l| l.code == "ja"));
    assert!(!prio_en.iter().any(|l| l.code == "en"));
    assert!(!rem_en.iter().any(|l| l.code == "en"));

    // 2. Switch En -> Ja while unlocked: restores `ui_language = "ja"`, `fallback_target_lang = "en"`,
    //    and live unlocked pair `"auto" -> "ja"`.
    app.apply_app_language_change(UiLocale::Ja);
    assert_eq!(app.config.app_language, UiLocale::Ja);
    assert_eq!(app.config.ui_language, "ja");
    assert_eq!(app.config.fallback_target_lang, "en");
    assert_eq!(app.source_lang, "auto");
    assert_eq!(app.target_lang, "ja");
    assert_eq!(app.status_message, "表示言語を日本語に切り替えました。");

    let disk_ja = store.load().unwrap();
    assert_eq!(disk_ja.app_language, UiLocale::Ja);
    assert_eq!(disk_ja.ui_language, "ja");
    assert_eq!(disk_ja.fallback_target_lang, "en");
    assert_eq!(disk_ja.target_lang, "ja");

    // 3. Non-colliding custom swap partner (e.g. `"ko"`) is preserved across Ja <-> En transitions.
    app.config.fallback_target_lang = "ko".to_string();
    app.save_config();
    app.apply_app_language_change(UiLocale::En);
    assert_eq!(app.config.ui_language, "en");
    assert_eq!(app.config.fallback_target_lang, "ko");
    app.apply_app_language_change(UiLocale::Ja);
    assert_eq!(app.config.ui_language, "ja");
    assert_eq!(app.config.fallback_target_lang, "ko");
}

#[test]
fn apply_app_language_change_preserves_locked_pair_while_updating_base_and_swap_partner() {
    use std::sync::atomic::AtomicU64;

    static SYNC_LOCKED_COUNTER: AtomicU64 = AtomicU64::new(0);
    let test_id = SYNC_LOCKED_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp_dir = std::env::temp_dir().join(format!(
        "azure_translator_tool_i18n_sync_locked_{}_{}",
        std::process::id(),
        test_id
    ));
    let _ = fs::remove_dir_all(&temp_dir);
    fs::create_dir_all(&temp_dir).unwrap();
    struct CleanupDir(PathBuf);
    impl Drop for CleanupDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = CleanupDir(temp_dir.clone());

    let store = ConfigStore::with_dir(temp_dir).unwrap();
    let ctx = egui::Context::default();
    let cred_store: Arc<dyn CredentialStore> =
        Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));

    let mut app = TranslatorApp::new(
        &ctx,
        AppConfig {
            app_language: UiLocale::Ja,
            ui_language: "ja".to_string(),
            fallback_target_lang: "en".to_string(),
            pair_locked: true,
            source_lang: "en".to_string(),
            target_lang: "ja".to_string(),
            ..AppConfig::default()
        },
        Some(store.clone()),
        None,
        cred_store,
        None,
        None,
    );
    assert!(app.config.pair_locked);
    assert_eq!(app.source_lang, "en");
    assert_eq!(app.target_lang, "ja");

    app.apply_app_language_change(UiLocale::En);
    assert_eq!(app.config.app_language, UiLocale::En);
    assert_eq!(app.config.ui_language, "en");
    assert_eq!(app.config.fallback_target_lang, "ja");
    assert!(app.config.pair_locked);
    assert_eq!(app.source_lang, "en");
    assert_eq!(app.target_lang, "ja");

    let disk_locked = store.load().unwrap();
    assert_eq!(disk_locked.app_language, UiLocale::En);
    assert_eq!(disk_locked.ui_language, "en");
    assert_eq!(disk_locked.fallback_target_lang, "ja");
    assert!(disk_locked.pair_locked);
    assert_eq!(disk_locked.source_lang, "en");
    assert_eq!(disk_locked.target_lang, "ja");
}

#[test]
fn ocr_source_kind_live_relocalizes_rendered_result_and_history_badges_on_locale_switch() {
    let ctx = egui::Context::default();
    ctx.options_mut(|o| o.warn_on_id_clash = true);
    let cred_store: Arc<dyn CredentialStore> =
        Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));

    let mut app = TranslatorApp::new(
        &ctx,
        AppConfig {
            app_language: UiLocale::Ja,
            ocr_only_mode: true,
            history_retain_mode: true,
            ..AppConfig::default()
        },
        None,
        None,
        cred_store,
        None,
        None,
    );

    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        app.apply_ocr_inference_result(
            ctx,
            OcrSourceKind::TrayMenu,
            Ok("Live relocalized OCR line.".to_string()),
        );
    });
    assert_eq!(app.history_log.len(), 1);

    let mut frame = eframe::Frame::_new_kittest();
    let viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(640.0, 480.0));
    let mut render_and_collect = |app: &mut TranslatorApp| -> Vec<String> {
        let mut texts = Vec::new();
        for pass in 0..2 {
            let out = ctx.run(
                egui::RawInput {
                    screen_rect: Some(viewport),
                    ..Default::default()
                },
                |ctx| {
                    eframe::App::update(app, ctx, &mut frame);
                },
            );
            if pass == 1 {
                collect_painted_texts(&out.shapes, &mut texts);
            }
        }
        texts
    };

    // 1. History retain view: Ja renders `[トレイメニュー]`, switching to En immediately renders `[Tray Menu]`.
    let ja_history_texts = render_and_collect(&mut app);
    assert!(ja_history_texts.iter().any(|t| t == "[トレイメニュー]"));
    assert!(!ja_history_texts.iter().any(|t| t == "[Tray Menu]"));

    app.config.app_language = UiLocale::En;
    let en_history_texts = render_and_collect(&mut app);
    assert!(en_history_texts.iter().any(|t| t == "[Tray Menu]"));
    assert!(!en_history_texts.iter().any(|t| t == "[トレイメニュー]"));

    // 2. One-shot `ResultView::OcrOnly` view (retain OFF): also switches live between `[Tray Menu]` and `[トレイメニュー]`.
    app.config.history_retain_mode = false;
    let en_oneshot_texts = render_and_collect(&mut app);
    assert!(en_oneshot_texts.iter().any(|t| t == "[Tray Menu]"));
    assert!(!en_oneshot_texts.iter().any(|t| t == "[トレイメニュー]"));

    app.config.app_language = UiLocale::Ja;
    let ja_oneshot_texts = render_and_collect(&mut app);
    assert!(ja_oneshot_texts.iter().any(|t| t == "[トレイメニュー]"));
    assert!(!ja_oneshot_texts.iter().any(|t| t == "[Tray Menu]"));
}

#[test]
fn english_ui_layout_geometry_at_520px_expands_dynamic_badges_and_switches_settings_app_language() {
    use crate::icons::{
        example_toggle_badge_button, query_mode_menu_row_locale, retranslate_sentence_badge_button,
    };
    use crate::ocr::manifest::builtin_en_ocrs_entry;
    use crate::ocr::storage::{InstalledFileRecord, InstalledModelConfig, InstalledOcrModel};
    use std::sync::atomic::AtomicU64;

    static EN_LAYOUT_COUNTER: AtomicU64 = AtomicU64::new(0);
    let test_id = EN_LAYOUT_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp_dir = std::env::temp_dir().join(format!(
        "azure_translator_tool_en_layout_520_{}_{}",
        std::process::id(),
        test_id
    ));
    let _ = fs::remove_dir_all(&temp_dir);
    fs::create_dir_all(&temp_dir).unwrap();
    struct CleanupDir(PathBuf);
    impl Drop for CleanupDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = CleanupDir(temp_dir.clone());

    let store = ConfigStore::with_dir(temp_dir.clone()).unwrap();
    let ctx = egui::Context::default();
    ctx.options_mut(|o| o.warn_on_id_clash = true);
    let cred_store: Arc<dyn CredentialStore> =
        Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));

    let mut app = TranslatorApp::new(
        &ctx,
        AppConfig {
            app_language: UiLocale::En,
            split_orientation: SplitOrientation::TopBottom,
            history_retain_mode: true,
            font_size: 22.0,
            ..AppConfig::default()
        },
        Some(store.clone()),
        None,
        cred_store,
        None,
        None,
    );
    app.installed_ocr_models.push(InstalledOcrModel {
        model_dir: temp_dir.join("models").join("en-ocrs"),
        config: InstalledModelConfig::from_catalog_entry(
            &builtin_en_ocrs_entry(),
            Vec::<InstalledFileRecord>::new(),
        ),
        total_bytes: 12_240_000,
    });
    app.history_log.push(HistoryEntryKind::OcrOnly {
        extracted_text: "Sample OCR entry".to_string(),
        source: OcrSourceKind::TrayMenu,
    });
    app.input_text = "Sample English input text for character count.".to_string();

    let mut frame = eframe::Frame::_new_kittest();
    let min_viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(MIN_WINDOW_WIDTH, 360.0));
    for _ in 0..2 {
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(min_viewport),
                ..Default::default()
            },
            |ctx| {
                eframe::App::update(&mut app, ctx, &mut frame);
            },
        );
    }

    // 1. Single-row non-overlapping Input Pane header fit at 520.0 px and 22.0 px font under UiLocale::En.
    let im: TestInputPaneMetrics = ctx
        .data(|d| d.get_temp(Id::new("test_input_pane_metrics")))
        .unwrap();
    let input_ordered = [
        ("input_label", im.input_label_rect),
        ("char_count", im.char_count_rect),
        ("ocr_only_pill", im.ocr_only_pill_rect),
        ("play_btn", im.play_btn_rect),
        ("enter_toggle", im.enter_toggle_rect),
        ("ocr_model_combo", im.ocr_model_combo_rect),
        ("ocr_viewfinder", im.ocr_viewfinder_rect),
        ("trash_clear", im.trash_clear_rect),
    ];
    let ref_input_cy = im.ocr_viewfinder_rect.center().y;
    for (name, r) in input_ordered {
        assert!(
            r.width() > 8.0 && r.height() > 10.0,
            "Invalid English Input header rect {name}: {r:?}"
        );
        assert!(
            r.min.x >= 0.0 && r.max.x <= MIN_WINDOW_WIDTH,
            "English Input header widget {name} ({r:?}) overflowed 520px viewport"
        );
        assert!(
            (r.center().y - ref_input_cy).abs() < 1.5,
            "English Input header widget {name} ({r:?}) wrapped off single row"
        );
    }
    for pair in input_ordered.windows(2) {
        assert!(
            pair[0].1.max.x <= pair[1].1.min.x + 0.5,
            "English Input header widgets {} ({:?}) and {} ({:?}) overlapped at 520px",
            pair[0].0,
            pair[0].1,
            pair[1].0,
            pair[1].1
        );
    }

    // 2. TopBottom middle output bar keeps `copy_all_rect.width() == 58.0` and `middle_source_combo_rect.width() >= 130.0`.
    let rp = read_test_result_pane_metrics(&ctx);
    assert!(rp.has_middle_language_bar);
    assert!(
        (rp.copy_all_rect.width() - 58.0).abs() < 1e-3
            && (rp.copy_all_rect.height() - 26.0).abs() < 1e-3,
        "English \"All\" output copy badge must preserve 58.0x26.0 footprint: {:?}",
        rp.copy_all_rect
    );
    assert!(
        rp.middle_source_combo_rect.width() >= 130.0
            && rp.middle_target_combo_rect.width() >= 130.0,
        "English TopBottom middle dropdowns must stay >= 130.0px at 520px: {:?} / {:?}",
        rp.middle_source_combo_rect,
        rp.middle_target_combo_rect
    );

    // 3. Dynamic badge expansion: `Translate` > 68.0 and `Examples` > 56.0 under En, exact 68.0 and 56.0 under Ja.
    let mut ja_retrans_w = 0.0_f32;
    let mut ja_example_w = 0.0_f32;
    let mut en_retrans_w = 0.0_f32;
    let mut en_example_w = 0.0_f32;
    let mut en_mode_row_w = 0.0_f32;
    let badge_screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(520.0, 240.0));
    let _ = ctx.run(
        egui::RawInput {
            screen_rect: Some(badge_screen),
            ..Default::default()
        },
        |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ja_retrans_w =
                        retranslate_sentence_badge_button(ui, true, true, UiLocale::Ja).rect.width();
                    ja_example_w =
                        example_toggle_badge_button(ui, true, false, false, true, UiLocale::Ja)
                            .rect
                            .width();
                    en_retrans_w =
                        retranslate_sentence_badge_button(ui, true, true, UiLocale::En).rect.width();
                    en_example_w =
                        example_toggle_badge_button(ui, true, false, false, true, UiLocale::En)
                            .rect
                            .width();
                });
                ui.set_max_width(212.0);
                let row_r =
                    query_mode_menu_row_locale(ui, QueryMode::Auto, true, true, UiLocale::En).rect;
                en_mode_row_w = row_r.width();
                assert!((row_r.height() - 28.0).abs() < 1e-3);
            });
        },
    );
    assert!(
        (ja_retrans_w - 68.0).abs() < 1e-3 && (ja_example_w - 56.0).abs() < 1e-3,
        "Ja badges must remain exact 68.0 and 56.0, got {ja_retrans_w} and {ja_example_w}"
    );
    assert!(
        en_retrans_w > 68.0 && en_example_w > 56.0,
        "En badges must dynamically expand above 68.0 and 56.0, got {en_retrans_w} and {en_example_w}"
    );
    assert!(en_mode_row_w >= 212.0);

    // 4. Settings modal under `UiLocale::En` across [520.0, 580.0] widths:
    //    preserves [2, 1, 2, 2] 7-card alignment, flush OCR check & API toggle right edges,
    //    and live-switches `settings_app_language` on Tab 1 Card 1 Row 1 + persists to `config.json`.
    let modal_ctx = egui::Context::default();
    modal_ctx.options_mut(|o| o.warn_on_id_clash = true);
    app.sync_fonts_and_visuals(&modal_ctx);

    for modal_width in [520.0_f32, 580.0_f32] {
        let mut all_col2_x = Vec::new();
        for tab in SettingsTab::ALL {
            app.active_settings_tab = tab;
            let mut m = SettingsModalLayoutMetrics::default();
            for _ in 0..2 {
                let _ = modal_ctx.run(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            Pos2::ZERO,
                            egui::vec2(modal_width, 1480.0),
                        )),
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default()
                            .frame(egui::Frame::NONE)
                            .show(ctx, |ui| {
                                ui.set_min_width(modal_width);
                                ui.set_max_width(modal_width);
                                m = app.render_settings_modal_contents(ctx, ui);
                            });
                    },
                );
            }

            let expected_cards = match tab {
                SettingsTab::AppearanceTray => 2,
                SettingsTab::TranslationLanguage => 1,
                SettingsTab::Ocr => 2,
                SettingsTab::ApiQuota => 2,
            };
            assert_eq!(m.card_rects.len(), expected_cards);
            assert_eq!(m.col2_left_x.len(), expected_cards);
            assert!(m.tab_rects[3].right() <= modal_width + 0.5);

            if tab == SettingsTab::AppearanceTray {
                assert!(
                    m.app_language_combo_rect.width() >= 160.0
                        && m.app_language_combo_rect.min.y < m.font_slider_rect.min.y,
                    "Expected settings_app_language combo on Tab 1 Card 1 Row 1: {:?}",
                    m.app_language_combo_rect
                );
            } else if tab == SettingsTab::Ocr {
                assert!(m.ocr_catalog_check_btn_rect.width() >= 78.0);
                let card2_inner_right = m.card_rects[1].max.x - 16.0;
                assert!(
                    m.ocr_catalog_check_btn_rect.max.x <= card2_inner_right + 1.5,
                    "OCR catalog Check button overflowed Card 2 at width={modal_width}: {:?} vs {card2_inner_right}",
                    m.ocr_catalog_check_btn_rect
                );
            } else if tab == SettingsTab::ApiQuota {
                assert!(
                    (m.endpoint_rect.max.x - m.api_toggle_btn_rect.max.x).abs() < 1.0,
                    "API Show/Hide button right edge misaligned from Endpoint right edge under En at width={modal_width}: {:?} vs {:?}",
                    m.endpoint_rect,
                    m.api_toggle_btn_rect
                );
            }

            all_col2_x.extend_from_slice(&m.col2_left_x);
        }
        assert_eq!(all_col2_x.len(), 7);
        for &x in &all_col2_x[1..] {
            assert!((all_col2_x[0] - x).abs() < 1.0);
        }
    }

    // Exercise live UI click on `settings_app_language` (switching Ja -> En via ComboBox popup)
    app.apply_app_language_change(UiLocale::Ja);
    assert_eq!(store.load().unwrap().app_language, UiLocale::Ja);
    assert_eq!(store.load().unwrap().ui_language, "ja");
    app.active_settings_tab = SettingsTab::AppearanceTray;

    let switch_screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(580.0, 900.0));
    let run_settings_ui = |app: &mut TranslatorApp, events: Vec<egui::Event>| {
        let mut m = SettingsModalLayoutMetrics::default();
        let _ = modal_ctx.run(
            egui::RawInput {
                screen_rect: Some(switch_screen),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ctx, |ui| {
                        ui.set_min_width(580.0);
                        ui.set_max_width(580.0);
                        m = app.render_settings_modal_contents(ctx, ui);
                    });
            },
        );
        m
    };
    let click_pos = |app: &mut TranslatorApp, pos: Pos2| {
        for pressed in [true, false] {
            let _ = run_settings_ui(
                app,
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ],
            );
        }
        run_settings_ui(app, Vec::new())
    };

    let m_init = run_settings_ui(&mut app, Vec::new());
    let combo_pos = m_init.app_language_combo_rect.center();
    let _ = click_pos(&mut app, combo_pos);
    // Second item ("English") sits directly below "日本語" inside `settings_app_language` popup.
    let en_option_pos = Pos2::new(
        m_init.app_language_combo_rect.min.x + 48.0,
        m_init.app_language_combo_rect.max.y + 38.0,
    );
    let _ = click_pos(&mut app, en_option_pos);

    assert_eq!(app.config.app_language, UiLocale::En);
    assert_eq!(app.config.ui_language, "en");
    assert_eq!(app.config.fallback_target_lang, "ja");
    assert_eq!(app.target_lang, "en");
    assert_eq!(app.status_message, "App language switched to English.");
    let persisted_after_click = store.load().unwrap();
    assert_eq!(persisted_after_click.app_language, UiLocale::En);
    assert_eq!(persisted_after_click.ui_language, "en");
    assert_eq!(persisted_after_click.fallback_target_lang, "ja");
    assert_eq!(persisted_after_click.target_lang, "en");

    let snap = crate::tray::TraySharedSnapshot::from_config(&app.config);
    assert_eq!(snap.app_language, UiLocale::En);
}

#[test]
fn settings_modal_window_width_stays_constant_across_frames_tabs_locales_and_dpi_scales() {
    use super::settings_modal::SETTINGS_MODAL_WINDOW_ID;

    let boot_ctx = egui::Context::default();
    let cred_store: Arc<dyn CredentialStore> =
        Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));
    let mut app = TranslatorApp::new(
        &boot_ctx,
        AppConfig::default(),
        None,
        None,
        cred_store,
        None,
        None,
    );

    #[cfg(target_os = "windows")]
    assert!(
        !app.loaded_system_fonts.is_empty(),
        "Expected real Windows candidate UI fonts (e.g. Meiryo / Yu Gothic) to be loaded"
    );

    let viewport_rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(1400.0, 900.0));
    let tab_cases: &[(SettingsTab, bool)] = &[
        (SettingsTab::AppearanceTray, false),
        (SettingsTab::TranslationLanguage, false),
        (SettingsTab::Ocr, false),
        (SettingsTab::ApiQuota, false),
        (SettingsTab::ApiQuota, true),
    ];

    for locale in [UiLocale::Ja, UiLocale::En] {
        app.config.app_language = locale;
        app.config.ui_language = locale.code().to_string();

        for ppp in [1.0_f32, 1.25, 1.5, 1.75, 2.0] {
            let mut api_quota_false_w: Option<f32> = None;

            for &(tab, show_api_key) in tab_cases {
                let ctx = egui::Context::default();
                ctx.options_mut(|o| o.warn_on_id_clash = true);

                app.applied_font_key = None;
                app.applied_theme_key = None;
                app.sync_fonts_and_visuals(&ctx);
                ctx.all_styles_mut(|style| {
                    style.animation_time = 0.0;
                });

                app.show_settings_modal = true;
                app.active_settings_tab = tab;
                app.show_api_key = show_api_key;
                app.ocr_manifest_fetch_in_flight = false;
                app.active_ocr_download = None;
                app.active_conn_test_id = None;

                let mut widths = [0.0_f32; 12];
                let mut frame_11_requested_repaint = false;

                for (frame_idx, slot) in widths.iter_mut().enumerate() {
                    let mut raw_input = egui::RawInput {
                        screen_rect: Some(viewport_rect),
                        ..Default::default()
                    };
                    raw_input
                        .viewports
                        .entry(egui::ViewportId::ROOT)
                        .or_default()
                        .native_pixels_per_point = Some(ppp);

                    let _ = ctx.run(raw_input, |ctx| {
                        assert!(
                            (ctx.pixels_per_point() - ppp).abs() < 1e-4,
                            "Expected pixels_per_point={ppp}, got {}",
                            ctx.pixels_per_point()
                        );
                        app.render_settings_modal(ctx);
                    });

                    let win_rect = ctx
                        .memory(|mem| mem.area_rect(Id::new(SETTINGS_MODAL_WINDOW_ID)))
                        .unwrap_or_else(|| {
                            panic!(
                                "Missing Settings modal window area_rect at frame={frame_idx}, locale={locale:?}, ppp={ppp}, tab={tab:?}"
                            )
                        });
                    *slot = win_rect.width();

                    if frame_idx == 11 {
                        frame_11_requested_repaint = ctx.has_requested_repaint();
                    }
                }

                let baseline_w = widths[2];
                assert!(
                    (520.0..700.0).contains(&baseline_w),
                    "Unexpected Settings window width {baseline_w} for locale={locale:?}, ppp={ppp}, tab={tab:?}"
                );
                for (k, &w_k) in widths.iter().enumerate().skip(3) {
                    assert_eq!(
                        (w_k - baseline_w).abs(),
                        0.0,
                        "Settings modal width drifted on frame {k} (frame2={baseline_w}, frame{k}={w_k}, all={widths:?}) for locale={locale:?}, ppp={ppp}, tab={tab:?}, show_api_key={show_api_key}"
                    );
                }
                assert!(
                    !frame_11_requested_repaint,
                    "Autonomous repaint loop detected on frame 11 for locale={locale:?}, ppp={ppp}, tab={tab:?}, show_api_key={show_api_key}"
                );

                if tab == SettingsTab::ApiQuota {
                    if !show_api_key {
                        api_quota_false_w = Some(baseline_w);
                    } else if let Some(w_false) = api_quota_false_w {
                        assert_eq!(
                            (baseline_w - w_false).abs(),
                            0.0,
                            "Settings modal width changed between Show and Hide for locale={locale:?}, ppp={ppp}: false={w_false}, true={baseline_w}"
                        );
                    }
                }
            }
        }
    }

    // Verify Ja 54.0 px toggle width preservation and En dynamic expansion + flush alignment with real Windows fonts at ppp = 1.0.
    for (locale, expect_exact_54) in [(UiLocale::Ja, true), (UiLocale::En, false)] {
        app.config.app_language = locale;
        app.config.ui_language = locale.code().to_string();
        app.active_settings_tab = SettingsTab::ApiQuota;
        app.show_api_key = false;

        let metrics_ctx = egui::Context::default();
        metrics_ctx.set_pixels_per_point(1.0);
        app.applied_font_key = None;
        app.applied_theme_key = None;
        app.sync_fonts_and_visuals(&metrics_ctx);

        let mut m = SettingsModalLayoutMetrics::default();
        for _ in 0..2 {
            let _ = metrics_ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(580.0, 900.0))),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE)
                        .show(ctx, |ui| {
                            ui.set_min_width(580.0);
                            ui.set_max_width(580.0);
                            m = app.render_settings_modal_contents(ctx, ui);
                        });
                },
            );
        }

        if expect_exact_54 {
            assert!(
                (m.api_toggle_btn_rect.width() - SETTINGS_API_TOGGLE_BTN_WIDTH).abs() < 1e-3,
                "Expected Ja API toggle button width to stay 54.0 px, got {:?}",
                m.api_toggle_btn_rect
            );
        } else {
            assert!(
                m.api_toggle_btn_rect.width() >= SETTINGS_API_TOGGLE_BTN_WIDTH,
                "Expected En API toggle button width >= 54.0 px, got {:?}",
                m.api_toggle_btn_rect
            );
        }
        assert!(
            (m.endpoint_rect.max.x - m.api_toggle_btn_rect.max.x).abs() < 1.0,
            "Expected flush right-edge alignment between Endpoint URL and API Key toggle button under {locale:?}: {:?} vs {:?}",
            m.endpoint_rect,
            m.api_toggle_btn_rect
        );
    }
}

#[test]
fn hotkey_failure_reasons_relocalize_live_on_app_language_switch() {
    use crate::tray::{HotkeyFailReason, TrayEvent};

    let ctx = egui::Context::default();
    let cred_store: Arc<dyn CredentialStore> =
        Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));

    let mut cfg = AppConfig {
        app_language: UiLocale::Ja,
        toggle_window_hotkey: HotkeyBinding {
            enabled: true,
            ctrl: true,
            alt: true,
            shift: false,
            win: false,
            vk: Some(0x54),
        },
        ocr_capture_hotkey: HotkeyBinding {
            enabled: true,
            ctrl: true,
            alt: false,
            shift: true,
            win: false,
            vk: Some(0x4F),
        },
        ..AppConfig::default()
    };
    cfg.sanitize();

    let mut app = TranslatorApp::new(&ctx, cfg, None, None, cred_store, None, None);
    app.open_settings_modal(Some(SettingsTab::AppearanceTray));

    // Deliver typed hotkey failure statuses (`AlreadyInUse` and `DuplicateToggleHotkey`).
    app.handle_tray_event(
        &ctx,
        TrayEvent::HotkeyStatusUpdated {
            toggle_status: HotkeyRegStatus::Failed(HotkeyFailReason::AlreadyInUse),
            ocr_status: HotkeyRegStatus::Failed(HotkeyFailReason::DuplicateToggleHotkey),
        },
    );

    let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(640.0, 960.0));
    let render_settings_texts = |app: &mut TranslatorApp| -> Vec<String> {
        let mut texts = Vec::new();
        for pass in 0..2 {
            let out = ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let _ = app.render_settings_modal_contents(ctx, ui);
                    });
                },
            );
            if pass == 1 {
                collect_painted_texts(&out.shapes, &mut texts);
            }
        }
        texts
    };

    // 1. Initial Ja rendering shows Japanese failure badges.
    let ja_texts = render_settings_texts(&mut app);
    assert!(ja_texts.iter().any(|t| t == "▲ 他アプリで使用中のため登録不可"));
    assert!(ja_texts.iter().any(|t| t == "▲ 表示切替ホットキーと重複しています"));

    // 2. Live switch to En immediately re-localizes both failure badges without re-registering.
    app.apply_app_language_change(UiLocale::En);
    let en_texts = render_settings_texts(&mut app);
    assert!(en_texts.iter().any(|t| t == "▲ Already in use by another app"));
    assert!(
        en_texts
            .iter()
            .any(|t| t == "▲ Duplicates the toggle window hotkey")
    );
    assert!(!en_texts.iter().any(|t| t == "▲ 他アプリで使用中のため登録不可"));

    // 3. Verify `Win32Error(1409)` also re-localizes live from En back to Ja while preserving error code 1409.
    app.handle_tray_event(
        &ctx,
        TrayEvent::HotkeyStatusUpdated {
            toggle_status: HotkeyRegStatus::Failed(HotkeyFailReason::Win32Error(1409)),
            ocr_status: HotkeyRegStatus::Disabled,
        },
    );
    let en_win32_texts = render_settings_texts(&mut app);
    assert!(
        en_win32_texts
            .iter()
            .any(|t| t == "▲ Registration failed (Win32 error 1409)")
    );

    app.apply_app_language_change(UiLocale::Ja);
    let ja_win32_texts = render_settings_texts(&mut app);
    assert!(
        ja_win32_texts
            .iter()
            .any(|t| t == "▲ 登録失敗 (Win32 error 1409)")
    );
}

#[test]
fn step2_worker_storage_credentials_capture_and_ocr_errors_localize_to_english() {
    use crate::azure::{AzureAuth, AzureClient};
    use crate::capture::decode_dib_to_rgba_locale;
    use crate::config::write_json_atomic_locale;
    use crate::ocr::manifest::{
        SemVer, fetch_and_cache_remote_manifest_locale, normalize_optional_sha256_locale,
    };
    use crate::ocr::storage::delete_installed_model_dir_locale;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::AtomicU64;

    // 1. Worker empty input & worker-side monthly quota hard-guard block in English.
    let client = AzureClient::new_with_locale(UiLocale::En).unwrap();
    let dummy_auth = AzureAuth::new("http://127.0.0.1:9", "", "dummy-secret");
    let tr_routing = crate::routing::RoutingParams {
        source_lang: "en".to_string(),
        target_lang: "ja".to_string(),
        mode: QueryMode::SentenceOnly,
    };

    match execute_query_on_worker_locale(
        &client,
        10,
        &dummy_auth,
        "   \n\t  ",
        &tr_routing,
        0,
        2_000_000,
        true,
        UiLocale::En,
    ) {
        WorkerEvent::QueryFailed { error_message, .. } => {
            assert_eq!(error_message, "Input text is empty.");
        }
        _ => panic!("Expected empty input QueryFailed"),
    }

    match execute_query_on_worker_locale(
        &client,
        11,
        &dummy_auth,
        "hello world",
        &tr_routing,
        1_999_995,
        2_000_000,
        true,
        UiLocale::En,
    ) {
        WorkerEvent::QueryFailed { error_message, .. } => {
            assert_eq!(
                error_message,
                "Blocked by local quota guard (would exceed the monthly 2,000,000-char limit)."
            );
        }
        _ => panic!("Expected hard-guard QueryFailed"),
    }

    // 2. Worker `DictionaryOnly` HTTP 400 unsupported pair & post-dictionary fallback quota block in English.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let srv_handle = std::thread::spawn(move || {
        for step in 0..2 {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 4096];
                let _ = stream.read(&mut buf);
                let (status_line, body) = if step == 0 {
                    (
                        "HTTP/1.1 400 Bad Request",
                        r#"{"error":{"code":400005,"message":"Language pair not valid"}}"#,
                    )
                } else {
                    (
                        "HTTP/1.1 200 OK",
                        r#"[{"normalizedSource":"pain","displaySource":"pain","translations":[]}]"#,
                    )
                };
                let resp = format!(
                    "{status_line}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
            }
        }
    });

    let local_auth = AzureAuth::new(format!("http://{addr}"), "", "dummy-secret");
    let dict_only_routing = crate::routing::RoutingParams {
        source_lang: "iu-Latn".to_string(),
        target_lang: "en".to_string(),
        mode: QueryMode::DictionaryOnly,
    };
    match execute_query_on_worker_locale(
        &client,
        12,
        &local_auth,
        "pain",
        &dict_only_routing,
        0,
        2_000_000,
        true,
        UiLocale::En,
    ) {
        WorkerEvent::QueryFailed { error_message, .. } => {
            assert!(error_message.contains("iu-Latn → en"));
            assert!(error_message.contains("not supported by the Azure bilingual dictionary"));
        }
        _ => panic!("Expected English DictionaryOnly HTTP 400 unsupported pair error"),
    }

    // HTTP 200 empty dictionary lookup ("pain" = 4 chars billed -> 1_999_996 + 4 = 2_000_000)
    // followed by fallback `/translate` (+4 chars > 2_000_000) blocked by post-dictionary hard guard in English!
    let auto_routing = crate::routing::RoutingParams {
        source_lang: "fr".to_string(),
        target_lang: "en".to_string(),
        mode: QueryMode::Auto,
    };
    match execute_query_on_worker_locale(
        &client,
        13,
        &local_auth,
        "pain",
        &auto_routing,
        1_999_996,
        2_000_000,
        true,
        UiLocale::En,
    ) {
        WorkerEvent::QueryFailed { error_message, .. } => {
            assert_eq!(
                error_message,
                "Stopped fallback translation after empty dictionary result because it would exceed the local quota limit (2,000,000 chars)."
            );
        }
        _ => panic!("Expected English post-dictionary fallback quota block"),
    }
    srv_handle.join().unwrap();

    // 3. CredentialStore empty key error in English vs Japanese.
    let mem_cred = crate::credentials::InMemoryCredStore::new();
    let en_cred_err = mem_cred.set_api_key_locale("   ", UiLocale::En).unwrap_err();
    assert_eq!(en_cred_err, "API key is empty. Please enter a valid API key.");
    let ja_cred_err = mem_cred.set_api_key_locale("   ", UiLocale::Ja).unwrap_err();
    assert_eq!(ja_cred_err, "APIキーが空です。有効なAPIキーを入力してください。");

    // 4. ConfigStore invalid JSON & atomic write failure in English.
    static STEP2_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);
    let id = STEP2_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp_dir = std::env::temp_dir().join(format!(
        "azure_translator_tool_step2_en_test_{}_{}",
        std::process::id(),
        id
    ));
    let _ = fs::remove_dir_all(&temp_dir);
    fs::create_dir_all(&temp_dir).unwrap();
    struct DirCleanup(PathBuf);
    impl Drop for DirCleanup {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = DirCleanup(temp_dir.clone());

    let cfg_store = ConfigStore::with_dir_locale(temp_dir.clone(), UiLocale::En).unwrap();
    fs::write(cfg_store.config_path(), b"{ invalid json ").unwrap();
    let en_cfg_parse_err = cfg_store.load_locale(UiLocale::En).unwrap_err();
    assert!(
        en_cfg_parse_err.starts_with("Failed to parse JSON in config file"),
        "Got: {en_cfg_parse_err}"
    );

    let dir_target = temp_dir.join("occupied_dir");
    fs::create_dir_all(&dir_target).unwrap();
    let en_atomic_err = write_json_atomic_locale(&dir_target, b"{}", UiLocale::En).unwrap_err();
    assert!(
        en_atomic_err.starts_with("Failed to atomically replace file"),
        "Got: {en_atomic_err}"
    );

    // 5. Clipboard DIB decoder errors in English.
    let short_dib_err = decode_dib_to_rgba_locale(&[0u8; 12], UiLocale::En).unwrap_err();
    assert_eq!(short_dib_err, "Clipboard DIB header is too short.");

    let mut bad_bisize = vec![0u8; 44];
    bad_bisize[0..4].copy_from_slice(&12u32.to_le_bytes());
    let bisize_err = decode_dib_to_rgba_locale(&bad_bisize, UiLocale::En).unwrap_err();
    assert_eq!(bisize_err, "Invalid DIB header size (biSize=12)");

    // 6. OCR manifest, SHA-256, and storage deletion errors in English.
    let semver_err = SemVer::parse_locale("1.2.x", UiLocale::En).unwrap_err();
    assert_eq!(semver_err, "Invalid semantic version: 1.2.x");

    let sha_err = normalize_optional_sha256_locale(Some("not-a-sha"), UiLocale::En).unwrap_err();
    assert!(sha_err.contains("SHA-256"));
    assert_eq!(sha_err, "Invalid SHA-256 hash string: not-a-sha");

    let scheme_err =
        fetch_and_cache_remote_manifest_locale("http://example.com/manifest.json", &temp_dir, UiLocale::En)
            .unwrap_err();
    assert!(scheme_err.starts_with("Catalog URL must start with https://"));

    let del_err =
        delete_installed_model_dir_locale(&temp_dir, "../escape", UiLocale::En).unwrap_err();
    assert_eq!(
        del_err,
        "Refused deletion due to invalid model ID: ../escape"
    );
}

fn read_test_settings_viewport_metrics(ctx: &egui::Context) -> SettingsModalLayoutMetrics {
    ctx.data(|d| {
        d.get_temp::<SettingsModalLayoutMetrics>(Id::new("test_settings_viewport_metrics"))
            .unwrap_or_default()
    })
}

fn find_painted_text_color(
    shapes: &[egui::epaint::ClippedShape],
    needle: &str,
) -> Option<Color32> {
    fn walk(shape: &egui::epaint::Shape, needle: &str) -> Option<Color32> {
        match shape {
            egui::epaint::Shape::Text(ts) => {
                if ts.galley.job.text == needle {
                    ts.override_text_color
                        .or_else(|| ts.galley.job.sections.first().map(|s| s.format.color))
                } else {
                    None
                }
            }
            egui::epaint::Shape::Vec(nested) => nested.iter().find_map(|s| walk(s, needle)),
            _ => None,
        }
    }

    shapes.iter().find_map(|c| walk(&c.shape, needle))
}

#[test]
fn standalone_settings_viewport_vertical_resize_dynamic_dual_list_status_bar_and_dpi_stability() {
    let boot_ctx = egui::Context::default();
    let cred_store: Arc<dyn CredentialStore> =
        Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));
    let mut app = TranslatorApp::new(
        &boot_ctx,
        AppConfig::default(),
        None,
        None,
        cred_store,
        None,
        None,
    );
    app.open_settings_modal(Some(SettingsTab::TranslationLanguage));
    app.pending_focus_settings_viewport = false;

    // 1. Verify bottom 1-line status bar ("settings_bottom_status_bar") paints normal and error states.
    let status_ctx = egui::Context::default();
    status_ctx.options_mut(|o| o.warn_on_id_clash = true);
    app.sync_fonts_and_visuals(&status_ctx);
    let vp_rect_580 = Rect::from_min_size(Pos2::ZERO, egui::vec2(580.0, 580.0));

    app.set_status("接続テスト成功 (detect応答: en)", false);
    let mut normal_shapes = Vec::new();
    for pass in 0..2 {
        let out = status_ctx.run(
            egui::RawInput {
                screen_rect: Some(vp_rect_580),
                ..Default::default()
            },
            |ctx| {
                app.render_settings_viewport_root(ctx);
            },
        );
        if pass == 1 {
            normal_shapes = out.shapes;
        }
    }
    let normal_color = find_painted_text_color(&normal_shapes, "接続テスト成功 (detect応答: en)")
        .expect("Expected normal status_message painted in settings_bottom_status_bar");
    assert_ne!(normal_color, Color32::from_rgb(239, 68, 68));

    app.set_status("HTTP 401 Unauthorized: API key rejected", true);
    let mut err_shapes = Vec::new();
    for pass in 0..2 {
        let out = status_ctx.run(
            egui::RawInput {
                screen_rect: Some(vp_rect_580),
                ..Default::default()
            },
            |ctx| {
                app.render_settings_viewport_root(ctx);
            },
        );
        if pass == 1 {
            err_shapes = out.shapes;
        }
    }
    let err_color =
        find_painted_text_color(&err_shapes, "HTTP 401 Unauthorized: API key rejected")
            .expect("Expected error status_message painted in settings_bottom_status_bar");
    assert_eq!(err_color, Color32::from_rgb(239, 68, 68));

    // 2. Render across [520.0, 380.0], [580.0, 580.0], and [760.0, 960.0] and verify Tab 2 dynamic dual-list expansion.
    let mut measure_tab2_at = |w: f32, h: f32| -> SettingsModalLayoutMetrics {
        let ctx = egui::Context::default();
        ctx.options_mut(|o| o.warn_on_id_clash = true);
        app.applied_font_key = None;
        app.applied_theme_key = None;
        app.sync_fonts_and_visuals(&ctx);
        app.active_settings_tab = SettingsTab::TranslationLanguage;
        app.pending_focus_settings_viewport = false;

        let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(w, h));
        for _ in 0..3 {
            let mut raw = egui::RawInput {
                screen_rect: Some(rect),
                ..Default::default()
            };
            raw.viewports.entry(egui::ViewportId::ROOT).or_default().inner_rect = Some(rect);
            let _ = ctx.run(raw, |ctx| {
                app.render_settings_viewport_root(ctx);
            });
        }
        read_test_settings_viewport_metrics(&ctx)
    };

    let m_380 = measure_tab2_at(SETTINGS_MIN_WINDOW_WIDTH, SETTINGS_MIN_WINDOW_HEIGHT);
    let m_580 = measure_tab2_at(580.0, 580.0);
    let m_960 = measure_tab2_at(760.0, 960.0);

    for (label, m) in [("520x380", &m_380), ("580x580", &m_580), ("760x960", &m_960)] {
        assert!(
            m.priority_list_frame_rect.height() >= 188.0
                && m.available_list_frame_rect.height() >= 188.0,
            "Dual-list height dropped below 188.0 at {label}: left={:?}, right={:?}",
            m.priority_list_frame_rect,
            m.available_list_frame_rect
        );
        assert!(
            (m.priority_list_frame_rect.top() - m.available_list_frame_rect.top()).abs() < 1.0
                && (m.priority_list_frame_rect.bottom() - m.available_list_frame_rect.bottom())
                    .abs()
                    < 1.0,
            "Dual-list top/bottom misaligned at {label}: left={:?}, right={:?}",
            m.priority_list_frame_rect,
            m.available_list_frame_rect
        );
    }
    assert!(
        m_580.priority_list_frame_rect.height() > m_380.priority_list_frame_rect.height() + 30.0,
        "Expected Tab 2 dual-list to expand vertically from 380px ({}) to 580px ({})",
        m_380.priority_list_frame_rect.height(),
        m_580.priority_list_frame_rect.height()
    );
    assert!(
        m_960.priority_list_frame_rect.height() > m_580.priority_list_frame_rect.height() + 100.0
            && m_960.priority_list_frame_rect.height() > 450.0,
        "Expected Tab 2 dual-list > 450px at 960px height, got {} (vs 580px={})",
        m_960.priority_list_frame_rect.height(),
        m_580.priority_list_frame_rect.height()
    );

    // 3. Verify 0.0 px layout drift and zero autonomous repaint requests across 10 consecutive frames
    //    at pixels_per_point in [1.0, 1.25, 1.5, 2.0] across all UiLocale::ALL variants.
    app.ocr_manifest_fetch_in_flight = false;
    app.active_ocr_download = None;
    app.active_conn_test_id = None;

    for &locale in UiLocale::ALL {
        app.config.app_language = locale;
        app.config.ui_language = locale.code().to_string();

        for ppp in [1.0_f32, 1.25, 1.5, 2.0] {
            for tab in SettingsTab::ALL {
                let ctx = egui::Context::default();
                ctx.options_mut(|o| o.warn_on_id_clash = true);
                app.applied_font_key = None;
                app.applied_theme_key = None;
                app.sync_fonts_and_visuals(&ctx);
                ctx.all_styles_mut(|s| s.animation_time = 0.0);

                app.show_settings_modal = true;
                app.pending_focus_settings_viewport = false;
                app.active_settings_tab = tab;

                let mut baseline_metrics: Option<SettingsModalLayoutMetrics> = None;
                for frame_idx in 0..10 {
                    let mut raw = egui::RawInput {
                        screen_rect: Some(vp_rect_580),
                        ..Default::default()
                    };
                    let vp_info = raw.viewports.entry(egui::ViewportId::ROOT).or_default();
                    vp_info.native_pixels_per_point = Some(ppp);
                    vp_info.inner_rect = Some(vp_rect_580);

                    let _ = ctx.run(raw, |ctx| {
                        app.render_settings_viewport_root(ctx);
                    });
                    let cur = read_test_settings_viewport_metrics(&ctx);

                    if frame_idx == 2 {
                        baseline_metrics = Some(cur);
                    } else if frame_idx >= 3 {
                        let base = baseline_metrics.as_ref().unwrap();
                        assert_eq!(cur.card_rects.len(), base.card_rects.len());
                        for (c_rect, b_rect) in cur.card_rects.iter().zip(base.card_rects.iter()) {
                            assert_eq!(
                                (c_rect.min.x - b_rect.min.x).abs()
                                    + (c_rect.min.y - b_rect.min.y).abs()
                                    + (c_rect.width() - b_rect.width()).abs()
                                    + (c_rect.height() - b_rect.height()).abs(),
                                0.0,
                                "Card rect drifted on frame {frame_idx} (locale={locale:?}, ppp={ppp}, tab={tab:?}): {b_rect:?} -> {c_rect:?}"
                            );
                        }
                        if tab == SettingsTab::TranslationLanguage {
                            assert_eq!(
                                (cur.priority_list_frame_rect.height()
                                    - base.priority_list_frame_rect.height())
                                .abs(),
                                0.0,
                                "Dual-list height drifted on frame {frame_idx} (locale={locale:?}, ppp={ppp})"
                            );
                        }
                        assert!(
                            !ctx.has_requested_repaint(),
                            "Unexpected repaint requested on settled frame {frame_idx} (locale={locale:?}, ppp={ppp}, tab={tab:?})"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn settings_viewport_size_latching_persistence_on_close_and_tray_hide_teardown() {
    use std::sync::atomic::AtomicU64;

    static VP_SIZE_TEST_COUNTER: AtomicU64 = AtomicU64::new(0);
    let test_id = VP_SIZE_TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp_dir = std::env::temp_dir().join(format!(
        "azure_translator_tool_settings_vp_size_{}_{}",
        std::process::id(),
        test_id
    ));
    let _ = fs::remove_dir_all(&temp_dir);
    fs::create_dir_all(&temp_dir).unwrap();
    struct CleanupDir(PathBuf);
    impl Drop for CleanupDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = CleanupDir(temp_dir.clone());

    let store = ConfigStore::with_dir(temp_dir).unwrap();
    let ctx = egui::Context::default();
    let cred_store: Arc<dyn CredentialStore> =
        Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));
    let mut app = TranslatorApp::new(
        &ctx,
        AppConfig::default(),
        Some(store.clone()),
        None,
        cred_store,
        None,
        None,
    );

    assert_eq!(app.config.saved_settings_size, DEFAULT_SETTINGS_WINDOW_SIZE);
    assert_eq!(
        app.settings_viewport_open_initial_size,
        DEFAULT_SETTINGS_WINDOW_SIZE
    );

    // 1. Opening Settings latches `[580.0, 580.0]` and arms `pending_focus_settings_viewport`.
    app.open_settings_modal(Some(SettingsTab::TranslationLanguage));
    assert!(app.show_settings_modal);
    assert!(app.pending_focus_settings_viewport);
    assert_eq!(app.settings_viewport_open_initial_size, [580.0, 580.0]);

    // 2. Simulate OS window resize to `710.0 x 730.0`:
    //    `pending_focus_settings_viewport` dispatches Minimized(false) + Focus once,
    //    `settings_viewport_open_initial_size` stays latched at `[580.0, 580.0]` while open,
    //    and `app.config.saved_settings_size` tracks `[710.0, 730.0]` in memory.
    let resized_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(710.0, 730.0));
    let mut raw_resize = egui::RawInput {
        screen_rect: Some(resized_rect),
        ..Default::default()
    };
    {
        let vp_info = raw_resize
            .viewports
            .entry(egui::ViewportId::ROOT)
            .or_default();
        vp_info.inner_rect = Some(resized_rect);
        vp_info.minimized = Some(false);
    }
    let resize_out = ctx.run(raw_resize, |ctx| {
        app.render_settings_viewport_root(ctx);
    });
    let vp_cmds = &resize_out.viewport_output[&egui::ViewportId::ROOT].commands;
    assert!(vp_cmds.contains(&egui::ViewportCommand::Minimized(false)));
    assert!(vp_cmds.contains(&egui::ViewportCommand::Focus));
    assert!(!app.pending_focus_settings_viewport);
    assert_eq!(
        app.settings_viewport_open_initial_size,
        [580.0, 580.0],
        "Latched ViewportBuilder inner_size must NOT mutate mid-session while Settings is open"
    );
    assert_eq!(app.config.saved_settings_size, [710.0, 730.0]);

    // Minimized OS geometry must be ignored and never clobber `saved_settings_size`.
    let min_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(160.0, 28.0));
    let mut raw_minimized = egui::RawInput {
        screen_rect: Some(min_rect),
        ..Default::default()
    };
    {
        let vp_info = raw_minimized
            .viewports
            .entry(egui::ViewportId::ROOT)
            .or_default();
        vp_info.inner_rect = Some(min_rect);
        vp_info.minimized = Some(true);
    }
    let _ = ctx.run(raw_minimized, |ctx| {
        app.render_settings_viewport_root(ctx);
    });
    assert_eq!(app.config.saved_settings_size, [710.0, 730.0]);

    // 3. Closing Settings persists the pure resize `[710.0, 730.0]` atomically to `config.json`,
    //    and the next `open_settings_modal` latches `[710.0, 730.0]`.
    app.close_settings_modal();
    assert!(!app.show_settings_modal);
    assert!(!app.pending_focus_settings_viewport);
    assert_eq!(store.load().unwrap().saved_settings_size, [710.0, 730.0]);

    app.open_settings_modal(Some(SettingsTab::Ocr));
    assert!(app.show_settings_modal);
    assert_eq!(app.active_settings_tab, SettingsTab::Ocr);
    assert_eq!(app.settings_viewport_open_initial_size, [710.0, 730.0]);

    // 4. Hiding main window to tray while Settings is open tears down Settings (`show_settings_modal == false`)
    //    while preserving `active_settings_tab` and persisting any new resize.
    let tray_resize_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(650.0, 610.0));
    let mut raw_tray_resize = egui::RawInput {
        screen_rect: Some(tray_resize_rect),
        ..Default::default()
    };
    raw_tray_resize
        .viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .inner_rect = Some(tray_resize_rect);
    let _ = ctx.run(raw_tray_resize, |ctx| {
        app.render_settings_viewport_root(ctx);
    });
    assert_eq!(app.config.saved_settings_size, [650.0, 610.0]);

    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        app.hide_window_to_tray(ctx);
    });
    assert!(
        !app.show_settings_modal,
        "hide_window_to_tray must close immediate child Settings viewport in the same pass"
    );
    assert!(!app.pending_focus_settings_viewport);
    assert_eq!(app.active_settings_tab, SettingsTab::Ocr);
    assert_eq!(store.load().unwrap().saved_settings_size, [650.0, 610.0]);
}

#[test]
fn standalone_settings_viewport_hotkey_recording_close_interception_always_on_top_and_root_shortcuts()
{
    use std::sync::atomic::AtomicU64;

    static VP_INPUT_TEST_COUNTER: AtomicU64 = AtomicU64::new(0);
    let test_id = VP_INPUT_TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp_dir = std::env::temp_dir().join(format!(
        "azure_translator_tool_settings_vp_input_{}_{}",
        std::process::id(),
        test_id
    ));
    let _ = fs::remove_dir_all(&temp_dir);
    fs::create_dir_all(&temp_dir).unwrap();
    struct CleanupDir(PathBuf);
    impl Drop for CleanupDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = CleanupDir(temp_dir.clone());

    let store = ConfigStore::with_dir(temp_dir).unwrap();
    let settings_ctx = egui::Context::default();
    settings_ctx.options_mut(|o| o.warn_on_id_clash = true);
    let cred_store: Arc<dyn CredentialStore> =
        Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));
    let mut app = TranslatorApp::new(
        &settings_ctx,
        AppConfig::default(),
        Some(store.clone()),
        None,
        cred_store,
        None,
        None,
    );

    let vp_rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(580.0, 580.0));

    // 1. Hotkey recording inside focused Settings OS viewport records Alt + Shift + K,
    //    clears `recording_hotkey`, and persists to `config.json`.
    app.open_settings_modal(Some(SettingsTab::AppearanceTray));
    app.pending_focus_settings_viewport = false;
    app.recording_hotkey = Some(HotkeySlot::ToggleWindow);

    let alt_shift_k = egui::Event::Key {
        key: Key::K,
        physical_key: Some(Key::K),
        pressed: true,
        repeat: false,
        modifiers: Modifiers {
            alt: true,
            shift: true,
            ..Modifiers::NONE
        },
    };
    let _ = settings_ctx.run(
        egui::RawInput {
            screen_rect: Some(vp_rect),
            events: vec![alt_shift_k],
            ..Default::default()
        },
        |ctx| {
            app.render_settings_viewport_root(ctx);
        },
    );
    assert_eq!(app.recording_hotkey, None);
    let expected_binding = HotkeyBinding {
        enabled: true,
        ctrl: false,
        alt: true,
        shift: true,
        win: false,
        vk: Some(0x4B),
    };
    assert_eq!(app.config.toggle_window_hotkey, expected_binding);
    assert_eq!(
        app.config.toggle_window_hotkey.format_display(),
        "Alt + Shift + K"
    );
    assert_eq!(
        store.load().unwrap().toggle_window_hotkey,
        expected_binding
    );

    // 2. Clicking the AlwaysOnTop checkbox inside Settings propagates `WindowLevel::AlwaysOnTop` to `ViewportId::ROOT`.
    assert!(!app.config.always_on_top);
    let _ = settings_ctx.run(
        egui::RawInput {
            screen_rect: Some(vp_rect),
            ..Default::default()
        },
        |ctx| {
            app.render_settings_viewport_root(ctx);
        },
    );
    let aot_center = read_test_settings_viewport_metrics(&settings_ctx)
        .always_on_top_checkbox_rect
        .center();
    let _ = settings_ctx.run(
        egui::RawInput {
            screen_rect: Some(vp_rect),
            events: vec![
                egui::Event::PointerMoved(aot_center),
                egui::Event::PointerButton {
                    pos: aot_center,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
            ],
            ..Default::default()
        },
        |ctx| {
            app.render_settings_viewport_root(ctx);
        },
    );
    let aot_out = settings_ctx.run(
        egui::RawInput {
            screen_rect: Some(vp_rect),
            events: vec![
                egui::Event::PointerMoved(aot_center),
                egui::Event::PointerButton {
                    pos: aot_center,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                },
            ],
            ..Default::default()
        },
        |ctx| {
            app.render_settings_viewport_root(ctx);
        },
    );
    assert!(app.config.always_on_top);
    assert!(store.load().unwrap().always_on_top);
    assert!(
        aot_out.viewport_output[&egui::ViewportId::ROOT]
            .commands
            .contains(&egui::ViewportCommand::WindowLevel(
                egui::WindowLevel::AlwaysOnTop
            )),
        "Expected AlwaysOnTop toggle inside Settings to forward WindowLevel::AlwaysOnTop to ViewportId::ROOT"
    );

    // 3. `render_settings_viewport_root` intercepts `ViewportEvent::Close` (`close_requested()`)
    //    by flushing text drafts and setting `app.show_settings_modal = false`.
    app.region_draft = "  westus2  ".to_string();
    let mut raw_close = egui::RawInput {
        screen_rect: Some(vp_rect),
        ..Default::default()
    };
    raw_close
        .viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .events
        .push(egui::ViewportEvent::Close);
    let _ = settings_ctx.run(raw_close, |ctx| {
        app.render_settings_viewport_root(ctx);
    });
    assert!(!app.show_settings_modal);
    assert_eq!(app.config.azure_region, "westus2");
    assert_eq!(store.load().unwrap().azure_region, "westus2");

    // 4. Main-window `Esc` (cancel row replace) and `Ctrl+Z` (undo row delete) remain active
    //    when `!ctx.embed_viewports()`, `show_settings_modal == true`, and `recording_hotkey.is_none()`.
    let desktop_ctx = egui::Context::default();
    desktop_ctx.set_embed_viewports(false);
    assert!(!desktop_ctx.embed_viewports());
    app.applied_font_key = None;
    app.applied_theme_key = None;
    app.set_history_retain_mode(true);
    app.set_list_edit_mode(true);
    let row_id = app.history_log.push(HistoryEntryKind::OcrOnly {
        extracted_text: "Desktop multi-viewport row".to_string(),
        source: OcrSourceKind::GlobalHotkey,
    });
    app.open_settings_modal(Some(SettingsTab::AppearanceTray));
    app.toggle_redo_history_entry(&desktop_ctx, row_id);
    assert_eq!(app.pending_replace_entry_id, Some(row_id));

    let mut frame = eframe::Frame::_new_kittest();
    let main_rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(640.0, 480.0));
    let _ = desktop_ctx.run(
        egui::RawInput {
            screen_rect: Some(main_rect),
            events: vec![egui::Event::Key {
                key: Key::Escape,
                physical_key: Some(Key::Escape),
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
            ..Default::default()
        },
        |ctx| {
            eframe::App::update(&mut app, ctx, &mut frame);
        },
    );
    assert_eq!(
        app.pending_replace_entry_id, None,
        "Main-window Esc must cancel armed row replacement when !ctx.embed_viewports()"
    );

    app.delete_history_entry(row_id);
    assert!(app.last_deleted_entry.is_some());
    desktop_ctx.memory_mut(|m| m.surrender_focus(Id::new(INPUT_TEXT_EDIT_ID)));
    let _ = desktop_ctx.run(
        egui::RawInput {
            screen_rect: Some(main_rect),
            ..Default::default()
        },
        |ctx| {
            eframe::App::update(&mut app, ctx, &mut frame);
        },
    );
    let _ = desktop_ctx.run(
        egui::RawInput {
            screen_rect: Some(main_rect),
            events: vec![egui::Event::Key {
                key: Key::Z,
                physical_key: Some(Key::Z),
                pressed: true,
                repeat: false,
                modifiers: Modifiers::CTRL,
            }],
            ..Default::default()
        },
        |ctx| {
            eframe::App::update(&mut app, ctx, &mut frame);
        },
    );
    assert!(
        app.last_deleted_entry.is_none() && app.history_log.len() == 1,
        "Main-window Ctrl+Z must restore deleted row when !ctx.embed_viewports()"
    );
}

#[test]
fn sfnt_validation_and_script_aware_font_definitions_order_and_deduplicate_across_all_four_scripts()
{
    use std::sync::atomic::AtomicU64;

    // 1. SFNT & TTC header validation
    assert!(is_valid_sfnt_font_bytes(&[
        0x00, 0x01, 0x00, 0x00, 0, 0, 0, 0, 0, 0, 0, 0
    ]));
    assert!(is_valid_sfnt_font_bytes(b"OTTO\x00\x01\x00\x00\x00\x00\x00\x00"));
    assert!(is_valid_sfnt_font_bytes(b"true\x00\x01\x00\x00\x00\x00\x00\x00"));
    assert!(is_valid_sfnt_font_bytes(b"ttcf\x00\x02\x00\x00\x00\x00\x00\x01"));
    assert!(is_valid_sfnt_font_bytes(b"ttcf\x00\x02\x00\x00\x00\x00\x00\x04"));

    assert!(!is_valid_sfnt_font_bytes(&[]));
    assert!(!is_valid_sfnt_font_bytes(&[0x00, 0x01, 0x00, 0x00, 0, 0, 0]));
    assert!(!is_valid_sfnt_font_bytes(b"not-an-sfnt-font-header"));
    assert!(!is_valid_sfnt_font_bytes(b"ttcf\x00\x02\x00\x00\x00\x00\x00\x00"));

    // 2. Single-pass loader & simulated overseas Windows font set:
    //    `Segoe UI`, `Yu Gothic Medium`, `Microsoft YaHei`, `Malgun Gothic` present;
    //    `Meiryo` absent, `BIZ UDGothic` corrupted (0-face TTC -> rejected).
    static FONT_DIR_TEST_COUNTER: AtomicU64 = AtomicU64::new(0);
    let test_id = FONT_DIR_TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp_dir = std::env::temp_dir().join(format!(
        "azure_translator_tool_font_chain_test_{}_{}",
        std::process::id(),
        test_id
    ));
    let _ = fs::remove_dir_all(&temp_dir);
    fs::create_dir_all(&temp_dir).unwrap();
    struct CleanupDir(PathBuf);
    impl Drop for CleanupDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = CleanupDir(temp_dir.clone());

    fs::write(
        temp_dir.join("segoeui.ttf"),
        [0x00, 0x01, 0x00, 0x00, 1, 2, 3, 4, 5, 6, 7, 8],
    )
    .unwrap();
    fs::write(
        temp_dir.join("YuGothM.ttc"),
        b"ttcf\x00\x02\x00\x00\x00\x00\x00\x02",
    )
    .unwrap();
    fs::write(
        temp_dir.join("msyh.ttc"),
        b"ttcf\x00\x02\x00\x00\x00\x00\x00\x03",
    )
    .unwrap();
    fs::write(
        temp_dir.join("malgun.ttf"),
        [0x00, 0x01, 0x00, 0x00, 9, 9, 9, 9, 0, 0, 0, 1],
    )
    .unwrap();
    fs::write(
        temp_dir.join("BIZ-UDGothicR.ttc"),
        b"ttcf\x00\x02\x00\x00\x00\x00\x00\x00",
    )
    .unwrap();

    let (loaded_system, loaded_fallbacks) = load_fonts_from_dir_single_pass(&temp_dir);
    assert_eq!(loaded_system.len(), 4);
    assert!(loaded_system.contains_key("Segoe UI"));
    assert!(loaded_system.contains_key("游ゴシック Medium"));
    assert!(loaded_system.contains_key("Microsoft YaHei"));
    assert!(loaded_system.contains_key("Malgun Gothic"));
    assert!(!loaded_system.contains_key("メイリオ"));
    assert!(!loaded_system.contains_key("BIZ UDゴシック"));

    let fallback_map: HashMap<&str, &Arc<FontData>> = loaded_fallbacks
        .iter()
        .map(|(k, v)| (k.as_str(), v))
        .collect();
    assert!(Arc::ptr_eq(&loaded_system["Segoe UI"], fallback_map["fallback_latin"]));
    assert!(Arc::ptr_eq(
        &loaded_system["游ゴシック Medium"],
        fallback_map["fallback_ja"]
    ));
    assert!(Arc::ptr_eq(
        &loaded_system["Microsoft YaHei"],
        fallback_map["fallback_zh_hans"]
    ));
    assert!(Arc::ptr_eq(
        &loaded_system["Malgun Gothic"],
        fallback_map["fallback_ko"]
    ));

    // 3. "auto" + LatinCyrillic
    for unify in [true, false] {
        let defs = build_font_definitions_for_script(
            "auto",
            unify,
            LocaleFontScript::LatinCyrillic,
            &loaded_system,
            &loaded_fallbacks,
        );
        assert_eq!(
            defs.families[&FontFamily::Proportional],
            vec![
                "fallback_latin",
                "Ubuntu-Light",
                "fallback_ja",
                "fallback_zh_hans",
                "fallback_ko",
                "NotoEmoji-Regular",
                "emoji-icon-font",
            ]
        );
        assert_eq!(
            defs.families[&FontFamily::Monospace],
            vec![
                "Hack",
                "Ubuntu-Light",
                "fallback_latin",
                "fallback_ja",
                "fallback_zh_hans",
                "fallback_ko",
                "NotoEmoji-Regular",
                "emoji-icon-font",
            ]
        );
    }

    // 4. "auto" + SimplifiedChinese (Chinese Hanzi `fallback_zh_hans` strictly ahead of Japanese Kanji `fallback_ja`)
    let defs_zh_unify = build_font_definitions_for_script(
        "auto",
        true,
        LocaleFontScript::SimplifiedChinese,
        &loaded_system,
        &loaded_fallbacks,
    );
    assert_eq!(
        defs_zh_unify.families[&FontFamily::Proportional],
        vec![
            "fallback_zh_hans",
            "fallback_latin",
            "Ubuntu-Light",
            "fallback_ja",
            "fallback_ko",
            "NotoEmoji-Regular",
            "emoji-icon-font",
        ]
    );
    let defs_zh_split = build_font_definitions_for_script(
        "auto",
        false,
        LocaleFontScript::SimplifiedChinese,
        &loaded_system,
        &loaded_fallbacks,
    );
    assert_eq!(
        defs_zh_split.families[&FontFamily::Proportional],
        vec![
            "fallback_latin",
            "Ubuntu-Light",
            "fallback_zh_hans",
            "fallback_ja",
            "fallback_ko",
            "NotoEmoji-Regular",
            "emoji-icon-font",
        ]
    );

    // 5. "auto" + Korean (`Malgun Gothic` ahead of `Yu Gothic Medium` and `Microsoft YaHei`)
    let defs_ko_unify = build_font_definitions_for_script(
        "auto",
        true,
        LocaleFontScript::Korean,
        &loaded_system,
        &loaded_fallbacks,
    );
    assert_eq!(
        defs_ko_unify.families[&FontFamily::Proportional],
        vec![
            "fallback_ko",
            "fallback_latin",
            "Ubuntu-Light",
            "fallback_ja",
            "fallback_zh_hans",
            "NotoEmoji-Regular",
            "emoji-icon-font",
        ]
    );
    let defs_ko_split = build_font_definitions_for_script(
        "auto",
        false,
        LocaleFontScript::Korean,
        &loaded_system,
        &loaded_fallbacks,
    );
    assert_eq!(
        defs_ko_split.families[&FontFamily::Proportional],
        vec![
            "fallback_latin",
            "Ubuntu-Light",
            "fallback_ko",
            "fallback_ja",
            "fallback_zh_hans",
            "NotoEmoji-Regular",
            "emoji-icon-font",
        ]
    );

    // 6. "auto" + Japanese uses `Yu Gothic Medium` (`fallback_ja`) when `Meiryo` is missing,
    //    and a legacy `"メイリオ"` config on that machine deterministically matches `"auto"` Japanese ordering.
    let defs_ja_auto = build_font_definitions_for_script(
        "auto",
        true,
        LocaleFontScript::Japanese,
        &loaded_system,
        &loaded_fallbacks,
    );
    let defs_ja_missing_meiryo = build_font_definitions_for_script(
        "メイリオ",
        true,
        LocaleFontScript::Japanese,
        &loaded_system,
        &loaded_fallbacks,
    );
    assert_eq!(
        defs_ja_auto.families[&FontFamily::Proportional],
        vec![
            "fallback_ja",
            "fallback_latin",
            "Ubuntu-Light",
            "fallback_zh_hans",
            "fallback_ko",
            "NotoEmoji-Regular",
            "emoji-icon-font",
        ]
    );
    assert_eq!(
        defs_ja_missing_meiryo.families[&FontFamily::Proportional],
        defs_ja_auto.families[&FontFamily::Proportional]
    );

    // 7. `Arc::ptr_eq` deduplication on manual `"Microsoft YaHei"` and `"Segoe UI"` selections
    let yahei_arc = Arc::clone(&loaded_system["Microsoft YaHei"]);
    let defs_manual_yahei = build_font_definitions_for_script(
        "Microsoft YaHei",
        true,
        LocaleFontScript::Japanese,
        &loaded_system,
        &loaded_fallbacks,
    );
    let yahei_count = defs_manual_yahei
        .font_data
        .values()
        .filter(|d| Arc::ptr_eq(d, &yahei_arc))
        .count();
    assert_eq!(
        yahei_count, 1,
        "Expected msyh.ttc Arc<FontData> to be registered once in defs.font_data"
    );
    assert!(!defs_manual_yahei.font_data.contains_key("fallback_zh_hans"));
    assert_eq!(
        defs_manual_yahei.families[&FontFamily::Proportional],
        vec![
            "selected_manual_font",
            "fallback_latin",
            "Ubuntu-Light",
            "fallback_ja",
            "fallback_ko",
            "NotoEmoji-Regular",
            "emoji-icon-font",
        ]
    );

    let segoe_arc = Arc::clone(&loaded_system["Segoe UI"]);
    let defs_manual_segoe = build_font_definitions_for_script(
        "Segoe UI",
        false,
        LocaleFontScript::Japanese,
        &loaded_system,
        &loaded_fallbacks,
    );
    let segoe_count = defs_manual_segoe
        .font_data
        .values()
        .filter(|d| Arc::ptr_eq(d, &segoe_arc))
        .count();
    assert_eq!(segoe_count, 1);
    assert!(!defs_manual_segoe.font_data.contains_key("fallback_latin"));
    assert_eq!(
        defs_manual_segoe.families[&FontFamily::Proportional],
        vec![
            "selected_manual_font",
            "Ubuntu-Light",
            "fallback_ja",
            "fallback_zh_hans",
            "fallback_ko",
            "NotoEmoji-Regular",
            "emoji-icon-font",
        ]
    );
}

#[test]
fn applied_font_key_reapplies_fonts_when_app_language_switches_under_auto_font() {
    use super::settings_modal::SETTINGS_MODAL_WINDOW_ID;

    let ctx = egui::Context::default();
    ctx.options_mut(|o| o.warn_on_id_clash = true);
    let cred_store: Arc<dyn CredentialStore> =
        Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));
    let mut app = TranslatorApp::new(
        &ctx,
        AppConfig::default(),
        None,
        None,
        cred_store,
        None,
        None,
    );

    // 1. Default `"auto"` font records 3-tuple `(font_family, unify_latin_font, app_language)`
    //    and updates 3rd element when switching between `UiLocale::Ja` and `UiLocale::En`.
    assert_eq!(
        app.applied_font_key,
        Some((AUTO_FONT_FAMILY.to_string(), true, UiLocale::Ja))
    );

    app.apply_app_language_change(UiLocale::En);
    app.sync_fonts_and_visuals(&ctx);
    assert_eq!(
        app.applied_font_key,
        Some((AUTO_FONT_FAMILY.to_string(), true, UiLocale::En))
    );

    app.apply_app_language_change(UiLocale::Ja);
    app.sync_fonts_and_visuals(&ctx);
    assert_eq!(
        app.applied_font_key,
        Some((AUTO_FONT_FAMILY.to_string(), true, UiLocale::Ja))
    );

    // 2. Simulate an overseas PC with only `"Segoe UI"` and `"游ゴシック Medium"` installed in `loaded_system_fonts`.
    let dummy_ttf = Arc::new(FontData::from_static(&[
        0x00, 0x01, 0x00, 0x00, 0, 0, 0, 0, 0, 0, 0, 0,
    ]));
    // Keep real font data if loaded from host Windows, else use synthetic valid FontData from default fonts
    let default_defs = FontDefinitions::default();
    let valid_arc = Arc::clone(&default_defs.font_data["Ubuntu-Light"]);
    let _ = dummy_ttf;
    app.loaded_system_fonts.clear();
    app.loaded_system_fonts
        .insert("Segoe UI".to_string(), Arc::clone(&valid_arc));
    app.loaded_system_fonts
        .insert("游ゴシック Medium".to_string(), Arc::clone(&valid_arc));

    app.show_settings_modal = true;
    app.active_settings_tab = SettingsTab::AppearanceTray;

    // 3. Verify Settings viewport at minimum 520.0 px window width maintains constant 520.0 px width
    //    (0.0 px card/window drift across Ja/En and popup open) and `"settings_font_family"` lists
    //    `"auto"` first followed only by disk-installed `FONT_CANDIDATES`.
    let vp_520_rect = Rect::from_min_size(
        Pos2::ZERO,
        egui::vec2(SETTINGS_MIN_WINDOW_WIDTH, 580.0),
    );
    let vp_ctx = egui::Context::default();
    vp_ctx.options_mut(|o| o.warn_on_id_clash = true);
    app.open_settings_modal(Some(SettingsTab::AppearanceTray));
    app.pending_focus_settings_viewport = false;
    app.applied_font_key = None;
    app.applied_theme_key = None;
    app.sync_fonts_and_visuals(&vp_ctx);

    let run_vp_520 = |app: &mut TranslatorApp, events: Vec<egui::Event>| {
        let mut raw = egui::RawInput {
            screen_rect: Some(vp_520_rect),
            events,
            ..Default::default()
        };
        let vp_info = raw.viewports.entry(egui::ViewportId::ROOT).or_default();
        vp_info.inner_rect = Some(vp_520_rect);
        vp_info.minimized = Some(false);
        let _ = vp_ctx.run(raw, |ctx| {
            app.render_settings_viewport_root(ctx);
        });
        read_test_settings_viewport_metrics(&vp_ctx)
    };

    let _ = run_vp_520(&mut app, Vec::new());
    let m_settled = run_vp_520(&mut app, Vec::new());
    assert_eq!(app.config.saved_settings_size[0], 520.0);
    let baseline_card_w = m_settled.card_rects[0].width();
    assert!(
        m_settled.card_rects[0].max.x <= 520.0 - 13.5,
        "Appearance card overflowed 520.0 px Settings window: {:?}",
        m_settled.card_rects[0]
    );
    assert!(
        m_settled.font_family_combo_rect.width() >= 160.0,
        "Expected settings_font_family combo width ~165.0, got {:?}",
        m_settled.font_family_combo_rect
    );

    // Click open `"settings_font_family"` inside the 520.0 px Settings viewport
    let combo_center = m_settled.font_family_combo_rect.center();
    for pressed in [true, false] {
        let _ = run_vp_520(
            &mut app,
            vec![
                egui::Event::PointerMoved(combo_center),
                egui::Event::PointerButton {
                    pos: combo_center,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
    }
    let m_open_ja = run_vp_520(&mut app, Vec::new());
    assert_eq!(app.config.saved_settings_size[0], 520.0);
    assert_eq!((m_open_ja.card_rects[0].width() - baseline_card_w).abs(), 0.0);
    assert_eq!(
        m_open_ja.font_family_popup_keys,
        vec![
            "auto".to_string(),
            "Segoe UI".to_string(),
            "游ゴシック Medium".to_string(),
        ],
        "settings_font_family must list \"auto\" first followed only by disk-installed FONT_CANDIDATES"
    );

    // Switch language to English while at 520.0 px Settings width and verify 0.0 px width drift
    app.apply_app_language_change(UiLocale::En);
    app.sync_fonts_and_visuals(&vp_ctx);
    let m_en = run_vp_520(&mut app, Vec::new());
    assert_eq!(
        app.applied_font_key,
        Some((AUTO_FONT_FAMILY.to_string(), true, UiLocale::En))
    );
    assert_eq!(app.config.saved_settings_size[0], 520.0);
    assert_eq!((m_en.card_rects[0].width() - baseline_card_w).abs(), 0.0);

    // Also verify embedded `egui::Window` Settings fallback keeps constant width across frames
    let embed_screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(960.0, 760.0));
    let win_ctx = egui::Context::default();
    win_ctx.options_mut(|o| o.warn_on_id_clash = true);
    app.applied_font_key = None;
    app.applied_theme_key = None;
    app.sync_fonts_and_visuals(&win_ctx);
    let mut embed_widths = Vec::new();
    for _ in 0..4 {
        let _ = win_ctx.run(
            egui::RawInput {
                screen_rect: Some(embed_screen),
                ..Default::default()
            },
            |ctx| {
                app.render_settings_modal(ctx);
            },
        );
        let win_rect = win_ctx
            .memory(|m| m.area_rect(Id::new(SETTINGS_MODAL_WINDOW_ID)))
            .expect("Expected Settings window rect");
        embed_widths.push(win_rect.width());
    }
    assert!(
        embed_widths[2] >= 520.0 && (embed_widths[3] - embed_widths[2]).abs() == 0.0,
        "Expected constant embedded Settings window width >= 520.0 px, got {embed_widths:?}"
    );
}

#[test]
fn zh_hans_and_ko_ui_layout_at_520px_and_language_switch_sync() {
    use crate::ocr::manifest::builtin_ppocr_v6_small_entry;
    use crate::ocr::storage::{InstalledFileRecord, InstalledModelConfig, InstalledOcrModel};
    use crate::tray::{HotkeyFailReason, TrayEvent, TraySharedSnapshot};
    use super::settings_modal::SETTINGS_MODAL_WINDOW_ID;
    use std::sync::atomic::AtomicU64;

    static ZH_KO_LAYOUT_COUNTER: AtomicU64 = AtomicU64::new(0);
    let test_id = ZH_KO_LAYOUT_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp_dir = std::env::temp_dir().join(format!(
        "azure_translator_tool_zh_ko_layout_520_{}_{}",
        std::process::id(),
        test_id
    ));
    let _ = fs::remove_dir_all(&temp_dir);
    fs::create_dir_all(&temp_dir).unwrap();
    struct CleanupDir(PathBuf);
    impl Drop for CleanupDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = CleanupDir(temp_dir.clone());

    let store = ConfigStore::with_dir(temp_dir.clone()).unwrap();
    let ctx = egui::Context::default();
    ctx.options_mut(|o| o.warn_on_id_clash = true);
    let cred_store: Arc<dyn CredentialStore> =
        Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));

    let mut app = TranslatorApp::new(
        &ctx,
        AppConfig {
            app_language: UiLocale::Ja,
            split_orientation: SplitOrientation::TopBottom,
            history_retain_mode: true,
            ocr_only_mode: true,
            font_size: 22.0,
            toggle_window_hotkey: HotkeyBinding {
                enabled: true,
                ctrl: true,
                alt: true,
                shift: false,
                win: false,
                vk: Some(0x54),
            },
            ocr_capture_hotkey: HotkeyBinding {
                enabled: true,
                ctrl: true,
                alt: false,
                shift: true,
                win: false,
                vk: Some(0x4F),
            },
            active_ocr_model_id: "ppocr-v6-small".to_string(),
            ..AppConfig::default()
        },
        Some(store.clone()),
        None,
        cred_store,
        None,
        None,
    );
    app.installed_ocr_models.push(InstalledOcrModel {
        model_dir: temp_dir.join("models").join("ppocr-v6-small"),
        config: InstalledModelConfig::from_catalog_entry(
            &builtin_ppocr_v6_small_entry(),
            Vec::<InstalledFileRecord>::new(),
        ),
        total_bytes: 31_251_000,
    });

    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        app.apply_ocr_inference_result(
            ctx,
            OcrSourceKind::TrayMenu,
            Ok("CJK & Hangul OCR sample".to_string()),
        );
    });
    app.handle_tray_event(
        &ctx,
        TrayEvent::HotkeyStatusUpdated {
            toggle_status: HotkeyRegStatus::Failed(HotkeyFailReason::AlreadyInUse),
            ocr_status: HotkeyRegStatus::Failed(HotkeyFailReason::Win32Error(1409)),
        },
    );
    app.input_text = "Sample text for 520px header fit.".to_string();

    let mut frame = eframe::Frame::_new_kittest();
    let min_main_rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(MIN_WINDOW_WIDTH, 360.0));
    let min_settings_rect = Rect::from_min_size(
        Pos2::ZERO,
        egui::vec2(SETTINGS_MIN_WINDOW_WIDTH, 760.0),
    );

    for (
        locale,
        expected_code,
        expected_switched_status,
        expected_ocr_src_badge,
        expected_hotkey_in_use,
        expected_hotkey_win32,
        expected_tray_hide,
    ) in [
        (
            UiLocale::ZhHans,
            "zh-Hans",
            "已将显示语言切换为简体中文。",
            "[托盘菜单]",
            "▲ 已被其他程序占用，无法注册",
            "▲ 注册失败 (Win32 error 1409)",
            "隐藏到托盘",
        ),
        (
            UiLocale::Ko,
            "ko",
            "표시 언어를 한국어로 전환했습니다.",
            "[트레이 메뉴]",
            "▲ 다른 앱에서 사용 중이므로 등록할 수 없음",
            "▲ 등록 실패 (Win32 error 1409)",
            "트레이로 숨기기",
        ),
    ] {
        // Pre-seed colliding `fallback_target_lang` to verify sanitization resets it to `"en"`.
        app.config.fallback_target_lang = expected_code.to_string();
        app.apply_app_language_change(locale);

        assert_eq!(app.config.app_language, locale);
        assert_eq!(app.config.ui_language, expected_code);
        assert_eq!(app.config.fallback_target_lang, "en");
        assert_eq!(app.source_lang, "auto");
        assert_eq!(app.target_lang, expected_code);
        assert_eq!(app.status_message, expected_switched_status);

        let persisted = store.load().unwrap();
        assert_eq!(persisted.app_language, locale);
        assert_eq!(persisted.ui_language, expected_code);
        assert_eq!(persisted.fallback_target_lang, "en");

        let snap = TraySharedSnapshot::from_config(&app.config);
        assert_eq!(snap.app_language, locale);
        assert_eq!(
            i18n::tray_toggle_visibility_label(true, snap.app_language),
            expected_tray_hide
        );

        // 1. Render 520.0 px main window across multiple frames: verify `applied_font_key` updates,
        //    live `OcrSourceKind` relocalization, single-row non-overlapping Input header at 22px font,
        //    exact 58.0x26.0 copy-all badge, and zero width creep.
        let mut main_texts = Vec::new();
        for pass in 0..4 {
            let out = ctx.run(
                egui::RawInput {
                    screen_rect: Some(min_main_rect),
                    ..Default::default()
                },
                |ctx| {
                    eframe::App::update(&mut app, ctx, &mut frame);
                },
            );
            if pass == 3 {
                collect_painted_texts(&out.shapes, &mut main_texts);
            }
        }
        assert_eq!(
            app.applied_font_key,
            Some((AUTO_FONT_FAMILY.to_string(), true, locale))
        );
        assert!(
            main_texts.iter().any(|t| t == expected_ocr_src_badge),
            "Expected {expected_ocr_src_badge} in rendered main window for {locale:?}, got {main_texts:?}"
        );

        let im: TestInputPaneMetrics = ctx
            .data(|d| d.get_temp(Id::new("test_input_pane_metrics")))
            .unwrap();
        let input_ordered = [
            ("input_label", im.input_label_rect),
            ("char_count", im.char_count_rect),
            ("ocr_only_pill", im.ocr_only_pill_rect),
            ("play_btn", im.play_btn_rect),
            ("enter_toggle", im.enter_toggle_rect),
            ("ocr_model_combo", im.ocr_model_combo_rect),
            ("ocr_viewfinder", im.ocr_viewfinder_rect),
            ("trash_clear", im.trash_clear_rect),
        ];
        let ref_cy = im.ocr_viewfinder_rect.center().y;
        for (name, r) in input_ordered {
            assert!(
                r.min.x >= 0.0 && r.max.x <= MIN_WINDOW_WIDTH,
                "{locale:?} Input header widget {name} ({r:?}) overflowed 520px viewport"
            );
            assert!(
                (r.center().y - ref_cy).abs() < 1.5,
                "{locale:?} Input header widget {name} ({r:?}) wrapped off single row"
            );
        }
        for pair in input_ordered.windows(2) {
            assert!(
                pair[0].1.max.x <= pair[1].1.min.x + 0.5,
                "{locale:?} Input header widgets {} ({:?}) and {} ({:?}) overlapped at 520px",
                pair[0].0,
                pair[0].1,
                pair[1].0,
                pair[1].1
            );
        }

        let rp = read_test_result_pane_metrics(&ctx);
        assert!(rp.has_middle_language_bar);
        assert!(
            (rp.copy_all_rect.width() - 58.0).abs() < 1e-3
                && (rp.copy_all_rect.height() - 26.0).abs() < 1e-3,
            "{locale:?} 2-char output copy badge must preserve 58.0x26.0 footprint: {:?}",
            rp.copy_all_rect
        );
        assert!(
            rp.middle_source_combo_rect.width() >= 130.0
                && rp.middle_target_combo_rect.width() >= 130.0,
            "{locale:?} TopBottom middle dropdowns must stay >= 130.0px at 520px: {:?} / {:?}",
            rp.middle_source_combo_rect,
            rp.middle_target_combo_rect
        );

        // 2. Render all 4 tabs of the 520.0 px Settings window across multiple frames:
        //    verify zero horizontal width creep, non-overlapping 4-tab strip, 7-card col2 alignment,
        //    and live `HotkeyFailReason` relocalization on Tab 1.
        let vp_ctx = egui::Context::default();
        vp_ctx.options_mut(|o| o.warn_on_id_clash = true);
        app.open_settings_modal(Some(SettingsTab::AppearanceTray));
        app.pending_focus_settings_viewport = false;
        app.applied_font_key = None;
        app.applied_theme_key = None;
        app.sync_fonts_and_visuals(&vp_ctx);
        vp_ctx.all_styles_mut(|s| s.animation_time = 0.0);

        let mut all_col2_x = Vec::new();
        for tab in SettingsTab::ALL {
            app.active_settings_tab = tab;
            let mut baseline_card_widths: Option<Vec<f32>> = None;
            let mut tab_texts = Vec::new();

            for frame_idx in 0..6 {
                let mut raw = egui::RawInput {
                    screen_rect: Some(min_settings_rect),
                    ..Default::default()
                };
                let vp_info = raw.viewports.entry(egui::ViewportId::ROOT).or_default();
                vp_info.inner_rect = Some(min_settings_rect);
                vp_info.minimized = Some(false);

                let out = vp_ctx.run(raw, |ctx| {
                    app.render_settings_viewport_root(ctx);
                });
                if frame_idx == 5 {
                    collect_painted_texts(&out.shapes, &mut tab_texts);
                }

                let m = read_test_settings_viewport_metrics(&vp_ctx);
                assert_eq!(app.config.saved_settings_size[0], 520.0);
                assert_eq!(m.tab_rects.len(), 4);
                assert!(
                    m.tab_rects[3].right() <= 520.0 + 0.5,
                    "Rightmost Settings tab overflowed 520px in {locale:?}: {:?}",
                    m.tab_rects
                );
                for i in 0..3 {
                    assert!(m.tab_rects[i].right() + 5.5 <= m.tab_rects[i + 1].left());
                }
                for cr in &m.card_rects {
                    assert!(
                        cr.max.x <= 520.0 - 13.5,
                        "Card overflowed 520px Settings window in {locale:?} on {tab:?}: {cr:?}"
                    );
                }

                let cur_widths: Vec<f32> = m.card_rects.iter().map(|r| r.width()).collect();
                if frame_idx == 2 {
                    baseline_card_widths = Some(cur_widths);
                } else if frame_idx >= 3 {
                    assert_eq!(
                        &cur_widths,
                        baseline_card_widths.as_ref().unwrap(),
                        "Settings card width drifted at 520px on frame {frame_idx} for {locale:?} {tab:?}"
                    );
                }

                if frame_idx == 5 {
                    all_col2_x.extend_from_slice(&m.col2_left_x);
                }
            }

            if tab == SettingsTab::AppearanceTray {
                assert!(
                    tab_texts.iter().any(|t| t == expected_hotkey_in_use),
                    "Missing localized AlreadyInUse badge in {locale:?}: {tab_texts:?}"
                );
                assert!(
                    tab_texts.iter().any(|t| t == expected_hotkey_win32),
                    "Missing localized Win32Error(1409) badge in {locale:?}: {tab_texts:?}"
                );
            }
        }

        assert_eq!(all_col2_x.len(), 7);
        for &x in &all_col2_x[1..] {
            assert!(
                (all_col2_x[0] - x).abs() < 1.0,
                "Settings column 2 misaligned at 520px in {locale:?}: {all_col2_x:?}"
            );
        }

        // Also verify embedded `egui::Window` Settings mode exhibits 0.0 px width creep across frames.
        let win_ctx = egui::Context::default();
        win_ctx.options_mut(|o| o.warn_on_id_clash = true);
        app.applied_font_key = None;
        app.applied_theme_key = None;
        app.sync_fonts_and_visuals(&win_ctx);
        win_ctx.all_styles_mut(|s| s.animation_time = 0.0);
        let embed_rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(960.0, 760.0));
        let mut win_widths = [0.0_f32; 6];
        for slot in &mut win_widths {
            let _ = win_ctx.run(
                egui::RawInput {
                    screen_rect: Some(embed_rect),
                    ..Default::default()
                },
                |ctx| {
                    app.render_settings_modal(ctx);
                },
            );
            *slot = win_ctx
                .memory(|m| m.area_rect(Id::new(SETTINGS_MODAL_WINDOW_ID)))
                .unwrap()
                .width();
        }
        for &w in &win_widths[3..] {
            assert_eq!(
                (w - win_widths[2]).abs(),
                0.0,
                "Embedded Settings window width drifted in {locale:?}: {win_widths:?}"
            );
        }

        app.close_settings_modal();
    }
}

#[test]
fn ru_and_de_long_text_layout_stress_at_520px_and_language_switch_sync() {
    use super::settings_modal::SETTINGS_MODAL_WINDOW_ID;
    use crate::ocr::manifest::builtin_ppocr_v6_small_entry;
    use crate::ocr::storage::{InstalledFileRecord, InstalledModelConfig, InstalledOcrModel};
    use crate::tray::{HotkeyFailReason, TrayEvent, TraySharedSnapshot};
    use std::sync::atomic::AtomicU64;

    static RU_DE_LAYOUT_COUNTER: AtomicU64 = AtomicU64::new(0);
    let test_id = RU_DE_LAYOUT_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp_dir = std::env::temp_dir().join(format!(
        "azure_translator_tool_ru_de_layout_520_{}_{}",
        std::process::id(),
        test_id
    ));
    let _ = fs::remove_dir_all(&temp_dir);
    fs::create_dir_all(&temp_dir).unwrap();
    struct CleanupDir(PathBuf);
    impl Drop for CleanupDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = CleanupDir(temp_dir.clone());

    let store = ConfigStore::with_dir(temp_dir.clone()).unwrap();
    let ctx = egui::Context::default();
    ctx.options_mut(|o| o.warn_on_id_clash = true);
    let cred_store: Arc<dyn CredentialStore> =
        Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));

    let mut app = TranslatorApp::new(
        &ctx,
        AppConfig {
            app_language: UiLocale::Ja,
            split_orientation: SplitOrientation::TopBottom,
            history_retain_mode: true,
            ocr_only_mode: true,
            font_size: 22.0,
            toggle_window_hotkey: HotkeyBinding {
                enabled: true,
                ctrl: true,
                alt: true,
                shift: false,
                win: false,
                vk: Some(0x54),
            },
            ocr_capture_hotkey: HotkeyBinding {
                enabled: true,
                ctrl: true,
                alt: true,
                shift: true,
                win: false,
                vk: Some(0x22), // Ctrl + Alt + Shift + PageDown -> dynamically expands > 148.0 up to <= 190.0 px
            },
            active_ocr_model_id: "ppocr-v6-small".to_string(),
            ..AppConfig::default()
        },
        Some(store.clone()),
        None,
        cred_store,
        None,
        None,
    );
    app.installed_ocr_models.push(InstalledOcrModel {
        model_dir: temp_dir.join("models").join("ppocr-v6-small"),
        config: InstalledModelConfig::from_catalog_entry(
            &builtin_ppocr_v6_small_entry(),
            Vec::<InstalledFileRecord>::new(),
        ),
        total_bytes: 31_251_000,
    });

    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        app.apply_ocr_inference_result(
            ctx,
            OcrSourceKind::TrayMenu,
            Ok("Cyrillic & German long-text 520px stress sample.".to_string()),
        );
    });
    app.handle_tray_event(
        &ctx,
        TrayEvent::HotkeyStatusUpdated {
            toggle_status: HotkeyRegStatus::Failed(HotkeyFailReason::AlreadyInUse),
            ocr_status: HotkeyRegStatus::Failed(HotkeyFailReason::Win32Error(1409)),
        },
    );
    app.input_text =
        "Проверка длинного текста и немецких составных слов на ширине 520 пикселей.".to_string();

    let mut frame = eframe::Frame::_new_kittest();
    let min_main_rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(MIN_WINDOW_WIDTH, 360.0));
    let min_settings_rect = Rect::from_min_size(
        Pos2::ZERO,
        egui::vec2(SETTINGS_MIN_WINDOW_WIDTH, 760.0),
    );

    for (locale, expected_code, expected_ocr_src_badge, expected_recording_btn) in [
        (UiLocale::Ru, "ru", "[Меню трея]", "Нажмите... (Esc)"),
        (UiLocale::De, "de", "[Tray-Menü]", "Drücken... (Esc)"),
    ] {
        assert_eq!(locale.primary_font_script(), LocaleFontScript::LatinCyrillic);
        assert_eq!(
            i18n::hotkey_recording_prompt(locale),
            expected_recording_btn
        );

        // 1. Verify `apply_app_language_change` synchronizes `ui_language`, heals colliding
        //    `fallback_target_lang` to `"en"`, refreshes `applied_font_key`, and relocalizes
        //    `OcrSourceKind`, `HotkeyFailReason`, and `TraySharedSnapshot` live.
        app.config.fallback_target_lang = expected_code.to_string();
        app.apply_app_language_change(locale);

        assert_eq!(app.config.app_language, locale);
        assert_eq!(app.config.ui_language, expected_code);
        assert_eq!(app.config.fallback_target_lang, "en");
        assert_eq!(app.source_lang, "auto");
        assert_eq!(app.target_lang, expected_code);
        assert_eq!(
            app.status_message,
            i18n::status_app_language_switched(locale)
        );

        let persisted = store.load().unwrap();
        assert_eq!(persisted.app_language, locale);
        assert_eq!(persisted.ui_language, expected_code);
        assert_eq!(persisted.fallback_target_lang, "en");

        let snap = TraySharedSnapshot::from_config(&app.config);
        assert_eq!(snap.app_language, locale);
        let expected_tray_hide = i18n::tray_toggle_visibility_label(true, locale);
        assert!(!expected_tray_hide.is_empty());
        assert_eq!(
            i18n::tray_toggle_visibility_label(true, snap.app_language),
            expected_tray_hide
        );
        let expected_hotkey_in_use =
            format!("▲ {}", HotkeyFailReason::AlreadyInUse.message(locale));
        let expected_hotkey_win32 =
            format!("▲ {}", HotkeyFailReason::Win32Error(1409).message(locale));
        assert!(expected_hotkey_win32.contains("1409"));

        // 2a. Main window at 520.0 px (`TopBottom` split orientation, `ocr_only_mode = true`,
        //     non-empty input/result cards, 22px font): single-row non-overlapping Input header,
        //     58.0x26.0 copy-all badge, middle dropdowns >= 130.0 px, zero horizontal overflow.
        app.config.split_orientation = SplitOrientation::TopBottom;
        let mut main_tb_texts = Vec::new();
        for pass in 0..4 {
            let out = ctx.run(
                egui::RawInput {
                    screen_rect: Some(min_main_rect),
                    ..Default::default()
                },
                |ctx| {
                    eframe::App::update(&mut app, ctx, &mut frame);
                },
            );
            if pass == 3 {
                collect_painted_texts(&out.shapes, &mut main_tb_texts);
            }
        }
        assert_eq!(
            app.applied_font_key,
            Some((AUTO_FONT_FAMILY.to_string(), true, locale))
        );
        assert!(
            main_tb_texts.iter().any(|t| t == expected_ocr_src_badge),
            "Expected {expected_ocr_src_badge} in rendered main window for {locale:?}, got {main_tb_texts:?}"
        );

        let tb_toolbar = app.last_toolbar_metrics;
        assert!(
            tb_toolbar.row_rect.min.x >= 0.0
                && tb_toolbar.row_rect.max.x <= MIN_WINDOW_WIDTH + 0.5
                && tb_toolbar.settings_gear_rect.max.x <= MIN_WINDOW_WIDTH + 0.5,
            "{locale:?} TopBottom toolbar overflowed 520px: {tb_toolbar:?}"
        );

        let im_tb: TestInputPaneMetrics = ctx
            .data(|d| d.get_temp(Id::new("test_input_pane_metrics")))
            .unwrap();
        let input_ordered = [
            ("input_label", im_tb.input_label_rect),
            ("char_count", im_tb.char_count_rect),
            ("ocr_only_pill", im_tb.ocr_only_pill_rect),
            ("play_btn", im_tb.play_btn_rect),
            ("enter_toggle", im_tb.enter_toggle_rect),
            ("ocr_model_combo", im_tb.ocr_model_combo_rect),
            ("ocr_viewfinder", im_tb.ocr_viewfinder_rect),
            ("trash_clear", im_tb.trash_clear_rect),
        ];
        let ref_cy = im_tb.ocr_viewfinder_rect.center().y;
        for (name, r) in input_ordered {
            assert!(
                r.min.x >= 0.0 && r.max.x <= MIN_WINDOW_WIDTH + 0.5,
                "{locale:?} TopBottom Input header widget {name} ({r:?}) overflowed 520px viewport"
            );
            assert!(
                (r.center().y - ref_cy).abs() < 1.5,
                "{locale:?} TopBottom Input header widget {name} ({r:?}) wrapped off single row"
            );
        }
        for pair in input_ordered.windows(2) {
            assert!(
                pair[0].1.max.x <= pair[1].1.min.x + 0.5,
                "{locale:?} TopBottom Input header widgets {} ({:?}) and {} ({:?}) overlapped at 520px",
                pair[0].0,
                pair[0].1,
                pair[1].0,
                pair[1].1
            );
        }

        let rp_tb = read_test_result_pane_metrics(&ctx);
        assert!(rp_tb.has_middle_language_bar);
        assert!(
            (rp_tb.copy_all_rect.width() - 58.0).abs() < 1e-3
                && (rp_tb.copy_all_rect.height() - 26.0).abs() < 1e-3
                && rp_tb.copy_all_rect.max.x <= MIN_WINDOW_WIDTH + 0.5,
            "{locale:?} TopBottom output copy badge must preserve 58.0x26.0 within 520px: {:?}",
            rp_tb.copy_all_rect
        );
        assert!(
            rp_tb.middle_source_combo_rect.width() >= 130.0
                && rp_tb.middle_target_combo_rect.width() >= 130.0
                && rp_tb.middle_target_combo_rect.max.x <= rp_tb.copy_all_rect.min.x + 0.5,
            "{locale:?} TopBottom middle dropdowns must stay >= 130.0px without overlapping copy badge at 520px: {:?} / {:?}",
            rp_tb.middle_source_combo_rect,
            rp_tb.middle_target_combo_rect
        );

        // 2b. Main window at 520.0 px (`LeftRight` split orientation, `ocr_only_mode = true`,
        //     non-empty input/result cards): verify top toolbar language dropdowns and both panes
        //     stay strictly within 520.0 px without horizontal overflow.
        app.config.split_orientation = SplitOrientation::LeftRight;
        for _ in 0..4 {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(min_main_rect),
                    ..Default::default()
                },
                |ctx| {
                    eframe::App::update(&mut app, ctx, &mut frame);
                },
            );
        }
        let lr_toolbar = app.last_toolbar_metrics;
        assert!(lr_toolbar.has_language_pair);
        assert!(
            lr_toolbar.source_combo_rect.min.x >= lr_toolbar.left_cluster_right_x - 0.5
                && lr_toolbar.source_combo_rect.max.x <= lr_toolbar.swap_btn_rect.min.x + 0.5
                && lr_toolbar.swap_btn_rect.max.x <= lr_toolbar.target_combo_rect.min.x + 0.5
                && lr_toolbar.target_combo_rect.max.x <= lr_toolbar.right_cluster_left_x + 0.5
                && lr_toolbar.settings_gear_rect.max.x <= MIN_WINDOW_WIDTH + 0.5,
            "{locale:?} LeftRight toolbar controls overlapped or overflowed 520px: {lr_toolbar:?}"
        );
        let im_lr: TestInputPaneMetrics = ctx
            .data(|d| d.get_temp(Id::new("test_input_pane_metrics")))
            .unwrap();
        assert!(
            im_lr.input_label_rect.min.x >= 0.0
                && im_lr.trash_clear_rect.max.x <= MIN_WINDOW_WIDTH + 0.5,
            "{locale:?} LeftRight Input pane overflowed 520px: {im_lr:?}"
        );
        let rp_lr = read_test_result_pane_metrics(&ctx);
        assert!(!rp_lr.has_middle_language_bar);
        assert!(
            rp_lr.copy_all_rect.min.x >= 0.0
                && rp_lr.copy_all_rect.max.x <= MIN_WINDOW_WIDTH + 0.5,
            "{locale:?} LeftRight Result pane copy badge overflowed 520px: {:?}",
            rp_lr.copy_all_rect
        );
        app.config.split_orientation = SplitOrientation::TopBottom;

        // 3. Render all 4 tabs of the 520.0 px Settings window across 10 consecutive frames
        //    and multiple DPI scales (1.0, 1.25, 1.5, 2.0), including active hotkey recording mode
        //    ("Нажмите... (Esc)" / "Drücken... (Esc)"), verifying zero horizontal window width creep
        //    (<= 520.0 + 0.5 px) and dynamic hotkey button width clamped to 148.0..=190.0 px.
        app.ocr_manifest_fetch_in_flight = false;
        app.active_ocr_download = None;
        app.active_conn_test_id = None;

        for ppp in [1.0_f32, 1.25, 1.5, 2.0] {
            let mut all_col2_x = Vec::new();
            for tab in SettingsTab::ALL {
                let vp_ctx = egui::Context::default();
                vp_ctx.options_mut(|o| o.warn_on_id_clash = true);
                app.open_settings_modal(Some(tab));
                app.pending_focus_settings_viewport = false;
                app.recording_hotkey = if tab == SettingsTab::AppearanceTray {
                    Some(HotkeySlot::ToggleWindow)
                } else {
                    None
                };
                app.applied_font_key = None;
                app.applied_theme_key = None;
                app.sync_fonts_and_visuals(&vp_ctx);
                vp_ctx.all_styles_mut(|s| s.animation_time = 0.0);

                let mut baseline_card_rects: Option<Vec<Rect>> = None;
                let mut tab_texts = Vec::new();

                for frame_idx in 0..10 {
                    let mut raw = egui::RawInput {
                        screen_rect: Some(min_settings_rect),
                        ..Default::default()
                    };
                    let vp_info = raw.viewports.entry(egui::ViewportId::ROOT).or_default();
                    vp_info.native_pixels_per_point = Some(ppp);
                    vp_info.inner_rect = Some(min_settings_rect);
                    vp_info.minimized = Some(false);

                    let out = vp_ctx.run(raw, |ctx| {
                        app.render_settings_viewport_root(ctx);
                    });
                    if frame_idx == 9 {
                        collect_painted_texts(&out.shapes, &mut tab_texts);
                    }

                    let m = read_test_settings_viewport_metrics(&vp_ctx);
                    assert!(
                        app.config.saved_settings_size[0] <= 520.0 + 0.5
                            && (app.config.saved_settings_size[0] - 520.0).abs() < 1e-3,
                        "Settings saved width crept at 520px (locale={locale:?}, ppp={ppp}, tab={tab:?}): {:?}",
                        app.config.saved_settings_size
                    );
                    assert_eq!(m.tab_rects.len(), 4);
                    assert!(
                        m.tab_rects[3].right() <= 520.0 + 0.5,
                        "Rightmost Settings tab overflowed 520px (locale={locale:?}, ppp={ppp}): {:?}",
                        m.tab_rects
                    );
                    for i in 0..3 {
                        assert!(
                            m.tab_rects[i].right() + 5.0 <= m.tab_rects[i + 1].left(),
                            "Settings tabs overlapped at 520px (locale={locale:?}, ppp={ppp}): {:?}",
                            m.tab_rects
                        );
                    }
                    for cr in &m.card_rects {
                        assert!(
                            cr.max.x <= 520.0 - 13.5,
                            "Card overflowed 520px Settings window (locale={locale:?}, ppp={ppp}, tab={tab:?}): {cr:?}"
                        );
                    }

                    if tab == SettingsTab::AppearanceTray {
                        assert_eq!(m.hotkey_btn_rects.len(), 2);
                        for (slot_idx, btn_rect) in m.hotkey_btn_rects.iter().enumerate() {
                            assert!(
                                btn_rect.width() >= 148.0 - 0.5
                                    && btn_rect.width() <= 190.0 + 0.5
                                    && btn_rect.height() >= 25.5
                                    && btn_rect.height() <= 28.0
                                    && btn_rect.max.x <= m.card_rects[1].max.x - 15.0,
                                "Hotkey capture button {slot_idx} out of 148..=190px or overflowed card (locale={locale:?}, ppp={ppp}): {btn_rect:?}"
                            );
                        }
                        assert!(
                            m.hotkey_btn_rects[1].width() > 148.0,
                            "Expected long hotkey label on slot 1 to expand dynamically above 148.0px (clamped <= 190.0px), got {:?}",
                            m.hotkey_btn_rects[1]
                        );
                    }

                    if tab == SettingsTab::TranslationLanguage && frame_idx >= 3 {
                        assert!(
                            m.priority_list_frame_rect.min.x >= m.card_rects[0].min.x
                                && m.available_list_frame_rect.max.x <= m.card_rects[0].max.x
                                && m.add_lang_btn_rect.width() <= m.center_actions_col_rect.width() + 0.5
                                && m.remove_lang_btn_rect.width() <= m.center_actions_col_rect.width() + 0.5,
                            "Tab 2 dual-list overflowed 520px card (locale={locale:?}, ppp={ppp}): prio={:?}, center={:?}, avail={:?}",
                            m.priority_list_frame_rect,
                            m.center_actions_col_rect,
                            m.available_list_frame_rect
                        );
                    }

                    if tab == SettingsTab::Ocr && frame_idx >= 3 {
                        assert!(
                            m.ocr_catalog_check_btn_rect.max.x <= m.card_rects[0].max.x - 15.0,
                            "Tab 3 catalog check button overflowed 520px card (locale={locale:?}, ppp={ppp}): {:?}",
                            m.ocr_catalog_check_btn_rect
                        );
                    }

                    if tab == SettingsTab::ApiQuota && frame_idx >= 3 {
                        assert!(
                            m.api_toggle_btn_rect.max.x <= m.card_rects[0].max.x - 15.0
                                && (m.api_toggle_btn_rect.max.x - m.endpoint_rect.max.x).abs()
                                    <= 1.5,
                            "Tab 4 API toggle button misaligned or overflowed 520px card (locale={locale:?}, ppp={ppp}): toggle={:?}, endpoint={:?}",
                            m.api_toggle_btn_rect,
                            m.endpoint_rect
                        );
                    }

                    if frame_idx == 2 {
                        baseline_card_rects = Some(m.card_rects.clone());
                    } else if frame_idx >= 3 {
                        let base = baseline_card_rects.as_ref().unwrap();
                        assert_eq!(m.card_rects.len(), base.len());
                        for (c_rect, b_rect) in m.card_rects.iter().zip(base.iter()) {
                            assert_eq!(
                                (c_rect.min.x - b_rect.min.x).abs()
                                    + (c_rect.width() - b_rect.width()).abs(),
                                0.0,
                                "Settings card horizontal width crept on frame {frame_idx} (locale={locale:?}, ppp={ppp}, tab={tab:?}): {b_rect:?} -> {c_rect:?}"
                            );
                        }
                    }

                    if frame_idx == 9 {
                        all_col2_x.extend_from_slice(&m.col2_left_x);
                    }
                }

                if tab == SettingsTab::AppearanceTray {
                    assert!(
                        tab_texts.iter().any(|t| t == expected_recording_btn),
                        "Missing active recording prompt {expected_recording_btn:?} in {locale:?} (ppp={ppp}): {tab_texts:?}"
                    );
                    assert!(
                        tab_texts.iter().any(|t| t == &expected_hotkey_in_use),
                        "Missing localized AlreadyInUse badge in {locale:?} (ppp={ppp}): {tab_texts:?}"
                    );
                    assert!(
                        tab_texts.iter().any(|t| t == &expected_hotkey_win32),
                        "Missing localized Win32Error(1409) badge in {locale:?} (ppp={ppp}): {tab_texts:?}"
                    );
                }
            }

            assert_eq!(all_col2_x.len(), 7);
            for &x in &all_col2_x[1..] {
                assert!(
                    (all_col2_x[0] - x).abs() < 1.0,
                    "Settings column 2 misaligned at 520px (locale={locale:?}, ppp={ppp}): {all_col2_x:?}"
                );
            }
        }

        app.recording_hotkey = None;

        // Also verify embedded `egui::Window` Settings mode exhibits 0.0 px width creep across 10 frames.
        let win_ctx = egui::Context::default();
        win_ctx.options_mut(|o| o.warn_on_id_clash = true);
        app.applied_font_key = None;
        app.applied_theme_key = None;
        app.sync_fonts_and_visuals(&win_ctx);
        win_ctx.all_styles_mut(|s| s.animation_time = 0.0);
        let embed_rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(960.0, 760.0));
        let mut win_widths = [0.0_f32; 10];
        for slot in &mut win_widths {
            let _ = win_ctx.run(
                egui::RawInput {
                    screen_rect: Some(embed_rect),
                    ..Default::default()
                },
                |ctx| {
                    app.render_settings_modal(ctx);
                },
            );
            *slot = win_ctx
                .memory(|m| m.area_rect(Id::new(SETTINGS_MODAL_WINDOW_ID)))
                .unwrap()
                .width();
        }
        for &w in &win_widths[3..] {
            assert_eq!(
                (w - win_widths[2]).abs(),
                0.0,
                "Embedded Settings window width drifted in {locale:?}: {win_widths:?}"
            );
        }

        app.close_settings_modal();
    }
}

#[test]
fn es_pt_br_and_fr_layout_at_520px_startup_self_heal_parity_and_language_switch_sync() {
    use super::settings_modal::SETTINGS_MODAL_WINDOW_ID;
    use crate::ocr::manifest::builtin_ppocr_v6_small_entry;
    use crate::ocr::storage::{InstalledFileRecord, InstalledModelConfig, InstalledOcrModel};
    use crate::tray::{HotkeyFailReason, TrayEvent, TraySharedSnapshot};
    use std::sync::atomic::AtomicU64;

    static ES_PT_FR_LAYOUT_COUNTER: AtomicU64 = AtomicU64::new(0);
    let test_id = ES_PT_FR_LAYOUT_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp_dir = std::env::temp_dir().join(format!(
        "azure_translator_tool_es_pt_fr_layout_520_{}_{}",
        std::process::id(),
        test_id
    ));
    let _ = fs::remove_dir_all(&temp_dir);
    fs::create_dir_all(&temp_dir).unwrap();
    struct CleanupDir(PathBuf);
    impl Drop for CleanupDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = CleanupDir(temp_dir.clone());

    let store = ConfigStore::with_dir(temp_dir.clone()).unwrap();
    let ctx = egui::Context::default();
    ctx.options_mut(|o| o.warn_on_id_clash = true);
    let cred_store: Arc<dyn CredentialStore> =
        Arc::new(crate::credentials::InMemoryCredStore::with_key("dummy-key"));

    // 0. Canonical `"pt"` code alignment & startup self-heal parity check:
    //    Reloading `TranslatorApp::new` with saved `app_language = UiLocale::PtBr` (`"pt"`, or `"pt-BR"`)
    //    and `ui_language = "pt"` MUST satisfy `needs_base_lang_heal == false` and boot cleanly
    //    with zero false-positive desync self-heal rewrite of `config.json` on disk.
    for raw_pt_app_lang in ["pt", "pt-BR"] {
        let sentinel_pt_json = format!(
            "{{\n  \"app_language\": \"{raw_pt_app_lang}\",\n  \"ui_language\": \"pt\",\n  \"target_lang\": \"pt\"\n}}"
        );
        fs::write(store.config_path(), &sentinel_pt_json).unwrap();
        let loaded_pt = store.load().unwrap();
        assert_eq!(loaded_pt.app_language, UiLocale::PtBr);
        assert_eq!(loaded_pt.app_language.code(), "pt");
        assert_eq!(loaded_pt.ui_language, "pt");

        let booted_pt = TranslatorApp::new(
            &ctx,
            loaded_pt,
            Some(store.clone()),
            None,
            Arc::clone(&cred_store),
            None,
            None,
        );
        assert_eq!(booted_pt.config.app_language, UiLocale::PtBr);
        assert_eq!(booted_pt.config.ui_language, "pt");
        assert_eq!(booted_pt.target_lang, "pt");
        assert_eq!(
            fs::read_to_string(store.config_path()).unwrap(),
            sentinel_pt_json,
            "TranslatorApp::new must not trigger a desync self-heal disk rewrite when app_language={raw_pt_app_lang:?} and ui_language=\"pt\""
        );
    }

    let mut app = TranslatorApp::new(
        &ctx,
        AppConfig {
            app_language: UiLocale::Ja,
            split_orientation: SplitOrientation::TopBottom,
            history_retain_mode: true,
            ocr_only_mode: true,
            font_size: 22.0,
            toggle_window_hotkey: HotkeyBinding {
                enabled: true,
                ctrl: true,
                alt: true,
                shift: false,
                win: false,
                vk: Some(0x54),
            },
            ocr_capture_hotkey: HotkeyBinding {
                enabled: true,
                ctrl: true,
                alt: true,
                shift: true,
                win: false,
                vk: Some(0x22), // Ctrl + Alt + Shift + PageDown -> dynamically expands > 148.0 up to <= 190.0 px
            },
            active_ocr_model_id: "ppocr-v6-small".to_string(),
            ..AppConfig::default()
        },
        Some(store.clone()),
        None,
        cred_store,
        None,
        None,
    );
    app.installed_ocr_models.push(InstalledOcrModel {
        model_dir: temp_dir.join("models").join("ppocr-v6-small"),
        config: InstalledModelConfig::from_catalog_entry(
            &builtin_ppocr_v6_small_entry(),
            Vec::<InstalledFileRecord>::new(),
        ),
        total_bytes: 31_251_000,
    });

    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        app.apply_ocr_inference_result(
            ctx,
            OcrSourceKind::TrayMenu,
            Ok("Romance languages 520px minimum-width OCR layout verification sample.".to_string()),
        );
    });
    app.handle_tray_event(
        &ctx,
        TrayEvent::HotkeyStatusUpdated {
            toggle_status: HotkeyRegStatus::Failed(HotkeyFailReason::AlreadyInUse),
            ocr_status: HotkeyRegStatus::Failed(HotkeyFailReason::Win32Error(1409)),
        },
    );
    app.input_text =
        "Verificación de diseño a 520 px en español, português (Brasil) et français.".to_string();

    let mut frame = eframe::Frame::_new_kittest();
    let min_main_rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(MIN_WINDOW_WIDTH, 360.0));
    let min_settings_rect = Rect::from_min_size(
        Pos2::ZERO,
        egui::vec2(SETTINGS_MIN_WINDOW_WIDTH, 760.0),
    );

    for (locale, expected_code, expected_ocr_src_badge, expected_recording_btn) in [
        (
            UiLocale::Es,
            "es",
            "[Menú de bandeja]",
            "Presione... (Esc)",
        ),
        (
            UiLocale::PtBr,
            "pt",
            "[Menu da bandeja]",
            "Pressione... (Esc)",
        ),
        (
            UiLocale::Fr,
            "fr",
            "[Menu de notification]",
            "Appuyez... (Esc)",
        ),
    ] {
        assert_eq!(locale.primary_font_script(), LocaleFontScript::LatinCyrillic);
        assert_eq!(
            i18n::hotkey_recording_prompt(locale),
            expected_recording_btn
        );

        // 1. Verify `apply_app_language_change` synchronizes `ui_language`, heals colliding
        //    `fallback_target_lang` to `"en"`, refreshes `applied_font_key`, and relocalizes
        //    `OcrSourceKind`, `HotkeyFailReason`, and `TraySharedSnapshot` live.
        app.config.fallback_target_lang = expected_code.to_string();
        app.apply_app_language_change(locale);

        assert_eq!(app.config.app_language, locale);
        assert_eq!(app.config.ui_language, expected_code);
        assert_eq!(app.config.fallback_target_lang, "en");
        assert_eq!(app.source_lang, "auto");
        assert_eq!(app.target_lang, expected_code);
        assert_eq!(
            app.status_message,
            i18n::status_app_language_switched(locale)
        );

        let persisted = store.load().unwrap();
        assert_eq!(persisted.app_language, locale);
        assert_eq!(persisted.ui_language, expected_code);
        assert_eq!(persisted.fallback_target_lang, "en");

        let snap = TraySharedSnapshot::from_config(&app.config);
        assert_eq!(snap.app_language, locale);
        let expected_tray_hide = i18n::tray_toggle_visibility_label(true, locale);
        assert!(!expected_tray_hide.is_empty());
        assert_eq!(
            i18n::tray_toggle_visibility_label(true, snap.app_language),
            expected_tray_hide
        );
        let expected_hotkey_in_use =
            format!("▲ {}", HotkeyFailReason::AlreadyInUse.message(locale));
        let expected_hotkey_win32 =
            format!("▲ {}", HotkeyFailReason::Win32Error(1409).message(locale));
        assert!(expected_hotkey_win32.contains("1409"));

        // 2a. Main window at 520.0 px (`TopBottom` split orientation, `ocr_only_mode = true`,
        //     non-empty input/result cards, 22px font): single-row non-overlapping Input header,
        //     58.0x26.0 copy-all badge, middle dropdowns >= 130.0 px, zero horizontal overflow.
        app.config.split_orientation = SplitOrientation::TopBottom;
        let mut main_tb_texts = Vec::new();
        for pass in 0..4 {
            let out = ctx.run(
                egui::RawInput {
                    screen_rect: Some(min_main_rect),
                    ..Default::default()
                },
                |ctx| {
                    eframe::App::update(&mut app, ctx, &mut frame);
                },
            );
            if pass == 3 {
                collect_painted_texts(&out.shapes, &mut main_tb_texts);
            }
        }
        assert_eq!(
            app.applied_font_key,
            Some((AUTO_FONT_FAMILY.to_string(), true, locale))
        );
        assert!(
            main_tb_texts.iter().any(|t| t == expected_ocr_src_badge),
            "Expected {expected_ocr_src_badge} in rendered main window for {locale:?}, got {main_tb_texts:?}"
        );

        let tb_toolbar = app.last_toolbar_metrics;
        assert!(
            tb_toolbar.row_rect.min.x >= 0.0
                && tb_toolbar.row_rect.max.x <= MIN_WINDOW_WIDTH + 0.5
                && tb_toolbar.settings_gear_rect.max.x <= MIN_WINDOW_WIDTH + 0.5,
            "{locale:?} TopBottom toolbar overflowed 520px: {tb_toolbar:?}"
        );

        let im_tb: TestInputPaneMetrics = ctx
            .data(|d| d.get_temp(Id::new("test_input_pane_metrics")))
            .unwrap();
        let input_ordered = [
            ("input_label", im_tb.input_label_rect),
            ("char_count", im_tb.char_count_rect),
            ("ocr_only_pill", im_tb.ocr_only_pill_rect),
            ("play_btn", im_tb.play_btn_rect),
            ("enter_toggle", im_tb.enter_toggle_rect),
            ("ocr_model_combo", im_tb.ocr_model_combo_rect),
            ("ocr_viewfinder", im_tb.ocr_viewfinder_rect),
            ("trash_clear", im_tb.trash_clear_rect),
        ];
        let ref_cy = im_tb.ocr_viewfinder_rect.center().y;
        for (name, r) in input_ordered {
            assert!(
                r.min.x >= 0.0 && r.max.x <= MIN_WINDOW_WIDTH + 0.5,
                "{locale:?} TopBottom Input header widget {name} ({r:?}) overflowed 520px viewport"
            );
            assert!(
                (r.center().y - ref_cy).abs() < 1.5,
                "{locale:?} TopBottom Input header widget {name} ({r:?}) wrapped off single row"
            );
        }
        for pair in input_ordered.windows(2) {
            assert!(
                pair[0].1.max.x <= pair[1].1.min.x + 0.5,
                "{locale:?} TopBottom Input header widgets {} ({:?}) and {} ({:?}) overlapped at 520px",
                pair[0].0,
                pair[0].1,
                pair[1].0,
                pair[1].1
            );
        }

        let rp_tb = read_test_result_pane_metrics(&ctx);
        assert!(rp_tb.has_middle_language_bar);
        assert!(
            (rp_tb.copy_all_rect.width() - 58.0).abs() < 1e-3
                && (rp_tb.copy_all_rect.height() - 26.0).abs() < 1e-3
                && rp_tb.copy_all_rect.max.x <= MIN_WINDOW_WIDTH + 0.5,
            "{locale:?} TopBottom output copy badge must preserve 58.0x26.0 within 520px: {:?}",
            rp_tb.copy_all_rect
        );
        assert!(
            rp_tb.middle_source_combo_rect.width() >= 130.0
                && rp_tb.middle_target_combo_rect.width() >= 130.0
                && rp_tb.middle_target_combo_rect.max.x <= rp_tb.copy_all_rect.min.x + 0.5,
            "{locale:?} TopBottom middle dropdowns must stay >= 130.0px without overlapping copy badge at 520px: {:?} / {:?}",
            rp_tb.middle_source_combo_rect,
            rp_tb.middle_target_combo_rect
        );

        // 2b. Main window at 520.0 px (`LeftRight` split orientation, `ocr_only_mode = true`,
        //     non-empty input/result cards): verify top toolbar language dropdowns and both panes
        //     stay strictly within 520.0 px without horizontal overflow.
        app.config.split_orientation = SplitOrientation::LeftRight;
        for _ in 0..4 {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(min_main_rect),
                    ..Default::default()
                },
                |ctx| {
                    eframe::App::update(&mut app, ctx, &mut frame);
                },
            );
        }
        let lr_toolbar = app.last_toolbar_metrics;
        assert!(lr_toolbar.has_language_pair);
        assert!(
            lr_toolbar.source_combo_rect.min.x >= lr_toolbar.left_cluster_right_x - 0.5
                && lr_toolbar.source_combo_rect.max.x <= lr_toolbar.swap_btn_rect.min.x + 0.5
                && lr_toolbar.swap_btn_rect.max.x <= lr_toolbar.target_combo_rect.min.x + 0.5
                && lr_toolbar.target_combo_rect.max.x <= lr_toolbar.right_cluster_left_x + 0.5
                && lr_toolbar.settings_gear_rect.max.x <= MIN_WINDOW_WIDTH + 0.5,
            "{locale:?} LeftRight toolbar controls overlapped or overflowed 520px: {lr_toolbar:?}"
        );
        let im_lr: TestInputPaneMetrics = ctx
            .data(|d| d.get_temp(Id::new("test_input_pane_metrics")))
            .unwrap();
        assert!(
            im_lr.input_label_rect.min.x >= 0.0
                && im_lr.trash_clear_rect.max.x <= MIN_WINDOW_WIDTH + 0.5,
            "{locale:?} LeftRight Input pane overflowed 520px: {im_lr:?}"
        );
        let rp_lr = read_test_result_pane_metrics(&ctx);
        assert!(!rp_lr.has_middle_language_bar);
        assert!(
            rp_lr.copy_all_rect.min.x >= 0.0
                && rp_lr.copy_all_rect.max.x <= MIN_WINDOW_WIDTH + 0.5,
            "{locale:?} LeftRight Result pane copy badge overflowed 520px: {:?}",
            rp_lr.copy_all_rect
        );
        app.config.split_orientation = SplitOrientation::TopBottom;

        // 3. Render all 4 tabs of the 520.0 px Settings window across 10 consecutive frames
        //    and multiple DPI scales (1.0, 1.25, 1.5, 2.0), including active hotkey recording mode,
        //    verifying zero horizontal window width creep (<= 520.0 + 0.5 px) and dynamic hotkey
        //    button width clamped to 148.0..=190.0 px.
        app.ocr_manifest_fetch_in_flight = false;
        app.active_ocr_download = None;
        app.active_conn_test_id = None;

        for ppp in [1.0_f32, 1.25, 1.5, 2.0] {
            let mut all_col2_x = Vec::new();
            for tab in SettingsTab::ALL {
                let vp_ctx = egui::Context::default();
                vp_ctx.options_mut(|o| o.warn_on_id_clash = true);
                app.open_settings_modal(Some(tab));
                app.pending_focus_settings_viewport = false;
                app.recording_hotkey = if tab == SettingsTab::AppearanceTray {
                    Some(HotkeySlot::ToggleWindow)
                } else {
                    None
                };
                app.applied_font_key = None;
                app.applied_theme_key = None;
                app.sync_fonts_and_visuals(&vp_ctx);
                vp_ctx.all_styles_mut(|s| s.animation_time = 0.0);

                let mut baseline_card_rects: Option<Vec<Rect>> = None;
                let mut tab_texts = Vec::new();

                for frame_idx in 0..10 {
                    let mut raw = egui::RawInput {
                        screen_rect: Some(min_settings_rect),
                        ..Default::default()
                    };
                    let vp_info = raw.viewports.entry(egui::ViewportId::ROOT).or_default();
                    vp_info.native_pixels_per_point = Some(ppp);
                    vp_info.inner_rect = Some(min_settings_rect);
                    vp_info.minimized = Some(false);

                    let out = vp_ctx.run(raw, |ctx| {
                        app.render_settings_viewport_root(ctx);
                    });
                    if frame_idx == 9 {
                        collect_painted_texts(&out.shapes, &mut tab_texts);
                    }

                    let m = read_test_settings_viewport_metrics(&vp_ctx);
                    assert!(
                        app.config.saved_settings_size[0] <= 520.0 + 0.5
                            && (app.config.saved_settings_size[0] - 520.0).abs() < 1e-3,
                        "Settings saved width crept at 520px (locale={locale:?}, ppp={ppp}, tab={tab:?}): {:?}",
                        app.config.saved_settings_size
                    );
                    assert_eq!(m.tab_rects.len(), 4);
                    assert!(
                        m.tab_rects[3].right() <= 520.0 + 0.5,
                        "Rightmost Settings tab overflowed 520px (locale={locale:?}, ppp={ppp}): {:?}",
                        m.tab_rects
                    );
                    for i in 0..3 {
                        assert!(
                            m.tab_rects[i].right() + 5.0 <= m.tab_rects[i + 1].left(),
                            "Settings tabs overlapped at 520px (locale={locale:?}, ppp={ppp}): {:?}",
                            m.tab_rects
                        );
                    }
                    for cr in &m.card_rects {
                        assert!(
                            cr.max.x <= 520.0 - 13.5,
                            "Card overflowed 520px Settings window (locale={locale:?}, ppp={ppp}, tab={tab:?}): {cr:?}"
                        );
                    }

                    if tab == SettingsTab::AppearanceTray {
                        assert_eq!(m.hotkey_btn_rects.len(), 2);
                        for (slot_idx, btn_rect) in m.hotkey_btn_rects.iter().enumerate() {
                            assert!(
                                btn_rect.width() >= 148.0 - 0.5
                                    && btn_rect.width() <= 190.0 + 0.5
                                    && btn_rect.height() >= 25.5
                                    && btn_rect.height() <= 28.0
                                    && btn_rect.max.x <= m.card_rects[1].max.x - 15.0,
                                "Hotkey capture button {slot_idx} out of 148..=190px or overflowed card (locale={locale:?}, ppp={ppp}): {btn_rect:?}"
                            );
                        }
                        assert!(
                            m.hotkey_btn_rects[1].width() > 148.0,
                            "Expected long hotkey label on slot 1 to expand dynamically above 148.0px (clamped <= 190.0px), got {:?}",
                            m.hotkey_btn_rects[1]
                        );
                    }

                    if tab == SettingsTab::TranslationLanguage && frame_idx >= 3 {
                        assert!(
                            m.priority_list_frame_rect.min.x >= m.card_rects[0].min.x
                                && m.available_list_frame_rect.max.x <= m.card_rects[0].max.x
                                && m.add_lang_btn_rect.width() <= m.center_actions_col_rect.width() + 0.5
                                && m.remove_lang_btn_rect.width() <= m.center_actions_col_rect.width() + 0.5,
                            "Tab 2 dual-list overflowed 520px card (locale={locale:?}, ppp={ppp}): prio={:?}, center={:?}, avail={:?}",
                            m.priority_list_frame_rect,
                            m.center_actions_col_rect,
                            m.available_list_frame_rect
                        );
                    }

                    if tab == SettingsTab::Ocr && frame_idx >= 3 {
                        assert!(
                            m.ocr_catalog_check_btn_rect.max.x <= m.card_rects[0].max.x - 15.0,
                            "Tab 3 catalog check button overflowed 520px card (locale={locale:?}, ppp={ppp}): {:?}",
                            m.ocr_catalog_check_btn_rect
                        );
                    }

                    if tab == SettingsTab::ApiQuota && frame_idx >= 3 {
                        assert!(
                            m.api_toggle_btn_rect.max.x <= m.card_rects[0].max.x - 15.0
                                && (m.api_toggle_btn_rect.max.x - m.endpoint_rect.max.x).abs()
                                    <= 1.5,
                            "Tab 4 API toggle button misaligned or overflowed 520px card (locale={locale:?}, ppp={ppp}): toggle={:?}, endpoint={:?}",
                            m.api_toggle_btn_rect,
                            m.endpoint_rect
                        );
                    }

                    if frame_idx == 2 {
                        baseline_card_rects = Some(m.card_rects.clone());
                    } else if frame_idx >= 3 {
                        let base = baseline_card_rects.as_ref().unwrap();
                        assert_eq!(m.card_rects.len(), base.len());
                        for (c_rect, b_rect) in m.card_rects.iter().zip(base.iter()) {
                            assert_eq!(
                                (c_rect.min.x - b_rect.min.x).abs()
                                    + (c_rect.width() - b_rect.width()).abs(),
                                0.0,
                                "Settings card horizontal width crept on frame {frame_idx} (locale={locale:?}, ppp={ppp}, tab={tab:?}): {b_rect:?} -> {c_rect:?}"
                            );
                        }
                    }

                    if frame_idx == 9 {
                        all_col2_x.extend_from_slice(&m.col2_left_x);
                    }
                }

                if tab == SettingsTab::AppearanceTray {
                    assert!(
                        tab_texts.iter().any(|t| t == expected_recording_btn),
                        "Missing active recording prompt {expected_recording_btn:?} in {locale:?} (ppp={ppp}): {tab_texts:?}"
                    );
                    assert!(
                        tab_texts.iter().any(|t| t == &expected_hotkey_in_use),
                        "Missing localized AlreadyInUse badge in {locale:?} (ppp={ppp}): {tab_texts:?}"
                    );
                    assert!(
                        tab_texts.iter().any(|t| t == &expected_hotkey_win32),
                        "Missing localized Win32Error(1409) badge in {locale:?} (ppp={ppp}): {tab_texts:?}"
                    );
                }
            }

            assert_eq!(all_col2_x.len(), 7);
            for &x in &all_col2_x[1..] {
                assert!(
                    (all_col2_x[0] - x).abs() < 1.0,
                    "Settings column 2 misaligned at 520px (locale={locale:?}, ppp={ppp}): {all_col2_x:?}"
                );
            }
        }

        app.recording_hotkey = None;

        // Also verify embedded `egui::Window` Settings mode exhibits 0.0 px width creep across 10 frames.
        let win_ctx = egui::Context::default();
        win_ctx.options_mut(|o| o.warn_on_id_clash = true);
        app.applied_font_key = None;
        app.applied_theme_key = None;
        app.sync_fonts_and_visuals(&win_ctx);
        win_ctx.all_styles_mut(|s| s.animation_time = 0.0);
        let embed_rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(960.0, 760.0));
        let mut win_widths = [0.0_f32; 10];
        for slot in &mut win_widths {
            let _ = win_ctx.run(
                egui::RawInput {
                    screen_rect: Some(embed_rect),
                    ..Default::default()
                },
                |ctx| {
                    app.render_settings_modal(ctx);
                },
            );
            *slot = win_ctx
                .memory(|m| m.area_rect(Id::new(SETTINGS_MODAL_WINDOW_ID)))
                .unwrap()
                .width();
        }
        for &w in &win_widths[3..] {
            assert_eq!(
                (w - win_widths[2]).abs(),
                0.0,
                "Embedded Settings window width drifted in {locale:?}: {win_widths:?}"
            );
        }

        app.close_settings_modal();
    }
}
