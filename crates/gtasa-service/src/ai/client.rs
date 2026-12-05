//! Pure-SDK client wrapper over `genai::Client` with shared Tokio runtime.

use super::config::{AiConfig, AiProfile};
use super::prompt::{
    build_system_prompt, build_user_prompt, parse_and_validate_resilient,
    parse_and_validate_translations, AiTranslationInput, AiTranslationOutput,
};
use super::providers::AiProviderPreset;
use super::AiError;
use genai::chat::{ChatMessage, ChatOptions, ChatRequest};
use genai::resolver::{AuthData, Endpoint, ProviderConfig, ServiceTargetResolver};
use genai::{Client, ModelIden, ServiceTarget};
use std::sync::OnceLock;
use tokio::runtime::Runtime;

static RUNTIME: OnceLock<Result<Runtime, String>> = OnceLock::new();

fn run_async<F: std::future::Future>(fut: F) -> Result<F::Output, AiError> {
    let rt_res = RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .map_err(|e| format!("failed to init Tokio runtime: {e}"))
    });
    let rt = rt_res.as_ref().map_err(|e| AiError::Sdk(e.clone()))?;
    Ok(rt.block_on(fut))
}

fn validate_profile(profile: &AiProfile) -> Result<String, AiError> {
    let key = profile.api_key.trim().to_string();
    if profile.provider.requires_api_key() && key.is_empty() {
        return Err(AiError::MissingApiKey(
            profile.provider.display_name().to_string(),
        ));
    }
    if profile.provider == AiProviderPreset::CustomOpenAi && profile.custom_endpoint.trim().is_empty()
    {
        return Err(AiError::InvalidConfig(
            "Custom endpoint URL is required for Custom OpenAI-Compatible provider".to_string(),
        ));
    }
    Ok(key)
}

fn build_provider_config(profile: &AiProfile, key: &str) -> ProviderConfig {
    let mut pcfg = ProviderConfig::default();
    if !key.is_empty() {
        pcfg = pcfg.with_auth(AuthData::from_single(key.to_string()));
    }
    if profile.provider.supports_custom_endpoint() && !profile.custom_endpoint.trim().is_empty() {
        let ep = profile.custom_endpoint.trim().trim_end_matches('/').to_string() + "/";
        pcfg = pcfg.with_endpoint(Endpoint::from_owned(ep));
    }
    pcfg
}

fn build_client(profile: &AiProfile, key: String) -> Result<Client, AiError> {
    let adapter = profile.provider.adapter_kind().ok_or_else(|| {
        AiError::InvalidConfig(format!(
            "{} uses an official MT SDK, not genai",
            profile.provider.display_name()
        ))
    })?;
    let custom_ep =
        if profile.provider.supports_custom_endpoint() && !profile.custom_endpoint.trim().is_empty()
        {
            Some(profile.custom_endpoint.trim().trim_end_matches('/').to_string() + "/")
        } else {
            None
        };

    if let Some(ep_url) = custom_ep {
        let resolver = ServiceTargetResolver::from_resolver_fn(
            move |target: ServiceTarget| -> Result<ServiceTarget, genai::resolver::Error> {
                let auth = if key.is_empty() {
                    AuthData::None
                } else {
                    AuthData::from_single(key.clone())
                };
                Ok(ServiceTarget {
                    endpoint: Endpoint::from_owned(ep_url.clone()),
                    auth,
                    model: ModelIden::new(adapter, target.model.model_name),
                })
            },
        );
        Ok(Client::builder()
            .with_adapter_kind(adapter)
            .with_service_target_resolver(resolver)
            .build())
    } else {
        Ok(Client::builder()
            .with_adapter_kind(adapter)
            .with_auth_resolver_fn(move |_| {
                if key.is_empty() {
                    Ok(None)
                } else {
                    Ok(Some(AuthData::from_single(key.clone())))
                }
            })
            .build())
    }
}

