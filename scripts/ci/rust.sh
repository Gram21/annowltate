#!/usr/bin/env bash
# Rust lint: rustfmt and clippy. tauri::generate_context needs dist/ to exist; an empty one is enough.
set -euo pipefail
cd "$(dirname "$0")/../.."
mkdir -p dist vendor/pdfium/current
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
