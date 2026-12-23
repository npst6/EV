#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
APP_DIR="$ROOT_DIR/dist/EV.app"
ARCH="$(uname -m)"
DMG_PATH="$ROOT_DIR/dist/EV-macos-${ARCH}.dmg"

if [ ! -d "$APP_DIR" ]; then
    echo "ERROR: $APP_DIR not found. Run ./macos/VietImeApp/build_bundle.sh first."
    exit 1
fi

rm -f "$DMG_PATH"
STAGING="$(mktemp -d)"
trap 'rm -rf "$STAGING"' EXIT

cp -R "$APP_DIR" "$STAGING/EV.app"
ln -s "/Library/Input Methods" "$STAGING/Input Methods"

hdiutil create \
    -volname "EV Vietnamese IME" \
    -srcfolder "$STAGING" \
    -ov \
    -format UDZO \
    "$DMG_PATH"

echo "SUCCESS: Created $DMG_PATH"
