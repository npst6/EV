#!/usr/bin/env bash
set -euo pipefail

export PATH="$HOME/.cargo/bin:$PATH"
ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
APP_DIR="$ROOT_DIR/dist/EnViIMK.app"
CONTENTS_DIR="$APP_DIR/Contents"
MACOS_DIR="$CONTENTS_DIR/MacOS"

VER="$(sed -n 's/^version = "\([^"]*\)"/\1/p' "$ROOT_DIR/Cargo.toml" | head -n1)"
(cd "$ROOT_DIR" && cargo build --release -p adapter-mac)

rm -rf "$APP_DIR"
mkdir -p "$MACOS_DIR" "$CONTENTS_DIR/Resources"
sed "s/__ENVI_VERSION__/$VER/g" "$ROOT_DIR/macos/EnViIMK/Info.plist" > "$CONTENTS_DIR/Info.plist"

SDK_PATH="$(xcrun --show-sdk-path)"
swiftc \
    -Osize \
    -sdk "$SDK_PATH" \
    -import-objc-header "$ROOT_DIR/crates/adapter-mac/include/envi_mac.h" \
    "$ROOT_DIR/macos/EnViIMK/Sources/EnViIMKController.swift" \
    "$ROOT_DIR/macos/EnViIMK/Sources/main.swift" \
    "$ROOT_DIR/target/release/libadapter_mac.a" \
    -framework Cocoa \
    -framework InputMethodKit \
    -o "$MACOS_DIR/EnViIMK"

plutil -lint "$CONTENTS_DIR/Info.plist"
echo "Built optional macOS IMK bundle at $APP_DIR (install into ~/Library/Input Methods/)."
