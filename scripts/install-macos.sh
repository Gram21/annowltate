#!/bin/sh
# Install or update annowltate on macOS from the GitHub release. REQ-PLT-42.
#
#   curl -fsSL https://raw.githubusercontent.com/Gram21/annowltate/main/scripts/install-macos.sh | sh
#
# Files that curl downloads carry no quarantine flag, so macOS opens the app
# without the Gatekeeper "Open Anyway" steps that a browser download needs.
#
# Environment variables:
#   ANNOWLTATE_VERSION      version to install, for example 0.7.2 (default: latest release)
#   ANNOWLTATE_INSTALL_DIR  target folder (default: /Applications, else ~/Applications)
#   ANNOWLTATE_DOWNLOAD_URL folder URL with the .dmg and SHA256SUMS.txt (default: the GitHub
#                           release of ANNOWLTATE_VERSION; the tests use a file:// URL)

set -eu

REPO="Gram21/annowltate"
APP="annowltate.app"

say() { printf '%s\n' "$*"; }
die() { printf 'Error: %s\n' "$*" >&2; exit 1; }

main() {
  [ "$(uname -s)" = Darwin ] || die "this script is for macOS. See https://github.com/$REPO#download-and-install"

  major=$(sw_vers -productVersion | cut -d. -f1)
  [ "$major" -ge 12 ] || die "annowltate needs macOS 12 or later (this Mac runs $(sw_vers -productVersion))."
  # Under Rosetta, uname -m reports x86_64 on Apple Silicon. Ask the hardware instead.
  [ "$(sysctl -n hw.optional.arm64 2>/dev/null || echo 0)" = 1 ] || die "the release has no Intel build."

  version=${ANNOWLTATE_VERSION:-}
  if [ -z "$version" ]; then
    # The /releases/latest page redirects to /releases/tag/v<version>. This
    # avoids the API rate limit.
    url=$(curl -fsSLI -o /dev/null -w '%{url_effective}' "https://github.com/$REPO/releases/latest") \
      || die "could not reach GitHub."
    version=${url##*/v}
    case "$version" in
      '' | */* | *[!0-9A-Za-z.-]*) die "could not find the latest release (got $url)." ;;
    esac
  fi
  version=${version#v}

  if [ -n "${ANNOWLTATE_INSTALL_DIR:-}" ]; then
    dest=$ANNOWLTATE_INSTALL_DIR
  elif [ -w /Applications ]; then
    dest=/Applications
  else
    dest="$HOME/Applications"
  fi
  mkdir -p "$dest"
  # Absolute path without symlinks, as in the process list below.
  dest=$(cd "$dest" && pwd -P)
  new="$dest/.$APP.new"
  old="$dest/.$APP.old"
  if [ -d "$(brew --prefix 2>/dev/null)/Caskroom/annowltate" ]; then
    say "Note: Homebrew installed annowltate on this Mac. 'brew upgrade --cask --greedy annowltate' keeps Homebrew's records right."
  fi

  dmg="annowltate_${version}_aarch64.dmg"
  base=${ANNOWLTATE_DOWNLOAD_URL:-"https://github.com/$REPO/releases/download/v$version"}

  tmp=$(mktemp -d -t annowltate-install)
  mnt="$tmp/mnt"
  trap 'hdiutil detach -quiet "$mnt" 2>/dev/null || true; rm -rf "$tmp" "$new"' EXIT INT TERM

  say "Downloading annowltate $version..."
  curl -fL --progress-bar -o "$tmp/$dmg" "$base/$dmg" || die "download of $base/$dmg failed."
  curl -fsSL -o "$tmp/SHA256SUMS.txt" "$base/SHA256SUMS.txt" || die "download of SHA256SUMS.txt failed."

  say "Checking the checksum..."
  expected=$(awk -v f="$dmg" '$2 == f || $2 == "*" f { print $1 }' "$tmp/SHA256SUMS.txt")
  [ -n "$expected" ] || die "$dmg is not listed in SHA256SUMS.txt."
  actual=$(shasum -a 256 "$tmp/$dmg" | awk '{ print $1 }')
  [ "$expected" = "$actual" ] || die "checksum mismatch for $dmg (expected $expected, got $actual)."

  # Literal match on the executable path. pgrep -f would read $dest as a regex.
  # shellcheck disable=SC2009
  if ps -axo comm= | grep -qF "$dest/$APP/Contents/MacOS/"; then
    die "annowltate is running. Quit it and run the script again."
  fi

  say "Installing to $dest/$APP..."
  mkdir "$mnt"
  # hdiutil sometimes fails with "Resource busy" right after a download. Retry.
  attached=
  for _ in 1 2 3; do
    if hdiutil attach -quiet -nobrowse -readonly -mountpoint "$mnt" "$tmp/$dmg"; then attached=1; break; fi
    sleep 2
  done
  [ -n "$attached" ] || die "could not open $dmg."
  [ -d "$mnt/$APP" ] || die "$APP not found in $dmg."
  # Copy next to the target first, then swap, so a failed copy or a failed
  # removal keeps the old app.
  rm -rf "$new" "$old"
  ditto "$mnt/$APP" "$new"
  if [ -e "$dest/$APP" ]; then
    mv "$dest/$APP" "$old" || die "could not move the installed $dest/$APP aside."
  fi
  if ! mv "$new" "$dest/$APP"; then
    [ -e "$old" ] && mv "$old" "$dest/$APP"
    die "could not install $dest/$APP."
  fi
  rm -rf "$old" || say "Warning: could not remove $old. Delete it by hand."
  # curl sets no quarantine flag. This only clears one left over from an
  # earlier browser download of the same app.
  xattr -dr com.apple.quarantine "$dest/$APP" 2>/dev/null || true

  say "Done. annowltate $version is installed in $dest."
  say "Start it from Launchpad or Spotlight, or run: open \"$dest/$APP\""
}

# Everything runs inside main, so a download cut off half way runs nothing.
main "$@"
