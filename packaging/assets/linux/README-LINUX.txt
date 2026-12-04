gtasa — GTA San Andreas Subtitle Editor (Linux)
===============================================

Included Executables:
1. gtasa-editor
   Desktop GUI editor for GTA San Andreas .gxt files.
   Run directly or launch from your application menu after installing.

2. gtasa-cli
   Headless CLI & JSON-RPC stdio bridge.
   Examples:
     gtasa-cli inspect american.gxt
     gtasa-cli validate american.gxt --strict
     gtasa-cli export american.gxt -o strings.json
     gtasa-cli --json-rpc

3. gtasa-mcp
   Model Context Protocol (MCP) stdio server for AI agents.

Installation Modes:
- Setup Package (gtasa-setup-linux-x64.deb / gtasa-setup-linux-arm64.deb):
  System-wide Debian/Ubuntu package installing into /usr/bin,
  /usr/share/applications, and /usr/share/icons.
  Install: sudo dpkg -i gtasa-setup-linux-x64.deb

- Portable (gtasa-portable-linux-x64.tar.gz / gtasa-portable-linux-arm64.tar.gz):
  Extract anywhere and run ./gtasa-editor directly, or run ./install.sh to
  install per-user into ~/.local/bin (supports ./install.sh --uninstall).

- Single Binary (gtasa-single-linux-x64 / gtasa-single-linux-arm64):
  Standalone gtasa-editor executable with zero external runtime files.
  Run: chmod +x gtasa-single-linux-x64 && ./gtasa-single-linux-x64
