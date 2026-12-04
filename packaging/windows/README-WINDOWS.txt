gtasa — GTA San Andreas Subtitle Editor (Windows)
==================================================

Included Executables:
1. gtasa-editor.exe
   Desktop GUI editor for GTA San Andreas .gxt files.
   Double-click to launch, or open any .gxt file directly.

2. gtasa-cli.exe
   Headless CLI & JSON-RPC stdio bridge.
   Examples:
     gtasa-cli.exe inspect american.gxt
     gtasa-cli.exe validate american.gxt --strict
     gtasa-cli.exe export american.gxt -o strings.json
     gtasa-cli.exe --json-rpc

3. gtasa-mcp.exe
   Model Context Protocol (MCP) stdio server for AI agents.

Installation Modes:
- Setup Installer (gtasa-setup-windows-x64.exe / gtasa-setup-windows-arm64.exe):
  Installs per-user into %LOCALAPPDATA%\Programs\gtasa (no admin required),
  registers Start Menu/Desktop shortcuts, optionally adds User PATH and .gxt
  file association, and includes a clean uninstaller via Windows Settings -> Apps.
  Silent install/uninstall: pass /S on the command line.

- Portable (gtasa-portable-windows-x64.zip / gtasa-portable-windows-arm64.zip):
  Extract anywhere and run gtasa-editor.exe directly with zero registry changes.

Notes:
- Standalone native Windows executables (no Node.js, Electron, or external runtime required).
- Saving creates an automatic .bak backup of the original .gxt file and a .changes.json audit log.
- SmartScreen notice: Unsigned binaries may show "Windows protected your PC" on first run;
  click "More info" -> "Run anyway".
