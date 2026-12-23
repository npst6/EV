#!/usr/bin/env bash
set -euo pipefail

REPO="npst6/EV"
ARCHIVE="EV-linux-x86_64.tar.gz"
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

echo "==> Downloading $ARCHIVE from GitHub Releases ($REPO)..."
curl -fsSL "https://github.com/${REPO}/releases/latest/download/${ARCHIVE}" -o "$TMP_DIR/$ARCHIVE"

tar -xzf "$TMP_DIR/$ARCHIVE" -C "$TMP_DIR"
mkdir -p "$HOME/.local/bin" "$HOME/.local/lib" "$HOME/.local/share/metainfo" \
         "$HOME/.local/share/applications" "$HOME/.config/autostart" \
         "$HOME/.local/share/icons/hicolor/256x256/apps"

install -m 755 "$TMP_DIR/EV-linux/ev-ime-daemon" "$HOME/.local/bin/ev-ime-daemon"
if [ -f "$TMP_DIR/EV-linux/ev-settings" ]; then
    install -m 755 "$TMP_DIR/EV-linux/ev-settings" "$HOME/.local/bin/ev-settings"
fi
if [ -f "$TMP_DIR/EV-linux/ev.png" ]; then
    install -m 644 "$TMP_DIR/EV-linux/ev.png" "$HOME/.local/share/icons/hicolor/256x256/apps/ev.png"
fi
install -m 644 "$TMP_DIR/EV-linux/libadapter_linux.so" "$HOME/.local/lib/libadapter_linux.so"
install -m 644 "$TMP_DIR/EV-linux/io.github.npst6.EV.metainfo.xml" "$HOME/.local/share/metainfo/io.github.npst6.EV.metainfo.xml"
if [ -f "$TMP_DIR/EV-linux/ev.desktop" ]; then
    install -m 644 "$TMP_DIR/EV-linux/ev.desktop" "$HOME/.local/share/applications/ev.desktop"
    install -m 644 "$TMP_DIR/EV-linux/ev.desktop" "$HOME/.config/autostart/ev.desktop"
fi

echo ""
echo "Installed EV -> $HOME/.local/bin/ev-ime-daemon (launcher & autostart registered)."
