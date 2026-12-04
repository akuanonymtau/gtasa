//! One-Click Translate To modal with searchable language catalog and smart auto-filtering.

use crate::app::GtasaEditorApp;
use crate::theme::Palette;
use crate::ui::ai_modal::AiModalTab;
use egui::RichText;
use gtasa_service::{
    filter_languages, is_translatable_entry, save_ai_config, AiTranslationInput, EntryFilterKind,
    EntryQuery,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OneClickScope {
    #[default]
    SmartCurrentTable,
    SmartEntireGxt,
    CurrentTableAll,
}

impl OneClickScope {
    pub const ALL: &'static [OneClickScope] = &[
        OneClickScope::SmartCurrentTable,
        OneClickScope::SmartEntireGxt,
        OneClickScope::CurrentTableAll,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Self::SmartCurrentTable => "Auto: Translatable in Selected Table",
            Self::SmartEntireGxt => "Auto: All Translatable in Entire .gxt",
            Self::CurrentTableAll => "Force All Words in Selected Table",
        }
    }
}

pub fn render_translate_to_modal(app: &mut GtasaEditorApp, ctx: &egui::Context, pal: &Palette) {
    if !app.translate_to_open {
        return;
    }

    let mut open = app.translate_to_open;
    let mut trigger_lang: Option<String> = None;

    egui::Window::new("One-Click Translate To...")
        .open(&mut open)
        .resizable(true)
        .default_width(470.0)
        .min_width(400.0)
        .show(ctx, |ui| {
            if app.metadata.is_none() {
                ui.label(RichText::new("Open a .gxt file first.").color(pal.warn));
                return;
            }
            if !app.ai_config.is_ready() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Configure AI profile, API key & model first.").color(pal.warn));
                    if ui.button("Open AI Settings").clicked() {
                        app.ai_modal_tab = AiModalTab::Settings;
                        app.ai_modal_open = true;
                    }
                });
                ui.separator();
            }

            ui.horizontal(|ui| {
                ui.label("Scope:");
                egui::ComboBox::from_id_salt("one_click_scope_combo")
                    .selected_text(app.translate_to_scope.label())
                    .width(265.0)
                    .show_ui(ui, |ui| {
                        for &s in OneClickScope::ALL {
                            ui.selectable_value(&mut app.translate_to_scope, s, s.label());
                        }
                    });
            });
            ui.label(
                RichText::new("Auto-skips tag-only entries (~z~4, ~1~), code IDs (STEAL_4), & translated rows.")
                    .small()
                    .weak(),
            );
            ui.add_space(4.0);

            ui.horizontal(|ui| {
                ui.label("Search Language:");
                ui.add(
                    egui::TextEdit::singleline(&mut app.translate_to_search)
                        .hint_text("Type language (e.g. Indonesian, Jawa, Spanish)...")
                        .desired_width(f32::INFINITY),
                );
            });
            ui.add_space(4.0);

            let matches = filter_languages(&app.translate_to_search);
            egui::ScrollArea::vertical().max_height(290.0).show(ui, |ui| {
                if matches.is_empty() {
                    ui.label(RichText::new("No preset matches. Use custom language below:").small().weak());
                } else {
                    for lang in matches {
                        egui::Frame::group(ui.style()).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(RichText::new(lang.display).strong());
                                    let c = if lang.gtasa_latin_safe { pal.ok } else { pal.warn };
                                    ui.label(RichText::new(lang.note).small().color(c));
                                });
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    let busy = app.ai_worker.batch_running;
                                    if ui.add_enabled(!busy, egui::Button::new("Translate Now")).clicked() {
                                        trigger_lang = Some(lang.name.to_string());
                                    }
                                });
                            });
                        });
                    }
                }
            });

            ui.separator();
            let custom_txt = app.translate_to_search.trim().to_string();
            ui.horizontal(|ui| {
                let busy = app.ai_worker.batch_running || custom_txt.is_empty();
                let lbl = format!("Translate to \"{}\"", if custom_txt.is_empty() { "..." } else { &custom_txt });
                if ui.add_enabled(!busy, egui::Button::new(lbl)).clicked() {
                    trigger_lang = Some(custom_txt);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new("No selection needed • Stages in AI Review").small().weak());
                });
            });
        });

    app.translate_to_open = open;
    if let Some(lang) = trigger_lang {
        start_one_click_translation(app, ctx, lang);
    }
}

fn start_one_click_translation(app: &mut GtasaEditorApp, ctx: &egui::Context, lang: String) {
    if !app.ai_config.is_ready() {
        app.ai_modal_tab = AiModalTab::Settings;
        app.ai_modal_open = true;
        app.set_status("Complete AI profile, API key & online model before translating.", true);
        return;
    }

    app.ai_config.target_language = lang.clone();
    let _ = save_ai_config(&app.ai_config);

    let table = match app.translate_to_scope {
        OneClickScope::SmartCurrentTable | OneClickScope::CurrentTableAll => app.selected_table.clone(),
        OneClickScope::SmartEntireGxt => None,
    };
    let rows = app
        .service
        .query_entries(&EntryQuery {
            table,
            search: String::new(),
            use_regex: false,
            filter: EntryFilterKind::All,
            offset: 0,
            limit: usize::MAX,
        })
        .map(|p| p.entries)
        .unwrap_or_default();

    let total_rows = rows.len();
    let smart_only = app.translate_to_scope != OneClickScope::CurrentTableAll;
    let items: Vec<AiTranslationInput> = rows
        .into_iter()
        .filter(|r| {
            let source = r.reference_text.as_deref().unwrap_or(&r.text);
            if !is_translatable_entry(source) {
                return false;
            }
            if !smart_only {
                return true;
            }
            if r.ai_pending {
                return false;
            }
            r.reference_text.as_ref().map_or(!r.modified, |rt| &r.text == rt)
        })
        .map(|r| AiTranslationInput {
            table: r.table,
            crc32: r.crc32,
            key: r.key,
            source_text: r.reference_text.clone().unwrap_or_else(|| r.text.clone()),
            current_text: r.reference_text.map(|_| r.text),
        })
        .collect();

    if items.is_empty() {
        app.set_status("All translatable entries in this scope are already modified/translated.", false);
        return;
    }

    let skipped = total_rows.saturating_sub(items.len());
    app.translate_to_open = false;
    app.set_status(
        format!("Translating {} entries to '{lang}' ({skipped} non-text/translated skipped)...", items.len()),
        false,
    );
    app.ai_worker.translate_batch_job(app.ai_config.clone(), items, ctx.clone());
}
