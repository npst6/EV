#!/usr/bin/env bash
set -euo pipefail

REPO="npst6/EV"
ARCHIVE="EV-linux-x86_64.tar.gz"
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

install -m 755 "$TMP_DIR/EV-linux/ev-ime-daemon" "$HOME/.local/bin/ev-ime-daemon"
if [ -f "$TMP_DIR/EV-linux/ibus-engine-ev" ]; then
    install -m 755 "$TMP_DIR/EV-linux/ibus-engine-ev" "$HOME/.local/bin/ibus-engine-ev"
fi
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

# Register systemd --user service for automatic startup after reboot (X11 & Wayland)
mkdir -p "$HOME/.config/systemd/user"
if [ -f "$TMP_DIR/EV-linux/ev-ime.service" ]; then
    install -m 644 "$TMP_DIR/EV-linux/ev-ime.service" "$HOME/.config/systemd/user/ev-ime.service"
else
    cat > "$HOME/.config/systemd/user/ev-ime.service" <<'EOF'
[Unit]
Description=EV Vietnamese Input Method Daemon (Offline Rust IME)
After=graphical-session.target

[Service]
Type=simple
ExecStart=%h/.local/bin/ev-ime-daemon
Restart=on-failure
RestartSec=2

[Install]
WantedBy=default.target
EOF
fi
if command -v systemctl >/dev/null 2>&1; then
    systemctl --user daemon-reload 2>/dev/null || true
    systemctl --user enable --now ev-ime.service 2>/dev/null || true
fi

echo ""
echo "Installed EV -> $HOME/.local/bin/ev-ime-daemon (XDG autostart + systemd --user enabled)."
