//! Official vendor Machine Translation SDK client (`deepl-rust`, `google-cloud-translation-v3`,
//! `aws-sdk-translate`) with strict system-controlled tag masking and lint validation.
//! Zero hardcoded REST URLs live in this module.

use super::config::{AiConfig, AiProfile};
use super::prompt::{AiTranslationInput, AiTranslationOutput};
use super::providers::AiProviderPreset;
use super::tag_mask::{
    mask_gtasa_tags_plain, mask_gtasa_tags_xml, unmask_gtasa_tags_plain, unmask_gtasa_tags_xml,
    MaskedGxtText,
};
use super::AiError;
use gtasa_core::{lint_entry, normalize_for_gtasa, LintSeverity};

/// Map a human-readable language label (e.g. `"Indonesian (Bahasa Indonesia)"`)
/// or raw ISO code into a standard ISO-639-1 code for official MT SDKs.
pub fn resolve_target_lang_code(label: &str) -> String {
    let trimmed = label.trim();
    let lower = trimmed.to_ascii_lowercase();

    let code = if lower.contains("indonesian") || lower.contains("indonesia") {
        "id"
    } else if lower.contains("jawa") || lower.contains("javanese") {
        "jv"
    } else if lower.contains("sunda") || lower.contains("sundanese") {
        "su"
    } else if lower.contains("malay") || lower.contains("melayu") {
        "ms"
    } else if lower.contains("english") {
        "en"
    } else if lower.contains("spanish") || lower.contains("español") {
        "es"
    } else if lower.contains("french") || lower.contains("français") {
        "fr"
    } else if lower.contains("german") || lower.contains("deutsch") {
        "de"
    } else if lower.contains("italian") || lower.contains("italiano") {
        "it"
    } else if lower.contains("portuguese") || lower.contains("português") {
        "pt"
    } else if lower.contains("dutch") || lower.contains("nederlands") {
        "nl"
    } else if lower.contains("polish") || lower.contains("polski") {
        "pl"
    } else if lower.contains("russian") {
        "ru"
    } else if lower.contains("japanese") {
        "ja"
    } else if lower.contains("korean") {
        "ko"
    } else if lower.contains("chinese") || lower.contains("mandarin") {
        "zh"
    } else if lower.contains("arabic") {
        "ar"
    } else if lower.contains("turkish") {
        "tr"
    } else if lower.contains("vietnamese") {
        "vi"
    } else if lower.contains("thai") {
        "th"
    } else {
        trimmed
    };

    code.to_string()
}

pub(crate) async fn translate_batch_mt_resilient(
    cfg: &AiConfig,
    inputs: &[AiTranslationInput],
) -> Result<Vec<Result<AiTranslationOutput, String>>, AiError> {
    if inputs.is_empty() {
        return Ok(Vec::new());
    }

    let profile = cfg.active_profile();
    let target_code = resolve_target_lang_code(&cfg.target_language);

    let (masked_items, raw_outputs, is_xml) = match profile.provider {
        AiProviderPreset::DeepL => {
            let masked: Vec<MaskedGxtText> = inputs
                .iter()
                .map(|i| mask_gtasa_tags_xml(&i.source_text))
                .collect();
            let texts: Vec<&str> = masked.iter().map(|m| m.masked.as_str()).collect();
            let translated = call_deepl(profile, &texts, &target_code).await?;
            (masked, translated, true)
        }
        AiProviderPreset::GoogleCloudTranslate => {
            let masked: Vec<MaskedGxtText> = inputs
                .iter()
                .map(|i| mask_gtasa_tags_xml(&i.source_text))
                .collect();
            let texts: Vec<String> = masked.iter().map(|m| m.masked.clone()).collect();
            let translated = call_google_cloud_v3(profile, texts, &target_code).await?;
            (masked, translated, true)
        }
        AiProviderPreset::AwsTranslate => {
            let masked: Vec<MaskedGxtText> = inputs
                .iter()
                .map(|i| mask_gtasa_tags_plain(&i.source_text))
                .collect();
            let texts: Vec<&str> = masked.iter().map(|m| m.masked.as_str()).collect();
            let translated = call_aws_translate(profile, &texts, &target_code).await?;
            (masked, translated, false)
        }
        other => {
            return Err(AiError::InvalidConfig(format!(
                "{} is not an official MT SDK provider",
                other.display_name()
            )));
        }
    };

    if raw_outputs.len() != inputs.len() {
        return Err(AiError::InvalidResponse(format!(
            "MT SDK returned {} items for {} inputs",
            raw_outputs.len(),
            inputs.len()
        )));
    }

    let mut out = Vec::with_capacity(inputs.len());
    for ((input, masked), raw_trans) in inputs
        .iter()
        .zip(masked_items.iter())
        .zip(raw_outputs.into_iter())
    {
        let restored = if is_xml {
            unmask_gtasa_tags_xml(&raw_trans, &masked.tags)
        } else {
            unmask_gtasa_tags_plain(&raw_trans, &masked.tags)
        };

        let restored_text = match restored {
            Ok(t) => t,
            Err(err) => {
                out.push(Err(format!("{}@0x{:08x}: {err}", input.table, input.crc32)));
                continue;
            }
        };

        let normalized = normalize_for_gtasa(&restored_text);
        let issues = lint_entry(&normalized, Some(&input.source_text));
        let errors: Vec<String> = issues
            .iter()
            .filter(|i| i.severity == LintSeverity::Error)
            .map(|i| i.message.clone())
            .collect();
        let warnings: Vec<String> = issues
            .iter()
            .filter(|i| i.severity == LintSeverity::Warning)
            .map(|i| i.message.clone())
            .collect();

        if !errors.is_empty() {
            out.push(Err(format!(
                "{}@0x{:08x}: {}",
                input.table,
                input.crc32,
                errors.join("; ")
            )));
            continue;
        }

        out.push(Ok(AiTranslationOutput {
            table: input.table.clone(),
            crc32: input.crc32,
            translated_text: normalized,
            warning: if warnings.is_empty() {
                None
            } else {
                Some(warnings.join("; "))
            },
        }));
    }

    Ok(out)
}

