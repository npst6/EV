#!/usr/bin/env bash
set -euo pipefail

REPO="npst6/VnKey"
ARCHIVE="VnKey-linux-x86_64.tar.gz"
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

echo "==> Downloading $ARCHIVE & SHA256SUMS.txt from GitHub Releases ($REPO)..."
curl --proto '=https' --tlsv1.2 -fsSL "https://github.com/${REPO}/releases/latest/download/${ARCHIVE}" -o "$TMP_DIR/$ARCHIVE"
curl --proto '=https' --tlsv1.2 -fsSL "https://github.com/${REPO}/releases/latest/download/SHA256SUMS.txt" -o "$TMP_DIR/SHA256SUMS.txt"

echo "==> Verifying SHA-256 checksum..."
EXPECTED_SHA="$(awk -v f="$ARCHIVE" '$2 == f || $2 == "*"f {print $1; exit}' "$TMP_DIR/SHA256SUMS.txt")"
ACTUAL_SHA="$(sha256sum "$TMP_DIR/$ARCHIVE" | awk '{print $1}')"
if [ -z "$EXPECTED_SHA" ] || [ "$EXPECTED_SHA" != "$ACTUAL_SHA" ]; then
    echo "ERROR: SHA-256 verification failed for $ARCHIVE (expected=$EXPECTED_SHA actual=$ACTUAL_SHA). Aborting safely." >&2
    exit 1
fi
echo "SHA-256 OK ($ACTUAL_SHA)"

tar -xzf "$TMP_DIR/$ARCHIVE" -C "$TMP_DIR"
mkdir -p "$HOME/.local/bin" "$HOME/.local/lib" "$HOME/.local/share/metainfo" \
         "$HOME/.local/share/applications" "$HOME/.config/autostart" \
         "$HOME/.local/share/icons/hicolor/256x256/apps"

install -m 755 "$TMP_DIR/VnKey-linux/ev-ime-daemon" "$HOME/.local/bin/ev-ime-daemon"
if [ -f "$TMP_DIR/VnKey-linux/ibus-engine-ev" ]; then
    install -m 755 "$TMP_DIR/VnKey-linux/ibus-engine-ev" "$HOME/.local/bin/ibus-engine-ev"
fi
if [ -f "$TMP_DIR/VnKey-linux/ev-settings" ]; then
    install -m 755 "$TMP_DIR/VnKey-linux/ev-settings" "$HOME/.local/bin/ev-settings"
fi
if [ -f "$TMP_DIR/VnKey-linux/ev.png" ]; then
    install -m 644 "$TMP_DIR/VnKey-linux/ev.png" "$HOME/.local/share/icons/hicolor/256x256/apps/ev.png"
fi
install -m 644 "$TMP_DIR/VnKey-linux/libadapter_linux.so" "$HOME/.local/lib/libadapter_linux.so"
install -m 644 "$TMP_DIR/VnKey-linux/io.github.npst6.EV.metainfo.xml" "$HOME/.local/share/metainfo/io.github.npst6.EV.metainfo.xml"
if [ -f "$TMP_DIR/VnKey-linux/ev.desktop" ]; then
    install -m 644 "$TMP_DIR/VnKey-linux/ev.desktop" "$HOME/.local/share/applications/ev.desktop"
    install -m 644 "$TMP_DIR/VnKey-linux/ev.desktop" "$HOME/.config/autostart/ev.desktop"
fi

if [ -f "$TMP_DIR/VnKey-linux/ev.xml" ]; then
    mkdir -p "$HOME/.local/share/ibus/component"
    sed "s|/usr/libexec/ibus-engine-ev|$HOME/.local/bin/ibus-engine-ev|g; s|/usr/share/icons/hicolor/256x256/apps/ev.png|$HOME/.local/share/icons/hicolor/256x256/apps/ev.png|g" \
        "$TMP_DIR/VnKey-linux/ev.xml" > "$HOME/.local/share/ibus/component/ev.xml"
fi

# Clean up any legacy stdin-EOF systemd service (ev-ime-daemon is spawned on demand by ibus-engine-ev)
if command -v systemctl >/dev/null 2>&1; then
    systemctl --user disable --now ev-ime.service 2>/dev/null || true
fi
rm -f "$HOME/.config/systemd/user/ev-ime.service" 2>/dev/null || true

if command -v ibus >/dev/null 2>&1; then
    ibus write-cache 2>/dev/null || true
    ibus restart 2>/dev/null || true
fi
# Auto-activate `ev-telex` input source on GNOME desktops so user needs zero manual Settings clicks
if command -v gsettings >/dev/null 2>&1; then
    CUR_SOURCES="$(gsettings get org.gnome.desktop.input-sources sources 2>/dev/null || true)"
    if [ -n "$CUR_SOURCES" ] && ! echo "$CUR_SOURCES" | grep -q "ev-telex"; then
        NEW_SOURCES="$(echo "$CUR_SOURCES" | sed "s/]$/, ('ibus', 'ev-telex')]/")"
        gsettings set org.gnome.desktop.input-sources sources "$NEW_SOURCES" 2>/dev/null || true
    fi
fi

echo ""
echo "Installed EV -> $HOME/.local/bin/ev-ime-daemon + ibus-engine-ev (IBus component registered)."
