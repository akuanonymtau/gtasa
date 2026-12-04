//! MCP tool execution handlers for `gtasa-mcp`.

use gtasa_core::{diff_documents, GxtDocument, PatchItem};
use gtasa_service::{EntryFilterKind, EntryQuery, GtasaService, SaveOptions};
use serde_json::{json, Value};

pub(crate) fn call_tool(name: &str, args: &Value) -> Result<Value, String> {
    match name {
        "gtasa_inspect_file" => {
            let file = arg_str(args, "file")?;
            let mut svc = GtasaService::new();
            let metadata = svc.open_file(file).map_err(|e| e.to_string())?;
            let tables = svc.list_tables().map_err(|e| e.to_string())?;
            Ok(json!({ "metadata": metadata, "tables": tables }))
        }
        "gtasa_search" => {
            let file = arg_str(args, "file")?;
            let query = args.get("query").and_then(Value::as_str).unwrap_or("").to_string();
            let table = args.get("table").and_then(Value::as_str).map(str::to_string);
            let use_regex = args.get("use_regex").and_then(Value::as_bool).unwrap_or(false);
            let offset = args.get("offset").and_then(Value::as_u64).unwrap_or(0) as usize;
            let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(50).min(200) as usize;
            let filter = match args.get("filter").and_then(Value::as_str).unwrap_or("all") {
                "modified" => EntryFilterKind::Modified,
                "errors_only" => EntryFilterKind::ErrorsOnly,
                "untranslated" => EntryFilterKind::Untranslated,
                "ai_pending" => EntryFilterKind::AiPending,
                _ => EntryFilterKind::All,
            };

            let mut svc = GtasaService::new();
            svc.open_file(file).map_err(|e| e.to_string())?;
            let page = svc
                .query_entries(&EntryQuery {
                    table,
                    search: query,
                    use_regex,
                    filter,
                    offset,
                    limit,
                })
                .map_err(|e| e.to_string())?;
            serde_json::to_value(page).map_err(|e| e.to_string())
        }
        "gtasa_get_batch" => {
            let file = arg_str(args, "file")?;
            let table = arg_str(args, "table")?.to_string();
            let offset = args.get("offset").and_then(Value::as_u64).unwrap_or(0) as usize;
            let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(50).min(200) as usize;

            let mut svc = GtasaService::new();
            svc.open_file(file).map_err(|e| e.to_string())?;
            let page = svc
                .query_entries(&EntryQuery {
                    table: Some(table),
                    search: String::new(),
                    use_regex: false,
                    filter: EntryFilterKind::All,
                    offset,
                    limit,
                })
                .map_err(|e| e.to_string())?;
            serde_json::to_value(page).map_err(|e| e.to_string())
        }
        "gtasa_patch_entries" => {
            let file = arg_str(args, "file")?;
            let updates_val = args
                .get("updates")
                .cloned()
                .ok_or_else(|| "Missing 'updates' array".to_string())?;
            let items: Vec<PatchItem> =
                serde_json::from_value(updates_val).map_err(|e| format!("Invalid updates: {e}"))?;
            let strict = args.get("strict").and_then(Value::as_bool).unwrap_or(true);
            let backup = args.get("backup").and_then(Value::as_bool).unwrap_or(true);

            let mut svc = GtasaService::new();
            svc.open_file(file).map_err(|e| e.to_string())?;
            let patch_res = svc.apply_patch_batch(&items, strict).map_err(|e| e.to_string())?;
            let save_res = svc
                .save_atomic(
                    None,
                    &SaveOptions {
                        backup,
                        strict,
                        source: "ai_mcp".to_string(),
                    },
                )
                .map_err(|e| e.to_string())?;

            Ok(json!({ "patch": patch_res, "save": save_res }))
        }
        "gtasa_validate" => {
            let file = arg_str(args, "file")?;
            let mut svc = GtasaService::new();
            svc.open_file(file).map_err(|e| e.to_string())?;
            if let Some(ref_file) = args.get("reference").and_then(Value::as_str) {
                svc.open_reference(ref_file).map_err(|e| e.to_string())?;
            }
            let report = svc.validate_all().map_err(|e| e.to_string())?;
            serde_json::to_value(report).map_err(|e| e.to_string())
        }
        "gtasa_diff" => {
            let base_file = arg_str(args, "base_file")?;
            let target_file = arg_str(args, "target_file")?;
            let base_doc = GxtDocument::from_file(base_file).map_err(|e| e.to_string())?;
            let target_doc = GxtDocument::from_file(target_file).map_err(|e| e.to_string())?;
            let diff = diff_documents(&base_doc, &target_doc);
            serde_json::to_value(diff).map_err(|e| e.to_string())
        }
        _ => Err(format!("Unknown tool: {name}")),
    }
}

fn arg_str<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("Missing required string argument '{key}'"))
}
