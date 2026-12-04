gtasa — GTA San Andreas Subtitle Editor (macOS)
===============================================

Included Components:
1. gtasa.app
   Desktop GUI editor bundle for GTA San Andreas .gxt files.

2. gtasa-cli
   Headless CLI & JSON-RPC stdio bridge.
   Examples:
     ./gtasa-cli inspect american.gxt
     ./gtasa-cli validate american.gxt --strict
     ./gtasa-cli export american.gxt -o strings.json
     ./gtasa-cli --json-rpc

3. gtasa-mcp
   Model Context Protocol (MCP) stdio server for AI agents.

Installation Modes:
- Setup Installer (gtasa-setup-macos-arm64.pkg / gtasa-setup-macos-x64.pkg):
  Native macOS installer placing gtasa.app in /Applications and
  gtasa-cli / gtasa-mcp in /usr/local/bin.

- Portable (gtasa-portable-macos-arm64.tar.gz / gtasa-portable-macos-x64.tar.gz):
  Extract anywhere and launch gtasa.app or run CLI/MCP tools directly.

- Single Disk Image (gtasa-single-macos-arm64.dmg / gtasa-single-macos-x64.dmg):
  Mount the DMG and drag gtasa.app into /Applications (or run directly).
