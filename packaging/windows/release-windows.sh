#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
PACK_DIR="$ROOT_DIR/packaging/windows"
TARGET="x86_64-pc-windows-gnu"
ARCH="x64"

VERSION="$(
    python3 -c '
import re, pathlib
text = pathlib.Path("'"$ROOT_DIR/Cargo.toml"'").read_text(encoding="utf-8")
m = re.search(r"^version\s*=\s*\"([^\"]+)\"", text, re.M)
print(m.group(1) if m else "0.1.0")
'
)"
NUMERIC_VERSION="$(printf '%s' "$VERSION" | sed -E 's/-.*$//').0"

DIST_DIR="$ROOT_DIR/dist"
WIN_DIR="$DIST_DIR/windows-$ARCH"
PORTABLE_STAGE="$DIST_DIR/_stage_portable"
PORTABLE_FOLDER="gtasa-windows-$ARCH"
PORTABLE_ZIP="$DIST_DIR/gtasa-portable-windows-$ARCH.zip"
SETUP_EXE="$DIST_DIR/gtasa-setup-windows-$ARCH.exe"

echo "[1/6] Running Linux workspace tests..."
cd "$ROOT_DIR"
cargo test --workspace

echo "[2/6] Generating Windows icon & installer bitmaps..."
python3 "$PACK_DIR/generate_assets.py"

echo "[3/6] Cross-compiling Windows $ARCH release executables ($TARGET)..."
cargo build --release --target "$TARGET" -p gtasa-ui-native -p gtasa-cli -p gtasa-mcp

TARGET_BIN="$ROOT_DIR/target/$TARGET/release"

echo "[4/6] Verifying PE headers & DLL imports..."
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

echo "[5/6] Staging Portable (manual) release..."
rm -rf "$WIN_DIR" "$PORTABLE_STAGE" "$PORTABLE_ZIP" "$SETUP_EXE" "$DIST_DIR"/*.sha256
mkdir -p "$WIN_DIR" "$PORTABLE_STAGE/$PORTABLE_FOLDER"

cp "$TARGET_BIN/gtasa-editor.exe" "$WIN_DIR/"
cp "$TARGET_BIN/gtasa-cli.exe" "$WIN_DIR/"
cp "$TARGET_BIN/gtasa-mcp.exe" "$WIN_DIR/"
cp "$PACK_DIR/README-WINDOWS.txt" "$WIN_DIR/"

cp "$WIN_DIR/"* "$PORTABLE_STAGE/$PORTABLE_FOLDER/"
cp "$ROOT_DIR/LICENSE.txt" "$PORTABLE_STAGE/$PORTABLE_FOLDER/"

(
    cd "$PORTABLE_STAGE"
    zip -9 -r "$PORTABLE_ZIP" "$PORTABLE_FOLDER" >/dev/null
)
rm -rf "$PORTABLE_STAGE"

echo "[6/6] Compiling NSIS Setup Installer & Uninstaller..."
makensis \
    -DAPP_VERSION="$VERSION" \
    -DPRODUCT_NUMERIC_VERSION="$NUMERIC_VERSION" \
    -DTARGET_ARCH="$ARCH" \
    -DDIST_BIN_DIR="$WIN_DIR" \
    -DOUT_FILE="$SETUP_EXE" \
    "$PACK_DIR/installer.nsi"

(
    cd "$DIST_DIR"
    sha256sum "$(basename "$PORTABLE_ZIP")" > "$(basename "$PORTABLE_ZIP").sha256"
    sha256sum "$(basename "$SETUP_EXE")" > "$(basename "$SETUP_EXE").sha256"
)

echo ""
echo "Release build complete in $DIST_DIR:"
ls -lh "$DIST_DIR"
ls -lh "$WIN_DIR"
