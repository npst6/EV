#!/usr/bin/env bash
set -euo pipefail

REPO="npst6/EV"
ARCH="$(uname -m)"
if [ "$ARCH" != "arm64" ]; then
    echo "NOTE: Prebuilt DMG targets Apple Silicon (arm64); detected $ARCH." >&2
    echo "Please build natively in 15s: git clone https://github.com/${REPO}.git && cd EV && ./macos/EVMenuBarApp/build_menubar_app.sh && cp -R dist/EV.app /Applications/" >&2
    exit 1
fi
DMG_NAME="EV-macos-arm64.dmg"
TMP_DIR="$(mktemp -d)"
MOUNT_POINT="$TMP_DIR/mnt"
trap 'hdiutil detach "$MOUNT_POINT" -quiet 2>/dev/null || true; rm -rf "$TMP_DIR"' EXIT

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

echo "==> Installing EV.app to /Applications/EV.app..."
pkill -f "EV.app/Contents/MacOS/EV" 2>/dev/null || true
rm -rf "/Applications/EV.app"
cp -R "$MOUNT_POINT/EV.app" "/Applications/EV.app"
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "/Applications/EV.app" 2>/dev/null || true
mdimport "/Applications/EV.app" 2>/dev/null || true

echo "==> Registering LaunchAgent for automatic startup after reboot..."
PLIST_DIR="$HOME/Library/LaunchAgents"
PLIST_PATH="$PLIST_DIR/io.github.npst6.EV.plist"
mkdir -p "$PLIST_DIR"
rm -f "$PLIST_DIR/io.github.npst6.ev.plist" 2>/dev/null || true
cat > "$PLIST_PATH" <<'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>io.github.npst6.EV</string>
    <key>ProgramArguments</key>
    <array>
        <string>/Applications/EV.app/Contents/MacOS/EV</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>KeepAlive</key>
    <false/>
</dict>
</plist>
EOF
launchctl bootout "gui/$(id -u)" "$PLIST_PATH" 2>/dev/null || true
launchctl bootstrap "gui/$(id -u)" "$PLIST_PATH" 2>/dev/null || launchctl load "$PLIST_PATH" 2>/dev/null || true

echo "==> Launching EV.app (look for the 'V' icon in your top-right menu bar)..."
open "/Applications/EV.app"

echo ""
echo "Installed & launched /Applications/EV.app (auto-start after reboot enabled)."
echo "Toggle Vietnamese/English: Option+Z (keep Apple keyboard on ABC)."
