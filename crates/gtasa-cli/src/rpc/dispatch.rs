//! JSON-RPC 2.0 method dispatch handlers for `gtasa-cli`.

use gtasa_core::PatchItem;
use gtasa_service::{EntryQuery, GtasaService, SaveOptions};
use serde_json::{json, Value};
use std::path::Path;

pub(super) fn dispatch(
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
        "metadata" => serde_json::to_value(service.metadata().map_err(svc_err)?).map_err(json_err),
        "list_tables" => {
            serde_json::to_value(service.list_tables().map_err(svc_err)?).map_err(json_err)
        }
        "query_entries" => {
            let q: EntryQuery = if params.is_null() {
                EntryQuery::default()
            } else {
                serde_json::from_value(params).map_err(json_err)?
            };
            serde_json::to_value(service.query_entries(&q).map_err(svc_err)?).map_err(json_err)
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
            let items: Vec<PatchItem> = serde_json::from_value(
                params.get("items").cloned().unwrap_or(Value::Array(vec![])),
            )
            .map_err(json_err)?;
            let strict = params.get("strict").and_then(Value::as_bool).unwrap_or(true);
            let res = service.apply_patch_batch(&items, strict).map_err(svc_err)?;
            serde_json::to_value(res).map_err(json_err)
        }
        "undo" => Ok(json!({ "target": service.undo().map_err(svc_err)? })),
        "redo" => Ok(json!({ "target": service.redo().map_err(svc_err)? })),
        "validate_all" => {
            serde_json::to_value(service.validate_all().map_err(svc_err)?).map_err(json_err)
        }
        "save_atomic" => {
            let target_path = params.get("path").and_then(Value::as_str).map(Path::new);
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
