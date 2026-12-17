#!/bin/sh
set -eu

REPO="ryanistr/kanata-vx9s-driver"
ASSET="Kanata-Linux-x64.tar.gz"
VERSION="${KANATA_VERSION:-latest}"

die() { printf 'Kanata installer: %s\n' "$*" >&2; exit 1; }
say() { printf '%s\n' "$*"; }

[ "$(uname -s)" = "Linux" ] || die "this installer supports Linux only"
[ "$(uname -m)" = "x86_64" ] || die "this installer supports x86_64 only"

tmp=""
cleanup() {
    if [ -n "$tmp" ]; then rm -rf "$tmp"; fi
}
trap cleanup EXIT INT TERM

script_dir=$(CDPATH= cd -- "$(dirname -- "$0")" 2>/dev/null && pwd || pwd)
if [ -f "$script_dir/kanata" ] && [ -f "$script_dir/kanata.desktop" ] \
    && [ -f "$script_dir/kanata.png" ] && [ -f "$script_dir/99-kanata.rules" ]; then
    src="$script_dir"
elif [ -f "./kanata" ] && [ -f "./kanata.desktop" ] \
    && [ -f "./kanata.png" ] && [ -f "./99-kanata.rules" ]; then
    src="$(pwd)"
else
    command -v curl >/dev/null 2>&1 || die "curl is required for the online installer"
    command -v tar >/dev/null 2>&1 || die "tar is required for the online installer"
    tmp=$(mktemp -d)
    if [ "$VERSION" = "latest" ]; then
        base="https://github.com/$REPO/releases/latest/download"
    else
        base="https://github.com/$REPO/releases/download/$VERSION"
    fi
    say "Downloading $ASSET..."
    curl -fsSL --retry 3 -o "$tmp/$ASSET" "$base/$ASSET" || die "could not download $ASSET"
    curl -fsSL --retry 3 -o "$tmp/$ASSET.sha256" "$base/$ASSET.sha256" \
        || die "could not download checksum"
    (cd "$tmp" && sha256sum -c "$ASSET.sha256") || die "checksum verification failed"
    tar -xzf "$tmp/$ASSET" -C "$tmp"
    src="$tmp"
fi

if [ "$(id -u)" -eq 0 ]; then
    SUDO=""
elif command -v sudo >/dev/null 2>&1; then
    SUDO="sudo"
else
    die "sudo is required to install Kanata and the udev rule"
fi

$SUDO install -Dm755 "$src/kanata" /usr/local/bin/kanata
$SUDO install -Dm644 "$src/kanata.png" /usr/local/share/icons/hicolor/256x256/apps/kanata.png
$SUDO install -Dm644 "$src/kanata.desktop" /usr/local/share/applications/kanata.desktop
$SUDO install -Dm644 "$src/99-kanata.rules" /etc/udev/rules.d/99-kanata.rules

if command -v udevadm >/dev/null 2>&1; then
    $SUDO udevadm control --reload-rules >/dev/null 2>&1 || true
    $SUDO udevadm trigger >/dev/null 2>&1 || true
fi
if command -v update-desktop-database >/dev/null 2>&1; then
    $SUDO update-desktop-database /usr/local/share/applications >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    $SUDO gtk-update-icon-cache -q /usr/local/share/icons/hicolor >/dev/null 2>&1 || true
fi

say ""
say 'Kanata installed. Reconnect the VX9S mouse, then launch "Kanata" from your app launcher or taskbar.'
