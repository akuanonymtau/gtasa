# `gtasa-sub` — GTA San Andreas Subtitle (`.gxt`) Editor

Lightweight, modular desktop editor, CLI, and MCP server for GTA San Andreas `.gxt` (version 4) files—built in Pure Rust with zero Node.js/Electron/React runtime overhead while remaining cleanly decoupled for future UI frontends (including Electron via `gtasa-cli --json-rpc`).

## Workspace Crates

- **`gtasa-core`**: GXT v4 binary parser/serializer (sorted `TKEY` JamCRC hashes, 4-byte `TABL` alignment padding), lossless GTA SA 8-bit charset codec, `~...~` tag linter, CRC32 dictionary lookup, and diff engine.
- **`gtasa-service`**: UI-agnostic session state, search/filter queries, undo/redo, and atomic saves (`.bak` backup + `.changes.json` audit log) with JSON-serializable DTOs.
- **`gtasa-ui-native` (`gtasa-editor`)**: Tidy 3-panel native desktop UI (`eframe`/`egui`) with virtualized table scrolling, side-by-side reference comparison, tag syntax highlighting, live 16:9 GTA SA HUD/subtitle preview, and AI review mode via file watcher.
- **`gtasa-cli`**: Headless CLI (`inspect`, `export`, `validate`, `diff`, `patch`) plus `--json-rpc` stdio server mode.
- **`gtasa-mcp`**: Model Context Protocol (MCP) server over `stdio` exposing `gtasa_inspect_file`, `gtasa_search`, `gtasa_get_batch`, `gtasa_patch_entries`, `gtasa_validate`, and `gtasa_diff`.

## Build & Run

```bash
# Run tests across the workspace
cargo test --workspace

# Launch the native desktop editor
cargo run -p gtasa-ui-native -- ../text/american.gxt

# CLI examples
cargo run -p gtasa-cli -- inspect ../text/american.gxt
cargo run -p gtasa-cli -- validate ../text/american.gxt --strict

# JSON-RPC stdio bridge (for Electron or external UIs)
cargo run -p gtasa-cli -- --json-rpc

# MCP server over stdio (for AI agents)
cargo run -p gtasa-mcp
```
