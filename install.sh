#!/bin/sh
# Installs the latest apivo on macOS and Linux:
#   curl -fsSL https://ntbang0901.github.io/apivo/install.sh | sh
#
# macOS: apivo.app in /Applications, or in ~/Applications when you cannot write there.
# Debian and Ubuntu: the .deb package, through apt.
# Other Linux distributions: the AppImage in ~/.local/bin, with a menu entry.
set -eu

SITE=https://ntbang0901.github.io/apivo
FILES=https://github.com/ntbang0901/apivo/releases/download

say() { printf '%s\n' "$*"; }
fail() { printf 'apivo was not installed: %s\n' "$*" >&2; exit 1; }

fetch() { curl -fsSL --proto '=https' --tlsv1.2 --retry 2 "$@"; }

# Downloads the file of the latest release whose name ends with $1, and checks it against the published checksum.
download() {
  manifest=$(fetch "$SITE/updates/latest.json") || fail "could not read the latest version from $SITE"
  url=$(printf '%s\n' "$manifest" | grep -o "\"$FILES/[^\"]*$1\"" | head -n 1 | tr -d '"')
  [ -n "$url" ] || fail "the latest release has no file for this system"
  name=${url##*/}
  version=$(printf '%s' "$name" | cut -d _ -f 2)
  say "Downloading apivo $version"
  curl -fL --progress-bar --proto '=https' --tlsv1.2 --retry 2 -o "$tmp/$name" "$url" || fail "could not download $url"
  want=$(fetch "${url%/*}/SHA256SUMS.txt" | awk -v name="$name" '$2 == name { print $1 }')
  if command -v sha256sum >/dev/null; then got=$(sha256sum "$tmp/$name"); else got=$(shasum -a 256 "$tmp/$name"); fi
  [ -n "$want" ] && [ "$want" = "${got%% *}" ] || fail "the download does not match its checksum"
}

install_macos() {
  major=$(sw_vers -productVersion | cut -d . -f 1)
  [ "$major" -ge 14 ] || fail "it needs macOS 14 or later"
  # A shell running under Rosetta reports an Intel processor.
  if [ "$(sysctl -n hw.optional.arm64 2>/dev/null || true)" = 1 ]; then arch=aarch64; else arch=x64; fi
  if [ -w /Applications ]; then folder=/Applications; else folder=$HOME/Applications; fi
  app=$folder/apivo.app
  if pgrep -f "^$app/Contents/MacOS/" >/dev/null; then fail "it is open. Quit apivo, then run this again"; fi

  download "_$arch.app.tar.gz"
  mkdir "$tmp/new"
  tar -xzf "$tmp/$name" -C "$tmp/new"
  codesign --verify --deep --strict "$tmp/new/apivo.app" || fail "the app inside the download is damaged"
  mkdir -p "$folder"
  if [ -e "$app" ]; then mv "$app" "$tmp/old.app" || fail "could not replace $app"; fi
  if ! mv "$tmp/new/apivo.app" "$app"; then
    if [ -e "$tmp/old.app" ]; then mv "$tmp/old.app" "$app"; fi
    fail "could not write to $folder"
  fi
  say "Installed apivo $version in $folder. Open it from Launchpad or Spotlight."
}

install_deb() {
  download "_amd64.deb"
  # apt reads the package as its own user.
  chmod 755 "$tmp"
  if [ "$(id -u)" = 0 ]; then sudo=; else
    command -v sudo >/dev/null || fail "installing a package needs root, and sudo was not found"
    say "Installing the package needs your password."
    sudo=sudo
  fi
  # Old package lists point at library versions the mirrors have removed. One broken source must not stop the install.
  $sudo apt-get update -q || true
  $sudo apt-get install -y "$tmp/$name" || fail "apt could not install the package"
  say "Installed apivo $version. Open it from your applications menu."
}

install_appimage() {
  download "_amd64.AppImage"
  bin=$HOME/.local/bin
  data=${XDG_DATA_HOME:-$HOME/.local/share}
  mkdir -p "$bin" "$data/applications" "$data/icons/hicolor/scalable/apps"
  chmod +x "$tmp/$name"
  # A running copy keeps the old file, so replacing it is safe.
  mv -f "$tmp/$name" "$bin/apivo.AppImage"
  fetch -o "$data/icons/hicolor/scalable/apps/apivo.svg" "$SITE/icon.svg" || true
  cat > "$data/applications/apivo.desktop" <<ENTRY
[Desktop Entry]
Type=Application
Name=apivo
Comment=API client for HTTP, gRPC and WebSocket
Exec="$bin/apivo.AppImage"
Icon=apivo
Categories=Development;
Terminal=false
ENTRY
  say "Installed apivo $version in $bin. Open it from your applications menu, or run $bin/apivo.AppImage"
}

main() {
  command -v curl >/dev/null || fail "curl was not found"
  tmp=$(mktemp -d)
  trap 'rm -rf "$tmp"' EXIT
  trap 'exit 1' INT TERM
  case $(uname -s) in
    Darwin) install_macos ;;
    Linux)
      [ "$(uname -m)" = x86_64 ] || fail "it needs a 64-bit Intel or AMD processor on Linux"
      if command -v apt-get >/dev/null; then install_deb; else install_appimage; fi ;;
    *) fail "this script supports macOS and Linux. See $SITE/#download" ;;
  esac
}

# Called on the last line, so a download that stops halfway runs nothing.
main
