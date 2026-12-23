#!/usr/bin/env bash
# Install the system libraries Tauri needs on Debian or Ubuntu. Usage: linux-deps.sh [extra apt packages...]
# APT_CACHE_DIR (absolute path, optional): keep the downloaded .deb files there, so CI can cache them.
set -euo pipefail
SUDO=""; [ "$(id -u)" -ne 0 ] && SUDO="sudo"
opts=()
if [ -n "${APT_CACHE_DIR:-}" ]; then
  mkdir -p "$APT_CACHE_DIR/partial"
  opts=(-o "Dir::Cache::Archives=$APT_CACHE_DIR" -o APT::Keep-Downloaded-Packages=true)
fi
$SUDO apt-get update
$SUDO apt-get "${opts[@]}" install -y --no-install-recommends libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev libssl-dev "$@"
# apt leaves root-only entries that the cache step cannot read.
if [ -n "${APT_CACHE_DIR:-}" ]; then $SUDO rm -rf "$APT_CACHE_DIR/partial" "$APT_CACHE_DIR/lock"; fi
