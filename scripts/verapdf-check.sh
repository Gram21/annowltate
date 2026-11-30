#!/usr/bin/env bash
# Manual PDF/A check. Converts the fixtures to PDF/A-2b and PDF/A-2u, then validates them with the pinned veraPDF.
# Run by hand only. Neither make ci nor the CI jobs call it. The pin is installed by scripts/conformance/install-verapdf.sh.
set -euo pipefail
cd "$(dirname "$0")/.."
verapdf=$(scripts/conformance/install-verapdf.sh)
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
PDFA_EXPORT_DIR="$out" cargo test -p annowltate-pdf --lib exports_fixture_conversions_for_verapdf -- --ignored --nocapture
files=("$out"/*.pdf)
[ -e "${files[0]}" ] || { echo "no PDF/A files were written" >&2; exit 1; }
status=0
for f in "${files[@]}"; do
  flavour=$(basename "$f" .pdf)
  flavour=${flavour##*-}
  result=$("$verapdf" --flavour "$flavour" --format text "$f" || true)
  echo "$result"
  case "$result" in PASS*) ;; *) status=1 ;; esac
done
exit $status
