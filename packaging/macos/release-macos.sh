#!/usr/bin/env bash
set -euo pipefail

# Build and package macOS release artifacts:
#   - Build package: dist/macos-<arch>/
#   - Portable:      dist/gtasa-portable-macos-<arch>.tar.gz (+ .sha256)
#   - Setup:         dist/gtasa-setup-macos-<arch>.pkg (+ .sha256, when pkgbuild is available)
#   - Single:        dist/gtasa-single-macos-<arch>.dmg (+ .sha256, when hdiutil is available)
#
# Usage:
#   packaging/macos/release-macos.sh [options] [arch] [target-triple]
# Options:
#   --skip-tests       Skip `cargo test --workspace`
#   --skip-build       Skip `cargo build --release`
#   --version <ver>    Override version from Cargo.toml

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SHARED_DIR="$ROOT_DIR/packaging/shared"
ASSET_DIR="$ROOT_DIR/packaging/assets/macos"

# shellcheck source=../shared/lib.sh
source "$SHARED_DIR/lib.sh"

if ! parse_release_args "$@"; then
    sed -n '3,15p' "${BASH_SOURCE[0]}"
    exit 0
fi

ARCH="${POSITIONAL_ARGS[0]:-arm64}"
TARGET="${POSITIONAL_ARGS[1]:-aarch64-apple-darwin}"
VERSION="${VERSION_OVERRIDE:-$(resolve_cargo_version "$ROOT_DIR")}"

DIST_DIR="$ROOT_DIR/dist"
MACOS_DIR="$DIST_DIR/macos-$ARCH"
APP_DIR="$MACOS_DIR/gtasa.app"
PORTABLE_STAGE="$DIST_DIR/_stage_portable_macos_$ARCH"
PORTABLE_FOLDER="gtasa-macos-$ARCH"
PORTABLE_TAR="$DIST_DIR/gtasa-portable-macos-$ARCH.tar.gz"
PKG_STAGE="$DIST_DIR/_stage_pkg_macos_$ARCH"
SETUP_PKG="$DIST_DIR/gtasa-setup-macos-$ARCH.pkg"
DMG_STAGE="$DIST_DIR/_stage_dmg_macos_$ARCH"
SINGLE_DMG="$DIST_DIR/gtasa-single-macos-$ARCH.dmg"
TARGET_BIN="$ROOT_DIR/target/$TARGET/release"

cd "$ROOT_DIR"

if [[ "$SKIP_TESTS" -eq 0 ]]; then
    log_step 1 6 "Running workspace tests..."
    cargo test --workspace
else
    log_step 1 6 "Skipping workspace tests (--skip-tests)."
fi

log_step 2 6 "Preparing macOS app bundle assets..."
rm -rf "$MACOS_DIR" "$PORTABLE_STAGE" "$PKG_STAGE" "$DMG_STAGE" \
    "$PORTABLE_TAR" "${PORTABLE_TAR}.sha256" \
    "$SETUP_PKG" "${SETUP_PKG}.sha256" \
    "$SINGLE_DMG" "${SINGLE_DMG}.sha256"
mkdir -p "$APP_DIR/Contents/MacOS" "$APP_DIR/Contents/Resources"

ICON_PLIST_ENTRY=""
if command -v sips >/dev/null 2>&1 && command -v iconutil >/dev/null 2>&1; then
    ICONSET_DIR="$MACOS_DIR/gtasa.iconset"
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
    ICON_PLIST_ENTRY=$'    <key>CFBundleIconFile</key>\n    <string>gtasa.icns</string>\n'
fi

render_template "$ASSET_DIR/Info.plist.in" "$APP_DIR/Contents/Info.plist" \
    "VERSION=$VERSION" \
    "ICON_PLIST_ENTRY=$ICON_PLIST_ENTRY"

if [[ "$SKIP_BUILD" -eq 0 ]]; then
    log_step 3 6 "Building macOS $ARCH release executables ($TARGET)..."
    cargo build --release --locked --target "$TARGET" -p gtasa-ui-native -p gtasa-cli -p gtasa-mcp
else
    log_step 3 6 "Skipping release build (--skip-build)."
fi

log_step 4 6 "Verifying & signing macOS release binaries..."
verify_bins_exist "$TARGET_BIN" gtasa-editor gtasa-cli gtasa-mcp

cp "$TARGET_BIN/gtasa-editor" "$APP_DIR/Contents/MacOS/gtasa-editor"
cp "$TARGET_BIN/gtasa-cli" "$MACOS_DIR/gtasa-cli"
cp "$TARGET_BIN/gtasa-mcp" "$MACOS_DIR/gtasa-mcp"
chmod +x "$APP_DIR/Contents/MacOS/gtasa-editor" "$MACOS_DIR/gtasa-cli" "$MACOS_DIR/gtasa-mcp"
cp "$ASSET_DIR/README-MACOS.txt" "$MACOS_DIR/"
cp "$ROOT_DIR/LICENSE.txt" "$MACOS_DIR/"

if command -v codesign >/dev/null 2>&1; then
    codesign --force --deep --sign - "$APP_DIR"
    codesign --force --sign - "$MACOS_DIR/gtasa-cli"
    codesign --force --sign - "$MACOS_DIR/gtasa-mcp"
fi

log_step 5 6 "Staging Portable tarball..."
mkdir -p "$PORTABLE_STAGE/$PORTABLE_FOLDER"
cp -R "$MACOS_DIR/"* "$PORTABLE_STAGE/$PORTABLE_FOLDER/"
tar -C "$PORTABLE_STAGE" -czf "$PORTABLE_TAR" "$PORTABLE_FOLDER"
rm -rf "$PORTABLE_STAGE"
write_sha256 "$PORTABLE_TAR"

log_step 6 6 "Building macOS Setup (.pkg) & Single (.dmg)..."
if command -v pkgbuild >/dev/null 2>&1; then
    mkdir -p "$PKG_STAGE/Applications" "$PKG_STAGE/usr/local/bin"
    cp -R "$APP_DIR" "$PKG_STAGE/Applications/gtasa.app"
    install -m 755 "$MACOS_DIR/gtasa-cli" "$PKG_STAGE/usr/local/bin/gtasa-cli"
    install -m 755 "$MACOS_DIR/gtasa-mcp" "$PKG_STAGE/usr/local/bin/gtasa-mcp"
    pkgbuild \
        --root "$PKG_STAGE" \
        --identifier "io.github.akuanonymtau.gtasa" \
        --version "$VERSION" \
        "$SETUP_PKG" >/dev/null
    rm -rf "$PKG_STAGE"
    write_sha256 "$SETUP_PKG"
else
    echo "WARNING: pkgbuild not found; skipping .pkg setup installer." >&2
fi

if command -v hdiutil >/dev/null 2>&1; then
    mkdir -p "$DMG_STAGE"
    cp -R "$APP_DIR" "$DMG_STAGE/gtasa.app"
    ln -s /Applications "$DMG_STAGE/Applications"
    hdiutil create -volname "GTA SA Subtitle Editor" -srcfolder "$DMG_STAGE" -ov -format UDZO "$SINGLE_DMG" >/dev/null
    rm -rf "$DMG_STAGE"
    write_sha256 "$SINGLE_DMG"
else
    echo "WARNING: hdiutil not found; skipping .dmg single image." >&2
fi

echo ""
echo "macOS release build complete in $DIST_DIR:"
ls -lh "$DIST_DIR"/*macos-"$ARCH"*
ls -lh "$MACOS_DIR"
