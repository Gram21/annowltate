#!/usr/bin/env bash
# Frontend checks: install, typecheck, unit tests, build.
set -euo pipefail
cd "$(dirname "$0")/../.."
npm ci
npm run typecheck
npm test
npm run build
