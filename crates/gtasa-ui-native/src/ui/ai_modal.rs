//! Aligned AI Localization Menu modal using grouped cards and 2-column grids.

use super::ai_batch::render_ai_batch_tab;
use super::ai_profiles::render_profile_editor;
use crate::app::GtasaEditorApp;
use crate::theme::Palette;
use egui::{Grid, RichText};
use gtasa_service::save_ai_config;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AiModalTab {
    #[default]
    Settings,
    Batch,
}

pub fn render_ai_modal(app: &mut GtasaEditorApp, ctx: &egui::Context, pal: &Palette) {
    if !app.ai_modal_open {
        return;
    }

    let mut open = app.ai_modal_open;
    egui::Window::new("AI Localization Menu (Pure SDK)")
        .open(&mut open)
        .resizable(true)
        .default_width(520.0)
        .min_width(470.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut app.ai_modal_tab, AiModalTab::Settings, "SDK & Profiles");
                ui.selectable_value(&mut app.ai_modal_tab, AiModalTab::Batch, "Batch Translate");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let status = if app.ai_config.is_ready() {
                        RichText::new("Ready").small().color(pal.ok).strong()
                    } else {
                        RichText::new("Needs Setup").small().color(pal.warn)
                    };
                    ui.label(status);
                });
            });
            ui.separator();

            match app.ai_modal_tab {
                AiModalTab::Settings => render_settings_tab(app, ctx, ui, pal),
                AiModalTab::Batch => render_ai_batch_tab(app, ctx, ui, pal),
            }
        });
    app.ai_modal_open = open;
}

fn render_settings_tab(
    app: &mut GtasaEditorApp,
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    pal: &Palette,
) {
    egui::ScrollArea::vertical().max_height(560.0).show(ui, |ui| {
        render_profile_editor(app, ui, pal);
        ui.add_space(6.0);
        if app.ai_config.active_provider().is_mt_sdk() {
            render_mt_sdk_info_card(ui, pal);
        } else {
            render_model_card(app, ctx, ui, pal);
        }
        ui.add_space(6.0);
        render_localization_card(app, ui);
        ui.add_space(6.0);

        if ui.button("Save All AI Settings").clicked() {
            match save_ai_config(&app.ai_config) {
                Ok(path) => app.set_status(format!("Saved AI settings to {}", path.display()), false),
                Err(e) => app.set_status(format!("Failed to save AI config: {e}"), true),
            }
        }
    });
}

fn render_model_card(
    app: &mut GtasaEditorApp,
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    pal: &Palette,
) {
    let cached: Vec<String> = app.ai_config.active_cached_models().to_vec();
    let mut selected = app.ai_config.active_model().to_string();
    let needle = app.ai_model_filter.trim().to_ascii_lowercase();

    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(RichText::new("Online Model Selection").strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let busy = app.ai_worker.fetching_models;
                let lbl = if busy { "Fetching..." } else { "Fetch Online Models" };
                if ui.add_enabled(!busy, egui::Button::new(lbl)).clicked() {
                    app.ai_worker.fetch_models(app.ai_config.clone(), ctx.clone());
                    app.set_status("Fetching live available models via AI SDK...", false);
                }
                ui.label(
                    RichText::new(format!("{} model(s)", cached.len()))
                        .small()
                        .color(pal.muted),
                );
            });
        });
        ui.add_space(4.0);

        Grid::new("ai_model_grid")
            .num_columns(2)
            .spacing([12.0, 6.0])
            .show(ui, |ui| {
                ui.label("Search Filter:");
                ui.add(
                    egui::TextEdit::singleline(&mut app.ai_model_filter)
                        .hint_text("Filter fetched models...")
                        .desired_width(300.0),
                );
                ui.end_row();

                ui.label("Online Model:");
                let display = if selected.is_empty() { "<Select fetched model>" } else { selected.as_str() };
                egui::ComboBox::from_id_salt("ai_model_combo")
                    .selected_text(display)
                    .width(300.0)
                    .show_ui(ui, |ui| {
                        if cached.is_empty() {
                            ui.label(RichText::new("Click 'Fetch Online Models' first.").small().weak());
                        } else {
                            for m in &cached {
                                if !needle.is_empty() && !m.to_ascii_lowercase().contains(&needle) {
                                    continue;
                                }
                                if ui.selectable_label(selected == *m, m).clicked() {
                                    selected = m.clone();
                                }
                            }
                        }
                    });
                ui.end_row();

                ui.label("Active Model ID:");
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut selected)
                            .hint_text("Selected or custom model ID...")
                            .desired_width(300.0),
                    )
                    .changed()
                    || selected != app.ai_config.active_model()
                {
                    app.ai_config.active_profile_mut().model = selected;
                    let _ = save_ai_config(&app.ai_config);
                }
                ui.end_row();
            });
    });
}

fn render_mt_sdk_info_card(ui: &mut egui::Ui, pal: &Palette) {
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new("Official Translation SDK Pipeline").strong());
        ui.add_space(4.0);
        ui.label(
            RichText::new(
                "System-controlled 4-stage pipeline: Filter translatable entries -> Mask ~...~ tags -> Official Vendor SDK -> Unmask, normalize & lint before staging.",
            )
            .small()
            .color(pal.muted),
        );
    });
}

fn render_localization_card(app: &mut GtasaEditorApp, ui: &mut egui::Ui) {
    let is_mt = app.ai_config.active_provider().is_mt_sdk();
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new("Localization & Batch Tuning").strong());
        ui.add_space(4.0);

        Grid::new("ai_tuning_grid")
            .num_columns(2)
            .spacing([12.0, 6.0])
            .show(ui, |ui| {
                ui.label("Target Language:");
                ui.add(
                    egui::TextEdit::singleline(&mut app.ai_config.target_language)
                        .desired_width(300.0),
                );
                ui.end_row();

                if !is_mt {
                    ui.label("Temperature:");
                    ui.add(
                        egui::Slider::new(&mut app.ai_config.temperature, 0.0..=1.2).step_by(0.05),
                    );
                    ui.end_row();
                }

                ui.label("Batch Chunk Size:");
                ui.add(egui::DragValue::new(&mut app.ai_config.batch_size).range(1..=200));
                ui.end_row();
            });

        if !is_mt {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Natural GTA SA Style & Glossary Rules").small().strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Reset Defaults").clicked() {
                        app.ai_config.reset_style_defaults();
                    }
                });
            });
            ui.add(
                egui::TextEdit::multiline(&mut app.ai_config.style_instructions)
                    .desired_rows(4)
                    .desired_width(f32::INFINITY),
            );
        }
    });
}
