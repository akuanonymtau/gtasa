//! Classic desktop Menu Bar (`File | Edit | Tools | AI | Help`).

use crate::app::{GtasaEditorApp, PendingDirtyAction};
use crate::ui::ai_modal::AiModalTab;
use egui::RichText;
use std::path::PathBuf;

pub fn render_menu_bar(app: &mut GtasaEditorApp, ctx: &egui::Context) {
    egui::TopBottomPanel::top("menu_bar").show(ctx, |ui| {
        egui::menu::bar(ui, |ui| {
            render_file_menu(app, ctx, ui);
            render_edit_menu(app, ui);
            render_tools_menu(app, ui);
            render_ai_menu(app, ui);
            render_help_menu(app, ui);
        });
    });
}

fn render_file_menu(app: &mut GtasaEditorApp, ctx: &egui::Context, ui: &mut egui::Ui) {
    let has_doc = app.metadata.is_some();
    ui.menu_button("File", |ui| {
        if ui.button("Open .gxt... (Ctrl+O)").clicked() {
            ui.close_menu();
            app.prompt_open_gxt();
        }
        if ui.button("Open Reference .gxt...").clicked() {
            ui.close_menu();
            if let Some(p) = rfd::FileDialog::new().add_filter("GTA SA GXT", &["gxt"]).pick_file() {
                app.load_reference(&p);
            }
        }
        ui.menu_button("Recent Files", |ui| {
            if app.prefs.recent_files.is_empty() {
                ui.label(RichText::new("No recent files").small().weak());
            } else {
                let recents = app.prefs.recent_files.clone();
                for path_str in recents {
                    if ui.button(&path_str).clicked() {
                        ui.close_menu();
                        app.request_open_gxt(PathBuf::from(path_str));
                    }
                }
            }
        });
        ui.separator();
        if ui.add_enabled(has_doc, egui::Button::new("Save (Ctrl+S)")).clicked() {
            ui.close_menu();
            app.save_document();
        }
        if ui.add_enabled(has_doc, egui::Button::new("Save As... (Ctrl+Shift+S)")).clicked() {
            ui.close_menu();
            app.save_document_as();
        }
        if ui.add_enabled(has_doc, egui::Button::new("Reload from Disk")).clicked() {
            ui.close_menu();
            if let Some(p) = app.service.file_path().map(|p| p.to_path_buf()) {
                app.request_open_gxt(p);
            }
        }
        ui.separator();
        if ui.button("Import Key Dictionary (.txt/.ini)...").clicked() {
            ui.close_menu();
            app.import_key_dictionary();
        }
        if ui.add_enabled(has_doc, egui::Button::new("Export Matched to JSON...")).clicked() {
            ui.close_menu();
            app.export_matched_json();
        }
        ui.separator();
        if ui.button("Exit").clicked() {
            ui.close_menu();
            if app.has_unsaved_changes() {
                app.pending_dirty_action = Some(PendingDirtyAction::ExitApp);
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    });
}

fn render_edit_menu(app: &mut GtasaEditorApp, ui: &mut egui::Ui) {
    let has_doc = app.metadata.is_some();
    let can_undo = app.metadata.as_ref().is_some_and(|m| m.can_undo);
    let can_redo = app.metadata.as_ref().is_some_and(|m| m.can_redo);
    ui.menu_button("Edit", |ui| {
        if ui.add_enabled(can_undo, egui::Button::new("Undo (Ctrl+Z)")).clicked() {
            ui.close_menu();
            if app.service.undo().is_ok() {
                app.editor_dirty = false;
                app.sync_after_service_change();
            }
        }
        if ui.add_enabled(can_redo, egui::Button::new("Redo (Ctrl+Y)")).clicked() {
            ui.close_menu();
            if app.service.redo().is_ok() {
                app.editor_dirty = false;
                app.sync_after_service_change();
            }
        }
        ui.separator();
        if ui.add_enabled(has_doc, egui::Button::new("Find & Replace... (Ctrl+H)")).clicked() {
            ui.close_menu();
            app.find_replace_open = true;
        }
        if ui.add_enabled(has_doc, egui::Button::new("Focus Search (Ctrl+F)")).clicked() {
            ui.close_menu();
            app.focus_search_requested = true;
        }
    });
}

fn render_tools_menu(app: &mut GtasaEditorApp, ui: &mut egui::Ui) {
    let has_doc = app.metadata.is_some();
    ui.menu_button("Tools", |ui| {
        if ui.add_enabled(has_doc, egui::Button::new("Validate All Entries...")).clicked() {
            ui.close_menu();
            app.open_validate_report();
        }
        if ui.add_enabled(has_doc, egui::Button::new("Next Untranslated (F3)")).clicked() {
            ui.close_menu();
            app.jump_next_untranslated();
        }
        if ui.add_enabled(has_doc, egui::Button::new("Next Lint Issue (F4)")).clicked() {
            ui.close_menu();
            app.jump_next_issue();
        }
    });
}

fn render_ai_menu(app: &mut GtasaEditorApp, ui: &mut egui::Ui) {
    ui.menu_button("AI", |ui| {
        if ui.button("One-Click Translate To...").clicked() {
            ui.close_menu();
            app.translate_to_open = true;
        }
        if ui.button("AI Profiles & SDK Settings...").clicked() {
            ui.close_menu();
            app.ai_modal_tab = AiModalTab::Settings;
            app.ai_modal_open = true;
        }
        if ui.button("Batch Translate...").clicked() {
            ui.close_menu();
            app.ai_modal_tab = AiModalTab::Batch;
            app.ai_modal_open = true;
        }
        let ai_cnt = app.metadata.as_ref().map(|m| m.ai_pending_count).unwrap_or(0);
        if ui.add_enabled(ai_cnt > 0, egui::Button::new("Accept All AI Changes")).clicked() {
            ui.close_menu();
            app.service.accept_all_ai_changes();
            app.sync_after_service_change();
        }
    });
}

fn render_help_menu(app: &mut GtasaEditorApp, ui: &mut egui::Ui) {
    ui.menu_button("Help", |ui| {
        if ui.button("GTA SA Tag & Color Reference").clicked() {
            ui.close_menu();
            app.help_tags_open = true;
        }
        if ui.button("Keyboard Shortcuts").clicked() {
            ui.close_menu();
            app.help_shortcuts_open = true;
        }
        ui.separator();
        if ui.button("About gtasa-editor").clicked() {
            ui.close_menu();
            app.about_open = true;
        }
    });
}
