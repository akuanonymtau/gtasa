//! AI & Machine Translation provider presets mapped directly to official Rust SDKs.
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
    DeepL,
    GoogleCloudTranslate,
    AwsTranslate,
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
        AiProviderPreset::DeepL,
        AiProviderPreset::GoogleCloudTranslate,
        AiProviderPreset::AwsTranslate,
    ];

    pub const LLM_PRESETS: &'static [AiProviderPreset] = &[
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

    pub const MT_SDK_PRESETS: &'static [AiProviderPreset] = &[
        AiProviderPreset::DeepL,
        AiProviderPreset::GoogleCloudTranslate,
        AiProviderPreset::AwsTranslate,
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
            Self::DeepL => "deepl",
            Self::GoogleCloudTranslate => "google_cloud_translate",
            Self::AwsTranslate => "aws_translate",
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
            Self::DeepL => "DeepL SDK (Free/Pro)",
            Self::GoogleCloudTranslate => "Google Cloud Translate v3 SDK",
            Self::AwsTranslate => "Amazon Translate SDK",
        }
    }

    /// Returns `true` when this preset uses an official Machine Translation SDK
    /// rather than an LLM chat-completion SDK (`genai`).
    pub fn is_mt_sdk(&self) -> bool {
        matches!(
            self,
            Self::DeepL | Self::GoogleCloudTranslate | Self::AwsTranslate
        )
    }

    pub fn adapter_kind(&self) -> Option<AdapterKind> {
        match self {
            Self::Gemini => Some(AdapterKind::Gemini),
            Self::Groq => Some(AdapterKind::Groq),
            Self::OpenAi | Self::CustomOpenAi => Some(AdapterKind::OpenAI),
            Self::OpenRouter => Some(AdapterKind::OpenRouter),
            Self::DeepSeek => Some(AdapterKind::DeepSeek),
            Self::Ollama => Some(AdapterKind::Ollama),
            Self::Anthropic => Some(AdapterKind::Anthropic),
            Self::Xai => Some(AdapterKind::Xai),
            Self::Together => Some(AdapterKind::Together),
            Self::Fireworks => Some(AdapterKind::Fireworks),
            Self::DeepL | Self::GoogleCloudTranslate | Self::AwsTranslate => None,
        }
    }

    pub fn requires_api_key(&self) -> bool {
        !matches!(
            self,
            Self::Ollama | Self::CustomOpenAi | Self::GoogleCloudTranslate
        )
    }

    pub fn supports_custom_endpoint(&self) -> bool {
        matches!(self, Self::CustomOpenAi | Self::Ollama)
    }
}
