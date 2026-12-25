#!/usr/bin/env bash
set -euo pipefail

REPO="npst6/EnVi"
DMG_NAME="EnVi-macos-arm64.dmg"
echo "==> Detected macOS $(uname -m) (Universal EnVi.app binary supports both Apple Silicon & Intel)"
LOCK_DIR="/tmp/envi-update-$(id -u).lock"
if ! mkdir "$LOCK_DIR" 2>/dev/null; then
    echo "EnVi installer is already running — skipping duplicate invocation." >&2
    exit 0
fi
TMP_DIR="$(mktemp -d)"
MOUNT_POINT="$TMP_DIR/mnt"
INSTALL_OK=0
cleanup() {
    # Nếu bị ngắt giữa chừng khi đang thay /Applications/EnVi.app, tự động khôi phục bản cũ.
    if [ "$INSTALL_OK" -ne 1 ] && [ ! -d "/Applications/EnVi.app" ] && [ -d "/Applications/EnVi.app.prev" ]; then
        mv "/Applications/EnVi.app.prev" "/Applications/EnVi.app" 2>/dev/null || true
    fi
    hdiutil detach "$MOUNT_POINT" -quiet 2>/dev/null || true
    rm -rf "$TMP_DIR" "$LOCK_DIR"
}
trap cleanup EXIT

# App gọi kèm đường dẫn DMG đã kiểm chữ ký thì không tải lại.
if [ -n "${1:-}" ]; then
    cp "$1" "$TMP_DIR/$DMG_NAME"
else
    echo "==> Downloading $DMG_NAME & SHA256SUMS.txt from GitHub Releases ($REPO)..."
    curl --proto '=https' --tlsv1.2 -fsSL "https://github.com/${REPO}/releases/latest/download/${DMG_NAME}" -o "$TMP_DIR/$DMG_NAME"
    curl --proto '=https' --tlsv1.2 -fsSL "https://github.com/${REPO}/releases/latest/download/SHA256SUMS.txt" -o "$TMP_DIR/SHA256SUMS.txt"

    echo "==> Verifying SHA-256 checksum..."
    EXPECTED_SHA="$(awk -v f="$DMG_NAME" '$2 == f || $2 == "*"f {print $1; exit}' "$TMP_DIR/SHA256SUMS.txt")"
    ACTUAL_SHA="$(shasum -a 256 "$TMP_DIR/$DMG_NAME" | awk '{print $1}')"
    if [ -z "$EXPECTED_SHA" ] || [ "$EXPECTED_SHA" != "$ACTUAL_SHA" ]; then
        echo "ERROR: SHA-256 verification failed for $DMG_NAME (expected=$EXPECTED_SHA actual=$ACTUAL_SHA). Aborting safely." >&2
        exit 1
    fi
    echo "SHA-256 OK ($ACTUAL_SHA)"
fi

echo "==> Mounting $DMG_NAME..."
mkdir -p "$MOUNT_POINT"
hdiutil attach "$TMP_DIR/$DMG_NAME" -mountpoint "$MOUNT_POINT" -nobrowse -quiet

echo "==> Installing EnVi.app to /Applications/EnVi.app (with automatic rollback guard)..."
pkill -x EV 2>/dev/null || true
pkill -x EnVi 2>/dev/null || true
pkill -x VnKey 2>/dev/null || true
rm -rf "/Applications/EV.app" "/Applications/EnVi.app.prev"
if [ -d "/Applications/EnVi.app" ]; then
    mv "/Applications/EnVi.app" "/Applications/EnVi.app.prev"
fi
if ! cp -R "$MOUNT_POINT/EnVi.app" "/Applications/EnVi.app" || ! codesign --verify --deep --strict "/Applications/EnVi.app" 2>/dev/null; then
    echo "WARN: New EnVi.app failed verification — rolling back to previous version..." >&2
    rm -rf "/Applications/EnVi.app"
    if [ -d "/Applications/EnVi.app.prev" ]; then
        mv "/Applications/EnVi.app.prev" "/Applications/EnVi.app"
    fi
    open -g "/Applications/EnVi.app" 2>/dev/null || true
    exit 1
fi
rm -rf "/Applications/EnVi.app.prev"
INSTALL_OK=1
# Tên cũ VnKey (đổi 24/12): chỉ gỡ sau khi bản EnVi đã cài và qua kiểm chữ ký.
rm -rf "/Applications/VnKey.app"
rm -f "$HOME/Library/LaunchAgents/io.github.npst6.VnKey.plist"
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "/Applications/EnVi.app" 2>/dev/null || true
mdimport "/Applications/EnVi.app" 2>/dev/null || true

echo "==> Registering LaunchAgent for automatic startup after reboot..."
PLIST_DIR="$HOME/Library/LaunchAgents"
PLIST_PATH="$PLIST_DIR/io.github.npst6.EnVi.plist"
mkdir -p "$PLIST_DIR"
rm -f "$PLIST_DIR/io.github.npst6.ev.plist" 2>/dev/null || true
cat > "$PLIST_PATH" <<'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>io.github.npst6.EnVi</string>
    <key>ProgramArguments</key>
    <array>
        <string>/Applications/EnVi.app/Contents/MacOS/EnVi</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>KeepAlive</key>
    <dict>
        <key>SuccessfulExit</key>
        <false/>
    </dict>
</dict>
</plist>
EOF
launchctl bootout "gui/$(id -u)" "$PLIST_PATH" 2>/dev/null || true
launchctl bootstrap "gui/$(id -u)" "$PLIST_PATH" 2>/dev/null || launchctl load "$PLIST_PATH" 2>/dev/null || true

echo "==> Launching EnVi.app quietly in the menu bar (look for 'V' in your top-right menu bar)..."
# Mở ngay sau khi thay tệp có lúc bị macOS từ chối (lỗi -600, gặp 25/12): thử lại, không để máy mất bộ gõ.
for _ in 1 2 3 4 5 6 7 8 9 10; do
    sleep 1
    pgrep -u "$(id -u)" -x EnVi >/dev/null 2>&1 && break
    open -g "/Applications/EnVi.app" 2>/dev/null || true
done

echo ""
echo "Installed & launched /Applications/EnVi.app (auto-start after reboot enabled)."
echo "Toggle Vietnamese/English: Ctrl+Shift (keep Apple keyboard on ABC)."
