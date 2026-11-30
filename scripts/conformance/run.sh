#!/usr/bin/env bash
# Conformance checks for the files that the app writes.
# Writes the save-path outputs with crates/pdf/tests/conformance_outputs.rs, then runs:
#   qpdf --check on every output (REQ-NFR-90)
#   mutool info on every output (REQ-NFR-240)
#   pdftoppm render of page 1 of every output (REQ-NFR-240)
#   veraPDF on every pdfa-*.pdf output, flavour from the file name (REQ-NFR-90, REQ-PDA-20)
# veraPDF comes from the pin in scripts/conformance/verapdf.env, installed by install-verapdf.sh.
# A missing tool is skipped with a message. With CI=true, a missing tool or failed veraPDF install fails the run.
# Usage: scripts/conformance/run.sh [output-dir]   (default target/conformance)
set -euo pipefail
cd "$(dirname "$0")/../.."

out="${1:-target/conformance}"
mkdir -p "$out"
out=$(cd "$out" && pwd)
rm -f "$out"/*.pdf
CONFORMANCE_OUT_DIR="$out" cargo test -p annowltate-pdf --test conformance_outputs -- --ignored

files=("$out"/*.pdf)
if [ ! -e "${files[0]}" ]; then
  echo "FAIL: no output files in $out" >&2
  exit 1
fi

status=0
fail() {
  echo "FAIL: $*" >&2
  status=1
}
have() {
  if command -v "$1" >/dev/null 2>&1; then
    return 0
  fi
  if [ "${CI:-}" = true ]; then
    fail "$1 is not on PATH"
  else
    echo "SKIP: $1 is not on PATH, $2 not run" >&2
  fi
  return 1
}

if have qpdf "qpdf --check"; then
  for f in "${files[@]}"; do
    rc=0
    qpdf --check "$f" >/dev/null || rc=$?
    case "$rc" in
      0) echo "PASS qpdf --check $(basename "$f")" ;;
      3) echo "PASS qpdf --check $(basename "$f") (warnings only)" ;;
      *) fail "qpdf --check $(basename "$f") exit $rc" ;;
    esac
  done
fi

if have mutool "mutool info"; then
  for f in "${files[@]}"; do
    if mutool info "$f" >/dev/null; then
      echo "PASS mutool info $(basename "$f")"
    else
      fail "mutool info $(basename "$f")"
    fi
  done
fi

if have pdftoppm "pdftoppm render"; then
  render=$(mktemp -d)
  trap 'rm -rf "$render"' EXIT
  for f in "${files[@]}"; do
    name=$(basename "$f" .pdf)
    if pdftoppm -r 96 -f 1 -l 1 -singlefile -png "$f" "$render/$name" && [ -s "$render/$name.png" ]; then
      echo "PASS pdftoppm $(basename "$f")"
    else
      fail "pdftoppm $(basename "$f")"
    fi
  done
fi

if verapdf_bin=$(scripts/conformance/install-verapdf.sh); then
  pdfa=("$out"/pdfa-*.pdf)
  if [ ! -e "${pdfa[0]}" ]; then
    fail "no pdfa-*.pdf output for veraPDF"
  fi
  for f in "${pdfa[@]}"; do
    [ -e "$f" ] || continue
    flavour=$(basename "$f" .pdf)
    flavour=${flavour##*-}
    result=$("$verapdf_bin" --flavour "$flavour" --format text "$f" || true)
    case "$result" in
      PASS*) echo "$result" ;;
      *) echo "$result" >&2; fail "veraPDF $(basename "$f")" ;;
    esac
  done
elif [ "${CI:-}" = true ]; then
  fail "veraPDF is not installed"
else
  echo "SKIP: veraPDF is not installed, veraPDF not run" >&2
fi

if [ "$status" -eq 0 ]; then
  echo "conformance: all run checks passed"
fi
exit "$status"
