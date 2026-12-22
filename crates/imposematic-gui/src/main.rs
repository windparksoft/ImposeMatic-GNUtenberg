// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod dialogs;
mod drawing;
mod icon;
mod links;
mod links_window;
mod output_profile;
mod preferences;
mod preview;
mod recent;
mod reveal;
mod settings_window;
mod state;
mod texts;
mod theme;
mod update;
mod widgets;

use eframe::egui;
use imposematic_core::i18n::{APP_NAME, Language};

pub const DEV: bool = false;

pub const WINDOW_NAME: &str = if DEV {
    "ImposeMatic GNUtenberg dev"
} else {
    APP_NAME
};

pub const VERSION: &str = if DEV {
    concat!(env!("CARGO_PKG_VERSION"), " · dev")
} else {
    env!("CARGO_PKG_VERSION")
};

fn forced_language() -> Option<Language> {
    std::env::var("IMPOSEMATIC_LANG")
        .ok()
        .and_then(|value| Language::from_code(&value))
}

fn main() -> eframe::Result {
    let language = forced_language();
    let initial: Vec<std::path::PathBuf> = std::env::args_os()
        .skip(1)
        .filter(|arg| !(cfg!(target_os = "macos") && arg.to_string_lossy().starts_with("-psn_")))
        .map(std::path::PathBuf::from)
        .collect();
    #[cfg(target_os = "macos")]
    imposematic_macos::install();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(WINDOW_NAME)
        .with_app_id(icon::APP_ID)
        .with_inner_size([1200.0, 760.0])
        .with_min_inner_size([720.0, 480.0])
        .with_drag_and_drop(true);
    if let Some(window_icon) = icon::window_icon() {
        viewport = viewport.with_icon(window_icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    let result = eframe::run_native(
        APP_NAME,
        options,
        Box::new(move |cc| {
            let mut app = app::ImposeApp::new(language, &cc.egui_ctx);
            #[cfg(target_os = "macos")]
            {
                let ctx = cc.egui_ctx.clone();
                imposematic_macos::attach(move || ctx.request_repaint());
            }
            if !initial.is_empty() {
                app.open(initial);
            }
            Ok(Box::new(app))
        }),
    );
    imposematic_core::discard_drafts();
    result
}

#[cfg(test)]
mod tests {
    #[test]
    fn window_name_starts_with_the_app_name() {
        assert!(super::WINDOW_NAME.starts_with(super::APP_NAME));
        assert_eq!(super::WINDOW_NAME == super::APP_NAME, !super::DEV);
    }

    #[test]
    fn the_changelog_starts_with_this_version() {
        let log = include_str!("../../../CHANGELOG.md");
        let top = log
            .lines()
            .find_map(|line| line.strip_prefix("## "))
            .expect("CHANGELOG.md nennt keine Version");
        assert_eq!(top.trim(), env!("CARGO_PKG_VERSION"));
    }
}
