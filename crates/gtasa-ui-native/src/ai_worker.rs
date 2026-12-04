//! Background worker for non-blocking AI model discovery and GXT translation.

use gtasa_service::{
    fetch_available_models, translate_batch, AiConfig, AiTranslationInput, AiTranslationOutput,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;

pub enum AiWorkerEvent {
    ModelsFetched {
        provider_id: String,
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
    },
    BatchFinished {
        total_applied: usize,
        cancelled: bool,
        error: Option<String>,
    },
}

pub struct AiWorker {
    rx: Option<Receiver<AiWorkerEvent>>,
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
            rx: None,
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
        self.rx = Some(rx);
        self.fetching_models = true;
        let provider_id = cfg.provider.id().to_string();

        std::thread::spawn(move || {
            let res = fetch_available_models(&cfg).map_err(|e| e.to_string());
            let _ = tx.send(AiWorkerEvent::ModelsFetched {
                provider_id,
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
        self.rx = Some(rx);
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
        self.rx = Some(rx);
        self.cancel_flag = Arc::new(AtomicBool::new(false));
        let cancel = self.cancel_flag.clone();

        self.batch_running = true;
        self.batch_done = 0;
        self.batch_total = items.len();

        std::thread::spawn(move || {
            let chunk_size = cfg.batch_size.clamp(1, 40);
            let total = items.len();
            let mut done = 0;
            let mut total_applied = 0;
            let mut error: Option<String> = None;
            let mut cancelled = false;

            for chunk in items.chunks(chunk_size) {
                if cancel.load(Ordering::SeqCst) {
                    cancelled = true;
                    break;
                }
                match translate_batch(&cfg, chunk) {
                    Ok(outputs) => {
                        done += chunk.len();
                        total_applied += outputs.len();
                        let _ = tx.send(AiWorkerEvent::BatchChunk {
                            done,
                            total,
                            outputs,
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
                cancelled,
                error,
            });
            ctx.request_repaint();
        });
    }

    pub fn drain_events(&mut self, ctx: &egui::Context) -> Vec<AiWorkerEvent> {
        let mut events = Vec::new();
        if let Some(rx) = &self.rx {
            while let Ok(ev) = rx.try_recv() {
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
        }
        if self.is_busy() {
            ctx.request_repaint();
        }
        events
    }
}
