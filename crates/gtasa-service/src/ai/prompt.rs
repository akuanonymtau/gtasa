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
        "GTA San Andreas GXT localizer. Target: {lang}.\n\
         Rules:\n{rules}\n\
         Constraints: Printable ASCII (0x20..=0x7E) or GTA SA Latin-1 only (no curly quotes, em-dash, ellipsis, emoji). \
         Reply ONLY with a compact JSON object mapping each id to its translated string: {{\"0\":\"...\",\"1\":\"...\"}}.",
        lang = cfg.target_language.trim(),
        rules = cfg.style_instructions.trim(),
    )
}

pub(crate) fn build_user_prompt(items: &[AiTranslationInput], target_language: &str) -> String {
    let single_table = items
        .first()
        .map(|f| f.table.as_str())
        .filter(|t| items.iter().all(|i| i.table == *t));

    let payload: Vec<Value> = items
        .iter()
        .enumerate()
        .map(|(idx, item)| {
            let ctx = match (single_table, item.key.as_deref()) {
                (Some(_), Some(k)) => k.to_string(),
                (Some(_), None) => String::new(),
                (None, Some(k)) => format!("{}:{k}", item.table),
                (None, None) => item.table.clone(),
            };
            let draft = item
                .current_text
                .as_deref()
                .filter(|c| *c != item.source_text && !c.trim().is_empty());

            match draft {
                Some(d) => json!([idx, ctx, item.source_text, d]),
                None => json!([idx, ctx, item.source_text]),
            }
        })
        .collect();

    let table_hdr = single_table
        .map(|t| format!(" Table: {t}."))
        .unwrap_or_default();
    let compact_json = serde_json::to_string(&payload).unwrap_or_default();

    format!(
        "Translate to {target_language}.{table_hdr} \
         Input rows: [id, key, source] or [id, key, source, draft_to_improve]. \
         Return ONLY JSON {{\"0\":\"...\"}}:\n{compact_json}"
    )
}

fn parse_id_map(slice: &str) -> Result<HashMap<usize, String>, AiError> {
    if slice.starts_with('{') {
        let map: HashMap<String, String> = serde_json::from_str(slice)
            .map_err(|e| AiError::InvalidResponse(format!("JSON object parse error: {e} | raw: {slice}")))?;
        let mut by_id = HashMap::with_capacity(map.len());
        for (k, v) in map {
            if let Ok(id) = k.trim().parse::<usize>() {
                by_id.insert(id, v);
            }
        }
        return Ok(by_id);
    }

    let parsed: Vec<RawTranslationItem> = serde_json::from_str(slice)
        .map_err(|e| AiError::InvalidResponse(format!("JSON array parse error: {e} | raw: {slice}")))?;
    Ok(parsed.into_iter().map(|item| (item.id, item.text)).collect())
}

pub(crate) fn parse_and_validate_resilient(
    raw: &str,
    inputs: &[AiTranslationInput],
) -> Result<Vec<Result<AiTranslationOutput, String>>, AiError> {
    let slice = extract_json_slice(raw)?;
    let mut by_id = parse_id_map(slice)?;

    let mut out = Vec::with_capacity(inputs.len());
    for (idx, input) in inputs.iter().enumerate() {
        let Some(raw_trans) = by_id.remove(&idx) else {
            out.push(Err(format!("{}@0x{:08x}: missing AI id={idx}", input.table, input.crc32)));
            continue;
        };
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
            warning: if warnings.is_empty() { None } else { Some(warnings.join("; ")) },
        }));
    }
    Ok(out)
}

pub(crate) fn parse_and_validate_translations(
    raw: &str,
    inputs: &[AiTranslationInput],
) -> Result<Vec<AiTranslationOutput>, AiError> {
    let items = parse_and_validate_resilient(raw, inputs)?;
    items
        .into_iter()
        .map(|res| res.map_err(AiError::InvalidResponse))
        .collect()
}

fn extract_json_slice(raw: &str) -> Result<&str, AiError> {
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

    let obj_start = stripped.find('{');
    let arr_start = stripped.find('[');
    let (open, close) = match (obj_start, arr_start) {
        (Some(o), Some(a)) if o < a => ('{', '}'),
        (Some(_), None) => ('{', '}'),
        (_, Some(_)) => ('[', ']'),
        (None, None) => {
            return Err(AiError::InvalidResponse(format!(
                "no JSON object or array in output: {stripped}"
            )));
        }
    };

    let start = stripped.find(open).unwrap();
    let end = stripped
        .rfind(close)
        .ok_or_else(|| AiError::InvalidResponse(format!("unclosed JSON in output: {stripped}")))?;
    if end < start {
        return Err(AiError::InvalidResponse("malformed JSON bounds".to_string()));
    }
    Ok(&stripped[start..=end])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resilient_parser_supports_compact_object_and_legacy_array() {
        let inputs = vec![
            AiTranslationInput {
                table: "MAIN".to_string(),
                crc32: 1,
                key: None,
                source_text: "~y~Lowrider".to_string(),
                current_text: None,
            },
            AiTranslationInput {
                table: "MAIN".to_string(),
                crc32: 2,
                key: None,
                source_text: "~r~Failed".to_string(),
                current_text: None,
            },
        ];
        let compact = "{\"0\":\"~y~Lowrider\",\"1\":\"~rGagal\"}";
        let res = parse_and_validate_resilient(compact, &inputs).unwrap();
        assert!(res[0].is_ok());
        assert!(res[1].is_ok() == false);

        let legacy = "[{\"id\": 0, \"text\": \"~y~Lowrider\"}, {\"id\": 1, \"text\": \"~rGagal\"}]";
        let res2 = parse_and_validate_resilient(legacy, &inputs).unwrap();
        assert!(res2[0].is_ok());
        assert!(res2[1].is_err());
    }
}
