#!/usr/bin/env bash
set -euo pipefail

# Package macOS release binaries + .app bundle into a version-less tarball:
#   dist/gtasa-portable-macos-<arch>.tar.gz
#
# Usage:
#   packaging/macos/package-macos.sh <arch> <target-triple> <version>
# Example:
#   packaging/macos/package-macos.sh arm64 aarch64-apple-darwin 0.1.0

ARCH="${1:-arm64}"
TARGET="${2:-aarch64-apple-darwin}"
VERSION="${3:-0.1.0}"

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
TARGET_BIN="$ROOT_DIR/target/$TARGET/release"
DIST_DIR="$ROOT_DIR/dist"
STAGE_ROOT="$DIST_DIR/_stage_macos_$ARCH"
BUNDLE_NAME="gtasa-macos-$ARCH"
STAGE_DIR="$STAGE_ROOT/$BUNDLE_NAME"
APP_DIR="$STAGE_DIR/gtasa.app"
OUT_TARBALL="$DIST_DIR/gtasa-portable-macos-$ARCH.tar.gz"

for bin in gtasa-editor gtasa-cli gtasa-mcp; do
    if [[ ! -x "$TARGET_BIN/$bin" ]]; then
        echo "ERROR: missing built binary: $TARGET_BIN/$bin" >&2
        exit 1
    fi
done

rm -rf "$STAGE_ROOT" "$OUT_TARBALL"
mkdir -p "$APP_DIR/Contents/MacOS" "$APP_DIR/Contents/Resources"

cp "$TARGET_BIN/gtasa-editor" "$APP_DIR/Contents/MacOS/gtasa-editor"
chmod +x "$APP_DIR/Contents/MacOS/gtasa-editor"

cp "$TARGET_BIN/gtasa-cli" "$STAGE_DIR/gtasa-cli"
cp "$TARGET_BIN/gtasa-mcp" "$STAGE_DIR/gtasa-mcp"
chmod +x "$STAGE_DIR/gtasa-cli" "$STAGE_DIR/gtasa-mcp"
cp "$ROOT_DIR/LICENSE.txt" "$STAGE_DIR/"
cp "$ROOT_DIR/README.md" "$STAGE_DIR/"

# Build gtasa.icns from assets/branding/logo.png using native macOS tools when available.
ICON_PLIST_ENTRY=""
if command -v sips >/dev/null 2>&1 && command -v iconutil >/dev/null 2>&1; then
    ICONSET_DIR="$STAGE_ROOT/gtasa.iconset"
    mkdir -p "$ICONSET_DIR"
    SRC_PNG="$ROOT_DIR/assets/branding/logo.png"
    sips -z 16 16     "$SRC_PNG" --out "$ICONSET_DIR/icon_16x16.png" >/dev/null
    sips -z 32 32     "$SRC_PNG" --out "$ICONSET_DIR/icon_16x16@2x.png" >/dev/null
    sips -z 32 32     "$SRC_PNG" --out "$ICONSET_DIR/icon_32x32.png" >/dev/null
    sips -z 64 64     "$SRC_PNG" --out "$ICONSET_DIR/icon_32x32@2x.png" >/dev/null
    sips -z 128 128   "$SRC_PNG" --out "$ICONSET_DIR/icon_128x128.png" >/dev/null
    sips -z 256 256   "$SRC_PNG" --out "$ICONSET_DIR/icon_128x128@2x.png" >/dev/null
    sips -z 256 256   "$SRC_PNG" --out "$ICONSET_DIR/icon_256x256.png" >/dev/null
    sips -z 512 512   "$SRC_PNG" --out "$ICONSET_DIR/icon_256x256@2x.png" >/dev/null
    iconutil -c icns "$ICONSET_DIR" -o "$APP_DIR/Contents/Resources/gtasa.icns"
    rm -rf "$ICONSET_DIR"
    ICON_PLIST_ENTRY=$'    <key>CFBundleIconFile</key>\n    <string>gtasa.icns</string>'
fi

cat > "$APP_DIR/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key>
    <string>gtasa</string>
    <key>CFBundleDisplayName</key>
    <string>GTA SA Subtitle Editor</string>
    <key>CFBundleIdentifier</key>
    <string>io.github.akuanonymtau.gtasa</string>
    <key>CFBundleVersion</key>
    <string>${VERSION}</string>
    <key>CFBundleShortVersionString</key>
    <string>${VERSION}</string>
    <key>CFBundleExecutable</key>
    <string>gtasa-editor</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>NSHighResolutionCapable</key>
    <true/>
${ICON_PLIST_ENTRY}
</dict>
</plist>
EOF

mkdir -p "$DIST_DIR"
if command -v codesign >/dev/null 2>&1; then
    codesign --force --deep --sign - "$APP_DIR"
    codesign --force --sign - "$STAGE_DIR/gtasa-cli"
    codesign --force --sign - "$STAGE_DIR/gtasa-mcp"
fi
tar -C "$STAGE_ROOT" -czf "$OUT_TARBALL" "$BUNDLE_NAME"
rm -rf "$STAGE_ROOT"

echo "Packaged $OUT_TARBALL ($(du -h "$OUT_TARBALL" | cut -f1))"
