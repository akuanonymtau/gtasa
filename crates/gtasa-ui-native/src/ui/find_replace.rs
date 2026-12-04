//! Find & Replace modal (`Ctrl+H`) with dry-run count preview and undoable replace.

use crate::app::GtasaEditorApp;
use crate::theme::Palette;
use egui::{Grid, RichText};

#[derive(Default)]
pub struct FindReplaceState {
    pub find_text: String,
    pub replace_text: String,
    pub use_regex: bool,
    pub case_sensitive: bool,
    pub current_table_only: bool,
    pub last_preview: Option<String>,
}

pub fn render_find_replace_modal(app: &mut GtasaEditorApp, ctx: &egui::Context, pal: &Palette) {
    if !app.find_replace_open {
        return;
    }

    let mut open = app.find_replace_open;
    let mut do_preview = false;
    let mut do_apply = false;

    egui::Window::new("Find & Replace")
        .open(&mut open)
        .resizable(true)
        .default_width(430.0)
        .show(ctx, |ui| {
            if app.metadata.is_none() {
                ui.label(RichText::new("Open a .gxt file first.").color(pal.warn));
                return;
            }

            Grid::new("find_replace_grid")
                .num_columns(2)
                .spacing([12.0, 6.0])
                .show(ui, |ui| {
                    ui.label("Find:");
                    ui.add(egui::TextEdit::singleline(&mut app.find_replace.find_text).desired_width(290.0));
                    ui.end_row();

                    ui.label("Replace with:");
                    ui.add(egui::TextEdit::singleline(&mut app.find_replace.replace_text).desired_width(290.0));
                    ui.end_row();
                });

            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut app.find_replace.use_regex, "Regex");
                ui.checkbox(&mut app.find_replace.case_sensitive, "Case Sensitive");
                ui.checkbox(&mut app.find_replace.current_table_only, "Current Table Only");
            });

            if let Some(msg) = &app.find_replace.last_preview {
                ui.add_space(4.0);
                ui.label(RichText::new(msg).small().color(pal.accent));
            }

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let empty = app.find_replace.find_text.is_empty();
                if ui.add_enabled(!empty, egui::Button::new("Count Matches")).clicked() {
                    do_preview = true;
                }
                if ui.add_enabled(!empty, egui::Button::new("Replace All")).clicked() {
                    do_apply = true;
                }
            });
        });

    app.find_replace_open = open;

    if do_preview || do_apply {
        if app.editor_dirty {
            app.commit_editor_buffer();
        }
        let table_filter = if app.find_replace.current_table_only {
            app.selected_table.as_deref()
        } else {
            None
        };
        match app.service.find_and_replace(
            table_filter,
            &app.find_replace.find_text,
            &app.find_replace.replace_text,
            app.find_replace.use_regex,
            app.find_replace.case_sensitive,
            do_preview,
        ) {
            Ok(res) => {
                if do_preview {
                    app.find_replace.last_preview =
                        Some(format!("Dry run: {} matching entry/entries found.", res.matched_entries));
                } else {
                    app.sync_after_service_change();
                    app.find_replace.last_preview =
                        Some(format!("Replaced in {} entry/entries (Ctrl+Z to undo).", res.updated_entries));
                    app.set_status(format!("Find & Replace updated {} entries.", res.updated_entries), false);
                }
            }
            Err(e) => {
                app.find_replace.last_preview = Some(format!("Error: {e}"));
                app.set_status(format!("Find & Replace failed: {e}"), true);
            }
        }
    }
}
