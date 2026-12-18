#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod alignment;
mod app;
mod azure;
mod config;
mod credentials;
mod icons;
mod quota;
mod routing;

use std::sync::Arc;

use eframe::egui;

use crate::app::TranslatorApp;
use crate::config::{AppConfig, ConfigStore, SplitOrientation};
use crate::credentials::WinCredStore;
use crate::quota::QuotaStore;

fn main() -> eframe::Result<()> {
    let mut startup_warning: Option<String> = None;

    let config_store = match ConfigStore::new_default() {
        Ok(store) => Some(store),
        Err(err) => {
            startup_warning = Some(err);
            None
        }
    };

    let config = match &config_store {
        Some(store) => match store.load() {
            Ok(cfg) => cfg,
            Err(err) => {
                startup_warning = Some(err);
                AppConfig::default()
            }
        },
        None => AppConfig::default(),
    };

    let quota_store = match QuotaStore::new_default() {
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

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Azure Translator Tool (v3.0 / F0)")
        .with_inner_size([initial_size[0], initial_size[1]])
        .with_min_inner_size([420.0, 360.0]);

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
            Ok(Box::new(TranslatorApp::new(
                &cc.egui_ctx,
                config,
                config_store,
                quota_store,
                cred_store,
                startup_warning,
            )))
        }),
    )
}
