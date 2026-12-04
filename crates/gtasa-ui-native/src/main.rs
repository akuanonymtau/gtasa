//! Native desktop entrypoint for `gtasa-editor` (Zero Node / Zero React).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actions;
mod ai_events;
mod ai_worker;
mod app;
mod file_ops;
mod prefs;
mod preview;
mod theme;
mod ui;
mod watcher;

use app::GtasaEditorApp;
use std::path::PathBuf;

fn main() -> eframe::Result {
    let initial_file = std::env::args().nth(1).map(PathBuf::from);
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("gtasa — GTA San Andreas Subtitle Editor")
        .with_inner_size([1240.0, 760.0])
        .with_min_inner_size([900.0, 560.0]);

    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!(
        "../../../assets/branding/logo.png"
    )) {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "gtasa",
        options,
        Box::new(move |cc| Ok(Box::new(GtasaEditorApp::new(cc, initial_file)))),
    )
}
