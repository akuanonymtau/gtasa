//! Pure-SDK AI localization module built over the `genai` crate.

pub mod client;
pub mod config;
pub mod prompt;
pub mod providers;

pub use client::{fetch_available_models, translate_batch};
pub use config::{ai_config_path, load_ai_config, save_ai_config, AiConfig};
pub use prompt::{AiTranslationInput, AiTranslationOutput};
pub use providers::AiProviderPreset;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum AiError {
    #[error("missing API key for {0}")]
    MissingApiKey(String),
    #[error("invalid AI configuration: {0}")]
    InvalidConfig(String),
    #[error("AI SDK error: {0}")]
    Sdk(String),
    #[error("invalid AI response: {0}")]
    InvalidResponse(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}
