#!/usr/bin/env bash
# Build a self-contained Tesseract tree in vendor/tesseract/current (bin/, lib/, tessdata/).
# Layout matches src-tauri/src/main.rs: bin/tesseract (bin/tesseract.exe on Windows), lib/, tessdata/.
# Prerequisite: tesseract on PATH, installed by the release workflow (.github/workflows/release.yml):
#   macOS:   brew install tesseract dylibbundler   (dylibs rewritten to @executable_path/../lib)
#   Linux:   apt-get install tesseract-ocr=4.1.1-2.1build1 patchelf (shared libs copied from ldd, RUNPATH $ORIGIN)
#   Windows: choco install tesseract, run from Git Bash (tesseract.exe and its DLLs copied)
# Traineddata: TESSERACT_LANGS (default "eng deu") from tessdata_fast at the commit in tessdata.lock.
#   Each file must match its SHA-256 in tessdata.lock.
#   --verify: check vendor/tesseract/current/tessdata without download or rebuild.
#   Add a language: shasum -a 256 <file>, then add "<lang>=<hash>" to tessdata.lock.
set -euo pipefail
cd "$(dirname "$0")/../.."
out=vendor/tesseract/current
langs="${TESSERACT_LANGS:-eng deu}"
pin() { grep "^$1=" tessdata.lock | cut -d= -f2 || true; }
sha() { (sha256sum "$1" 2>/dev/null || shasum -a 256 "$1") | cut -d' ' -f1; }

if [ "${1:-}" = --verify ]; then
  for l in $langs; do
    f="$out/tessdata/$l.traineddata"
    [ -f "$f" ] || { echo "missing $f" >&2; exit 1; }
    [ "$(sha "$f")" = "$(pin "$l")" ] || { echo "SHA-256 mismatch for $l" >&2; exit 1; }
  done
  exit 0
fi

rm -rf "$out" && mkdir -p "$out/bin" "$out/lib" "$out/tessdata"

exe="$(command -v tesseract || true)"
[ -n "$exe" ] || { echo "tesseract not found on PATH" >&2; exit 1; }

case "$(uname -s)" in
  Darwin)
    command -v dylibbundler >/dev/null || { echo "install dylibbundler (brew)" >&2; exit 1; }
    cp "$exe" "$out/bin/tesseract"
    dylibbundler -od -b -x "$out/bin/tesseract" -d "$out/lib" -p @executable_path/../lib >/dev/null 2>&1
    ;;
  Linux)
    cp "$exe" "$out/bin/tesseract"
    ldd "$exe" | awk '/=> \//{print $3}' | grep -Ev '/(libc|libm|libpthread|libdl|librt|libgcc_s|libstdc\+\+)\.so' \
      | xargs -I{} cp -L {} "$out/lib/"
    command -v patchelf >/dev/null || { echo "install patchelf (apt)" >&2; exit 1; }
    # shellcheck disable=SC2016
    patchelf --set-rpath '$ORIGIN/../lib' "$out/bin/tesseract"
    # shellcheck disable=SC2016
    for lib in "$out"/lib/*; do patchelf --set-rpath '$ORIGIN' "$lib"; done
    ;;
  *)
    cp "$exe" "$out/bin/tesseract.exe"
    cp "$(dirname "$exe")"/*.dll "$out/bin/"
    ;;
esac

commit=$(pin commit)
for l in $langs; do
  want=$(pin "$l")
  [ -n "$want" ] || { echo "no pin for $l in tessdata.lock" >&2; exit 1; }
  dest="$out/tessdata/$l.traineddata"
  curl -fsSL -o "$dest" "https://github.com/tesseract-ocr/tessdata_fast/raw/$commit/$l.traineddata"
  [ "$(sha "$dest")" = "$want" ] || { echo "SHA-256 mismatch for $l" >&2; exit 1; }
done
"$out/bin/tesseract" --version | head -1
