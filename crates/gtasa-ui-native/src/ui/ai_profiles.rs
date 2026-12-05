//! Saved AI profile switcher and aligned grid editor inside the AI Menu.

use crate::app::GtasaEditorApp;
use crate::theme::Palette;
use egui::{Grid, RichText};
use gtasa_service::{save_ai_config, AiProviderPreset};

pub(super) fn render_profile_editor(
    app: &mut GtasaEditorApp,
    ui: &mut egui::Ui,
    pal: &Palette,
) {
    let profiles_meta: Vec<(String, String, AiProviderPreset)> = app
        .ai_config
        .profiles
        .iter()
        .map(|p| (p.id.clone(), p.name.clone(), p.provider))
        .collect();
    let active_id = app.ai_config.active_profile_id.clone();
    let active_label = {
        let p = app.ai_config.active_profile();
        format!("{} ({})", p.name, p.provider.display_name())
    };

    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new("Saved AI Profiles").strong());
        ui.add_space(4.0);

        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("ai_saved_profile_combo")
                .selected_text(active_label)
                .width(270.0)
                .show_ui(ui, |ui| {
                    for (id, name, provider) in &profiles_meta {
                        let lbl = format!("{name} ({})", provider.display_name());
                        if ui.selectable_label(active_id == *id, lbl).clicked() {
                            app.ai_config.select_profile(id);
                            let _ = save_ai_config(&app.ai_config);
                        }
                    }
                });
            if ui.button("+ New").clicked() {
                let cur_provider = app.ai_config.active_provider();
                app.ai_config.add_profile(cur_provider);
                let _ = save_ai_config(&app.ai_config);
            }
            let can_del = app.ai_config.profiles.len() > 1;
            if ui.add_enabled(can_del, egui::Button::new("Delete")).clicked() {
                app.ai_config.delete_active_profile();
                let _ = save_ai_config(&app.ai_config);
            }
        });

        ui.add_space(6.0);
        let show_key = app.ai_show_api_key;
        let mut changed = false;
        let profile = app.ai_config.active_profile_mut();

        Grid::new("ai_profile_grid")
            .num_columns(2)
            .spacing([12.0, 6.0])
            .show(ui, |ui| {
                ui.label("Profile Name:");
                if ui
                    .add(egui::TextEdit::singleline(&mut profile.name).desired_width(300.0))
                    .changed()
                {
                    changed = true;
                }
                ui.end_row();

                ui.label("Provider:");
                let prev = profile.provider;
                egui::ComboBox::from_id_salt("ai_provider_combo")
                    .selected_text(profile.provider.display_name())
                    .width(300.0)
                    .show_ui(ui, |ui| {
                        ui.label(RichText::new("LLM AI SDK (genai)").small().weak());
                        for &preset in AiProviderPreset::LLM_PRESETS {
                            ui.selectable_value(&mut profile.provider, preset, preset.display_name());
                        }
                        ui.separator();
                        ui.label(
                            RichText::new("Official Translation SDKs (Free Tier)")
                                .small()
                                .weak(),
                        );
                        for &preset in AiProviderPreset::MT_SDK_PRESETS {
                            ui.selectable_value(&mut profile.provider, preset, preset.display_name());
                        }
                    });
                if profile.provider != prev {
                    profile.model.clear();
                    changed = true;
                }
                ui.end_row();

                if profile.provider.supports_custom_endpoint() {
                    ui.label("Endpoint:");
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut profile.custom_endpoint)
                                .hint_text("Optional custom OpenAI-compatible base URL")
                                .desired_width(300.0),
                        )
                        .changed()
                    {
                        changed = true;
                    }
                    ui.end_row();
                }

                match profile.provider {
                    AiProviderPreset::GoogleCloudTranslate => {
                        ui.label("GCP Project ID:");
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut profile.project_id)
                                    .hint_text("my-gcp-project (uses ADC / GOOGLE_APPLICATION_CREDENTIALS)")
                                    .desired_width(300.0),
                            )
                            .changed()
                        {
                            changed = true;
                        }
                        ui.end_row();
                    }
                    AiProviderPreset::AwsTranslate => {
                        ui.label("Access Key ID:");
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut profile.api_key)
                                    .password(!show_key)
                                    .hint_text("AWS Access Key ID...")
                                    .desired_width(300.0),
                            )
                            .changed()
                        {
                            changed = true;
                        }
                        ui.end_row();

                        ui.label("Secret Key:");
                        ui.horizontal(|ui| {
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut profile.secret_key)
                                        .password(!show_key)
                                        .hint_text("AWS Secret Access Key...")
                                        .desired_width(245.0),
                                )
                                .changed()
                            {
                                changed = true;
                            }
                            if ui.button(if show_key { "Hide" } else { "Show" }).clicked() {
                                app.ai_show_api_key = !app.ai_show_api_key;
                            }
                        });
                        ui.end_row();

                        ui.label("AWS Region:");
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut profile.region)
                                    .hint_text("us-east-1 (default if blank)")
                                    .desired_width(300.0),
                            )
                            .changed()
                        {
                            changed = true;
                        }
                        ui.end_row();
                    }
                    _ => {
                        let requires_key = profile.provider.requires_api_key();
                        let key_hint = if profile.provider == AiProviderPreset::DeepL {
                            "DeepL Auth Key (free keys end with :fx)..."
                        } else if requires_key {
                            "Paste provider API key..."
                        } else {
                            "Optional for local/custom..."
                        };
                        ui.label("API Key:");
                        ui.horizontal(|ui| {
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut profile.api_key)
                                        .password(!show_key)
                                        .hint_text(key_hint)
                                        .desired_width(245.0),
                                )
                                .changed()
                            {
                                changed = true;
                            }
                            if ui.button(if show_key { "Hide" } else { "Show" }).clicked() {
                                app.ai_show_api_key = !app.ai_show_api_key;
                            }
                        });
                        ui.end_row();
                    }
                }
            });

        if changed {
            let _ = save_ai_config(&app.ai_config);
        }

        let active_p = app.ai_config.active_profile();
        let creds_ok = match active_p.provider {
            AiProviderPreset::GoogleCloudTranslate => !active_p.project_id.trim().is_empty(),
            AiProviderPreset::AwsTranslate => {
                !active_p.api_key.trim().is_empty() && !active_p.secret_key.trim().is_empty()
            }
            _ => !active_p.api_key.trim().is_empty() || !active_p.provider.requires_api_key(),
        };
        let status = if creds_ok {
            RichText::new("Profile & credentials saved locally.").small().color(pal.ok)
        } else {
            RichText::new("Enter required credentials to enable translation.")
                .small()
                .color(pal.warn)
        };
        ui.label(status);
    });
}
