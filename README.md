# `gtasa-sub` — GTA San Andreas Subtitle (`.gxt`) Editor

Lightweight, modular desktop editor, CLI, and MCP server for GTA San Andreas `.gxt` (version 4) files—built in Pure Rust with zero Node.js/Electron/React runtime overhead while remaining cleanly decoupled for future UI frontends (including Electron via `gtasa-cli --json-rpc`).

## Workspace Crates

- **`gtasa-core`**: GXT v4 binary parser/serializer (sorted `TKEY` JamCRC hashes, 4-byte `TABL` alignment padding), lossless GTA SA 8-bit charset codec, `~...~` tag linter, CRC32 dictionary lookup, and diff engine.
- **`gtasa-service`**: UI-agnostic session state, search/filter queries, undo/redo, and atomic saves (`.bak` backup + `.changes.json` audit log) with JSON-serializable DTOs.
- **`gtasa-ui-native` (`gtasa-editor`)**: Tidy 3-panel native desktop UI (`eframe`/`egui`) with virtualized table scrolling, side-by-side reference comparison, tag syntax highlighting, live 16:9 GTA SA HUD/subtitle preview, and AI review mode via file watcher.
- **`gtasa-cli`**: Headless, deterministic CLI (`inspect`, `export`, `validate`, `diff`, `patch`) plus `--json-rpc` stdio server mode. Intentionally contains **no** embedded AI SDK (the CLI is a tool *for* AI agents, not an AI wrapper; see [crates/gtasa-cli/README.md](crates/gtasa-cli/README.md)).
- **`gtasa-mcp`**: Model Context Protocol (MCP) server over `stdio` exposing `gtasa_inspect_file`, `gtasa_search`, `gtasa_get_batch`, `gtasa_patch_entries`, `gtasa_validate`, and `gtasa_diff`.

---

## Development & Quick Run

### Prerequisites

- **All platforms**: Rust stable toolchain + Cargo (`rustup` / `cargo`)
- **Linux**: No extra C `-dev` headers required for `eframe`/`rfd` (windowing & file dialogs load dynamically or via XDG Desktop Portal)
- **Windows (MSVC)**: Visual Studio Build Tools (Windows SDK `rc.exe` is invoked automatically by `winresource`)
- **macOS**: Xcode Command Line Tools (`sips` and `iconutil` are used for `.icns` icon bundling)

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

---

## Building Release Binaries

To compile optimized release binaries (`gtasa-editor`, `gtasa-cli`, `gtasa-mcp`) for your current host machine:

```bash
cargo build --release --locked -p gtasa-ui-native -p gtasa-cli -p gtasa-mcp
```

Binaries are written to `target/release/` (or `target/<target-triple>/release/` when passing `--target`). Release profile settings in `Cargo.toml` use `opt-level = 3`, `lto = "thin"`, and `strip = "symbols"`.

---

## Cross-Platform & Packaging Scripts

All packaging scripts emit **version-less** output filenames inside `dist/` so download URLs stay consistent across release tags.

### 1. Linux (`x64` / `arm64`)

```bash
# Replace target triple with aarch64-unknown-linux-gnu and arch with arm64 for ARM64
./packaging/linux/release-linux.sh x64 x86_64-unknown-linux-gnu
```

This script runs `cargo test --workspace`, compiles release binaries, and produces:
- **Build package**: `dist/linux-x64/` (`gtasa-editor`, `gtasa-cli`, `gtasa-mcp`, `gtasa.png`, `gtasa.desktop`, `install.sh`, `README-LINUX.txt`, `LICENSE.txt`)
- **Setup (`.deb`)**: `dist/gtasa-setup-linux-x64.deb` (+ `.sha256`, when `dpkg-deb` is available)
- **Portable**: `dist/gtasa-portable-linux-x64.tar.gz` (+ `.sha256`)
- **Single**: `dist/gtasa-single-linux-x64` (+ `.sha256`, standalone `gtasa-editor` binary)

*(Pass `--skip-tests` and/or `--skip-build` to package pre-built binaries.)*

### 2. Windows x64 Cross-Build from Linux (MinGW + NSIS)

