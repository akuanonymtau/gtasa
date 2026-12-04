#!/usr/bin/env bash
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN_DIR="${HOME}/.local/bin"
APP_DIR="${HOME}/.local/share/applications"
ICON_DIR="${HOME}/.local/share/icons/hicolor/256x256/apps"

if [[ "${1:-}" == "--uninstall" ]]; then
    rm -f "$BIN_DIR/gtasa-editor" "$BIN_DIR/gtasa-cli" "$BIN_DIR/gtasa-mcp"
    rm -f "$APP_DIR/gtasa.desktop" "$ICON_DIR/gtasa.png"
    command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$APP_DIR" || true
    echo "Uninstalled gtasa from $BIN_DIR and $APP_DIR"
    exit 0
fi

mkdir -p "$BIN_DIR" "$APP_DIR" "$ICON_DIR"
install -m 755 "$HERE/gtasa-editor" "$BIN_DIR/gtasa-editor"
install -m 755 "$HERE/gtasa-cli" "$BIN_DIR/gtasa-cli"
install -m 755 "$HERE/gtasa-mcp" "$BIN_DIR/gtasa-mcp"
install -m 644 "$HERE/gtasa.png" "$ICON_DIR/gtasa.png"
sed "s|^Exec=gtasa-editor|Exec=$BIN_DIR/gtasa-editor|" "$HERE/gtasa.desktop" > "$APP_DIR/gtasa.desktop"
chmod 644 "$APP_DIR/gtasa.desktop"
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$APP_DIR" || true

echo "Installed gtasa binaries to $BIN_DIR"
echo "Make sure $BIN_DIR is in your PATH."
