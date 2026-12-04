#!/usr/bin/env bash
set -euo pipefail

# Package Linux release binaries into a version-less portable tarball:
#   dist/gtasa-portable-linux-<arch>.tar.gz
#
# Usage:
#   packaging/linux/package-linux.sh <arch> <target-triple>
# Example:
#   packaging/linux/package-linux.sh x64 x86_64-unknown-linux-gnu

ARCH="${1:-x64}"
TARGET="${2:-x86_64-unknown-linux-gnu}"

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
TARGET_BIN="$ROOT_DIR/target/$TARGET/release"
DIST_DIR="$ROOT_DIR/dist"
STAGE_ROOT="$DIST_DIR/_stage_linux_$ARCH"
BUNDLE_NAME="gtasa-linux-$ARCH"
STAGE_DIR="$STAGE_ROOT/$BUNDLE_NAME"
OUT_TARBALL="$DIST_DIR/gtasa-portable-linux-$ARCH.tar.gz"

for bin in gtasa-editor gtasa-cli gtasa-mcp; do
    if [[ ! -x "$TARGET_BIN/$bin" ]]; then
        echo "ERROR: missing built binary: $TARGET_BIN/$bin" >&2
        exit 1
    fi
done

rm -rf "$STAGE_ROOT" "$OUT_TARBALL"
mkdir -p "$STAGE_DIR"

cp "$TARGET_BIN/gtasa-editor" "$STAGE_DIR/"
cp "$TARGET_BIN/gtasa-cli" "$STAGE_DIR/"
cp "$TARGET_BIN/gtasa-mcp" "$STAGE_DIR/"
cp "$ROOT_DIR/assets/branding/logo.png" "$STAGE_DIR/gtasa.png"
cp "$ROOT_DIR/LICENSE.txt" "$STAGE_DIR/"
cp "$ROOT_DIR/README.md" "$STAGE_DIR/"

cat > "$STAGE_DIR/gtasa.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=GTA SA Subtitle Editor
GenericName=Subtitle Editor
Comment=GTA San Andreas .gxt Subtitle Editor
Exec=gtasa-editor %f
Icon=gtasa
Terminal=false
Categories=Utility;Development;
MimeType=application/x-gtasa-gxt;
StartupNotify=true
EOF

cat > "$STAGE_DIR/install.sh" <<'EOF'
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
EOF
chmod +x "$STAGE_DIR/install.sh"

mkdir -p "$DIST_DIR"
tar -C "$STAGE_ROOT" -czf "$OUT_TARBALL" "$BUNDLE_NAME"
rm -rf "$STAGE_ROOT"

echo "Packaged $OUT_TARBALL ($(du -h "$OUT_TARBALL" | cut -f1))"
