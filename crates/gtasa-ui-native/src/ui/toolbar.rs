//! Top toolbar, quick AI profile switcher, filter strip, and external-reload banner.

use crate::app::GtasaEditorApp;
use crate::theme::{apply_theme, Palette};
use egui::{FontFamily, FontId, RichText};
use gtasa_service::{save_ai_config, EntryFilterKind};
use std::path::Path;

pub fn render_top_toolbar(app: &mut GtasaEditorApp, ctx: &egui::Context, pal: &Palette) {
    egui::TopBottomPanel::top("top_toolbar")
        .frame(
            egui::Frame::side_top_panel(&ctx.style()).inner_margin(egui::Margin::symmetric(12, 8)),
        )
        .show(ctx, |ui| {
            render_action_row(app, ctx, ui, pal);
            ui.add_space(4.0);
            render_filter_row(app, ui);

            if app.external_reload_banner {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("External file update detected on disk (AI/CLI).")
                            .color(pal.warn)
                            .strong(),
                    );
                    if ui.button("Reload from Disk").clicked() {
                        if let Some(p) = app.service.file_path().map(Path::to_path_buf) {
                            app.load_gxt(&p);
                        }
                    }
                    if ui.button("Dismiss").clicked() {
                        app.external_reload_banner = false;
                    }
                });
            }
        });
}

fn render_action_row(
    app: &mut GtasaEditorApp,
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    pal: &Palette,
) {
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new("gtasa")
                .font(FontId::new(20.0, FontFamily::Name("display".into())))
                .color(pal.accent),
        );
        ui.separator();

        if ui.button("Open .gxt").clicked() {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("GTA SA GXT", &["gxt"])
                .pick_file()
            {
                app.load_gxt(&path);
            }
        }
        if ui.button("Reference .gxt").clicked() {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("GTA SA GXT", &["gxt"])
                .pick_file()
            {
                app.load_reference(&path);
            }
        }
        if app.metadata.as_ref().is_some_and(|m| m.reference_path.is_some())
            && ui.button("Clear Ref").clicked()
        {
            app.service.clear_reference();
            app.sync_after_service_change();
        }

        let has_doc = app.metadata.is_some();
        if ui.add_enabled(has_doc, egui::Button::new("Save (Ctrl+S)")).clicked() {
            app.save_document();
        }

        let can_undo = app.metadata.as_ref().is_some_and(|m| m.can_undo);
        let can_redo = app.metadata.as_ref().is_some_and(|m| m.can_redo);
        if ui.add_enabled(can_undo, egui::Button::new("Undo")).clicked() && app.service.undo().is_ok()
        {
            app.editor_dirty = false;
            app.sync_after_service_change();
        }
        if ui.add_enabled(can_redo, egui::Button::new("Redo")).clicked() && app.service.redo().is_ok()
        {
            app.editor_dirty = false;
            app.sync_after_service_change();
        }

        ui.separator();
        ui.label("Search:");
        let search_resp = ui.add(
            egui::TextEdit::singleline(&mut app.search_text)
                .hint_text("Text, key, or 0xCRC32...")
                .desired_width(155.0),
        );
        if app.focus_search_requested {
            search_resp.request_focus();
            app.focus_search_requested = false;
        }
        if search_resp.changed() || ui.checkbox(&mut app.use_regex, "Regex").changed() {
            app.refresh_rows();
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let theme_label = if app.dark_mode { "Light" } else { "Dark" };
            if ui.button(theme_label).clicked() {
                app.dark_mode = !app.dark_mode;
                apply_theme(ctx, app.dark_mode);
            }

            let ai_color = if app.ai_config.is_ready() { pal.ok } else { pal.ai };
            if ui
                .button(RichText::new("AI Menu").color(ai_color).strong())
                .on_hover_text("Manage saved AI profiles, API keys, online models & batch translate")
                .clicked()
            {
                app.ai_modal_open = !app.ai_modal_open;
            }

            render_quick_profile_switcher(app, ui);
        });
    });
}

fn render_quick_profile_switcher(app: &mut GtasaEditorApp, ui: &mut egui::Ui) {
    let profiles: Vec<(String, String)> = app
        .ai_config
        .profiles
        .iter()
        .map(|p| (p.id.clone(), format!("{} ({})", p.name, p.provider.display_name())))
        .collect();
    let active_id = app.ai_config.active_profile_id.clone();
    let active_text = app.ai_config.active_profile().name.clone();

    egui::ComboBox::from_id_salt("toolbar_ai_profile_combo")
        .selected_text(active_text)
        .width(145.0)
        .show_ui(ui, |ui| {
            for (id, label) in &profiles {
                if ui.selectable_label(active_id == *id, label).clicked() {
                    app.ai_config.select_profile(id);
                    let _ = save_ai_config(&app.ai_config);
                }
            }
        });
}

fn render_filter_row(app: &mut GtasaEditorApp, ui: &mut egui::Ui) {
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Filter:").small().weak());
        let ai_cnt = app.metadata.as_ref().map(|m| m.ai_pending_count).unwrap_or(0);
        let filters = [
            (EntryFilterKind::All, "All".to_string()),
            (EntryFilterKind::Modified, "Modified".to_string()),
            (EntryFilterKind::ErrorsOnly, "Lint Issues".to_string()),
            (EntryFilterKind::Untranslated, "Untranslated".to_string()),
            (
                EntryFilterKind::AiPending,
                if ai_cnt > 0 {
                    format!("AI Review ({ai_cnt})")
                } else {
                    "AI Review".to_string()
                },
            ),
        ];
        for (kind, label) in filters {
            if ui.selectable_label(app.filter_kind == kind, label).clicked() {
                app.filter_kind = kind;
                app.refresh_rows();
            }
        }

        if ai_cnt > 0 {
            ui.separator();
            if ui.button("Accept All AI Changes").clicked() {
                app.service.accept_all_ai_changes();
                app.sync_after_service_change();
            }
        }
    });
}
