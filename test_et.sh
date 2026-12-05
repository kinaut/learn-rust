#!/usr/bin/env sh
set -eu

SCRIPT_DIR="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
cd "$SCRIPT_DIR"

if ! command -v cargo >/dev/null 2>&1; then
    echo "[HATA] Rust / Cargo kurulu degil. Kurulum icin: https://rustup.rs" >&2
    exit 1
fi

echo "[1/3] Kod bicimi (rustfmt) kontrol ediliyor..."
cargo fmt --all -- --check

echo "[2/3] Clippy kod kalitesi denetimi calistiriliyor..."
cargo clippy --all-targets -- -D warnings

echo "[3/3] Tum birim ve simulasyon testleri calistiriliyor..."
cargo test -- --nocapture
