//! Model Context Protocol (MCP) server over stdio for GTA San Andreas `.gxt` files.
//!
//! Exposes structured tools (`gtasa_inspect_file`, `gtasa_search`, `gtasa_get_batch`,
//! `gtasa_patch_entries`, `gtasa_validate`, `gtasa_diff`) so AI agents can inspect
//! and edit subtitles safely without manipulating binary offsets.

use gtasa_core::{diff_documents, GxtDocument, PatchItem};
use gtasa_service::{EntryFilterKind, EntryQuery, GtasaService, SaveOptions};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};

#[derive(Debug, Deserialize)]
struct McpRequest {
    #[allow(dead_code)]
    jsonrpc: Option<String>,
    #[serde(default)]
    id: Option<Value>,
    method: String,
    #[serde(default)]
    params: Value,
}

#[derive(Debug, Serialize)]
struct McpResponse {
    jsonrpc: &'static str,
    id: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<McpError>,
}

#[derive(Debug, Serialize)]
struct McpError {
    code: i32,
    message: String,
}

fn main() -> io::Result<()> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();

    for line in stdin.lock().lines() {
        let line = line?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let req: McpRequest = match serde_json::from_str(trimmed) {
            Ok(r) => r,
            Err(e) => {
                let resp = McpResponse {
                    jsonrpc: "2.0",
                    id: Value::Null,
                    result: None,
                    error: Some(McpError {
                        code: -32700,
                        message: format!("Invalid JSON: {e}"),
                    }),
                };
                writeln!(out, "{}", serde_json::to_string(&resp)?)?;
                out.flush()?;
                continue;
            }
        };

        let Some(id) = req.id else {
            // Notification (e.g., notifications/initialized): do not emit response.
            continue;
        };

        let resp = match handle_request(&req.method, &req.params) {
            Ok(result) => McpResponse {
                jsonrpc: "2.0",
                id,
                result: Some(result),
                error: None,
            },
            Err((code, message)) => McpResponse {
                jsonrpc: "2.0",
                id,
                result: None,
                error: Some(McpError { code, message }),
            },
        };

        writeln!(out, "{}", serde_json::to_string(&resp)?)?;
        out.flush()?;
    }

    Ok(())
}

fn handle_request(method: &str, params: &Value) -> Result<Value, (i32, String)> {
    match method {
        "initialize" => Ok(json!({
            "protocolVersion": "2024-11-05",
            "capabilities": {
                "tools": {}
            },
            "serverInfo": {
                "name": "gtasa-mcp",
                "version": env!("CARGO_PKG_VERSION")
            }
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tool_definitions() })),
        "tools/call" => {
            let name = params
                .get("name")
                .and_then(Value::as_str)
                .ok_or_else(|| (-32602, "Missing 'name' in tools/call".to_string()))?;
            let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
            match call_tool(name, &args) {
                Ok(payload) => Ok(json!({
                    "content": [{
                        "type": "text",
                        "text": serde_json::to_string_pretty(&payload).unwrap_or_else(|_| payload.to_string())
                    }],
                    "isError": false
                })),
                Err(msg) => Ok(json!({
                    "content": [{
                        "type": "text",
                        "text": msg
                    }],
                    "isError": true
                })),
            }
        }
        _ => Err((-32601, format!("Method not found: {method}"))),
    }
}

fn call_tool(name: &str, args: &Value) -> Result<Value, String> {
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
            let query = args
                .get("query")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let table = args
                .get("table")
                .and_then(Value::as_str)
                .map(str::to_string);
            let use_regex = args
                .get("use_regex")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let offset = args.get("offset").and_then(Value::as_u64).unwrap_or(0) as usize;
            let limit = args
                .get("limit")
                .and_then(Value::as_u64)
                .unwrap_or(50)
                .min(200) as usize;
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
            let limit = args
                .get("limit")
                .and_then(Value::as_u64)
                .unwrap_or(50)
                .min(200) as usize;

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
            let patch_res = svc
                .apply_patch_batch(&items, strict)
                .map_err(|e| e.to_string())?;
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

            Ok(json!({
                "patch": patch_res,
                "save": save_res
            }))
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

fn tool_definitions() -> Value {
    json!([
        {
            "name": "gtasa_inspect_file",
            "description": "Inspect a GTA San Andreas .gxt file's metadata, table list, entry counts, and tag lint summary.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "file": { "type": "string", "description": "Absolute path to the .gxt file." }
                },
                "required": ["file"]
            }
        },
        {
            "name": "gtasa_search",
            "description": "Search subtitle entries across all or one GXT table by text, regex, CRC32 hex, or key name.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "file": { "type": "string" },
                    "query": { "type": "string" },
                    "table": { "type": "string" },
                    "use_regex": { "type": "boolean" },
                    "filter": { "type": "string", "enum": ["all", "modified", "errors_only", "untranslated", "ai_pending"] },
                    "offset": { "type": "integer", "minimum": 0 },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 200 }
                },
                "required": ["file", "query"]
            }
        },
        {
            "name": "gtasa_get_batch",
            "description": "Fetch a bounded batch of entries from a specific GXT table (up to 200 per call).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "file": { "type": "string" },
                    "table": { "type": "string" },
                    "offset": { "type": "integer", "minimum": 0 },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 200 }
                },
                "required": ["file", "table"]
            }
        },
        {
            "name": "gtasa_patch_entries",
            "description": "Safely patch subtitle entries in a GTA SA .gxt file with strict ~tag~ & charset linting, atomic save, .bak backup, and .changes.json audit log.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "file": { "type": "string" },
                    "updates": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "properties": {
                                "table": { "type": "string" },
                                "crc32": { "type": "integer" },
                                "key": { "type": "string" },
                                "new_text": { "type": "string" }
                            },
                            "required": ["new_text"]
                        }
                    },
                    "strict": { "type": "boolean", "default": true },
                    "backup": { "type": "boolean", "default": true }
                },
                "required": ["file", "updates"]
            }
        },
        {
            "name": "gtasa_validate",
            "description": "Validate all entries in a .gxt file for broken ~...~ tags, missing placeholders, and GTA SA 8-bit charset compatibility.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "file": { "type": "string" },
                    "reference": { "type": "string" }
                },
                "required": ["file"]
            }
        },
        {
            "name": "gtasa_diff",
            "description": "Compare two GTA San Andreas .gxt files and return modified, added, and removed entries.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "base_file": { "type": "string" },
                    "target_file": { "type": "string" }
                },
                "required": ["base_file", "target_file"]
            }
        }
    ])
}
