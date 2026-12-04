//! JSON-RPC 2.0 over stdio bridge exposing `GtasaService` for future Electron
//! or external UI consumers without coupling `gtasa-service` to any UI runtime.

use gtasa_core::PatchItem;
use gtasa_service::{EntryQuery, GtasaService, SaveOptions};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};
use std::path::Path;

#[derive(Debug, Deserialize)]
struct RpcRequest {
    #[allow(dead_code)]
    jsonrpc: Option<String>,
    #[serde(default)]
    id: Option<Value>,
    method: String,
    #[serde(default)]
    params: Value,
}

#[derive(Debug, Serialize)]
struct RpcResponse {
    jsonrpc: &'static str,
    id: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<RpcError>,
}

#[derive(Debug, Serialize)]
struct RpcError {
    code: i32,
    message: String,
}

pub fn run_stdio_rpc() -> io::Result<()> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();
    let mut service = GtasaService::new();

    for line in stdin.lock().lines() {
        let line = line?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let req: RpcRequest = match serde_json::from_str(trimmed) {
            Ok(r) => r,
            Err(e) => {
                let resp = RpcResponse {
                    jsonrpc: "2.0",
                    id: Value::Null,
                    result: None,
                    error: Some(RpcError {
                        code: -32700,
                        message: format!("Parse error: {e}"),
                    }),
                };
                writeln!(out, "{}", serde_json::to_string(&resp)?)?;
                out.flush()?;
                continue;
            }
        };

        let Some(id) = req.id else {
            // Notification without id: no response required.
            continue;
        };

        let resp = match dispatch(&mut service, &req.method, req.params) {
            Ok(result) => RpcResponse {
                jsonrpc: "2.0",
                id,
                result: Some(result),
                error: None,
            },
            Err((code, message)) => RpcResponse {
                jsonrpc: "2.0",
                id,
                result: None,
                error: Some(RpcError { code, message }),
            },
        };
        writeln!(out, "{}", serde_json::to_string(&resp)?)?;
        out.flush()?;
    }

    Ok(())
}

fn dispatch(
    service: &mut GtasaService,
    method: &str,
    params: Value,
) -> Result<Value, (i32, String)> {
    match method {
        "ping" => Ok(json!({ "ok": true })),
        "open_file" => {
            let path = req_str(&params, "path")?;
            let meta = service.open_file(path).map_err(svc_err)?;
            serde_json::to_value(meta).map_err(json_err)
        }
        "open_reference" => {
            let path = req_str(&params, "path")?;
            let meta = service.open_reference(path).map_err(svc_err)?;
            serde_json::to_value(meta).map_err(json_err)
        }
        "metadata" => {
            let meta = service.metadata().map_err(svc_err)?;
            serde_json::to_value(meta).map_err(json_err)
        }
        "list_tables" => {
            let tables = service.list_tables().map_err(svc_err)?;
            serde_json::to_value(tables).map_err(json_err)
        }
        "query_entries" => {
            let q: EntryQuery = if params.is_null() {
                EntryQuery::default()
            } else {
                serde_json::from_value(params).map_err(json_err)?
            };
            let page = service.query_entries(&q).map_err(svc_err)?;
            serde_json::to_value(page).map_err(json_err)
        }
        "update_entry" => {
            let table = req_str(&params, "table")?.to_string();
            let crc32 = req_crc32(&params, "crc32")?;
            let new_text = req_str(&params, "new_text")?.to_string();
            let issues = service
                .update_entry(&table, crc32, new_text)
                .map_err(svc_err)?;
            serde_json::to_value(issues).map_err(json_err)
        }
        "apply_patch_batch" => {
            let items: Vec<PatchItem> =
                serde_json::from_value(params.get("items").cloned().unwrap_or(Value::Array(vec![])))
                    .map_err(json_err)?;
            let strict = params
                .get("strict")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let res = service.apply_patch_batch(&items, strict).map_err(svc_err)?;
            serde_json::to_value(res).map_err(json_err)
        }
        "undo" => {
            let target = service.undo().map_err(svc_err)?;
            Ok(json!({ "target": target }))
        }
        "redo" => {
            let target = service.redo().map_err(svc_err)?;
            Ok(json!({ "target": target }))
        }
        "validate_all" => {
            let report = service.validate_all().map_err(svc_err)?;
            serde_json::to_value(report).map_err(json_err)
        }
        "save_atomic" => {
            let target_path = params
                .get("path")
                .and_then(Value::as_str)
                .map(Path::new);
            let opts: SaveOptions = params
                .get("options")
                .cloned()
                .map(serde_json::from_value)
                .transpose()
                .map_err(json_err)?
                .unwrap_or_default();
            let res = service.save_atomic(target_path, &opts).map_err(svc_err)?;
            serde_json::to_value(res).map_err(json_err)
        }
        _ => Err((-32601, format!("Method not found: {method}"))),
    }
}

fn req_str<'a>(params: &'a Value, key: &str) -> Result<&'a str, (i32, String)> {
    params
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| (-32602, format!("Missing string parameter '{key}'")))
}

fn req_crc32(params: &Value, key: &str) -> Result<u32, (i32, String)> {
    let v = params
        .get(key)
        .ok_or_else(|| (-32602, format!("Missing parameter '{key}'")))?;
    if let Some(n) = v.as_u64() {
        return u32::try_from(n).map_err(|_| (-32602, format!("'{key}' out of u32 range")));
    }
    if let Some(s) = v.as_str() {
        let s = s.trim();
        if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
            return u32::from_str_radix(hex, 16)
                .map_err(|e| (-32602, format!("Invalid hex '{key}': {e}")));
        }
        return s
            .parse::<u32>()
            .map_err(|e| (-32602, format!("Invalid '{key}': {e}")));
    }
    Err((-32602, format!("Invalid type for '{key}'")))
}

fn svc_err(e: gtasa_service::ServiceError) -> (i32, String) {
    (-32000, e.to_string())
}

fn json_err(e: serde_json::Error) -> (i32, String) {
    (-32602, e.to_string())
}
