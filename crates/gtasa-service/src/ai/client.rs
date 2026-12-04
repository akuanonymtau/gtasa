//! Pure-SDK client wrapper over `genai::Client` for live model discovery and chat translation.

use super::config::{AiConfig, AiProfile};
use super::prompt::{
    build_system_prompt, build_user_prompt, parse_and_validate_translations, AiTranslationInput,
    AiTranslationOutput,
};
use super::providers::AiProviderPreset;
use super::AiError;
use genai::chat::{ChatMessage, ChatOptions, ChatRequest};
use genai::resolver::{AuthData, Endpoint, ProviderConfig, ServiceTargetResolver};
use genai::{Client, ModelIden, ServiceTarget};

fn run_async<F: std::future::Future>(fut: F) -> Result<F::Output, AiError> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| AiError::Sdk(format!("failed to create async runtime: {e}")))?;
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

fn build_client(profile: &AiProfile, key: String) -> Client {
    let adapter = profile.provider.adapter_kind();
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
        Client::builder()
            .with_adapter_kind(adapter)
            .with_service_target_resolver(resolver)
            .build()
    } else {
        Client::builder()
            .with_adapter_kind(adapter)
            .with_auth_resolver_fn(move |_| {
                if key.is_empty() {
                    Ok(None)
                } else {
                    Ok(Some(AuthData::from_single(key.clone())))
                }
            })
            .build()
    }
}

/// Query available models live from the active AI profile's provider via `genai`.
pub fn fetch_available_models(cfg: &AiConfig) -> Result<Vec<String>, AiError> {
    let profile = cfg.active_profile();
    let key = validate_profile(profile)?;
    let adapter = profile.provider.adapter_kind();
    let pcfg = build_provider_config(profile, &key);
    let client = Client::default();

    let mut models = run_async(client.all_model_names(adapter, pcfg))?
        .map_err(|e| AiError::Sdk(e.to_string()))?;

    models.sort();
    models.dedup();
    Ok(models)
}

/// Translate or naturalize a batch of GXT entries using the active AI profile via `genai`.
pub fn translate_batch(
    cfg: &AiConfig,
    items: &[AiTranslationInput],
) -> Result<Vec<AiTranslationOutput>, AiError> {
    if items.is_empty() {
        return Ok(Vec::new());
    }
    let profile = cfg.active_profile();
    let key = validate_profile(profile)?;
    let model_name = profile.model.trim();
    if model_name.is_empty() {
        return Err(AiError::InvalidConfig(
            "No model selected — fetch online models first".to_string(),
        ));
    }

    let adapter = profile.provider.adapter_kind();
    let client = build_client(profile, key);
    let model = ModelIden::new(adapter, model_name.to_string());

    let system_prompt = build_system_prompt(cfg);
    let user_prompt = build_user_prompt(items, &cfg.target_language);
    let chat_req = ChatRequest::new(vec![
        ChatMessage::system(system_prompt),
        ChatMessage::user(user_prompt),
    ]);
    let options = ChatOptions::default().with_temperature(cfg.temperature as f64);

    let res = run_async(client.exec_chat(model, chat_req, Some(&options)))?
        .map_err(|e| AiError::Sdk(e.to_string()))?;

    let raw_text = res
        .first_text()
        .ok_or_else(|| AiError::InvalidResponse("AI returned empty response".to_string()))?;

    parse_and_validate_translations(raw_text, items)
}
