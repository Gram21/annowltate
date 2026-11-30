#!/usr/bin/env bash
# Installs the veraPDF release pinned in scripts/conformance/verapdf.env into target/verapdf/<version>.
# Checks the zip against the pinned SHA-256 before it runs the installer. Installs the CLI only, unattended.
# Prints the path of the veraPDF binary on stdout. Other output goes to stderr.
# Usage: scripts/conformance/install-verapdf.sh
set -euo pipefail
cd "$(dirname "$0")/../.."
# shellcheck source=scripts/conformance/verapdf.env
. scripts/conformance/verapdf.env

root=$(pwd)
base="$root/target/verapdf"
dir="$base/$VERAPDF_VERSION"
bin="$dir/verapdf"
folder="verapdf-greenfield-$VERAPDF_VERSION"
zip="$base/cache/$folder-installer.zip"

fail() {
  echo "FAIL: $*" >&2
  exit 1
}
sha256_of() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | cut -d' ' -f1
  else
    shasum -a 256 "$1" | cut -d' ' -f1
  fi
}
installed_version() {
  [ -x "$bin" ] || return 1
  version=$("$bin" --version 2>/dev/null || true)
  case "$version" in
    "veraPDF $VERAPDF_VERSION"*) return 0 ;;
    *) return 1 ;;
  esac
}

if installed_version; then
  echo "$bin"
  exit 0
fi

command -v java >/dev/null 2>&1 || fail "java is not on PATH. veraPDF $VERAPDF_VERSION needs a Java runtime."
command -v unzip >/dev/null 2>&1 || fail "unzip is not on PATH"
command -v curl >/dev/null 2>&1 || fail "curl is not on PATH"

mkdir -p "$base/cache"
if [ ! -f "$zip" ] || [ "$(sha256_of "$zip")" != "$VERAPDF_SHA256" ]; then
  echo "downloading veraPDF $VERAPDF_VERSION from $VERAPDF_URL" >&2
  curl -fsSL -o "$zip.part" "$VERAPDF_URL"
  mv "$zip.part" "$zip"
fi
actual=$(sha256_of "$zip")
if [ "$actual" != "$VERAPDF_SHA256" ]; then
  rm -f "$zip"
  fail "SHA-256 of $zip is $actual, expected $VERAPDF_SHA256"
fi

work=$(mktemp -d "$base/work.XXXXXX")
trap 'rm -rf "$work"' EXIT
unzip -q "$zip" -d "$work"
installer="$work/$folder/verapdf-izpack-installer-$VERAPDF_VERSION.jar"
[ -f "$installer" ] || fail "installer jar not found in $zip"

xml="$work/auto-install.xml"
cat > "$xml" <<EOF
<AutomatedInstallation langpack="eng">
    <com.izforge.izpack.panels.htmlhello.HTMLHelloPanel id="welcome"/>
    <com.izforge.izpack.panels.target.TargetPanel id="install_dir">
        <installpath>$dir</installpath>
    </com.izforge.izpack.panels.target.TargetPanel>
    <com.izforge.izpack.panels.packs.PacksPanel id="sdk_pack_select">
        <pack index="0" name="veraPDF GUI" selected="false"/>
        <pack index="1" name="veraPDF CLI" selected="true"/>
        <pack index="2" name="veraPDF Documentation" selected="false"/>
        <pack index="3" name="veraPDF Sample Plugins" selected="false"/>
    </com.izforge.izpack.panels.packs.PacksPanel>
    <com.izforge.izpack.panels.install.InstallPanel id="install"/>
    <com.izforge.izpack.panels.finish.FinishPanel id="finish"/>
</AutomatedInstallation>
EOF

rm -rf "$dir"
(cd "$work/$folder" && java -jar "$installer" "$xml" >&2)
installed_version || fail "veraPDF $VERAPDF_VERSION was not installed at $bin"
echo "$bin"
