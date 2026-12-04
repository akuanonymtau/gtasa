//! Batch AI translation tab inside the AI Localization Menu.

use crate::app::GtasaEditorApp;
use crate::theme::Palette;
use egui::RichText;
use gtasa_service::{is_translatable_entry, AiTranslationInput, EntryFilterKind, EntryQuery};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BatchScope {
    #[default]
    UntranslatedInTable,
    AllInTable,
    CurrentFilteredRows,
    ModifiedInTable,
}

impl BatchScope {
    pub const ALL: &'static [BatchScope] = &[
        BatchScope::UntranslatedInTable,
        BatchScope::AllInTable,
        BatchScope::CurrentFilteredRows,
        BatchScope::ModifiedInTable,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Self::UntranslatedInTable => "Untranslated in Selected Table",
            Self::AllInTable => "All Entries in Selected Table",
            Self::CurrentFilteredRows => "Current Filtered Grid Rows",
            Self::ModifiedInTable => "Modified Entries (Naturalize/Polish)",
        }
    }
}

pub fn render_ai_batch_tab(
    app: &mut GtasaEditorApp,
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    pal: &Palette,
) {
    if app.metadata.is_none() {
        ui.label(RichText::new("Open a .gxt file first to run batch translation.").color(pal.warn));
        return;
    }
    if !app.ai_config.is_ready() {
        ui.label(
            RichText::new(
                "Select a saved profile, enter API key, and choose an online model in 'SDK & Profiles' first.",
            )
            .color(pal.warn),
        );
        return;
    }

    let profile = app.ai_config.active_profile();
    ui.label(
        RichText::new(format!(
            "Profile: {} ({})  •  Model: {}",
            profile.name,
            profile.provider.display_name(),
            profile.model
        ))
        .small()
        .color(pal.ok),
    );
    ui.add_space(4.0);

    ui.horizontal(|ui| {
        ui.label("Scope:");
        egui::ComboBox::from_id_salt("batch_scope_combo")
            .selected_text(app.ai_batch_scope.label())
            .width(260.0)
            .show_ui(ui, |ui| {
                for &scope in BatchScope::ALL {
                    ui.selectable_value(&mut app.ai_batch_scope, scope, scope.label());
                }
            });
    });

    ui.horizontal(|ui| {
        ui.label("Max entries (0 = all):");
        ui.add(egui::DragValue::new(&mut app.ai_batch_limit).range(0..=5000));
    });

    ui.add_space(4.0);
    ui.label(
        RichText::new(
            "Batch outputs are staged into 'AI Review' so you can inspect, Accept, or Revert every entry safely.",
        )
        .small()
        .weak(),
    );
    ui.add_space(8.0);

    if app.ai_worker.batch_running {
        let total = app.ai_worker.batch_total.max(1);
        let frac = (app.ai_worker.batch_done as f32 / total as f32).clamp(0.0, 1.0);
        ui.add(
            egui::ProgressBar::new(frac)
                .text(format!(
                    "{}/{} entries",
                    app.ai_worker.batch_done, app.ai_worker.batch_total
                ))
                .animate(true),
        );
        ui.add_space(4.0);
        if ui.button("Stop Batch").clicked() {
            app.ai_worker.request_cancel();
        }
        return;
    }

    if ui.button("Start Batch Translate").clicked() {
        let items = collect_batch_inputs(app);
        if items.is_empty() {
            app.set_status("No matching entries found for the selected batch scope.", true);
        } else {
            app.set_status(
                format!("Starting AI batch translation for {} entries...", items.len()),
                false,
            );
            app.ai_worker
                .translate_batch_job(app.ai_config.clone(), items, ctx.clone());
        }
    }
}

fn collect_batch_inputs(app: &GtasaEditorApp) -> Vec<AiTranslationInput> {
    let rows = match app.ai_batch_scope {
        BatchScope::CurrentFilteredRows => app.rows.clone(),
        BatchScope::UntranslatedInTable | BatchScope::AllInTable | BatchScope::ModifiedInTable => {
            let filter = match app.ai_batch_scope {
                BatchScope::ModifiedInTable => EntryFilterKind::Modified,
                _ => EntryFilterKind::All,
            };
            let query = EntryQuery {
                table: app.selected_table.clone(),
                search: String::new(),
                use_regex: false,
                filter,
                offset: 0,
                limit: usize::MAX,
            };
            app.service
                .query_entries(&query)
                .map(|p| p.entries)
                .unwrap_or_default()
        }
    };

    let limit = if app.ai_batch_limit == 0 {
        usize::MAX
    } else {
        app.ai_batch_limit
    };

    rows.into_iter()
        .filter(|row| {
            let source = row.reference_text.as_deref().unwrap_or(&row.text);
            if !is_translatable_entry(source) {
                return false;
            }
            if app.ai_batch_scope == BatchScope::UntranslatedInTable {
                if row.ai_pending {
                    return false;
                }
                return match &row.reference_text {
                    Some(ref_txt) => &row.text == ref_txt,
                    None => !row.modified,
                };
            }
            true
        })
        .take(limit)
        .map(|row| {
            let source_text = row.reference_text.clone().unwrap_or_else(|| row.text.clone());
            let current_text = row.reference_text.map(|_| row.text);
            AiTranslationInput {
                table: row.table,
                crc32: row.crc32,
                key: row.key,
                source_text,
                current_text,
            }
        })
        .collect()
}
