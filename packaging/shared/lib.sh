#!/usr/bin/env bash
# Shared reusable helper functions for gtasa release packaging scripts.

log_step() {
    local step="$1"
    local total="$2"
    local msg="$3"
    echo "[${step}/${total}] ${msg}"
}

resolve_cargo_version() {
    local root_dir="$1"
    python3 -c '
import re, pathlib, sys
text = pathlib.Path(sys.argv[1]).read_text(encoding="utf-8")
m = re.search(r"^version\s*=\s*\"([^\"]+)\"", text, re.M)
print(m.group(1) if m else "0.1.0")
' "$root_dir/Cargo.toml"
}

to_numeric_version() {
    local version="$1"
    printf '%s.0\n' "$(printf '%s' "$version" | sed -E 's/-.*$//')"
}

verify_bins_exist() {
    local bin_dir="$1"
    shift
    local bin
    for bin in "$@"; do
        if [[ ! -f "$bin_dir/$bin" ]]; then
            echo "ERROR: missing built binary: $bin_dir/$bin" >&2
            exit 1
        fi
    done
}

write_sha256() {
    local file_path="$1"
    local dir_name
    local base_name
    dir_name="$(dirname "$file_path")"
    base_name="$(basename "$file_path")"

    (
        cd "$dir_name"
        if command -v sha256sum >/dev/null 2>&1; then
            sha256sum "$base_name" > "${base_name}.sha256"
        elif command -v shasum >/dev/null 2>&1; then
            shasum -a 256 "$base_name" > "${base_name}.sha256"
        else
            echo "WARNING: neither sha256sum nor shasum found; skipping checksum for $base_name" >&2
        fi
    )
}

render_template() {
    local template_path="$1"
    local output_path="$2"
    shift 2

    python3 - "$template_path" "$output_path" "$@" <<'PYEOF'
import pathlib, sys

tpl_path = pathlib.Path(sys.argv[1])
out_path = pathlib.Path(sys.argv[2])
text = tpl_path.read_text(encoding="utf-8")

for pair in sys.argv[3:]:
    key, _, val = pair.partition("=")
    text = text.replace("{{" + key + "}}", val)

out_path.parent.mkdir(parents=True, exist_ok=True)
out_path.write_text(text, encoding="utf-8")
PYEOF
}

parse_release_args() {
    SKIP_TESTS="${SKIP_TESTS:-0}"
    SKIP_BUILD="${SKIP_BUILD:-0}"
    VERSION_OVERRIDE="${VERSION_OVERRIDE:-}"
    POSITIONAL_ARGS=()

    while [[ $# -gt 0 ]]; do
        case "$1" in
            --skip-tests)
                SKIP_TESTS=1
                shift
                ;;
            --skip-build)
                SKIP_BUILD=1
                shift
                ;;
            --version)
                if [[ $# -lt 2 ]]; then
                    echo "ERROR: --version requires a value" >&2
                    exit 1
                fi
                VERSION_OVERRIDE="$2"
                shift 2
                ;;
            --help|-h)
                return 2
                ;;
            -*)
                echo "ERROR: unknown option: $1" >&2
                exit 1
                ;;
            *)
                POSITIONAL_ARGS+=("$1")
                shift
                ;;
        esac
    done
    return 0
}
