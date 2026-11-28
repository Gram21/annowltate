#!/usr/bin/env bash
# Download the pinned pdfium binary for a target into vendor/pdfium/<platform>/ and verify SHA-256.
# Usage: scripts/pdfium/fetch.sh [platform]   (default: detect)
set -euo pipefail
cd "$(dirname "$0")/../.."
TAG=$(grep '^tag=' pdfium.lock | cut -d= -f2)
plat=${1:-}
if [ -z "$plat" ]; then
  case "$(uname -s)-$(uname -m)" in
    Darwin-arm64) plat=mac-arm64 ;;
    Darwin-x86_64) plat=mac-x64 ;;
    Linux-x86_64) plat=linux-x64 ;;
    Linux-aarch64) plat=linux-arm64 ;;
    MINGW*|MSYS*|CYGWIN*) plat=win-x64 ;;
    *) echo "unsupported platform" >&2; exit 1 ;;
  esac
fi
want=$(grep "^$plat=" pdfium.lock | cut -d= -f2 || true)
[ -n "$want" ] || { echo "no pin for $plat in pdfium.lock" >&2; exit 1; }
dest=vendor/pdfium/$plat
flatten() { rm -rf vendor/pdfium/current; mkdir -p vendor/pdfium/current; cp "$dest"/lib/* "$dest"/bin/* vendor/pdfium/current/ 2>/dev/null || true; }
if [ -f "$dest/.ok" ] && [ "$(cat "$dest/.ok")" = "$want" ]; then flatten; exit 0; fi
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
curl -fsSL "https://github.com/bblanchon/pdfium-binaries/releases/download/$TAG/pdfium-$plat.tgz" -o "$tmp/p.tgz"
got=$( (sha256sum "$tmp/p.tgz" 2>/dev/null || shasum -a 256 "$tmp/p.tgz") | cut -d' ' -f1)
[ "$got" = "$want" ] || { echo "SHA-256 mismatch for $plat: $got" >&2; exit 1; }
rm -rf "$dest"; mkdir -p "$dest"; tar -xzf "$tmp/p.tgz" -C "$dest"
echo "$want" > "$dest/.ok"
flatten
