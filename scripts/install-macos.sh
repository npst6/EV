#!/usr/bin/env bash
set -euo pipefail

REPO="npst6/EV"
ARCH="$(uname -m)"
TARGET_DIR="$HOME/Library/Input Methods"
DMG_NAME="EV-macos-${ARCH}.dmg"
TMP_DIR="$(mktemp -d)"
MOUNT_POINT="$TMP_DIR/mnt"
trap 'hdiutil detach "$MOUNT_POINT" -quiet 2>/dev/null || true; rm -rf "$TMP_DIR"' EXIT

echo "==> Downloading $DMG_NAME from GitHub Releases ($REPO)..."
URL="https://github.com/${REPO}/releases/latest/download/${DMG_NAME}"
curl -fsSL "$URL" -o "$TMP_DIR/$DMG_NAME"

echo "==> Mounting $DMG_NAME..."
mkdir -p "$MOUNT_POINT"
hdiutil attach "$TMP_DIR/$DMG_NAME" -mountpoint "$MOUNT_POINT" -nobrowse -quiet

echo "==> Installing EV.app to $TARGET_DIR..."
mkdir -p "$TARGET_DIR"
rm -rf "$TARGET_DIR/EV.app"
cp -R "$MOUNT_POINT/EV.app" "$TARGET_DIR/EV.app"

echo "==> Registering & enabling EV in macOS Text Input Sources..."
swift -e '
import Carbon
import Foundation
let url = URL(fileURLWithPath: NSHomeDirectory() + "/Library/Input Methods/EV.app") as CFURL
_ = TISRegisterInputSource(url)
let props = [kTISPropertyBundleID as String: "io.github.npst6.inputmethod.EV"] as CFDictionary
if let list = TISCreateInputSourceList(props, true)?.takeRetainedValue() as? [TISInputSource] {
    for src in list { _ = TISEnableInputSource(src) }
}
' 2>/dev/null || true

echo ""
echo "Installed & registered EV.app -> $TARGET_DIR/EV.app"
echo "Switch to EV from the macOS menu bar Input Menu (or System Settings -> Keyboard -> Input Sources)."
