#!/usr/bin/env bash
set -euo pipefail

REPO="npst6/VnKey"
DMG_NAME="VnKey-macos-arm64.dmg"
echo "==> Detected macOS $(uname -m) (Universal VnKey.app binary supports both Apple Silicon & Intel)"
LOCK_DIR="/tmp/vnkey-update.lock"
if ! mkdir "$LOCK_DIR" 2>/dev/null; then
    echo "VnKey installer is already running — skipping duplicate invocation." >&2
    exit 0
fi
TMP_DIR="$(mktemp -d)"
MOUNT_POINT="$TMP_DIR/mnt"
trap 'hdiutil detach "$MOUNT_POINT" -quiet 2>/dev/null || true; rm -rf "$TMP_DIR" "$LOCK_DIR"' EXIT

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

echo "==> Mounting $DMG_NAME..."
mkdir -p "$MOUNT_POINT"
hdiutil attach "$TMP_DIR/$DMG_NAME" -mountpoint "$MOUNT_POINT" -nobrowse -quiet

echo "==> Installing VnKey.app to /Applications/VnKey.app (with automatic rollback guard)..."
pkill -x EV 2>/dev/null || true
pkill -x VnKey 2>/dev/null || true
rm -rf "/Applications/EV.app" "/Applications/VnKey.app.prev"
if [ -d "/Applications/VnKey.app" ]; then
    mv "/Applications/VnKey.app" "/Applications/VnKey.app.prev"
fi
if ! cp -R "$MOUNT_POINT/VnKey.app" "/Applications/VnKey.app" || ! codesign --verify --deep --strict "/Applications/VnKey.app" 2>/dev/null; then
    echo "WARN: New VnKey.app failed verification — rolling back to previous version..." >&2
    rm -rf "/Applications/VnKey.app"
    if [ -d "/Applications/VnKey.app.prev" ]; then
        mv "/Applications/VnKey.app.prev" "/Applications/VnKey.app"
    fi
    open -g "/Applications/VnKey.app" 2>/dev/null || true
    exit 1
fi
rm -rf "/Applications/VnKey.app.prev"
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "/Applications/VnKey.app" 2>/dev/null || true
mdimport "/Applications/VnKey.app" 2>/dev/null || true

echo "==> Registering LaunchAgent for automatic startup after reboot..."
PLIST_DIR="$HOME/Library/LaunchAgents"
PLIST_PATH="$PLIST_DIR/io.github.npst6.VnKey.plist"
mkdir -p "$PLIST_DIR"
rm -f "$PLIST_DIR/io.github.npst6.ev.plist" 2>/dev/null || true
cat > "$PLIST_PATH" <<'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>io.github.npst6.VnKey</string>
    <key>ProgramArguments</key>
    <array>
        <string>/Applications/VnKey.app/Contents/MacOS/VnKey</string>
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

echo "==> Launching VnKey.app quietly in the menu bar (look for 'V' in your top-right menu bar)..."
sleep 0.5
pgrep -x VnKey >/dev/null 2>&1 || open -g "/Applications/VnKey.app"

echo ""
echo "Installed & launched /Applications/VnKey.app (auto-start after reboot enabled)."
echo "Toggle Vietnamese/English: Option+Z (keep Apple keyboard on ABC)."
