//! Pure-SDK AI localization module built over the `genai` crate.

pub mod batch;
pub mod client;
pub mod config;
pub mod filter;
pub mod languages;
pub mod mt_client;
pub mod prompt;
pub mod providers;
pub mod tag_mask;

pub use batch::{expand_chunk_results, plan_translation_batches, BatchTarget, PlannedChunk};
pub use client::{fetch_available_models, translate_batch, translate_batch_resilient};
pub use config::{ai_config_path, load_ai_config, save_ai_config, AiConfig, AiProfile};
pub use filter::is_translatable_entry;
pub use languages::{filter_languages, LanguageOption, LANGUAGE_CATALOG};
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profiles_can_be_added_switched_and_deleted() {
        let mut cfg = AiConfig::default();
        assert_eq!(cfg.profiles.len(), 1);
        assert_eq!(cfg.active_provider(), AiProviderPreset::Gemini);

        let p2 = cfg.add_profile(AiProviderPreset::Groq);
        cfg.active_profile_mut().api_key = "gsk_test_123".to_string();
        cfg.active_profile_mut().model = "llama-model".to_string();
        assert_eq!(cfg.profiles.len(), 2);
        assert!(cfg.is_ready());

        cfg.select_profile("profile-1");
        assert_eq!(cfg.active_provider(), AiProviderPreset::Gemini);
        assert!(!cfg.is_ready());

        cfg.select_profile(&p2);
        assert_eq!(cfg.active_provider(), AiProviderPreset::Groq);
        assert_eq!(cfg.active_profile().api_key, "gsk_test_123");

        assert!(cfg.delete_active_profile());
        assert_eq!(cfg.profiles.len(), 1);
        assert!(!cfg.delete_active_profile());
    }
}