async fn call_deepl(
    profile: &AiProfile,
    texts: &[&str],
    target_code: &str,
) -> Result<Vec<String>, AiError> {
    let key = profile.api_key.trim();
    if key.is_empty() {
        return Err(AiError::MissingApiKey(
            profile.provider.display_name().to_string(),
        ));
    }

    let client = deepl::DeepLClient::new(key)
        .map_err(|e| AiError::Sdk(format!("DeepL client init error: {e}")))?;

    let results = client
        .translate_texts(texts.iter().copied(), target_code.to_uppercase())
        .tag_handling(deepl::TagHandlingMode::Xml)
        .ignore_tags(["x"])
        .send()
        .await
        .map_err(|e| AiError::Sdk(format!("DeepL SDK error: {e}")))?;

    Ok(results.into_iter().map(|r| r.text).collect())
}

async fn call_google_cloud_v3(
    profile: &AiProfile,
    texts: Vec<String>,
    target_code: &str,
) -> Result<Vec<String>, AiError> {
    let project_id = profile.project_id.trim();
    if project_id.is_empty() {
        return Err(AiError::InvalidConfig(
            "GCP Project ID is required for Google Cloud Translate v3 SDK".to_string(),
        ));
    }

    let client = google_cloud_translation_v3::client::TranslationService::builder()
        .build()
        .await
        .map_err(|e| AiError::Sdk(format!("Google Cloud Translate SDK init error: {e}")))?;

    let parent = format!("projects/{project_id}/locations/global");
    let resp = client
        .translate_text()
        .set_parent(parent)
        .set_contents(texts)
        .set_mime_type("text/html")
        .set_target_language_code(target_code)
        .send()
        .await
        .map_err(|e| AiError::Sdk(format!("Google Cloud Translate SDK error: {e}")))?;

    Ok(resp
        .translations
        .into_iter()
        .map(|t| t.translated_text)
        .collect())
}

async fn call_aws_translate(
    profile: &AiProfile,
    texts: &[&str],
    target_code: &str,
) -> Result<Vec<String>, AiError> {
    let access_key = profile.api_key.trim();
    let secret_key = profile.secret_key.trim();
    if access_key.is_empty() || secret_key.is_empty() {
        return Err(AiError::MissingApiKey(
            "Amazon Translate SDK (Access Key ID & Secret Key)".to_string(),
        ));
    }

    let region_str = if profile.region.trim().is_empty() {
        "us-east-1"
    } else {
        profile.region.trim()
    };

    let creds = aws_sdk_translate::config::Credentials::new(
        access_key,
        secret_key,
        None,
        None,
        "gtasa-editor",
    );
    let sdk_config = aws_config::defaults(aws_config::BehaviorVersion::latest())
        .region(aws_config::Region::new(region_str.to_string()))
        .credentials_provider(creds)
        .load()
        .await;
    let client = aws_sdk_translate::Client::new(&sdk_config);

    let mut results = Vec::with_capacity(texts.len());
    for &text in texts {
        let resp = client
            .translate_text()
            .source_language_code("en")
            .target_language_code(target_code)
            .text(text)
            .send()
            .await
            .map_err(|e| AiError::Sdk(format!("Amazon Translate SDK error: {e}")))?;
        results.push(resp.translated_text);
    }
    Ok(results)
}
