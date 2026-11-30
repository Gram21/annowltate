#!/usr/bin/env bash
# Build the Tesseract engine archive for this platform in vendor/tesseract/:
#   tesseract-<key>.tar.gz   bin/ and lib/ only (the app unpacks it into <data>/ocr/engine)
#   tesseract-<key>.version  engine version, read by scripts/ocr/make-manifest.mjs
# Language data is not part of the archive. The app downloads it, see src-tauri/ocr-components.json.
# Prerequisite: tesseract on PATH, installed by the release workflow (.github/workflows/release.yml):
#   macOS:   brew install tesseract dylibbundler   (dylibs rewritten to @executable_path/../lib)
#   Linux:   apt-get install tesseract-ocr=4.1.1-2.1build1 patchelf (shared libs copied from ldd, RUNPATH $ORIGIN)
#   Windows: choco install tesseract, run from Git Bash (tesseract.exe and its DLLs copied to bin/)
set -euo pipefail
cd "$(dirname "$0")/../.."
out=vendor/tesseract/current
case "$(uname -s)-$(uname -m)" in
  Darwin-arm64) key=macos-aarch64 ;;
  Darwin-x86_64) key=macos-x86_64 ;;
  Linux-x86_64) key=linux-x86_64 ;;
  Linux-aarch64) key=linux-aarch64 ;;
  MINGW*-x86_64 | MSYS*-x86_64 | CYGWIN*-x86_64) key=windows-x86_64 ;;
  *) echo "unsupported platform $(uname -s)-$(uname -m)" >&2; exit 1 ;;
esac
exe=tesseract
[ "$key" = windows-x86_64 ] && exe=tesseract.exe

rm -rf "$out" && mkdir -p "$out/bin" "$out/lib"

src="$(command -v tesseract || true)"
[ -n "$src" ] || { echo "tesseract not found on PATH" >&2; exit 1; }

case "$key" in
  macos-*)
    command -v dylibbundler >/dev/null || { echo "install dylibbundler (brew)" >&2; exit 1; }
    cp "$src" "$out/bin/tesseract"
    dylibbundler -od -b -x "$out/bin/tesseract" -d "$out/lib" -p @executable_path/../lib >/dev/null 2>&1
    ;;
  linux-*)
    cp "$src" "$out/bin/tesseract"
    ldd "$src" | awk '/=> \//{print $3}' | grep -Ev '/(libc|libm|libpthread|libdl|librt|libgcc_s|libstdc\+\+)\.so' \
      | xargs -I{} cp -L {} "$out/lib/"
    command -v patchelf >/dev/null || { echo "install patchelf (apt)" >&2; exit 1; }
    # shellcheck disable=SC2016
    patchelf --set-rpath '$ORIGIN/../lib' "$out/bin/tesseract"
    # shellcheck disable=SC2016
    for lib in "$out"/lib/*; do patchelf --set-rpath '$ORIGIN' "$lib"; done
    ;;
  *)
    cp "$src" "$out/bin/$exe"
    cp "$(dirname "$src")"/*.dll "$out/bin/"
    ;;
esac

"$out/bin/$exe" --version | head -1 | awk '{print $2}' > "vendor/tesseract/tesseract-$key.version"
tar -C "$out" -czf "vendor/tesseract/tesseract-$key.tar.gz" bin lib
echo "vendor/tesseract/tesseract-$key.tar.gz $(cat "vendor/tesseract/tesseract-$key.version")"
