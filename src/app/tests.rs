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
                applied_font_key: Some(("Yu Gothic UI".to_string(), false)),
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
                settings_lang_search_query: String::new(),
                settings_selected_priority_lang: Some("ja".to_string()),
                settings_selected_available_lang: Some("sv".to_string()),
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

            let mut run_modal_pass = |font_size: f32| {
                app.config.font_size = font_size;
                app.sync_fonts_and_visuals(&ctx);
                let mut metrics = SettingsModalLayoutMetrics::default();
                let raw_input = egui::RawInput {
                    screen_rect: Some(screen_rect),
                    ..Default::default()
                };
                let _ = ctx.run(raw_input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        ui.set_min_width(modal_width);
                        ui.set_max_width(modal_width);
                        metrics = app.render_settings_modal_contents(ctx, ui);
                    });
                });
                metrics
            };

            // Warm-up + measure at default 15.0 px and max 22.0 px body font size
            let _ = run_modal_pass(15.0);
            let m15 = run_modal_pass(15.0);
            let m22 = run_modal_pass(22.0);

            assert_eq!(m15.card_rects.len(), 5);
            assert_eq!(m22.card_rects.len(), 5);

            for m in [&m15, &m22] {
                // Verify 12.0 px inter-card spacing between all 5 elevated section cards
                for pair in m.card_rects.windows(2) {
                    assert!(
                        ((pair[1].min.y - pair[0].max.y) - 12.0).abs() < 0.5,
                        "Expected 12.0px spacing between cards at width={modal_width}, got {} ({pair:?})",
                        pair[1].min.y - pair[0].max.y
                    );
                }

                // Verify unified Column-2 left X alignment across all 5 section cards
                for idx in 1..5 {
                    assert!(
                        (m.col2_left_x[0] - m.col2_left_x[idx]).abs() < 1.0,
                        "Column 2 left edges misaligned across 5 cards at width={modal_width}: {:?}",
                        m.col2_left_x
                    );
                }

                // Verify zero horizontal overflow and clean 3-column geometry in Card #2 ("翻訳・言語設定")
                let card2 = m.card_rects[1];
                let inner_left = card2.min.x + 15.0;
                let inner_right = card2.max.x - 15.0;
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
                        "Invalid Card #2 widget rect {name} at width={modal_width}: {r:?}"
                    );
                    assert!(
                        r.min.x >= inner_left - 1.0 && r.max.x <= inner_right + 1.0,
                        "Card #2 widget {name} ({r:?}) overflowed card inner bounds [{inner_left}, {inner_right}] at width={modal_width}"
                    );
                }

                assert!(
                    m.restore_defaults_btn_rect.width() >= 103.5,
                    "Restore Defaults button must reserve >= 104px for English localization: {:?}",
                    m.restore_defaults_btn_rect
                );
                assert!(
                    m.priority_list_frame_rect.max.x <= m.add_lang_btn_rect.min.x - 4.0
                        && m.add_lang_btn_rect.max.x <= m.available_list_frame_rect.min.x - 4.0,
                    "3-column In/Out customizer columns collided at width={modal_width}: left={:?}, center_btn={:?}, right={:?}",
                    m.priority_list_frame_rect,
                    m.add_lang_btn_rect,
                    m.available_list_frame_rect
                );
                assert!(
                    (m.priority_list_frame_rect.min.y - m.available_list_frame_rect.min.y).abs()
                        < 0.5
                        && (m.priority_list_frame_rect.max.y - m.available_list_frame_rect.max.y)
                            .abs()
                            < 0.5,
                    "Left and Right list boxes misaligned vertically: {:?} vs {:?}",
                    m.priority_list_frame_rect,
                    m.available_list_frame_rect
                );
                assert!(
                    m.lang_search_input_rect.max.x <= m.lang_search_clear_btn_rect.min.x + 0.5
                        && m.lang_search_clear_btn_rect.max.x
                            <= m.available_list_frame_rect.max.x + 1.0,
                    "Search input ({:?}) and clear button ({:?}) collided or overflowed right pane ({:?})",
                    m.lang_search_input_rect,
                    m.lang_search_clear_btn_rect,
                    m.available_list_frame_rect
                );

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

            // Verify pinned modal font metrics keep the font-size slider stationary when font_size changes 15 -> 22 px
            assert!(
                (m15.font_slider_rect.min.y - m22.font_slider_rect.min.y).abs() < 1.0
                    && (m15.font_slider_rect.height() - m22.font_slider_rect.height()).abs() < 1.0,
                "Font-size slider shifted when body font_size changed 15->22: {:?} vs {:?}",
                m15.font_slider_rect,
                m22.font_slider_rect
            );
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
        applied_font_key: Some(("Yu Gothic UI".to_string(), false)),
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
        settings_lang_search_query: String::new(),
        settings_selected_priority_lang: None,
        settings_selected_available_lang: None,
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
            "トレイメニュー",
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
        app.apply_ocr_inference_result(ctx, "トレイメニュー", Ok("   \n\t  ".to_string()));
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
            "ホットキー",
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
            "ホットキー",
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
        applied_font_key: Some(("Yu Gothic UI".to_string(), false)),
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
        settings_lang_search_query: String::new(),
        settings_selected_priority_lang: None,
        settings_selected_available_lang: None,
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
            "トレイメニュー",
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
        ResultView::OcrOnly { extracted_text, source_label }
            if extracted_text == "First OCR paragraph." && source_label == "トレイメニュー"
    ));

    let out2 = ctx.run(egui::RawInput::default(), |ctx| {
        app.apply_ocr_inference_result(
            ctx,
            "ホットキー",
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
        source_label: "ホットキー".to_string(),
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
                                    source_label,
                                } => {
                                    let _ = render_ocr_only_card(
                                        ui,
                                        ctx,
                                        extracted_text,
                                        source_label,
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
    // fits cleanly on a single row within the 480.0 px minimum viewport width without overlap.
    app.set_history_retain_mode(true);
    let id1 = app.history_log.push(HistoryEntryKind::OcrOnly {
        extracted_text: "Sample row 1".to_string(),
        source_label: "ホットキー".to_string(),
    });
    let _ = run_app_pass(&mut app, Vec::new());
    let m_retain = run_app_pass(&mut app, Vec::new());
    let edit_rect = m_retain
        .edit_pill_rect
        .expect("Edit pill must appear when history_retain_mode == true");

    assert!(m_retain.target_combo_rect.min.x >= 0.0);
    assert!(m_retain.target_combo_rect.max.x <= m_retain.retain_pill_rect.min.x + 0.5);
    assert!(m_retain.retain_pill_rect.max.x <= m_retain.hide_source_pill_rect.min.x + 0.5);
    assert!(m_retain.hide_source_pill_rect.max.x <= edit_rect.min.x + 0.5);
    assert!(
        edit_rect.max.x < m_retain.copy_all_rect.min.x,
        "Edit pill ({edit_rect:?}) overlapped Copy-All ({:?}) at 480px width",
        m_retain.copy_all_rect
    );
    assert!(m_retain.copy_all_rect.max.x <= m_retain.clear_all_rect.min.x + 0.5);
    assert!(
        m_retain.clear_all_rect.max.x <= MIN_WINDOW_WIDTH,
        "Clear-All overflowed 480px viewport: {:?}",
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
        applied_font_key: Some(("Yu Gothic UI".to_string(), false)),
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
        settings_lang_search_query: String::new(),
        settings_selected_priority_lang: None,
        settings_selected_available_lang: None,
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
        source_label: "ホットキー".to_string(),
    });
    let id2 = app.history_log.push(HistoryEntryKind::OcrOnly {
        extracted_text: "Row 2 typo".to_string(),
        source_label: "ホットキー".to_string(),
    });
    let id3 = app.history_log.push(HistoryEntryKind::OcrOnly {
        extracted_text: "Row 3 text".to_string(),
        source_label: "ホットキー".to_string(),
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
            "再キャプチャ",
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
        applied_font_key: Some(("Yu Gothic UI".to_string(), false)),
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
        settings_lang_search_query: String::new(),
        settings_selected_priority_lang: None,
        settings_selected_available_lang: None,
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
        source_label: "ホットキー".to_string(),
    });
    let id2 = app.history_log.push(HistoryEntryKind::OcrOnly {
        extracted_text: "Second bubble".to_string(),
        source_label: "ホットキー".to_string(),
    });
    let id3 = app.history_log.push(HistoryEntryKind::OcrOnly {
        extracted_text: "Third bubble".to_string(),
        source_label: "ホットキー".to_string(),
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
        source_label: "ホットキー".to_string(),
    });
    let id2 = app.history_log.push(HistoryEntryKind::OcrOnly {
        extracted_text: "Row 2".to_string(),
        source_label: "ホットキー".to_string(),
    });
    let id3 = app.history_log.push(HistoryEntryKind::OcrOnly {
        extracted_text: "Row 3".to_string(),
        source_label: "ホットキー".to_string(),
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
        source_label: String::new(),
    });
    app.delete_history_entry(id_a);
    assert!(app.last_deleted_entry.is_some());
    app.set_list_edit_mode(false);
    assert!(app.last_deleted_entry.is_none());

    app.set_list_edit_mode(true);
    let id_b = app.history_log.push(HistoryEntryKind::OcrOnly {
        extracted_text: "Temp B".to_string(),
        source_label: String::new(),
    });
    app.delete_history_entry(id_b);
    assert!(app.last_deleted_entry.is_some());
    app.set_history_retain_mode(false);
    assert!(app.last_deleted_entry.is_none());

    app.set_history_retain_mode(true);
    app.set_list_edit_mode(true);
    let id_c = app.history_log.push(HistoryEntryKind::OcrOnly {
        extracted_text: "Temp C".to_string(),
        source_label: String::new(),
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
        source_label: "ホットキー".to_string(),
    });
    let id2 = app.history_log.push(HistoryEntryKind::OcrOnly {
        extracted_text: "Second row".to_string(),
        source_label: "ホットキー".to_string(),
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
        source_label: "ホットキー".to_string(),
    });
    let id2 = app.history_log.push(HistoryEntryKind::OcrOnly {
        extracted_text: "Short row 2".to_string(),
        source_label: "ホットキー".to_string(),
    });
    let id3 = app.history_log.push(HistoryEntryKind::OcrOnly {
        extracted_text: "Short row 3".to_string(),
        source_label: "ホットキー".to_string(),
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
        app.apply_ocr_inference_result(ctx, "入力欄ボタン", Ok("手紙".to_string()));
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
fn toolbar_and_output_bar_combos_stay_bounded_at_480px_and_22px_font_and_mode_popup_switches() {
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
        source_label: "ホットキー".to_string(),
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
        let tb = ctx.data(|d| {
            d.get_temp::<TestToolbarMetrics>(Id::new("test_toolbar_metrics"))
                .unwrap_or_default()
        });
        let rp = read_test_result_pane_metrics(&ctx);
        (tb, rp)
    };

    let _ = run_pass(&mut app, Vec::new());
    let (tb, rp) = run_pass(&mut app, Vec::new());

    // 1. Top toolbar non-collision & bounds at 480.0 px width
    let tb_ordered = [
        ("source_combo", tb.source_combo_rect),
        ("pair_lock", tb.pair_lock_rect),
        ("query_mode", tb.query_mode_rect),
        ("theme_toggle", tb.theme_btn_rect),
        ("pin_toggle", tb.pin_btn_rect),
        ("settings_gear", tb.settings_btn_rect),
    ];
    for (name, r) in tb_ordered {
        assert!(
            r.min.x >= 0.0 && r.max.x <= MIN_WINDOW_WIDTH && r.height() <= 30.0,
            "Toolbar widget {name} out of bounds at 480px: {r:?}"
        );
    }
    for pair in tb_ordered.windows(2) {
        assert!(
            pair[0].1.max.x <= pair[1].1.min.x + 0.5,
            "Toolbar widgets {} ({:?}) and {} ({:?}) collided at 480px",
            pair[0].0,
            pair[0].1,
            pair[1].0,
            pair[1].1
        );
    }

    // 2. Output control bar Target Language ComboBox height bounded (`<= 28.0` px) at `font_size = 22.0`
    // and zero overlap with `"履歴保持"`, `"原文非表示"`, `"編集"`, `"全文"`, and Clear!
    assert!(
        rp.target_combo_rect.height() <= 28.0 && rp.target_combo_rect.height() >= 24.0,
        "Target Language ComboBox height distorted by 22px body font_size: {:?}",
        rp.target_combo_rect
    );
    let edit_rect = rp.edit_pill_rect.expect("Edit pill visible in retain mode");
    let rp_ordered = [
        ("target_combo", rp.target_combo_rect),
        ("retain_pill", rp.retain_pill_rect),
        ("hide_source_pill", rp.hide_source_pill_rect),
        ("edit_pill", edit_rect),
        ("copy_all", rp.copy_all_rect),
        ("clear_all", rp.clear_all_rect),
    ];
    for pair in rp_ordered.windows(2) {
        assert!(
            pair[0].1.max.x <= pair[1].1.min.x + 0.5,
            "Output bar widgets {} ({:?}) and {} ({:?}) collided at 480px",
            pair[0].0,
            pair[0].1,
            pair[1].0,
            pair[1].1
        );
    }

    // 3. Click QueryMode icon button to open popup menu, then click 2nd row (`SentenceOnly`) to switch mode!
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

    // 4. Also verify `LeftRight` split at 480.0 px width renders cleanly without overlap
    app.config.split_orientation = SplitOrientation::LeftRight;
    app.set_history_retain_mode(false);
    let _ = run_pass(&mut app, Vec::new());
    let (_, rp_lr) = run_pass(&mut app, Vec::new());
    assert!(rp_lr.target_combo_rect.height() <= 28.0);
    assert!(rp_lr.clear_all_rect.max.x <= MIN_WINDOW_WIDTH);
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
        ui_language: "ja".to_string(),
        fallback_target_lang: "en".to_string(),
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
    use crate::languages::{NONE_LANG_CODE, build_target_dropdown_groups};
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

    // 1. Update `fallback_target_lang` to `"es"` and `"none"` -> persists to config.json,
    // updates `RoutingParams` fold-back routing, and leaves unlocked `[fr, de]` untouched.
    app.config.fallback_target_lang = "es".to_string();
    app.save_config();
    assert_eq!(app.source_lang, "fr");
    assert_eq!(app.target_lang, "de");
    let disk_es = store.load().unwrap();
    assert_eq!(disk_es.fallback_target_lang, "es");
    assert_eq!(disk_es.source_lang, "auto");
    assert_eq!(disk_es.target_lang, "ja");

    let params_es = RoutingParams {
        source_lang: "auto".to_string(),
        target_lang: "ja".to_string(),
        ui_language: app.config.ui_language.clone(),
        fallback_target_lang: app.config.fallback_target_lang.clone(),
        mode: QueryMode::Auto,
    };
    assert_eq!(
        plan_request("おつかれ", &params_es),
        InitialRoute::Ready(ExecutionPlan::Translate {
            from: Some("ja".to_string()),
            to: "es".to_string(),
        })
    );

    app.config.fallback_target_lang = NONE_LANG_CODE.to_string();
    app.save_config();
    assert_eq!(app.source_lang, "fr");
    assert_eq!(app.target_lang, "de");
    assert_eq!(store.load().unwrap().fallback_target_lang, "none");

    let params_none = RoutingParams {
        fallback_target_lang: app.config.fallback_target_lang.clone(),
        ..params_es
    };
    assert_eq!(
        plan_request("おつかれ", &params_none),
        InitialRoute::Ready(ExecutionPlan::Translate {
            from: Some("ja".to_string()),
            to: "ja".to_string(),
        })
    );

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
    app.show_settings_modal = true;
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
    app.show_settings_modal = true;

    let screen_rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(1024.0, 1200.0));

    // Verify full `render_settings_modal` (`egui::Window` with updated 5-card title) renders cleanly without ID clash.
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
    assert!(app.show_settings_modal);

    // Exercise `[↑ 上へ]`, `[↓ 下へ]`, and `[除外 →]` buttons via real pointer clicks at 580.0 px default width.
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

    app.settings_selected_priority_lang = Some("fr".to_string());
    let _ = run_frame(&mut app, Vec::new());
    let m0 = run_frame(&mut app, Vec::new());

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
