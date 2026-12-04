# `gtasa-cli` — Headless CLI & Translation Workflow Guide

`gtasa-cli` is the headless command-line tool and JSON-RPC 2.0 stdio bridge for inspecting, exporting, validating, diffing, and patching GTA San Andreas `.gxt` (version 4) files.

> [!IMPORTANT]
> **Design Rule — No Embedded AI SDK in `gtasa-cli`:**
> `gtasa-cli` intentionally does **not** include an AI SDK or an LLM-based `translate` subcommand, and adding one is prohibited. `gtasa-cli` (alongside `gtasa-mcp`) is a **deterministic tool built for AI agents**, scripts, and external UIs. Embedding an AI SDK inside the CLI would create a redundant `AI Agent -> CLI -> Another AI Agent` loop and mix deterministic binary file operations with non-deterministic API calls.
>
> - **For AI Agents & Automation**: Drive `gtasa-cli` directly (`export` -> translate in the calling agent/pipeline -> `patch`).
> - **For Interactive Human Users**: Use the desktop GUI (`gtasa-editor`), which integrates `gtasa-service`'s AI module directly.

---

## Commands Overview

```bash
gtasa-cli inspect <file.gxt> [--json]
gtasa-cli export <file.gxt> -o <output.json> [--table <TABLE_NAME>]
gtasa-cli validate <file.gxt> [--reference <ref.gxt>] [--strict] [--json]
gtasa-cli diff <base.gxt> <target.gxt> [--json]
gtasa-cli patch <file.gxt> --from <patch.json> [--backup true|false] [--strict true|false] [--dry-run] [--source <label>]
gtasa-cli --json-rpc
```

---

## Translation Workflow (`export` -> `patch`)

### 1. Export Entries to JSON

Export all tables (or a single table with `--table`) to a structured JSON file:

```bash
gtasa-cli export ../text/american.gxt -o american.json
# Or export only the MAIN table:
gtasa-cli export ../text/american.gxt -o main.json --table MAIN
```

Each entry in the exported JSON looks like:

```json
[
  {
    "table": "MAIN",
    "crc32": 558642385,
    "crc32_hex": "0x214c34d1",
    "text": "Original English text..."
  }
]
```

### 2. Prepare the Patch JSON

Create a JSON array of `PatchItem` objects (`table`, `crc32`, `text`) containing only the translated entries you want to update:

```json
[
  {
    "table": "MAIN",
    "crc32": 558642385,
    "text": "Translated Indonesian text..."
  }
]
```

### 3. Dry-Run & Apply Patch

Test the patch first without writing to disk:

```bash
gtasa-cli patch ../text/american.gxt --from patch.json --dry-run
```

Apply the patch atomically (creates `.bak` backup and `.changes.json` audit log by default):

```bash
gtasa-cli patch ../text/american.gxt --from patch.json
```

#### Ignoring Linter Errors/Warnings During Patch

By default, `patch` runs with `--strict true`. If you want to bypass linter checks when applying a patch (for example, to accept entries flagged by the linter), pass `--strict false`:

```bash
gtasa-cli patch ../text/american.gxt --from patch.json --strict false
```

---

## Translation & Formatting Rules

Follow these rules (aligned with `gtasa-service/src/ai/` and `gtasa-core/src/linter/`) so translated `.gxt` files work cleanly in-game:

### Explicit Prompt Rules
1. **Tone & Style**: Use natural, idiomatic localization matching GTA San Andreas (90s Los Santos street/gang tone for dialogue; crisp, concise labels for HUD/menus).
2. **Keep Iconic Terms Untranslated**: Preserve proper nouns and iconic terms such as `Lowrider`, `Grove Street`, `Ballas`, `Vagos`, `Drive-by`, `Homie`, `Respect`, `Pay 'n' Spray`, `Ammu-Nation`, `Los Santos`, `San Fierro`, `Las Venturas`, `CJ`, `Big Smoke`, `Sweet`, `Ryder`, and `OG Loc`.
3. **Preserve Formatting Tags**: Keep all `~...~` tags (`~z~`, `~n~`, `~r~`, `~g~`, `~b~`, `~y~`, `~w~`, `~h~`, `~s~`, `~1~`, `~a~`, `~k~~...~`, `~u~`, `~d~`, `~<~`, `~>~`) completely intact.
4. **Charset Constraints**: Use only printable ASCII (`0x20..=0x7E`) or GTA SA Latin-1 characters. Do **not** use curly quotes (`“”‘’`), em-dashes (`—`), ellipsis (`…`), or emojis.

### Implicit Rules (Handled by Filter & Linter)
5. **Skip Non-Translatable Entries**: Do not translate entries that only contain tags/numbers/symbols (`~z~4`, `~1~`, `~u~~d~`) or internal identifiers (`STEAL_4`, `SYND_4C`, `DUMMY`, `NULL`, `NONE`).
6. **Exact Placeholder & Keybind Parity**: The count of placeholder (`~1~`, `~a~`), keybind (`~k~~...~`), and button/action tokens in the translation must match the source string.
7. **Line Length**: Texts longer than 180 visible characters without a `~n~` line break trigger a `long_unbroken_line` warning.

---

## Why Original `.gxt` Files Trigger Linter Warnings

Running `gtasa-cli validate ../text/american.gxt` on Rockstar's original file reports **0 errors** and **9 warnings** (`long_unbroken_line`).

This happens because the linter flags any entry exceeding 180 visible characters without an explicit `~n~` newline as a **Warning** (a heuristic reminder to prevent overly long single-line HUD/subtitle strings). Rockstar's original `american.gxt` contains 9 long strings (182–369 characters) that rely on the game's automatic word-wrapping. These warnings are non-fatal—even `validate --strict` only fails on **Errors** (`error_count > 0`), not warnings.
