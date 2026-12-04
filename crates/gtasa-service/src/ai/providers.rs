//! AI provider presets mapped directly to `genai::adapter::AdapterKind`.
//! No hardcoded API URLs or model names live in this crate.

use genai::adapter::AdapterKind;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AiProviderPreset {
    #[default]
    Gemini,
    Groq,
    OpenAi,
    OpenRouter,
    DeepSeek,
    Ollama,
    Anthropic,
    Xai,
    Together,
    Fireworks,
    CustomOpenAi,
}

impl AiProviderPreset {
    pub const ALL: &'static [AiProviderPreset] = &[
        AiProviderPreset::Gemini,
        AiProviderPreset::Groq,
        AiProviderPreset::OpenAi,
        AiProviderPreset::OpenRouter,
        AiProviderPreset::DeepSeek,
        AiProviderPreset::Ollama,
        AiProviderPreset::Anthropic,
        AiProviderPreset::Xai,
        AiProviderPreset::Together,
        AiProviderPreset::Fireworks,
        AiProviderPreset::CustomOpenAi,
    ];

    pub fn id(&self) -> &'static str {
        match self {
            Self::Gemini => "gemini",
            Self::Groq => "groq",
            Self::OpenAi => "openai",
            Self::OpenRouter => "openrouter",
            Self::DeepSeek => "deepseek",
            Self::Ollama => "ollama",
            Self::Anthropic => "anthropic",
            Self::Xai => "xai",
            Self::Together => "together",
            Self::Fireworks => "fireworks",
            Self::CustomOpenAi => "custom_openai",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Gemini => "Google Gemini",
            Self::Groq => "Groq",
            Self::OpenAi => "OpenAI",
            Self::OpenRouter => "OpenRouter",
            Self::DeepSeek => "DeepSeek",
            Self::Ollama => "Ollama (Local)",
            Self::Anthropic => "Anthropic",
            Self::Xai => "xAI (Grok)",
            Self::Together => "Together AI",
            Self::Fireworks => "Fireworks AI",
            Self::CustomOpenAi => "Custom (OpenAI-Compatible)",
        }
    }

    pub fn adapter_kind(&self) -> AdapterKind {
        match self {
            Self::Gemini => AdapterKind::Gemini,
            Self::Groq => AdapterKind::Groq,
            Self::OpenAi | Self::CustomOpenAi => AdapterKind::OpenAI,
            Self::OpenRouter => AdapterKind::OpenRouter,
            Self::DeepSeek => AdapterKind::DeepSeek,
            Self::Ollama => AdapterKind::Ollama,
            Self::Anthropic => AdapterKind::Anthropic,
            Self::Xai => AdapterKind::Xai,
            Self::Together => AdapterKind::Together,
            Self::Fireworks => AdapterKind::Fireworks,
        }
    }

    pub fn requires_api_key(&self) -> bool {
        !matches!(self, Self::Ollama | Self::CustomOpenAi)
    }

    pub fn supports_custom_endpoint(&self) -> bool {
        matches!(self, Self::CustomOpenAi | Self::Ollama)
    }
}
