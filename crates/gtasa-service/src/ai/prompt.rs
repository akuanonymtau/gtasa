//! Localization prompt construction, JSON parsing, and GTA SA lint validation.

use super::config::AiConfig;
use super::AiError;
use gtasa_core::{lint_entry, normalize_for_gtasa, LintSeverity};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct AiTranslationInput {
    pub table: String,
    pub crc32: u32,
    pub key: Option<String>,
    pub source_text: String,
    pub current_text: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AiTranslationOutput {
    pub table: String,
    pub crc32: u32,
    pub translated_text: String,
    pub warning: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RawTranslationItem {
    id: usize,
    text: String,
}

pub(crate) fn build_system_prompt(cfg: &AiConfig) -> String {
    format!(
        "You are an expert video game localization specialist for Grand Theft Auto: San Andreas (GTA SA).\n\
         Target language: {lang}.\n\n\
         Guidelines:\n\
         {rules}\n\n\
         Technical constraints:\n\
         1. Only use printable ASCII (0x20..=0x7E) or supported GTA SA Latin-1 accents. Never use curly quotes, em-dashes, ellipsis chars, or emojis.\n\
         2. Output ONLY a valid JSON array matching input IDs: [{{\"id\": 0, \"text\": \"...\"}}].",
        lang = cfg.target_language.trim(),
        rules = cfg.style_instructions.trim(),
    )
}

pub(crate) fn build_user_prompt(items: &[AiTranslationInput], target_language: &str) -> String {
    let payload: Vec<Value> = items
        .iter()
        .enumerate()
        .map(|(idx, item)| {
            let mut obj = serde_json::Map::new();
            obj.insert("id".to_string(), json!(idx));
            obj.insert("table".to_string(), json!(item.table));
            if let Some(k) = &item.key {
                obj.insert("key".to_string(), json!(k));
            }
            obj.insert("source".to_string(), json!(item.source_text));
            if let Some(cur) = &item.current_text {
                if cur != &item.source_text && !cur.trim().is_empty() {
                    obj.insert("draft_to_improve".to_string(), json!(cur));
                }
            }
            Value::Object(obj)
        })
        .collect();

    format!(
        "Translate/naturalize each entry into {target_language}. \
         If 'draft_to_improve' is present and sounds literal or awkward, rewrite it naturally using 'source'. \
         Return ONLY a JSON array of {{\"id\": <int>, \"text\": <string>}}:\n{}",
        serde_json::to_string_pretty(&payload).unwrap_or_default()
    )
}

pub(crate) fn parse_and_validate_translations(
    raw: &str,
    inputs: &[AiTranslationInput],
) -> Result<Vec<AiTranslationOutput>, AiError> {
    let slice = extract_json_array_slice(raw)?;
    let parsed: Vec<RawTranslationItem> = serde_json::from_str(slice)
        .map_err(|e| AiError::InvalidResponse(format!("JSON parse error: {e} | raw: {slice}")))?;

    let mut by_id: HashMap<usize, String> = HashMap::new();
    for item in parsed {
        by_id.insert(item.id, item.text);
    }

    let mut out = Vec::with_capacity(inputs.len());
    for (idx, input) in inputs.iter().enumerate() {
        let raw_trans = by_id.remove(&idx).ok_or_else(|| {
            AiError::InvalidResponse(format!("AI output missing translation for id={idx}"))
        })?;
        let normalized = normalize_for_gtasa(&raw_trans);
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
            return Err(AiError::InvalidResponse(format!(
                "Entry {}@0x{:08x} failed GTA SA lint: {}",
                input.table,
                input.crc32,
                errors.join("; ")
            )));
        }

        out.push(AiTranslationOutput {
            table: input.table.clone(),
            crc32: input.crc32,
            translated_text: normalized,
            warning: if warnings.is_empty() {
                None
            } else {
                Some(warnings.join("; "))
            },
        });
    }

    Ok(out)
}

fn extract_json_array_slice(raw: &str) -> Result<&str, AiError> {
    let trimmed = raw.trim();
    let stripped = if let Some(rest) = trimmed.strip_prefix("```") {
        let rest = rest
            .strip_prefix("json")
            .or_else(|| rest.strip_prefix("JSON"))
            .unwrap_or(rest)
            .trim();
        rest.strip_suffix("```").unwrap_or(rest).trim()
    } else {
        trimmed
    };

    let start = stripped
        .find('[')
        .ok_or_else(|| AiError::InvalidResponse(format!("no JSON array in output: {stripped}")))?;
    let end = stripped
        .rfind(']')
        .ok_or_else(|| AiError::InvalidResponse(format!("unclosed JSON array: {stripped}")))?;
    if end < start {
        return Err(AiError::InvalidResponse("malformed JSON array bounds".to_string()));
    }
    Ok(&stripped[start..=end])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_and_validates_fenced_json_preserving_tags() {
        let inputs = vec![AiTranslationInput {
            table: "MAIN".to_string(),
            crc32: 0x1234_5678,
            key: Some("LOW_01".to_string()),
            source_text: "~z~Yo CJ, meet me at the ~y~low rider~w~ meet!".to_string(),
            current_text: None,
        }];
        let raw = "```json\n[{\"id\": 0, \"text\": \"~z~Yo CJ, ketemuan di acara ~y~Lowrider~w~!\"}]\n```";
        let res = parse_and_validate_translations(raw, &inputs).expect("valid translation");
        assert_eq!(
            res[0].translated_text,
            "~z~Yo CJ, ketemuan di acara ~y~Lowrider~w~!"
        );
    }

    #[test]
    fn rejects_broken_tag_in_ai_output() {
        let inputs = vec![AiTranslationInput {
            table: "MAIN".to_string(),
            crc32: 0x1234_5678,
            key: None,
            source_text: "~r~Mission Failed!".to_string(),
            current_text: None,
        }];
        let raw = "[{\"id\": 0, \"text\": \"~rMisi Gagal!\"}]";
        assert!(parse_and_validate_translations(raw, &inputs).is_err());
    }
}
