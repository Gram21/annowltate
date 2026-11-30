#!/usr/bin/env bash
# Rebuild the architecture diagrams and fail if they differ from the committed copy.
set -euo pipefail
cd "$(dirname "$0")/../.."
npm ci
node scripts/arch/c4.mjs
git diff --exit-code -- docs/architecture
