#!/usr/bin/env bash
set -euo pipefail

export PATH="$HOME/.cargo/bin:$PATH"
ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
APP_DIR="$ROOT_DIR/dist/EV.app"
CONTENTS_DIR="$APP_DIR/Contents"
MACOS_DIR="$CONTENTS_DIR/MacOS"

echo "==> [1/4] Building Rust static library (adapter-mac --release)..."
(cd "$ROOT_DIR" && cargo build --release -p adapter-mac)

echo "==> [2/4] Preparing Menu-Bar bundle & generating AppIcon.icns at $APP_DIR..."
rm -rf "$APP_DIR"
mkdir -p "$MACOS_DIR" "$CONTENTS_DIR/Resources"
cp "$ROOT_DIR/macos/EVMenuBarApp/Info.plist" "$CONTENTS_DIR/Info.plist"

ICONSET_TMP="$(mktemp -d)/AppIcon.iconset"
swift "$ROOT_DIR/macos/EVMenuBarApp/generate_icons.swift" "$ICONSET_TMP"
iconutil -c icns "$ICONSET_TMP" -o "$CONTENTS_DIR/Resources/AppIcon.icns"
rm -rf "$(dirname "$ICONSET_TMP")"

echo "==> [3/4] Compiling Swift Menu-Bar EV.app & linking libadapter_mac.a..."
SDK_PATH="$(xcrun --show-sdk-path)"
swiftc \
    -Osize \
    -whole-module-optimization \
    -Xlinker -dead_strip \
    -Xlinker -dead_strip_dylibs \
    -sdk "$SDK_PATH" \
    -import-objc-header "$ROOT_DIR/crates/adapter-mac/include/vietime_mac.h" \
    "$ROOT_DIR/macos/VietImeApp/Sources/PreferencesWindow.swift" \
    "$ROOT_DIR/macos/EVMenuBarApp/Sources/EVMenuBarMain.swift" \
    "$ROOT_DIR/target/release/libadapter_mac.a" \
    -framework Cocoa \
    -framework Carbon \
    -framework ApplicationServices \
    -o "$MACOS_DIR/EV"
strip "$MACOS_DIR/EV"

echo "==> [4/4] Code signing & validating plist..."
plutil -lint "$CONTENTS_DIR/Info.plist"
if [ -n "${CODESIGN_IDENTITY:-}" ]; then
    SIGN_ID="$CODESIGN_IDENTITY"
elif security find-identity -v -p codesigning 2>/dev/null | grep -q '"EV Local Dev"'; then
    SIGN_ID="EV Local Dev"
else
    SIGN_ID="-"
fi
if [ "$SIGN_ID" = "-" ]; then
    codesign --force --deep --sign - --entitlements "$ROOT_DIR/macos/VietImeApp/EV.entitlements" "$APP_DIR"
else
    codesign --force --deep --options runtime --timestamp --sign "$SIGN_ID" --entitlements "$ROOT_DIR/macos/VietImeApp/EV.entitlements" "$APP_DIR"
fi
codesign --verify --deep --strict "$APP_DIR"

echo "SUCCESS: Built Menu-Bar $APP_DIR"
