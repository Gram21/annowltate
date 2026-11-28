#!/usr/bin/env bash
# Rebuild the C4 docs and fail if they differ from the committed copy.
set -euo pipefail
cd "$(dirname "$0")/../.."
node scripts/arch/c4.mjs
git diff --exit-code -- docs/architecture
