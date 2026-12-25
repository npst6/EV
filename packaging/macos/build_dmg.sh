#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
APP_DIR="$ROOT_DIR/dist/EnVi.app"
ARCH="$(uname -m)"
DMG_PATH="$ROOT_DIR/dist/EnVi-macos-${ARCH}.dmg"

if [ ! -d "$APP_DIR" ]; then
    echo "ERROR: $APP_DIR not found. Run ./macos/EnViMenuBarApp/build_menubar_app.sh first."
    exit 1
fi

rm -f "$DMG_PATH"
STAGING="$(mktemp -d)"
trap 'rm -rf "$STAGING"' EXIT

# Dùng `ditto` để bảo toàn đầy đủ quyền, dấu thời gian, xattr và chữ ký mã bên trong EnVi.app.
ditto "$APP_DIR" "$STAGING/EnVi.app"
ln -s "/Applications" "$STAGING/Applications"

hdiutil create \
    -volname "EnVi" \
    -srcfolder "$STAGING" \
    -ov \
    -format ULMO \
    "$DMG_PATH"

echo "SUCCESS: Created $DMG_PATH"
