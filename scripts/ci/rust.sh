#!/usr/bin/env bash
# Rust lint: rustfmt and clippy (needs the frontend build in dist/ for tauri::generate_context).
set -euo pipefail
cd "$(dirname "$0")/../.."
mkdir -p dist vendor/pdfium/current vendor/tesseract/current
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
