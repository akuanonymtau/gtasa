#!/usr/bin/env bash
set -euo pipefail

# Build and package Windows release artifacts:
#   - Build package: dist/windows-<arch>/
#   - Portable:      dist/gtasa-portable-windows-<arch>.zip (+ .sha256)
#   - Setup:         dist/gtasa-setup-windows-<arch>.exe (+ .sha256)
#
# Usage:
#   packaging/windows/release-windows.sh [options] [arch] [target-triple]
# Options:
#   --skip-tests       Skip `cargo test --workspace`
#   --skip-build       Skip `cargo build --release`
#   --version <ver>    Override version from Cargo.toml

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SHARED_DIR="$ROOT_DIR/packaging/shared"
ASSET_DIR="$ROOT_DIR/packaging/assets/windows"

# shellcheck source=../shared/lib.sh
source "$SHARED_DIR/lib.sh"

if ! parse_release_args "$@"; then
    sed -n '3,14p' "${BASH_SOURCE[0]}"
    exit 0
fi

ARCH="${POSITIONAL_ARGS[0]:-x64}"
TARGET="${POSITIONAL_ARGS[1]:-x86_64-pc-windows-gnu}"
VERSION="${VERSION_OVERRIDE:-$(resolve_cargo_version "$ROOT_DIR")}"
NUMERIC_VERSION="$(to_numeric_version "$VERSION")"

DIST_DIR="$ROOT_DIR/dist"
WIN_DIR="$DIST_DIR/windows-$ARCH"
PORTABLE_STAGE="$DIST_DIR/_stage_portable_windows_$ARCH"
PORTABLE_FOLDER="gtasa-windows-$ARCH"
PORTABLE_ZIP="$DIST_DIR/gtasa-portable-windows-$ARCH.zip"
SETUP_EXE="$DIST_DIR/gtasa-setup-windows-$ARCH.exe"
TARGET_BIN="$ROOT_DIR/target/$TARGET/release"

cd "$ROOT_DIR"

if [[ "$SKIP_TESTS" -eq 0 ]]; then
    log_step 1 6 "Running workspace tests..."
    cargo test --workspace
else
    log_step 1 6 "Skipping workspace tests (--skip-tests)."
fi

log_step 2 6 "Generating Windows icon & installer bitmaps..."
python3 "$SHARED_DIR/generate_assets.py"

if [[ "$SKIP_BUILD" -eq 0 ]]; then
    log_step 3 6 "Cross-compiling Windows $ARCH release executables ($TARGET)..."
    cargo build --release --locked --target "$TARGET" -p gtasa-ui-native -p gtasa-cli -p gtasa-mcp
else
    log_step 3 6 "Skipping release build (--skip-build)."
fi

log_step 4 6 "Verifying PE headers & DLL imports..."
verify_bins_exist "$TARGET_BIN" gtasa-editor.exe gtasa-cli.exe gtasa-mcp.exe
if [[ "$TARGET" == *"-gnu"* ]] && command -v x86_64-w64-mingw32-objdump >/dev/null 2>&1; then
    for exe in gtasa-editor.exe gtasa-cli.exe gtasa-mcp.exe; do
        echo "  -> $exe"
        x86_64-w64-mingw32-objdump -h "$TARGET_BIN/$exe" | grep -q "\.rsrc" || {
            echo "ERROR: $exe missing .rsrc section!" >&2
            exit 1
        }
        if x86_64-w64-mingw32-objdump -p "$TARGET_BIN/$exe" | grep -i "DLL Name:" | grep -qiE "libgcc|libwinpthread|libstdc"; then
            echo "ERROR: $exe has unexpected MinGW runtime DLL dependency!" >&2
            exit 1
        fi
    done
fi

log_step 5 6 "Staging Build Package & Portable ZIP..."
rm -rf "$WIN_DIR" "$PORTABLE_STAGE" "$PORTABLE_ZIP" "${PORTABLE_ZIP}.sha256" "$SETUP_EXE" "${SETUP_EXE}.sha256"
mkdir -p "$WIN_DIR" "$PORTABLE_STAGE/$PORTABLE_FOLDER"

cp "$TARGET_BIN/gtasa-editor.exe" "$WIN_DIR/"
cp "$TARGET_BIN/gtasa-cli.exe" "$WIN_DIR/"
cp "$TARGET_BIN/gtasa-mcp.exe" "$WIN_DIR/"
cp "$ASSET_DIR/README-WINDOWS.txt" "$WIN_DIR/"

cp "$WIN_DIR/"* "$PORTABLE_STAGE/$PORTABLE_FOLDER/"
cp "$ROOT_DIR/LICENSE.txt" "$PORTABLE_STAGE/$PORTABLE_FOLDER/"

(
    cd "$PORTABLE_STAGE"
    zip -9 -r "$PORTABLE_ZIP" "$PORTABLE_FOLDER" >/dev/null
)
rm -rf "$PORTABLE_STAGE"
write_sha256 "$PORTABLE_ZIP"

log_step 6 6 "Compiling NSIS Setup Installer & Uninstaller..."
makensis \
    -DAPP_VERSION="$VERSION" \
    -DPRODUCT_NUMERIC_VERSION="$NUMERIC_VERSION" \
    -DTARGET_ARCH="$ARCH" \
    -DDIST_BIN_DIR="$WIN_DIR" \
    -DOUT_FILE="$SETUP_EXE" \
    -DLICENSE_FILE="$ROOT_DIR/LICENSE.txt" \
    "$ASSET_DIR/installer.nsi"
write_sha256 "$SETUP_EXE"

echo ""
echo "Windows release build complete in $DIST_DIR:"
ls -lh "$DIST_DIR"/*windows-"$ARCH"*
ls -lh "$WIN_DIR"
