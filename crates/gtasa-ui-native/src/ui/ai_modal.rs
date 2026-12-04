//! Dedicated AI Menu modal for SDK provider setup, live model discovery, and batch translation.

use super::ai_batch::render_ai_batch_tab;
use crate::app::GtasaEditorApp;
use crate::theme::Palette;
use egui::RichText;
use gtasa_service::{save_ai_config, AiProviderPreset};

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
        .default_width(540.0)
        .min_width(440.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut app.ai_modal_tab, AiModalTab::Settings, "SDK & Models");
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
    egui::ScrollArea::vertical().max_height(520.0).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label("Provider:");
            egui::ComboBox::from_id_salt("ai_provider_combo")
                .selected_text(app.ai_config.provider.display_name())
                .width(260.0)
                .show_ui(ui, |ui| {
                    for &preset in AiProviderPreset::ALL {
                        ui.selectable_value(
                            &mut app.ai_config.provider,
                            preset,
                            preset.display_name(),
                        );
                    }
                });
        });

        if app.ai_config.provider.supports_custom_endpoint() {
            ui.horizontal(|ui| {
                ui.label("Endpoint:");
                ui.add(
                    egui::TextEdit::singleline(&mut app.ai_config.custom_endpoint)
                        .hint_text("Optional custom OpenAI-compatible base URL")
                        .desired_width(f32::INFINITY),
                );
            });
        }

        ui.horizontal(|ui| {
            ui.label("API Key:");
            let requires_key = app.ai_config.provider.requires_api_key();
            let show_key = app.ai_show_api_key;
            let key_buf = app.ai_config.active_api_key_mut();
            ui.add(
                egui::TextEdit::singleline(key_buf)
                    .password(!show_key)
                    .hint_text(if requires_key {
                        "Paste provider API key..."
                    } else {
                        "Optional for local/custom..."
                    })
                    .desired_width(290.0),
            );
            if ui.button(if show_key { "Hide" } else { "Show" }).clicked() {
                app.ai_show_api_key = !app.ai_show_api_key;
            }
        });

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let busy = app.ai_worker.fetching_models;
            let lbl = if busy { "Fetching Online Models..." } else { "Fetch Online Models" };
            if ui.add_enabled(!busy, egui::Button::new(lbl)).clicked() {
                app.ai_worker.fetch_models(app.ai_config.clone(), ctx.clone());
                app.set_status("Fetching live available models via AI SDK...", false);
            }
            let cached_len = app.ai_config.active_cached_models().len();
            ui.label(RichText::new(format!("{cached_len} online model(s)")).small().color(pal.muted));
        });

        render_model_picker(app, ui);

        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Target Language:");
            ui.add(egui::TextEdit::singleline(&mut app.ai_config.target_language).desired_width(220.0));
        });
        ui.horizontal(|ui| {
            ui.label("Temperature:");
            ui.add(egui::Slider::new(&mut app.ai_config.temperature, 0.0..=1.2).step_by(0.05));
            ui.label("Batch:");
            ui.add(egui::DragValue::new(&mut app.ai_config.batch_size).range(1..=40));
        });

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
                .desired_rows(5)
                .desired_width(f32::INFINITY),
        );

        ui.add_space(6.0);
        if ui.button("Save AI Settings").clicked() {
            match save_ai_config(&app.ai_config) {
                Ok(path) => app.set_status(format!("Saved AI config to {}", path.display()), false),
                Err(e) => app.set_status(format!("Failed to save AI config: {e}"), true),
            }
        }
    });
}

fn render_model_picker(app: &mut GtasaEditorApp, ui: &mut egui::Ui) {
    let cached: Vec<String> = app.ai_config.active_cached_models().to_vec();
    let mut selected = app.ai_config.active_model().to_string();
    let needle = app.ai_model_filter.trim().to_ascii_lowercase();

    ui.horizontal(|ui| {
        ui.label("Model:");
        let display = if selected.is_empty() { "<Select fetched model>" } else { selected.as_str() };
        egui::ComboBox::from_id_salt("ai_model_combo")
            .selected_text(display)
            .width(260.0)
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
        ui.add(
            egui::TextEdit::singleline(&mut app.ai_model_filter)
                .hint_text("Filter models...")
                .desired_width(140.0),
        );
    });

    ui.horizontal(|ui| {
        ui.label("Active Model ID:");
        if ui
            .add(
                egui::TextEdit::singleline(&mut selected)
                    .hint_text("Fetched or custom model ID...")
                    .desired_width(f32::INFINITY),
            )
            .changed()
            || selected != app.ai_config.active_model()
        {
            app.ai_config.set_active_model(selected);
        }
    });
}
