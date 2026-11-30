#!/usr/bin/env bash
# Rust tests. Fetches the pinned pdfium build first.
set -euo pipefail
cd "$(dirname "$0")/../.."
scripts/pdfium/fetch.sh
mkdir -p dist vendor/pdfium/current vendor/tesseract/current
cargo test --workspace
