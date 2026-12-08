#!/usr/bin/env bash
# Weekly dependency update. Keeps the npm or cargo update only when its checks pass.
# Usage: deps.sh <output dir>. Writes lock snapshots, audit JSON and pr-body.md there.
set -euo pipefail
cd "$(dirname "$0")/../.."
out="$(mkdir -p "${1:?usage: $0 <output dir>}" && cd "$1" && pwd)"
snapshot() { mkdir -p "$out/$1" && cp package-lock.json Cargo.lock "$out/$1/"; }

snapshot before
npm audit --omit=dev --json > "$out/before/npm-audit.json" || true
cargo audit --json > "$out/before/cargo-audit.json" || true
: > "$out/dropped.txt"

if ! { npm update && scripts/ci/web.sh && scripts/ci/audit.sh npm; }; then
  echo "npm update: dropped, because typecheck, tests, build or npm audit failed" >> "$out/dropped.txt"
  cp "$out/before/package-lock.json" package-lock.json
  npm ci
fi

mkdir -p dist vendor/pdfium/current
if ! { cargo update && scripts/pdfium/fetch.sh && cargo check --workspace && scripts/ci/audit.sh cargo; }; then
  echo "cargo update: dropped, because cargo check or cargo audit failed" >> "$out/dropped.txt"
  cp "$out/before/Cargo.lock" Cargo.lock
fi

snapshot after
npm audit --omit=dev --json > "$out/after/npm-audit.json" || true
cargo audit --json > "$out/after/cargo-audit.json" || true
node scripts/ci/deps-summary.mjs "$out/before" "$out/after" "$out/dropped.txt" > "$out/pr-body.md"
