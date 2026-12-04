//! Left table navigator side panel.

use crate::app::GtasaEditorApp;
use egui::RichText;

pub fn render_tables_panel(app: &mut GtasaEditorApp, ctx: &egui::Context) {
    egui::SidePanel::left("tables_panel")
        .resizable(true)
        .default_width(205.0)
        .min_width(165.0)
        .max_width(300.0)
        .show(ctx, |ui| {
            ui.add_space(4.0);
            ui.label(
                RichText::new(format!("TABLES ({})", app.tables.len()))
                    .small()
                    .strong(),
            );
            ui.add(
                egui::TextEdit::singleline(&mut app.table_filter_text)
                    .hint_text("Filter tables...")
                    .desired_width(f32::INFINITY),
            );
            ui.add_space(4.0);

            egui::ScrollArea::vertical().show(ui, |ui| {
                if ui
                    .selectable_label(app.selected_table.is_none(), "All Tables")
                    .clicked()
                {
                    if app.editor_dirty {
                        app.commit_editor_buffer();
                    }
                    app.selected_table = None;
                    app.refresh_rows();
                }
                ui.separator();

                let needle = app.table_filter_text.trim().to_ascii_lowercase();
                let mut clicked_table: Option<String> = None;
                for t in &app.tables {
                    if !needle.is_empty() && !t.name.to_ascii_lowercase().contains(&needle) {
                        continue;
                    }
                    let selected = app.selected_table.as_deref() == Some(t.name.as_str());
                    let mut label = format!("{} ({})", t.name, t.entry_count);
                    if t.error_count > 0 {
                        label.push_str(" !");
                    } else if t.ai_pending_count > 0 {
                        label.push_str(" *AI");
                    } else if t.modified_count > 0 {
                        label.push_str(" •");
                    }
                    if ui.selectable_label(selected, label).clicked() {
                        clicked_table = Some(t.name.clone());
                    }
                }
                if let Some(tbl) = clicked_table {
                    if app.editor_dirty {
                        app.commit_editor_buffer();
                    }
                    app.selected_table = Some(tbl);
                    app.refresh_rows();
                }
            });
        });
}
