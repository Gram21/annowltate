#!/usr/bin/env bash
# Build a self-contained Tesseract tree in vendor/tesseract/current (bin/, lib/, tessdata/).
# Needs an installed tesseract: brew (macOS, plus dylibbundler), apt (Linux), choco/scoop (Windows).
set -euo pipefail
cd "$(dirname "$0")/../.."
out=vendor/tesseract/current
langs="${TESSERACT_LANGS:-eng deu}"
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
    command -v patchelf >/dev/null && patchelf --set-rpath '$ORIGIN/../lib' "$out/bin/tesseract"
    ;;
  *)
    d="$(dirname "$exe")"
    cp "$d"/*.exe "$d"/*.dll "$out/bin/"
    ;;
esac

for l in $langs; do
  curl -fsSL -o "$out/tessdata/$l.traineddata" \
    "https://github.com/tesseract-ocr/tessdata_fast/raw/main/$l.traineddata"
done
"$out/bin/tesseract" --version | head -1
