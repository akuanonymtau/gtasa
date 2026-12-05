//! Persistent AI profiles (provider + API key + model) and localization settings.

use super::providers::AiProviderPreset;
use super::AiError;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

const DEFAULT_STYLE_INSTRUCTIONS: &str = "\
- Natural, idiomatic GTA: San Andreas localization (90s Los Santos street/gang tone for dialogue; crisp HUD/menu labels).\n\
- Keep iconic terms untranslated: Lowrider, Grove Street, Ballas, Vagos, Drive-by, Homie, Respect, Pay 'n' Spray, Ammu-Nation, Los Santos, San Fierro, Las Venturas, CJ, Big Smoke, Sweet, Ryder, OG Loc.\n\
- Preserve all ~...~ tags (~z~, ~n~, ~r~, ~g~, ~b~, ~y~, ~w~, ~h~, ~s~, ~1~, ~a~, ~k~~...~, ~u~, ~d~, ~<~, ~>~) exactly intact.";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct AiProfile {
    pub id: String,
    pub name: String,
    pub provider: AiProviderPreset,
    pub api_key: String,
    pub secret_key: String,
    pub region: String,
    pub project_id: String,
    pub model: String,
    pub custom_endpoint: String,
}

impl Default for AiProfile {
    fn default() -> Self {
        Self {
            id: "profile-1".to_string(),
            name: "Default Profile".to_string(),
            provider: AiProviderPreset::Gemini,
            api_key: String::new(),
            secret_key: String::new(),
            region: String::new(),
            project_id: String::new(),
            model: String::new(),
            custom_endpoint: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AiConfig {
    pub profiles: Vec<AiProfile>,
    pub active_profile_id: String,
    pub cached_models: HashMap<String, Vec<String>>,
    pub target_language: String,
    pub style_instructions: String,
    pub temperature: f32,
    pub batch_size: usize,
}

impl Default for AiConfig {
    fn default() -> Self {
        let initial = AiProfile::default();
        let active_profile_id = initial.id.clone();
        Self {
            profiles: vec![initial],
            active_profile_id,
            cached_models: HashMap::new(),
            target_language: "Indonesian (Bahasa Indonesia)".to_string(),
            style_instructions: DEFAULT_STYLE_INSTRUCTIONS.to_string(),
            temperature: 0.3,
            batch_size: 60,
        }
    }
}

impl AiConfig {
    pub fn ensure_valid(&mut self) {
        if self.profiles.is_empty() {
            let p = AiProfile::default();
            self.active_profile_id = p.id.clone();
            self.profiles.push(p);
        }
        if !self.profiles.iter().any(|p| p.id == self.active_profile_id) {
            self.active_profile_id = self.profiles[0].id.clone();
        }
    }

    pub fn active_profile(&self) -> &AiProfile {
        self.profiles
            .iter()
            .find(|p| p.id == self.active_profile_id)
            .unwrap_or(&self.profiles[0])
    }

    pub fn active_profile_mut(&mut self) -> &mut AiProfile {
        self.ensure_valid();
        let idx = self.profiles.iter().position(|p| p.id == self.active_profile_id).unwrap_or(0);
        &mut self.profiles[idx]
    }

    pub fn select_profile(&mut self, id: &str) {
        if self.profiles.iter().any(|p| p.id == id) {
            self.active_profile_id = id.to_string();
        }
    }

    pub fn add_profile(&mut self, provider: AiProviderPreset) -> String {
        let mut n = self.profiles.len() + 1;
        let mut id = format!("profile-{n}");
        while self.profiles.iter().any(|p| p.id == id) {
            n += 1;
            id = format!("profile-{n}");
        }
        let profile = AiProfile {
            id: id.clone(),
            name: format!("{} #{n}", provider.display_name()),
            provider,
            api_key: String::new(),
            secret_key: String::new(),
            region: String::new(),
            project_id: String::new(),
            model: String::new(),
            custom_endpoint: String::new(),
        };
        self.profiles.push(profile);
        self.active_profile_id = id.clone();
        id
    }

    pub fn delete_active_profile(&mut self) -> bool {
        if self.profiles.len() <= 1 {
            return false;
        }
        let remove_id = self.active_profile_id.clone();
        self.profiles.retain(|p| p.id != remove_id);
        self.cached_models.remove(&remove_id);
        self.ensure_valid();
        true
    }

    pub fn active_provider(&self) -> AiProviderPreset {
        self.active_profile().provider
    }

    pub fn active_model(&self) -> &str {
        self.active_profile().model.as_str()
    }

    pub fn active_cached_models(&self) -> &[String] {
        let id = &self.active_profile().id;
        self.cached_models.get(id).map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn set_cached_models_for(&mut self, profile_id: &str, models: Vec<String>) {
        self.cached_models.insert(profile_id.to_string(), models);
    }

    pub fn is_ready(&self) -> bool {
        let p = self.active_profile();
        match p.provider {
            AiProviderPreset::DeepL => !p.api_key.trim().is_empty(),
            AiProviderPreset::GoogleCloudTranslate => !p.project_id.trim().is_empty(),
            AiProviderPreset::AwsTranslate => {
                !p.api_key.trim().is_empty() && !p.secret_key.trim().is_empty()
            }
            _ => {
                let has_model = !p.model.trim().is_empty();
                let has_key = !p.provider.requires_api_key() || !p.api_key.trim().is_empty();
                let has_ep = p.provider != AiProviderPreset::CustomOpenAi
                    || !p.custom_endpoint.trim().is_empty();
                has_model && has_key && has_ep
            }
        }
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
        if let Ok(mut cfg) = serde_json::from_str::<AiConfig>(&raw) {
            cfg.ensure_valid();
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
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    }
    Ok(path)
}
