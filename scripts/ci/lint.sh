#!/usr/bin/env bash
# Lint workflows and shell scripts. Needs actionlint and shellcheck.
set -euo pipefail
cd "$(dirname "$0")/../.."
actionlint
shellcheck scripts/**/*.sh scripts/*/*.sh
