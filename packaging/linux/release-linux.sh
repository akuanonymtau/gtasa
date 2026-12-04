#!/usr/bin/env bash
set -euo pipefail

# Build and package Linux release artifacts:
#   - Build package: dist/linux-<arch>/
#   - Portable:      dist/gtasa-portable-linux-<arch>.tar.gz (+ .sha256)
#   - Setup:         dist/gtasa-setup-linux-<arch>.deb (+ .sha256, when dpkg-deb is available)
#   - Single:        dist/gtasa-single-linux-<arch> (+ .sha256)
#
# Usage:
#   packaging/linux/release-linux.sh [options] [arch] [target-triple]
# Options:
#   --skip-tests       Skip `cargo test --workspace`
#   --skip-build       Skip `cargo build --release`
#   --version <ver>    Override version from Cargo.toml

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SHARED_DIR="$ROOT_DIR/packaging/shared"
ASSET_DIR="$ROOT_DIR/packaging/assets/linux"

# shellcheck source=../shared/lib.sh
source "$SHARED_DIR/lib.sh"

if ! parse_release_args "$@"; then
    sed -n '3,15p' "${BASH_SOURCE[0]}"
    exit 0
fi

ARCH="${POSITIONAL_ARGS[0]:-x64}"
TARGET="${POSITIONAL_ARGS[1]:-x86_64-unknown-linux-gnu}"
VERSION="${VERSION_OVERRIDE:-$(resolve_cargo_version "$ROOT_DIR")}"

case "$ARCH" in
    x64|amd64|x86_64) DEB_ARCH="amd64" ;;
    arm64|aarch64)    DEB_ARCH="arm64" ;;
    *)                DEB_ARCH="$ARCH" ;;
esac

DIST_DIR="$ROOT_DIR/dist"
LINUX_DIR="$DIST_DIR/linux-$ARCH"
PORTABLE_STAGE="$DIST_DIR/_stage_portable_linux_$ARCH"
PORTABLE_FOLDER="gtasa-linux-$ARCH"
PORTABLE_TAR="$DIST_DIR/gtasa-portable-linux-$ARCH.tar.gz"
DEB_STAGE="$DIST_DIR/_stage_deb_linux_$ARCH"
SETUP_DEB="$DIST_DIR/gtasa-setup-linux-$ARCH.deb"
SINGLE_BIN="$DIST_DIR/gtasa-single-linux-$ARCH"
TARGET_BIN="$ROOT_DIR/target/$TARGET/release"

cd "$ROOT_DIR"

if [[ "$SKIP_TESTS" -eq 0 ]]; then
    log_step 1 6 "Running workspace tests..."
    cargo test --workspace
else
    log_step 1 6 "Skipping workspace tests (--skip-tests)."
fi

log_step 2 6 "Validating Linux packaging assets..."
for required in \
    "$ROOT_DIR/assets/branding/logo.png" \
    "$ASSET_DIR/gtasa.desktop" \
    "$ASSET_DIR/install.sh" \
    "$ASSET_DIR/README-LINUX.txt" \
    "$ASSET_DIR/DEBIAN/control.in"; do
    if [[ ! -f "$required" ]]; then
        echo "ERROR: missing packaging asset: $required" >&2
        exit 1
    fi
done

if [[ "$SKIP_BUILD" -eq 0 ]]; then
    log_step 3 6 "Building Linux $ARCH release executables ($TARGET)..."
    cargo build --release --locked --target "$TARGET" -p gtasa-ui-native -p gtasa-cli -p gtasa-mcp
else
    log_step 3 6 "Skipping release build (--skip-build)."
fi

log_step 4 6 "Verifying Linux release binaries..."
verify_bins_exist "$TARGET_BIN" gtasa-editor gtasa-cli gtasa-mcp
for bin in gtasa-editor gtasa-cli gtasa-mcp; do
    chmod +x "$TARGET_BIN/$bin"
    echo "  -> $bin"
done

