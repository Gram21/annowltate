#!/usr/bin/env bash
# Optional PDF/A check. Converts the fixtures to PDF/A-2b and PDF/A-2u, then validates them with veraPDF.
# Skips when verapdf is not on PATH. Called by scripts/ci/web.sh, so make ci and CI skip it unless verapdf is installed.
set -euo pipefail
cd "$(dirname "$0")/.."
command -v verapdf >/dev/null || { echo "verapdf not on PATH, skipping PDF/A validation" >&2; exit 0; }
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
PDFA_EXPORT_DIR="$out" cargo test -p annowltate-pdf --lib exports_fixture_conversions_for_verapdf -- --ignored --nocapture
files=("$out"/*.pdf)
[ -e "${files[0]}" ] || { echo "no PDF/A files were written" >&2; exit 1; }
status=0
for f in "${files[@]}"; do
  flavour=$(basename "$f" .pdf)
  flavour=${flavour##*-}
  result=$(verapdf --flavour "$flavour" --format text "$f" || true)
  echo "$result"
  case "$result" in PASS*) ;; *) status=1 ;; esac
done
exit $status
