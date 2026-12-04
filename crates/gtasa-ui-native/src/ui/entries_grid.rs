//! Center virtualized entry grid and status bar.

use crate::app::GtasaEditorApp;
use crate::theme::Palette;
use egui::{Color32, FontFamily, FontId, Key, RichText};
use egui_extras::{Column, TableBuilder};
use gtasa_core::LintSeverity;
use gtasa_service::EntryRowDto;

pub fn render_status_bar(app: &GtasaEditorApp, ctx: &egui::Context, pal: &Palette) {
    egui::TopBottomPanel::bottom("status_bar")
        .frame(
            egui::Frame::side_top_panel(&ctx.style()).inner_margin(egui::Margin::symmetric(12, 6)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                let msg_color = if app.status_is_error { pal.err } else { pal.muted };
                ui.label(RichText::new(&app.status_message).small().color(msg_color));

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(meta) = &app.metadata {
                        ui.label(
                            RichText::new(format!(
                                "Entries: {}  |  Modified: {}  |  Errors: {}  |  Warnings: {}  |  AI: {}",
                                meta.total_entries,
                                meta.modified_count,
                                meta.error_count,
                                meta.warning_count,
                                meta.ai_pending_count
                            ))
                            .small()
                            .color(pal.muted),
                        );
                    }
                });
            });
        });
}

pub fn render_entries_grid(app: &mut GtasaEditorApp, ctx: &egui::Context, pal: &Palette) {
    egui::CentralPanel::default().show(ctx, |ui| {
        if app.metadata.is_none() {
            ui.centered_and_justified(|ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(60.0);
                    ui.label(
                        RichText::new("GTA San Andreas Subtitle Editor")
                            .font(FontId::new(30.0, FontFamily::Name("display".into()))),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("Click 'Open .gxt' above to load american.gxt or another GXT v4 file.")
                            .weak(),
                    );
                });
            });
            return;
        }

        if ui.input(|i| i.key_pressed(Key::ArrowDown)) && !ctx.wants_keyboard_input() {
            app.move_selection(1);
        } else if ui.input(|i| i.key_pressed(Key::ArrowUp)) && !ctx.wants_keyboard_input() {
            app.move_selection(-1);
        }

        let tbl_label = app.selected_table.as_deref().unwrap_or("All Tables");
        ui.label(
            RichText::new(format!("{tbl_label} — {} matched", app.total_matched))
                .small()
                .strong(),
        );
        ui.add_space(4.0);

        let has_ref = app.metadata.as_ref().is_some_and(|m| m.reference_path.is_some());
        let mut clicked_row: Option<EntryRowDto> = None;
        let selected_key = app.selected_entry.clone();

        let mut table = TableBuilder::new(ui)
            .striped(true)
            .resizable(true)
            .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
            .column(Column::exact(28.0))
            .column(Column::initial(118.0).at_least(90.0));
        table = if has_ref {
            table.column(Column::initial(220.0).at_least(120.0))
        } else {
            table.column(Column::initial(78.0).at_least(65.0))
        };
        table = table.column(Column::remainder().at_least(180.0));

        table
            .header(24.0, |mut header| {
                header.col(|ui| { ui.label(RichText::new("St").small().strong()); });
                header.col(|ui| { ui.label(RichText::new("Key / CRC32").small().strong()); });
                header.col(|ui| {
                    ui.label(RichText::new(if has_ref { "Reference" } else { "Table" }).small().strong());
                });
                header.col(|ui| { ui.label(RichText::new("Text").small().strong()); });
            })
            .body(|body| {
                body.rows(24.0, app.rows.len(), |mut row_ui| {
                    let row = &app.rows[row_ui.index()];
                    let is_selected = selected_key.as_ref() == Some(&(row.table.clone(), row.crc32));
                    row_ui.set_selected(is_selected);

                    row_ui.col(|ui| {
                        let (glyph, color) = status_glyph(row, pal);
                        ui.label(RichText::new(glyph).small().color(color).strong());
                    });
                    row_ui.col(|ui| {
                        let label = row.key.as_deref().unwrap_or(row.crc32_hex.as_str());
                        if clickable_cell(ui, RichText::new(label).monospace().small()) {
                            clicked_row = Some(row.clone());
                        }
                    });
                    row_ui.col(|ui| {
                        let txt = if has_ref {
                            row.reference_text.as_deref().unwrap_or("")
                        } else {
                            row.table.as_str()
                        };
                        if clickable_cell(ui, RichText::new(txt).small().weak()) {
                            clicked_row = Some(row.clone());
                        }
                    });
                    row_ui.col(|ui| {
                        if clickable_cell(ui, RichText::new(&row.text).small()) {
                            clicked_row = Some(row.clone());
                        }
                    });
                });
            });

        if let Some(r) = clicked_row {
            app.select_row(&r);
        }
    });
}

fn clickable_cell(ui: &mut egui::Ui, text: RichText) -> bool {
    ui.add(egui::Label::new(text).truncate().sense(egui::Sense::click()))
        .clicked()
}

fn status_glyph(row: &EntryRowDto, pal: &Palette) -> (&'static str, Color32) {
    if row.issues.iter().any(|i| i.severity == LintSeverity::Error) {
        ("!", pal.err)
    } else if !row.issues.is_empty() {
        ("▲", pal.warn)
    } else if row.ai_pending {
        ("AI", pal.ai)
    } else if row.modified {
        ("●", pal.modified)
    } else {
        ("•", Color32::from_rgb(90, 98, 112))
    }
}
