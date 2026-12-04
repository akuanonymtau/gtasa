//! Handles completed background AI SDK events inside `GtasaEditorApp`.

use crate::ai_worker::AiWorkerEvent;
use crate::app::GtasaEditorApp;
use gtasa_service::save_ai_config;

impl GtasaEditorApp {
    pub(crate) fn poll_ai_events(&mut self, ctx: &egui::Context) {
        for ev in self.ai_worker.drain_events(ctx) {
            match ev {
                AiWorkerEvent::ModelsFetched { profile_id, result } => match result {
                    Ok(models) => {
                        let count = models.len();
                        if let Some(p) = self
                            .ai_config
                            .profiles
                            .iter_mut()
                            .find(|p| p.id == profile_id)
                        {
                            if p.model.trim().is_empty() {
                                if let Some(first) = models.first() {
                                    p.model = first.clone();
                                }
                            }
                        }
                        self.ai_config.set_cached_models_for(&profile_id, models);
                        let _ = save_ai_config(&self.ai_config);
                        self.set_status(format!("Fetched {count} online model(s)."), false);
                    }
                    Err(e) => self.set_status(format!("Model fetch failed: {e}"), true),
                },
                AiWorkerEvent::SingleTranslated {
                    table,
                    crc32,
                    result,
                } => match result {
                    Ok(text) => {
                        if self.selected_entry.as_ref() == Some(&(table.clone(), crc32)) {
                            self.editor_buffer = text;
                            self.editor_dirty = true;
                        } else {
                            let _ = self.service.apply_ai_translation(&table, crc32, text);
                            self.sync_after_service_change();
                        }
                        self.set_status("AI translation ready — review and click Apply.", false);
                    }
                    Err(e) => self.set_status(format!("AI translate failed: {e}"), true),
                },
                AiWorkerEvent::BatchChunk {
                    done,
                    total,
                    outputs,
                    item_errors,
                } => {
                    for out in outputs {
                        let _ = self.service.apply_ai_translation(
                            &out.table,
                            out.crc32,
                            out.translated_text,
                        );
                    }
                    self.sync_after_service_change();
                    let extra = if item_errors > 0 {
                        format!(" ({item_errors} skipped in chunk)")
                    } else {
                        String::new()
                    };
                    self.set_status(format!("AI batch translating... ({done}/{total}){extra}"), false);
                }
                AiWorkerEvent::BatchFinished {
                    total_applied,
                    total_failed,
                    cancelled,
                    error,
                } => {
                    let skip_note = if total_failed > 0 {
                        format!(", {total_failed} skipped")
                    } else {
                        String::new()
                    };
                    if let Some(err) = error {
                        self.set_status(
                            format!("AI batch stopped after {total_applied} entries{skip_note}: {err}"),
                            true,
                        );
                    } else if cancelled {
                        self.set_status(
                            format!("AI batch cancelled ({total_applied} staged in AI Review{skip_note})."),
                            false,
                        );
                    } else {
                        self.set_status(
                            format!("AI batch complete: {total_applied} staged in AI Review{skip_note}."),
                            false,
                        );
                    }
                }
            }
        }
    }
}
