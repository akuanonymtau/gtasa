//! MCP JSON tool schema definitions for `gtasa-mcp`.

use serde_json::{json, Value};

pub(crate) fn tool_definitions() -> Value {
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
