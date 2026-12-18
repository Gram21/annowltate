#!/usr/bin/env bash
# Weekly dependency update. Keeps an update only when its checks pass.
# npm: versions at least 7 days old. Try every update including majors, then minor and patch only.
# cargo: same two tries. cargo has no age filter, so crates.io versions are taken as they are.
# Usage: deps.sh <output dir>. Writes manifest snapshots, audit JSON, pr-body.md and changed/ there.
# Needs npm-check-updates (via npx), cargo-edit, cargo-audit and cargo-deny.
set -euo pipefail
cd "$(dirname "$0")/../.."
out="$(mkdir -p "${1:?usage: $0 <output dir>}" && cd "$1" && pwd)"
NCU=npm-check-updates@23.1.1
COOLDOWN_DAYS=7
NPM_FILES=(package.json package-lock.json)
CARGO_FILES=(Cargo.lock Cargo.toml crates/*/Cargo.toml src-tauri/Cargo.toml)
cutoff="$(node -p "new Date(Date.now() - $COOLDOWN_DAYS * 864e5).toISOString()")"

snapshot() { mkdir -p "$out/$1" && cp package-lock.json Cargo.lock "$out/$1/"; }
restore() { tar -xf "$out/$1.tar" "${@:2}"; }

tar -cf "$out/npm.tar" "${NPM_FILES[@]}"
tar -cf "$out/cargo.tar" "${CARGO_FILES[@]}"
snapshot before
npm audit --omit=dev --json > "$out/before/npm-audit.json" || true
cargo audit --json > "$out/before/cargo-audit.json" || true
: > "$out/dropped.txt"
: > "$out/applied.txt"

npm_attempt() {
  restore npm "${NPM_FILES[@]}"
  npx --yes "$NCU" --cooldown "$COOLDOWN_DAYS" -u "$@" &&
    npm install --before "$cutoff" &&
    npm update --before "$cutoff" &&
    scripts/ci/web.sh &&
    scripts/ci/audit.sh npm
}

cargo_attempt() {
  restore cargo "${CARGO_FILES[@]}"
  mkdir -p dist vendor/pdfium/current
  { [ "$#" -eq 0 ] || cargo upgrade "$@"; } &&
    cargo update &&
    scripts/pdfium/fetch.sh &&
    scripts/ci/rust.sh &&
    cargo test --workspace &&
    scripts/ci/audit.sh cargo &&
    scripts/ci/arch.sh
}

if npm_attempt; then
  echo "npm: updated all dependencies, majors included." >> "$out/applied.txt"
elif npm_attempt --target minor; then
  echo "npm: updated minor and patch versions. At least one major update fails the checks." >> "$out/applied.txt"
else
  echo "npm update: dropped, because typecheck, tests, build or npm audit failed" >> "$out/dropped.txt"
  restore npm "${NPM_FILES[@]}"
  npm ci
fi

if cargo_attempt --incompatible; then
  echo "cargo: updated all dependencies, majors included." >> "$out/applied.txt"
elif cargo_attempt; then
  echo "cargo: updated within the version ranges. At least one major update fails the checks." >> "$out/applied.txt"
else
  echo "cargo update: dropped, because clippy, tests, cargo audit or the architecture check failed" >> "$out/dropped.txt"
  restore cargo "${CARGO_FILES[@]}"
fi

snapshot after
npm audit --omit=dev --json > "$out/after/npm-audit.json" || true
cargo audit --json > "$out/after/cargo-audit.json" || true
node scripts/ci/deps-summary.mjs "$out/before" "$out/after" "$out/dropped.txt" > "$out/pr-body.md"
{ echo; echo "## Update scope"; echo; sed 's/^/- /' "$out/applied.txt" "$out/dropped.txt"; } >> "$out/pr-body.md"

mkdir -p "$out/changed"
for f in "${NPM_FILES[@]}" "${CARGO_FILES[@]}"; do
  git diff --quiet -- "$f" || { mkdir -p "$out/changed/$(dirname "$f")" && cp "$f" "$out/changed/$f"; }
done
[ -z "$(find "$out/changed" -type f)" ] || cp "$out/pr-body.md" "$out/changed/pr-body.md"
