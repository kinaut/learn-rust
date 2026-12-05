#!/usr/bin/env sh
set -eu

SCRIPT_DIR="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
cd "$SCRIPT_DIR"

if ! command -v cargo >/dev/null 2>&1 || ! command -v rustc >/dev/null 2>&1; then
    echo "[HATA] Rust / Cargo kurulu degil. Kurulum icin: https://rustup.rs" >&2
    exit 1
fi

exec cargo run --release --quiet -- "$@"
