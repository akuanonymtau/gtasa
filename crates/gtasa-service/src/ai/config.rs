//! Persistent AI provider configuration, API keys, and localization preferences.

use super::providers::AiProviderPreset;
use super::AiError;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

const DEFAULT_STYLE_INSTRUCTIONS: &str = "\
- Translate naturally and idiomatically like an official GTA: San Andreas localization, NOT literal word-for-word translation.\n\
- Match 1990s Los Santos street/gang/hip-hop tone for dialogue, and keep HUD/menu strings concise.\n\
- Preserve iconic GTA, automotive, and slang terms instead of translating literally (e.g., keep 'Lowrider' as 'Lowrider', NOT 'pengendara rendah'; keep 'Grove Street', 'Ballas', 'Vagos', 'Drive-by', 'Homie', 'Respect', \"Pay 'n' Spray\", 'Ammu-Nation', 'Los Santos', 'San Fierro', 'Las Venturas', 'CJ', 'Big Smoke', 'Sweet', 'Ryder', 'OG Loc').\n\
- Preserve every GTA SA formatting tag (~z~, ~n~, ~r~, ~g~, ~b~, ~y~, ~w~, ~h~, ~s~, ~1~, ~a~, ~k~~...~, ~u~, ~d~, ~<~, ~>~) exactly intact.";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AiConfig {
    pub provider: AiProviderPreset,
    pub api_keys: HashMap<String, String>,
    pub models_by_provider: HashMap<String, String>,
    pub cached_models: HashMap<String, Vec<String>>,
    pub custom_endpoint: String,
    pub target_language: String,
    pub style_instructions: String,
    pub temperature: f32,
    pub batch_size: usize,
}

impl Default for AiConfig {
    fn default() -> Self {
        Self {
            provider: AiProviderPreset::Gemini,
            api_keys: HashMap::new(),
            models_by_provider: HashMap::new(),
            cached_models: HashMap::new(),
            custom_endpoint: String::new(),
            target_language: "Indonesian (Bahasa Indonesia)".to_string(),
            style_instructions: DEFAULT_STYLE_INSTRUCTIONS.to_string(),
            temperature: 0.3,
            batch_size: 15,
        }
    }
}

impl AiConfig {
    pub fn active_api_key(&self) -> &str {
        self.api_keys
            .get(self.provider.id())
            .map(String::as_str)
            .unwrap_or("")
    }

    pub fn active_api_key_mut(&mut self) -> &mut String {
        self.api_keys
            .entry(self.provider.id().to_string())
            .or_default()
    }

    pub fn active_model(&self) -> &str {
        self.models_by_provider
            .get(self.provider.id())
            .map(String::as_str)
            .unwrap_or("")
    }

    pub fn set_active_model(&mut self, model: String) {
        self.models_by_provider
            .insert(self.provider.id().to_string(), model);
    }

    pub fn active_cached_models(&self) -> &[String] {
        self.cached_models
            .get(self.provider.id())
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    pub fn set_cached_models(&mut self, models: Vec<String>) {
        self.cached_models
            .insert(self.provider.id().to_string(), models);
    }

    pub fn is_ready(&self) -> bool {
        let has_model = !self.active_model().trim().is_empty();
        let has_key = !self.provider.requires_api_key() || !self.active_api_key().trim().is_empty();
        let has_custom_ep =
            self.provider != AiProviderPreset::CustomOpenAi || !self.custom_endpoint.trim().is_empty();
        has_model && has_key && has_custom_ep
    }

    pub fn reset_style_defaults(&mut self) {
        self.style_instructions = DEFAULT_STYLE_INSTRUCTIONS.to_string();
    }
}

pub fn ai_config_path() -> PathBuf {
    #[cfg(target_os = "windows")]
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    #[cfg(not(target_os = "windows"))]
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));

    base.join("gtasa-editor").join("ai_config.json")
}

pub fn load_ai_config() -> AiConfig {
    let path = ai_config_path();
    if let Ok(raw) = fs::read_to_string(path) {
        if let Ok(cfg) = serde_json::from_str::<AiConfig>(&raw) {
            return cfg;
        }
    }
    AiConfig::default()
}

pub fn save_ai_config(cfg: &AiConfig) -> Result<PathBuf, AiError> {
    let path = ai_config_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let data = serde_json::to_vec_pretty(cfg)
        .map_err(|e| AiError::InvalidResponse(format!("failed to serialize AI config: {e}")))?;
    fs::write(&path, data)?;
    Ok(path)
}
