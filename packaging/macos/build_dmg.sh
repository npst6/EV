#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
APP_DIR="$ROOT_DIR/dist/VnKey.app"
ARCH="$(uname -m)"
DMG_PATH="$ROOT_DIR/dist/VnKey-macos-${ARCH}.dmg"

if [ ! -d "$APP_DIR" ]; then
    echo "ERROR: $APP_DIR not found. Run ./macos/EVMenuBarApp/build_menubar_app.sh first."
    exit 1
fi

rm -f "$DMG_PATH"
STAGING="$(mktemp -d)"
trap 'rm -rf "$STAGING"' EXIT

cp -R "$APP_DIR" "$STAGING/VnKey.app"
ln -s "/Applications" "$STAGING/Applications"

hdiutil create \
    -volname "VnKey" \
    -srcfolder "$STAGING" \
    -ov \
    -format ULMO \
    "$DMG_PATH"

echo "SUCCESS: Created $DMG_PATH"
