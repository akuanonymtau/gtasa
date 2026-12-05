//! Multi-channel background worker for concurrent AI model discovery and translation.

use gtasa_service::{
    expand_chunk_results, fetch_available_models, plan_translation_batches, translate_batch,
    translate_batch_resilient, AiConfig, AiTranslationInput, AiTranslationOutput,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;

pub enum AiWorkerEvent {
    ModelsFetched {
        profile_id: String,
        result: Result<Vec<String>, String>,
    },
    SingleTranslated {
        table: String,
        crc32: u32,
        result: Result<String, String>,
    },
    BatchChunk {
        done: usize,
        total: usize,
        outputs: Vec<AiTranslationOutput>,
        item_errors: usize,
    },
    BatchFinished {
        total_applied: usize,
        total_failed: usize,
        cancelled: bool,
        error: Option<String>,
    },
}

pub struct AiWorker {
    receivers: Vec<Receiver<AiWorkerEvent>>,
    cancel_flag: Arc<AtomicBool>,
    pub fetching_models: bool,
    pub translating_single: bool,
    pub batch_running: bool,
    pub batch_done: usize,
    pub batch_total: usize,
}

impl AiWorker {
    pub fn new() -> Self {
        Self {
            receivers: Vec::new(),
            cancel_flag: Arc::new(AtomicBool::new(false)),
            fetching_models: false,
            translating_single: false,
            batch_running: false,
            batch_done: 0,
            batch_total: 0,
        }
    }

    pub fn is_busy(&self) -> bool {
        self.fetching_models || self.translating_single || self.batch_running
    }

    pub fn request_cancel(&self) {
        self.cancel_flag.store(true, Ordering::SeqCst);
    }

    pub fn fetch_models(&mut self, cfg: AiConfig, ctx: egui::Context) {
        let (tx, rx) = mpsc::channel();
        self.receivers.push(rx);
        self.fetching_models = true;
        let profile_id = cfg.active_profile().id.clone();

        std::thread::spawn(move || {
            let res = fetch_available_models(&cfg).map_err(|e| e.to_string());
            let _ = tx.send(AiWorkerEvent::ModelsFetched {
                profile_id,
                result: res,
            });
            ctx.request_repaint();
        });
    }

    pub fn translate_single(
        &mut self,
        cfg: AiConfig,
        input: AiTranslationInput,
        ctx: egui::Context,
    ) {
        let (tx, rx) = mpsc::channel();
        self.receivers.push(rx);
        self.translating_single = true;
        let table = input.table.clone();
        let crc32 = input.crc32;

        std::thread::spawn(move || {
            let res = translate_batch(&cfg, &[input])
                .map_err(|e| e.to_string())
                .and_then(|mut outs| {
                    outs.pop()
                        .map(|o| o.translated_text)
                        .ok_or_else(|| "Empty AI translation output".to_string())
                });
            let _ = tx.send(AiWorkerEvent::SingleTranslated {
                table,
                crc32,
                result: res,
            });
            ctx.request_repaint();
        });
    }

    pub fn translate_batch_job(
        &mut self,
        cfg: AiConfig,
        items: Vec<AiTranslationInput>,
        ctx: egui::Context,
    ) {
        let (tx, rx) = mpsc::channel();
        self.receivers.push(rx);
        self.cancel_flag = Arc::new(AtomicBool::new(false));
        let cancel = self.cancel_flag.clone();

        let chunks = plan_translation_batches(items, cfg.batch_size);
        let total: usize = chunks.iter().map(|c| c.total_targets()).sum();

        self.batch_running = true;
        self.batch_done = 0;
        self.batch_total = total;

        std::thread::spawn(move || {
            let (mut done, mut total_applied, mut total_failed) = (0, 0, 0);
            let (mut error, mut cancelled) = (None, false);

            for chunk in chunks {
                if cancel.load(Ordering::SeqCst) {
                    cancelled = true;
                    break;
                }
                let chunk_targets = chunk.total_targets();
                match translate_batch_resilient(&cfg, &chunk.inputs) {
                    Ok(results) => {
                        let (outputs, item_errors) = expand_chunk_results(results, &chunk.targets);
                        done += chunk_targets;
                        total_applied += outputs.len();
                        total_failed += item_errors;
                        let _ = tx.send(AiWorkerEvent::BatchChunk {
                            done,
                            total,
                            outputs,
                            item_errors,
                        });
                        ctx.request_repaint();
                    }
                    Err(gtasa_service::AiError::InvalidResponse(_)) => {
                        // Skip only the malformed chunk instead of aborting the whole batch.
                        done += chunk_targets;
                        total_failed += chunk_targets;
                        let _ = tx.send(AiWorkerEvent::BatchChunk {
                            done,
                            total,
                            outputs: Vec::new(),
                            item_errors: chunk_targets,
                        });
                        ctx.request_repaint();
                    }
                    Err(e) => {
                        error = Some(e.to_string());
                        break;
                    }
                }
            }

            let _ = tx.send(AiWorkerEvent::BatchFinished {
                total_applied,
                total_failed,
                cancelled,
                error,
            });
            ctx.request_repaint();
        });
    }

    pub fn drain_events(&mut self, ctx: &egui::Context) -> Vec<AiWorkerEvent> {
        let mut events = Vec::new();
        self.receivers.retain(|rx| {
            loop {
                match rx.try_recv() {
                    Ok(ev) => {
                        match &ev {
                            AiWorkerEvent::ModelsFetched { .. } => self.fetching_models = false,
                            AiWorkerEvent::SingleTranslated { .. } => self.translating_single = false,
                            AiWorkerEvent::BatchChunk { done, total, .. } => {
                                self.batch_done = *done;
                                self.batch_total = *total;
                            }
                            AiWorkerEvent::BatchFinished { .. } => self.batch_running = false,
                        }
                        events.push(ev);
                    }
                    Err(TryRecvError::Empty) => return true,
                    Err(TryRecvError::Disconnected) => return false,
                }
            }
        });
        if self.is_busy() {
            ctx.request_repaint();
        }
        events
    }
}
