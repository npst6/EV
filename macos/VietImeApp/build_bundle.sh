#!/usr/bin/env bash
set -euo pipefail

export PATH="$HOME/.cargo/bin:$PATH"
ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
APP_DIR="$ROOT_DIR/dist/EV.app"
CONTENTS_DIR="$APP_DIR/Contents"
MACOS_DIR="$CONTENTS_DIR/MacOS"

echo "==> [1/4] Building Rust static library (adapter-mac --release)..."
(cd "$ROOT_DIR" && cargo build --release -p adapter-mac)

echo "==> [2/4] Preparing bundle structure at $APP_DIR..."
rm -rf "$ROOT_DIR/dist/VietIme.app" "$APP_DIR"
mkdir -p "$MACOS_DIR"
cp "$ROOT_DIR/macos/VietImeApp/Info.plist" "$CONTENTS_DIR/Info.plist"

echo "==> [3/4] Compiling Swift IMKInputController & linking libadapter_mac.a..."
SDK_PATH="$(xcrun --show-sdk-path)"
swiftc \
    -O \
    -sdk "$SDK_PATH" \
    -import-objc-header "$ROOT_DIR/crates/adapter-mac/include/vietime_mac.h" \
    "$ROOT_DIR/macos/VietImeApp/Sources/main.swift" \
    "$ROOT_DIR/macos/VietImeApp/Sources/PreferencesWindow.swift" \
    "$ROOT_DIR/macos/VietImeApp/Sources/VietImeInputController.swift" \
    "$ROOT_DIR/target/release/libadapter_mac.a" \
    -framework Cocoa \
    -framework InputMethodKit \
    -framework Carbon \
    -o "$MACOS_DIR/EV"

echo "==> [4/4] Code signing & validating plist..."
plutil -lint "$CONTENTS_DIR/Info.plist"
SIGN_ID="${CODESIGN_IDENTITY:--}"
if [ "$SIGN_ID" = "-" ]; then
    codesign --force --deep --sign - --entitlements "$ROOT_DIR/macos/VietImeApp/EV.entitlements" "$APP_DIR"
else
    codesign --force --deep --options runtime --timestamp --sign "$SIGN_ID" --entitlements "$ROOT_DIR/macos/VietImeApp/EV.entitlements" "$APP_DIR"
fi
codesign --verify --deep --strict "$APP_DIR"

echo ""
echo "SUCCESS: Built $APP_DIR"
echo "To install for current user:"
echo "  cp -R \"$APP_DIR\" \"$HOME/Library/Input Methods/EV.app\""
echo "  Then log out/in (or System Settings -> Keyboard -> Input Sources -> '+' -> Vietnamese -> EV)"