/// Query available models live from the active AI profile's provider via `genai`.
pub fn fetch_available_models(cfg: &AiConfig) -> Result<Vec<String>, AiError> {
    let profile = cfg.active_profile();
    if profile.provider.is_mt_sdk() {
        return Ok(Vec::new());
    }
    let key = validate_profile(profile)?;
    let adapter = profile.provider.adapter_kind().ok_or_else(|| {
        AiError::InvalidConfig("Selected provider does not support LLM model listing".to_string())
    })?;
    let pcfg = build_provider_config(profile, &key);
    let client = Client::default();

    let mut models = run_async(client.all_model_names(adapter, pcfg))?
        .map_err(|e| AiError::Sdk(e.to_string()))?;

    models.sort();
    models.dedup();
    Ok(models)
}

fn exec_raw_chat(cfg: &AiConfig, items: &[AiTranslationInput]) -> Result<String, AiError> {
    let profile = cfg.active_profile();
    let key = validate_profile(profile)?;
    let model_name = profile.model.trim();
    if model_name.is_empty() {
        return Err(AiError::InvalidConfig(
            "No model selected — fetch online models first".to_string(),
        ));
    }

    let adapter = profile.provider.adapter_kind().ok_or_else(|| {
        AiError::InvalidConfig("Selected provider does not use genai chat".to_string())
    })?;
    let client = build_client(profile, key)?;
    let model = ModelIden::new(adapter, model_name.to_string());
    let chat_req = ChatRequest::new(vec![
        ChatMessage::system(build_system_prompt(cfg)),
        ChatMessage::user(build_user_prompt(items, &cfg.target_language)),
    ]);
    let options = ChatOptions::default().with_temperature(cfg.temperature as f64);

    // Retry momentary RPM 429 spikes, but fail fast on daily quota exhaustion.
    let mut last_err = None;
    for attempt in 0..3 {
        if attempt > 0 {
            std::thread::sleep(std::time::Duration::from_secs(1 << attempt));
        }
        match run_async(client.exec_chat(model.clone(), chat_req.clone(), Some(&options)))? {
            Ok(res) => {
                return res
                    .first_text()
                    .map(str::to_string)
                    .ok_or_else(|| AiError::InvalidResponse("AI returned empty response".to_string()));
            }
            Err(e) => {
                let msg = e.to_string();
                let is_rpm_429 = msg.contains("429")
                    && !msg.contains("PerDay")
                    && !msg.contains("FreeTier")
                    && !msg.contains("per day");
                last_err = Some(AiError::Sdk(msg));
                if !is_rpm_429 {
                    break;
                }
            }
        }
    }
    Err(last_err.unwrap_or_else(|| AiError::Sdk("Unknown AI SDK error".to_string())))
}

pub fn translate_batch(
    cfg: &AiConfig,
    items: &[AiTranslationInput],
) -> Result<Vec<AiTranslationOutput>, AiError> {
    if items.is_empty() {
        return Ok(Vec::new());
    }
    if cfg.active_provider().is_mt_sdk() {
        return translate_batch_resilient(cfg, items)?
            .into_iter()
            .map(|res| res.map_err(AiError::InvalidResponse))
            .collect();
    }
    let raw = exec_raw_chat(cfg, items)?;
    parse_and_validate_translations(&raw, items)
}

/// Per-item resilient batch translation so one bad entry doesn't discard valid entries.
pub fn translate_batch_resilient(
    cfg: &AiConfig,
    items: &[AiTranslationInput],
) -> Result<Vec<Result<AiTranslationOutput, String>>, AiError> {
    if items.is_empty() {
        return Ok(Vec::new());
    }
    if cfg.active_provider().is_mt_sdk() {
        return run_async(super::mt_client::translate_batch_mt_resilient(cfg, items))?;
    }
    let raw = exec_raw_chat(cfg, items)?;
    parse_and_validate_resilient(&raw, items)
}
