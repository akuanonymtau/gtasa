//! Desktop dialogs: Validation Report, Tag Guide, Keyboard Shortcuts, About, and Unsaved Guard.

use crate::app::GtasaEditorApp;
use crate::theme::Palette;
use egui::{Grid, RichText};
use gtasa_core::LintSeverity;

pub fn render_dialogs(app: &mut GtasaEditorApp, ctx: &egui::Context, pal: &Palette) {
    render_validate_modal(app, ctx, pal);
    render_help_tags_modal(app, ctx);
    render_shortcuts_modal(app, ctx);
    render_about_modal(app, ctx, pal);
    render_unsaved_guard(app, ctx, pal);
}

fn render_validate_modal(app: &mut GtasaEditorApp, ctx: &egui::Context, pal: &Palette) {
    if !app.validate_modal_open {
        return;
    }
    let mut open = app.validate_modal_open;
    let mut jump_to: Option<(String, u32)> = None;

    egui::Window::new("Validation & Lint Report")
        .open(&mut open)
        .resizable(true)
        .default_width(560.0)
        .show(ctx, |ui| {
            let Some(report) = &app.last_validation else {
                ui.label("No validation report available.");
                return;
            };
            ui.label(
                RichText::new(format!(
                    "Scanned {} entries — {} error(s), {} warning(s)",
                    report.total_entries, report.error_count, report.warning_count
                ))
                .strong(),
            );
            ui.separator();

            if report.items.is_empty() {
                ui.label(RichText::new("All entries pass GTA SA tags and 8-bit charset checks!").color(pal.ok));
                return;
            }

            egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                for item in report.items.iter().take(300) {
                    for issue in &item.issues {
                        let color = if issue.severity == LintSeverity::Error { pal.err } else { pal.warn };
                        ui.horizontal(|ui| {
                            if ui.small_button(format!("{}@{}", item.table, item.crc32_hex)).clicked() {
                                jump_to = Some((item.table.clone(), item.crc32));
                            }
                            ui.label(RichText::new(&issue.message).small().color(color));
                        });
                    }
                }
            });
        });
    app.validate_modal_open = open;
    if let Some((table, crc)) = jump_to {
        app.jump_to_entry(&table, crc);
        app.validate_modal_open = false;
    }
}

fn render_help_tags_modal(app: &mut GtasaEditorApp, ctx: &egui::Context) {
    if !app.help_tags_open {
        return;
    }
    let mut open = app.help_tags_open;
    egui::Window::new("GTA San Andreas Tag & Color Reference")
        .open(&mut open)
        .resizable(false)
        .default_width(440.0)
        .show(ctx, |ui| {
            Grid::new("tags_help_grid").num_columns(2).spacing([16.0, 6.0]).show(ui, |ui| {
                for (tag, desc) in [
                    ("~z~", "Dialogue subtitle prefix (bottom-centered)"),
                    ("~n~", "Line break inside HUD / subtitle"),
                    ("~r~ ~g~ ~b~ ~y~", "Red, Green, Blue, Yellow text color"),
                    ("~w~ ~s~ ~h~ ~p~ ~l~", "White, Default, Highlight, Purple, Dark"),
                    ("~1~ / ~a~", "Numeric / String runtime placeholder (must preserve!)"),
                    ("~k~~PED_...~", "Dynamic player keybind icon/label"),
                    ("~u~ ~d~ ~<~ ~>~", "Up, Down, Left, Right navigation arrows"),
                ] {
                    ui.label(RichText::new(tag).monospace().strong());
                    ui.label(desc);
                    ui.end_row();
                }
            });
        });
    app.help_tags_open = open;
}

fn render_shortcuts_modal(app: &mut GtasaEditorApp, ctx: &egui::Context) {
    if !app.help_shortcuts_open {
        return;
    }
    let mut open = app.help_shortcuts_open;
    egui::Window::new("Keyboard Shortcuts")
        .open(&mut open)
        .resizable(false)
        .show(ctx, |ui| {
            Grid::new("shortcuts_grid").num_columns(2).spacing([18.0, 6.0]).show(ui, |ui| {
                for (key, desc) in [
                    ("Ctrl + O", "Open .gxt file"),
                    ("Ctrl + S", "Save .gxt atomically"),
                    ("Ctrl + Shift + S", "Save As new .gxt file"),
                    ("Ctrl + F", "Focus search box"),
                    ("Ctrl + H", "Open Find & Replace"),
                    ("Ctrl + Enter", "Apply edit and move to next row"),
                    ("Ctrl + Z / Ctrl + Y", "Undo / Redo entry edit"),
                    ("F3 / F4", "Jump to next Untranslated / Lint Issue"),
                    ("Arrow Up / Down", "Navigate grid rows (when editor unfocused)"),
                ] {
                    ui.label(RichText::new(key).monospace().strong());
                    ui.label(desc);
                    ui.end_row();
                }
            });
        });
    app.help_shortcuts_open = open;
}

fn render_about_modal(app: &mut GtasaEditorApp, ctx: &egui::Context, pal: &Palette) {
    if !app.about_open {
        return;
    }
    let mut open = app.about_open;
    egui::Window::new("About gtasa-editor")
        .open(&mut open)
        .resizable(false)
        .default_width(380.0)
        .show(ctx, |ui| {
            ui.label(RichText::new("gtasa — GTA San Andreas Subtitle Editor").strong().color(pal.accent));
            ui.label(format!("Version: {}", env!("CARGO_PKG_VERSION")));
            ui.add_space(4.0);
            ui.label("Native Rust desktop editor with deterministic GXT v4 binary codec, strict ~tag~ & 8-bit charset linter, live 16:9 HUD preview, and pure-SDK multi-provider AI localization.");
            ui.add_space(4.0);
            ui.label(RichText::new(format!("AI Config: {}", gtasa_service::ai_config_path().display())).small().weak());
        });
    app.about_open = open;
}

fn render_unsaved_guard(app: &mut GtasaEditorApp, ctx: &egui::Context, pal: &Palette) {
    let Some(pending) = app.pending_dirty_action.clone() else {
        return;
    };
    egui::Window::new("Unsaved Changes")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.label(RichText::new("You have unsaved GXT changes. Save before continuing?").color(pal.warn).strong());
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Save & Continue").clicked() {
                    app.save_document();
                    if !app.has_unsaved_changes() {
                        app.execute_pending_dirty(pending.clone(), ctx);
                    }
                }
                if ui.button("Discard").clicked() {
                    app.editor_dirty = false;
                    app.execute_pending_dirty(pending, ctx);
                }
                if ui.button("Cancel").clicked() {
                    app.pending_dirty_action = None;
                }
            });
        });
}