log_step 5 6 "Staging Build Package, Portable tarball & Single binary..."
rm -rf "$LINUX_DIR" "$PORTABLE_STAGE" "$DEB_STAGE" \
    "$PORTABLE_TAR" "${PORTABLE_TAR}.sha256" \
    "$SETUP_DEB" "${SETUP_DEB}.sha256" \
    "$SINGLE_BIN" "${SINGLE_BIN}.sha256"
mkdir -p "$LINUX_DIR" "$PORTABLE_STAGE/$PORTABLE_FOLDER"

cp "$TARGET_BIN/gtasa-editor" "$LINUX_DIR/"
cp "$TARGET_BIN/gtasa-cli" "$LINUX_DIR/"
cp "$TARGET_BIN/gtasa-mcp" "$LINUX_DIR/"
cp "$ROOT_DIR/assets/branding/logo.png" "$LINUX_DIR/gtasa.png"
cp "$ASSET_DIR/gtasa.desktop" "$LINUX_DIR/"
cp "$ASSET_DIR/install.sh" "$LINUX_DIR/"
cp "$ASSET_DIR/README-LINUX.txt" "$LINUX_DIR/"
cp "$ROOT_DIR/LICENSE.txt" "$LINUX_DIR/"
chmod +x "$LINUX_DIR/install.sh" "$LINUX_DIR/gtasa-editor" "$LINUX_DIR/gtasa-cli" "$LINUX_DIR/gtasa-mcp"

cp "$LINUX_DIR/"* "$PORTABLE_STAGE/$PORTABLE_FOLDER/"
tar -C "$PORTABLE_STAGE" -czf "$PORTABLE_TAR" "$PORTABLE_FOLDER"
rm -rf "$PORTABLE_STAGE"
write_sha256 "$PORTABLE_TAR"

cp "$TARGET_BIN/gtasa-editor" "$SINGLE_BIN"
chmod +x "$SINGLE_BIN"
write_sha256 "$SINGLE_BIN"

log_step 6 6 "Building Debian Setup package (.deb)..."
if command -v dpkg-deb >/dev/null 2>&1; then
    mkdir -p "$DEB_STAGE/DEBIAN" \
        "$DEB_STAGE/usr/bin" \
        "$DEB_STAGE/usr/share/applications" \
        "$DEB_STAGE/usr/share/icons/hicolor/256x256/apps" \
        "$DEB_STAGE/usr/share/doc/gtasa"

    render_template "$ASSET_DIR/DEBIAN/control.in" "$DEB_STAGE/DEBIAN/control" \
        "VERSION=$VERSION" \
        "DEB_ARCH=$DEB_ARCH"

    install -m 755 "$LINUX_DIR/gtasa-editor" "$DEB_STAGE/usr/bin/gtasa-editor"
    install -m 755 "$LINUX_DIR/gtasa-cli" "$DEB_STAGE/usr/bin/gtasa-cli"
    install -m 755 "$LINUX_DIR/gtasa-mcp" "$DEB_STAGE/usr/bin/gtasa-mcp"
    install -m 644 "$LINUX_DIR/gtasa.desktop" "$DEB_STAGE/usr/share/applications/gtasa.desktop"
    install -m 644 "$LINUX_DIR/gtasa.png" "$DEB_STAGE/usr/share/icons/hicolor/256x256/apps/gtasa.png"
    install -m 644 "$LINUX_DIR/README-LINUX.txt" "$DEB_STAGE/usr/share/doc/gtasa/README-LINUX.txt"
    install -m 644 "$LINUX_DIR/LICENSE.txt" "$DEB_STAGE/usr/share/doc/gtasa/copyright"

    dpkg-deb --build --root-owner-group "$DEB_STAGE" "$SETUP_DEB" >/dev/null
    rm -rf "$DEB_STAGE"
    write_sha256 "$SETUP_DEB"
else
    echo "WARNING: dpkg-deb not found; skipping .deb setup package." >&2
fi

echo ""
echo "Linux release build complete in $DIST_DIR:"
ls -lh "$DIST_DIR"/*linux-"$ARCH"*
ls -lh "$LINUX_DIR"
