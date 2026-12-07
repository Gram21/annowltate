#!/usr/bin/env bash
# Install the system libraries Tauri needs on Debian or Ubuntu. Usage: linux-deps.sh [extra apt packages...]
set -euo pipefail
SUDO=""; [ "$(id -u)" -ne 0 ] && SUDO="sudo"
$SUDO apt-get update
$SUDO apt-get install -y --no-install-recommends libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev libssl-dev "$@"