Additional tools required on Linux:
- Rust target: `rustup target add x86_64-pc-windows-gnu`
- MinGW-w64 (`x86_64-w64-mingw32-gcc`, `x86_64-w64-mingw32-windres`, `x86_64-w64-mingw32-objdump`)
- NSIS (`makensis`), `zip`, `sha256sum`, `python3` with `Pillow`

```bash
./packaging/windows/release-windows.sh
```

This single script runs `cargo test --workspace`, regenerates `.ico`/`.bmp` assets via `packaging/shared/generate_assets.py`, cross-compiles all 3 `.exe` binaries with embedded PE `.rsrc` metadata (`winresource`), verifies zero MinGW runtime DLL dependencies, and produces:
- **Build package**: `dist/windows-x64/`
- **Portable**: `dist/gtasa-portable-windows-x64.zip` (+ `.sha256`)
- **Setup**: `dist/gtasa-setup-windows-x64.exe` (+ `.sha256`)

### 3. Windows Native (`x64` / `arm64` MSVC)

On Windows (`x86_64-pc-windows-msvc` or `aarch64-pc-windows-msvc`) with NSIS (`makensis`) installed:

```powershell
cargo build --release --locked --target x86_64-pc-windows-msvc -p gtasa-ui-native -p gtasa-cli -p gtasa-mcp
makensis /DAPP_VERSION=0.1.0 /DPRODUCT_NUMERIC_VERSION=0.1.0.0 /DTARGET_ARCH=x64 `
  /DDIST_BIN_DIR=../../../target/x86_64-pc-windows-msvc/release `
  /DOUT_FILE=../../../dist/gtasa-setup-windows-x64.exe `
  /DLICENSE_FILE=../../../LICENSE.txt `
  packaging/assets/windows/installer.nsi
```

*(Pass `TARGET_ARCH=arm64` and `aarch64-pc-windows-msvc` for Windows ARM64.)*

### 4. macOS (`arm64` / `x64`)

On macOS (`macos-latest` builds both Apple Silicon natively and Intel `x86_64-apple-darwin` via the Xcode Universal SDK):

```bash
rustup target add aarch64-apple-darwin x86_64-apple-darwin

./packaging/macos/release-macos.sh arm64 aarch64-apple-darwin
./packaging/macos/release-macos.sh x64 x86_64-apple-darwin
```

Each run produces:
- **Build package**: `dist/macos-<arch>/` (`gtasa.app` with `gtasa.icns`, `gtasa-cli`, `gtasa-mcp`, `README-MACOS.txt`, `LICENSE.txt`)
- **Setup (`.pkg`)**: `dist/gtasa-setup-macos-<arch>.pkg` (+ `.sha256`, when `pkgbuild` is available)
- **Portable**: `dist/gtasa-portable-macos-<arch>.tar.gz` (+ `.sha256`)
- **Single (`.dmg`)**: `dist/gtasa-single-macos-<arch>.dmg` (+ `.sha256`, when `hdiutil` is available)

---

## Automated GitHub Actions Release Workflow

The workflow at `.github/workflows/build-and-release.yml` builds, tests, and packages all 6 targets (`windows-x64`, `windows-arm64`, `linux-x64`, `linux-arm64`, `macos-arm64`, `macos-x64`) on every `v*` tag push (or manual `workflow_dispatch` dry-run), generates `SHA256SUMS.txt`, and creates AI release notes via `doksmith/release-notes@v1` using `GEMINI_API_KEY`.

> [!NOTE]
> When pushing a release tag (e.g. `v0.1.0`), `Cargo.toml`'s `[workspace.package] version` must match the tag without the `v` prefix (`0.1.0`).

### Rate-Limit-Free Tag Downloads

Because release asset filenames omit version numbers, any tag or `latest` release can be downloaded directly without calling the GitHub REST API:

```bash
# Always fetch the latest Windows x64 installer
curl -fLO https://github.com/akuanonymtau/gtasa/releases/latest/download/gtasa-setup-windows-x64.exe

# Fetch a specific tag (e.g. v0.1.0) and verify SHA-256
TAG=v0.1.0
curl -fLO "https://github.com/akuanonymtau/gtasa/releases/download/${TAG}/gtasa-portable-linux-x64.tar.gz"
curl -fLO "https://github.com/akuanonymtau/gtasa/releases/download/${TAG}/SHA256SUMS.txt"
sha256sum -c --ignore-missing SHA256SUMS.txt
```
