#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod alignment;
mod app;
mod azure;
mod capture;
mod config;
mod credentials;
mod history;
mod i18n;
mod icons;
mod languages;
mod ocr;
mod quota;
mod routing;
mod tray;

use std::sync::Arc;

use eframe::egui;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use crate::app::TranslatorApp;
use crate::config::{
    AppConfig, ConfigStore, MIN_WINDOW_HEIGHT, MIN_WINDOW_WIDTH, SplitOrientation,
};
use crate::credentials::WinCredStore;
use crate::icons::generate_app_icon_rgba;
use crate::quota::QuotaStore;
use crate::tray::{TrayHandle, TraySharedSnapshot, acquire_single_instance_or_wake_existing};

fn main() -> eframe::Result<()> {
    let Some(_single_instance_guard) = acquire_single_instance_or_wake_existing() else {
        return Ok(());
    };

    let os_locale = i18n::detect_os_ui_locale();
    let mut startup_warning: Option<String> = None;

    let config_store = match ConfigStore::new_default_locale(os_locale) {
        Ok(store) => Some(store),
        Err(err) => {
            startup_warning = Some(err);
            None
        }
    };

    let config = match &config_store {
        Some(store) => match store.load_or_init_for_locale(os_locale) {
            Ok(cfg) => cfg,
            Err(err) => {
                startup_warning = Some(err);
                AppConfig::default_for_locale(os_locale)
            }
        },
        None => AppConfig::default_for_locale(os_locale),
    };

    let quota_store = match QuotaStore::new_default_locale(config.app_language) {
        Ok(qs) => Some(qs),
        Err(err) => {
            if startup_warning.is_none() {
                startup_warning = Some(err);
            }
            None
        }
    };

    let initial_size = match config.split_orientation {
        SplitOrientation::LeftRight => config.saved_lr_size,
        SplitOrientation::TopBottom => config.saved_tb_size,
    };

    let app_icon = egui::IconData {
        rgba: generate_app_icon_rgba(64),
        width: 64,
        height: 64,
    };

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Azure Translator Tool (v3.0 / F0)")
        .with_inner_size([initial_size[0], initial_size[1]])
        .with_min_inner_size([MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT])
        .with_icon(Arc::new(app_icon));

    if config.always_on_top {
        viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnTop);
    }

    let native_options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    let cred_store = Arc::new(WinCredStore::new());

    eframe::run_native(
        "Azure Translator Tool",
        native_options,
        Box::new(move |cc| {
            let main_hwnd_raw = cc.window_handle().ok().and_then(|wh| match wh.as_raw() {
                RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
                _ => None,
            });
            let tray_handle = main_hwnd_raw.map(|hwnd| {
                TrayHandle::spawn(
                    hwnd,
                    cc.egui_ctx.clone(),
                    TraySharedSnapshot::from_config(&config),
                )
            });

            Ok(Box::new(TranslatorApp::new(
                &cc.egui_ctx,
                config,
                config_store,
                quota_store,
                cred_store,
                startup_warning,
                tray_handle,
            )))
        }),
    )
}
