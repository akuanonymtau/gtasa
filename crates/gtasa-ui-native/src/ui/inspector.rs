//! Right inspector panel: editor, AI single translate, quick tags, lints, and HUD preview.

use crate::app::GtasaEditorApp;
use crate::preview::{build_highlighted_job, render_gtasa_hud_preview};
use crate::theme::Palette;
use egui::RichText;
use gtasa_core::{normalize_for_gtasa, LintSeverity};
use gtasa_service::{AiTranslationInput, EntryRowDto};

const QUICK_TAGS: &[(&str, &str)] = &[
    ("~z~", "Subtitle"), ("~n~", "Newline"), ("~r~", "Red"), ("~g~", "Green"),
    ("~b~", "Blue"), ("~y~", "Yellow"), ("~w~", "White"), ("~h~", "Highlight"), ("~1~", "Number"),
];

pub fn render_inspector_panel(app: &mut GtasaEditorApp, ctx: &egui::Context, pal: &Palette) {
    egui::SidePanel::right("inspector_panel")
        .resizable(true)
        .default_width(370.0)
        .min_width(300.0)
        .max_width(520.0)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.add_space(4.0);
                let selected_row = app.selected_entry.as_ref().and_then(|(t, c)| {
                    app.rows.iter().find(|r| &r.table == t && r.crc32 == *c).cloned()
                });
                let Some(row) = selected_row else {
                    render_empty_inspector(app, ui, pal);
                    return;
                };

                render_row_header(app, ui, pal, &row);
                render_reference_box(app, ui, &row);
                render_editor_area(app, ctx, ui, &row);
                render_diagnostics_and_preview(app, ui, pal, &row);
            });
        });
}

fn render_empty_inspector(app: &mut GtasaEditorApp, ui: &mut egui::Ui, pal: &Palette) {
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new("Entry Inspector & HUD Preview").strong().color(pal.accent));
        ui.add_space(4.0);
        if app.metadata.is_none() {
            ui.label(RichText::new("1. Open american.gxt (File -> Open .gxt).").small().weak());
            ui.label(RichText::new("2. Optionally open a Reference .gxt for comparison.").small().weak());
            ui.label(RichText::new("3. Configure AI Settings or click Translate To...").small().weak());
        } else {
            ui.label(RichText::new("Click any row in the center table to edit text, check ~tag~ lints, and preview the 16:9 GTA SA HUD.").small().weak());
        }
    });
}

fn render_row_header(app: &mut GtasaEditorApp, ui: &mut egui::Ui, pal: &Palette, row: &EntryRowDto) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(format!("{}  •  {}", row.table, row.crc32_hex)).strong());
        if let Some(k) = &row.key {
            ui.label(RichText::new(k).monospace().color(pal.accent));
        }
    });
    if row.ai_pending {
        ui.horizontal(|ui| {
            ui.label(RichText::new("AI Pending Review").small().color(pal.ai).strong());
            if ui.small_button("Accept").clicked() {
                app.service.accept_ai_change(&row.table, row.crc32);
                app.sync_after_service_change();
            }
            if ui.small_button("Revert").clicked() {
                let _ = app.service.revert_entry(&row.table, row.crc32);
                app.editor_dirty = false;
                app.sync_after_service_change();
            }
        });
    }
    ui.separator();
}

fn render_reference_box(app: &mut GtasaEditorApp, ui: &mut egui::Ui, row: &EntryRowDto) {
    let Some(ref_text) = &row.reference_text else { return };
    ui.horizontal(|ui| {
        ui.label(RichText::new("Reference").small().strong());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("Copy to Editor").clicked() {
                app.editor_buffer = ref_text.clone();
                app.editor_dirty = true;
            }
        });
    });
    let mut ro = ref_text.clone();
    ui.add(egui::TextEdit::multiline(&mut ro).desired_rows(2).desired_width(f32::INFINITY));
    ui.add_space(4.0);
}

fn render_editor_area(
    app: &mut GtasaEditorApp,
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    row: &EntryRowDto,
) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("Subtitle / Text Editor").small().strong());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("Normalize").clicked() {
                app.editor_buffer = normalize_for_gtasa(&app.editor_buffer);
                app.editor_dirty = true;
            }
            render_ai_single_button(app, ctx, ui, row);
        });
    });

    let resp = ui.add(
        egui::TextEdit::multiline(&mut app.editor_buffer).desired_rows(4).desired_width(f32::INFINITY),
    );
    if resp.changed() { app.editor_dirty = true; }

    ui.horizontal_wrapped(|ui| {
        for &(tag, desc) in QUICK_TAGS {
            if ui.small_button(tag).on_hover_text(format!("Append {tag} ({desc})")).clicked() {
                app.editor_buffer.push_str(tag);
                app.editor_dirty = true;
            }
        }
    });

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if ui.button("Apply & Next (Ctrl+Enter)").clicked() { app.commit_and_next(); }
        if ui.button("Apply").clicked() { app.commit_editor_buffer(); }
        if row.modified && ui.button("Revert Row").clicked() {
            let _ = app.service.revert_entry(&row.table, row.crc32);
            app.editor_dirty = false;
            app.sync_after_service_change();
        }
    });
}

fn render_diagnostics_and_preview(
    app: &GtasaEditorApp,
    ui: &mut egui::Ui,
    pal: &Palette,
    row: &EntryRowDto,
) {
    ui.add_space(6.0);
    ui.label(RichText::new("Tag Syntax View").small().weak());
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(build_highlighted_job(&app.editor_buffer, app.dark_mode));
    });

    ui.add_space(6.0);
    let live_issues = gtasa_core::lint_entry(&app.editor_buffer, row.reference_text.as_deref());
    if live_issues.is_empty() {
        ui.label(RichText::new("Lint: OK (GTA SA tags & 8-bit charset valid)").small().color(pal.ok));
    } else {
        for issue in &live_issues {
            let c = match issue.severity {
                LintSeverity::Error => pal.err,
                LintSeverity::Warning => pal.warn,
            };
            ui.label(RichText::new(format!("• {}", issue.message)).small().color(c));
        }
    }
    ui.add_space(8.0);
    render_gtasa_hud_preview(ui, &app.editor_buffer);
}

fn render_ai_single_button(
    app: &mut GtasaEditorApp,
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    row: &EntryRowDto,
) {
    let busy = app.ai_worker.translating_single || app.ai_worker.batch_running;
    let label = if app.ai_worker.translating_single { "AI Translating..." } else { "AI Translate" };
    if !ui.add_enabled(!busy, egui::Button::new(label).small()).clicked() {
        return;
    }
    if !app.ai_config.is_ready() {
        app.ai_modal_open = true;
        app.set_status("Configure AI provider, API key, and online model first.", true);
        return;
    }
    let input = AiTranslationInput {
        table: row.table.clone(),
        crc32: row.crc32,
        key: row.key.clone(),
        source_text: row.reference_text.clone().unwrap_or_else(|| app.editor_buffer.clone()),
        current_text: row.reference_text.as_ref().map(|_| app.editor_buffer.clone()),
    };
    app.set_status(format!("Translating {}@{}...", row.table, row.crc32_hex), false);
    app.ai_worker.translate_single(app.ai_config.clone(), input, ctx.clone());
}
