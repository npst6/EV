#!/usr/bin/env bash
set -euo pipefail

export PATH="$HOME/.cargo/bin:$PATH"
ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
APP_DIR="$ROOT_DIR/dist/EnVi.app"
CONTENTS_DIR="$APP_DIR/Contents"
MACOS_DIR="$CONTENTS_DIR/MacOS"

echo "==> [1/4] Building Rust static library (adapter-mac --release)..."
if [ "${UNIVERSAL:-0}" = "1" ]; then
    (cd "$ROOT_DIR" && cargo build --release --target aarch64-apple-darwin -p adapter-mac && cargo build --release --target x86_64-apple-darwin -p adapter-mac)
    LIB_ARM64="$ROOT_DIR/target/aarch64-apple-darwin/release/libadapter_mac.a"
    LIB_X64="$ROOT_DIR/target/x86_64-apple-darwin/release/libadapter_mac.a"
else
    (cd "$ROOT_DIR" && cargo build --release -p adapter-mac)
fi

echo "==> [2/4] Preparing Menu-Bar bundle & generating AppIcon.icns at $APP_DIR..."
rm -rf "$APP_DIR"
mkdir -p "$MACOS_DIR" "$CONTENTS_DIR/Resources"
cp "$ROOT_DIR/macos/EnViMenuBarApp/Info.plist" "$CONTENTS_DIR/Info.plist"
cp "$ROOT_DIR/scripts/install-macos.sh" "$CONTENTS_DIR/Resources/install-macos.sh"

ICONSET_TMP="$(mktemp -d)/AppIcon.iconset"
swift "$ROOT_DIR/macos/EnViMenuBarApp/generate_icons.swift" "$ICONSET_TMP"
iconutil -c icns "$ICONSET_TMP" -o "$CONTENTS_DIR/Resources/AppIcon.icns"
rm -rf "$(dirname "$ICONSET_TMP")"

echo "==> [3/4] Compiling Swift Menu-Bar EnVi.app & linking libadapter_mac.a..."
SDK_PATH="$(xcrun --show-sdk-path)"
if [ "${UNIVERSAL:-0}" = "1" ]; then
    swiftc \
        -target arm64-apple-macos13.0 \
        -Osize -whole-module-optimization -Xlinker -dead_strip -Xlinker -dead_strip_dylibs \
        -sdk "$SDK_PATH" \
        -import-objc-header "$ROOT_DIR/crates/adapter-mac/include/envi_mac.h" \
        "$ROOT_DIR/macos/EnViMenuBarApp/Sources/PreferencesWindow.swift" \
        "$ROOT_DIR/macos/EnViMenuBarApp/Sources/SettingsPages.swift" \
        "$ROOT_DIR/macos/EnViMenuBarApp/Sources/SuggestionField.swift" \
        "$ROOT_DIR/macos/EnViMenuBarApp/Sources/CaretContext.swift" \
        "$ROOT_DIR/macos/EnViMenuBarApp/Sources/RemoteTab.swift" \
        "$ROOT_DIR/macos/EnViMenuBarApp/Sources/RivalInputMethod.swift" \
        "$ROOT_DIR/macos/EnViMenuBarApp/Sources/SecretBox.swift" \
        "$ROOT_DIR/macos/EnViMenuBarApp/Sources/KeyDeliveryWatch.swift" \
        "$ROOT_DIR/macos/EnViMenuBarApp/Sources/EnViConfig.swift" \
        "$ROOT_DIR/macos/EnViMenuBarApp/Sources/EnViFocusAndRemote.swift" \
        "$ROOT_DIR/macos/EnViMenuBarApp/Sources/EnViEventTap.swift" \
        "$ROOT_DIR/macos/EnViMenuBarApp/Sources/EnViUpdaterAndActions.swift" \
        "$ROOT_DIR/macos/EnViMenuBarApp/Sources/EnViMenuBarMain.swift" \
        "$LIB_ARM64" \
        -framework Cocoa -framework Carbon -framework ApplicationServices \
        -o "$MACOS_DIR/EnVi-arm64"
    swiftc \
        -target x86_64-apple-macos13.0 \
        -Osize -whole-module-optimization -Xlinker -dead_strip -Xlinker -dead_strip_dylibs \
        -sdk "$SDK_PATH" \
        -import-objc-header "$ROOT_DIR/crates/adapter-mac/include/envi_mac.h" \
        "$ROOT_DIR/macos/EnViMenuBarApp/Sources/PreferencesWindow.swift" \
        "$ROOT_DIR/macos/EnViMenuBarApp/Sources/SettingsPages.swift" \
        "$ROOT_DIR/macos/EnViMenuBarApp/Sources/SuggestionField.swift" \
        "$ROOT_DIR/macos/EnViMenuBarApp/Sources/CaretContext.swift" \
        "$ROOT_DIR/macos/EnViMenuBarApp/Sources/RemoteTab.swift" \
        "$ROOT_DIR/macos/EnViMenuBarApp/Sources/RivalInputMethod.swift" \
        "$ROOT_DIR/macos/EnViMenuBarApp/Sources/SecretBox.swift" \
        "$ROOT_DIR/macos/EnViMenuBarApp/Sources/KeyDeliveryWatch.swift" \
        "$ROOT_DIR/macos/EnViMenuBarApp/Sources/EnViConfig.swift" \
        "$ROOT_DIR/macos/EnViMenuBarApp/Sources/EnViFocusAndRemote.swift" \
        "$ROOT_DIR/macos/EnViMenuBarApp/Sources/EnViEventTap.swift" \
        "$ROOT_DIR/macos/EnViMenuBarApp/Sources/EnViUpdaterAndActions.swift" \
        "$ROOT_DIR/macos/EnViMenuBarApp/Sources/EnViMenuBarMain.swift" \
        "$LIB_X64" \
        -framework Cocoa -framework Carbon -framework ApplicationServices \
        -o "$MACOS_DIR/EnVi-x86_64"
    lipo -create "$MACOS_DIR/EnVi-arm64" "$MACOS_DIR/EnVi-x86_64" -output "$MACOS_DIR/EnVi"
    rm -f "$MACOS_DIR/EnVi-arm64" "$MACOS_DIR/EnVi-x86_64"
else
    swiftc \
        -Osize \
        -whole-module-optimization \
        -Xlinker -dead_strip \
        -Xlinker -dead_strip_dylibs \
        -sdk "$SDK_PATH" \
        -import-objc-header "$ROOT_DIR/crates/adapter-mac/include/envi_mac.h" \
        "$ROOT_DIR/macos/EnViMenuBarApp/Sources/PreferencesWindow.swift" \
        "$ROOT_DIR/macos/EnViMenuBarApp/Sources/SettingsPages.swift" \
        "$ROOT_DIR/macos/EnViMenuBarApp/Sources/SuggestionField.swift" \
        "$ROOT_DIR/macos/EnViMenuBarApp/Sources/CaretContext.swift" \
        "$ROOT_DIR/macos/EnViMenuBarApp/Sources/RemoteTab.swift" \
        "$ROOT_DIR/macos/EnViMenuBarApp/Sources/RivalInputMethod.swift" \
        "$ROOT_DIR/macos/EnViMenuBarApp/Sources/SecretBox.swift" \
        "$ROOT_DIR/macos/EnViMenuBarApp/Sources/KeyDeliveryWatch.swift" \
        "$ROOT_DIR/macos/EnViMenuBarApp/Sources/EnViConfig.swift" \
        "$ROOT_DIR/macos/EnViMenuBarApp/Sources/EnViFocusAndRemote.swift" \
        "$ROOT_DIR/macos/EnViMenuBarApp/Sources/EnViEventTap.swift" \
        "$ROOT_DIR/macos/EnViMenuBarApp/Sources/EnViUpdaterAndActions.swift" \
        "$ROOT_DIR/macos/EnViMenuBarApp/Sources/EnViMenuBarMain.swift" \
        "$ROOT_DIR/target/release/libadapter_mac.a" \
        -framework Cocoa \
        -framework Carbon \
        -framework ApplicationServices \
        -o "$MACOS_DIR/EnVi"
fi
strip "$MACOS_DIR/EnVi"

echo "==> [4/4] Code signing & validating plist..."
plutil -lint "$CONTENTS_DIR/Info.plist"
# Stable self-signed identity "EV Local Dev" (dedicated keychain, see
# scripts/dev/create-local-signing-cert.sh): keeps the designated requirement identical across
# rebuilds AND across CI release builds, so macOS keeps the Accessibility permission after updates.
LOCAL_KC="$HOME/Library/Keychains/vnkey-signing.keychain-db"
if [ -f "$LOCAL_KC" ] && [ -f "$HOME/.vnkey-signing/kc.pass" ]; then
    security unlock-keychain -p "$(cat "$HOME/.vnkey-signing/kc.pass")" "$LOCAL_KC" 2>/dev/null || true
fi
if [ -n "${CODESIGN_IDENTITY:-}" ]; then
    SIGN_ID="$CODESIGN_IDENTITY"
elif security find-identity -p codesigning 2>/dev/null | grep -q '"EV Local Dev"'; then
    SIGN_ID="EV Local Dev"
else
    SIGN_ID="-"
fi
if [ "$SIGN_ID" = "-" ]; then
    echo "WARN: no stable signing identity — ad-hoc signature (Accessibility must be re-granted after each rebuild)."
    codesign --force --deep --sign - --entitlements "$ROOT_DIR/macos/EnViMenuBarApp/EnVi.entitlements" "$APP_DIR"
elif [ "$SIGN_ID" = "EV Local Dev" ]; then
    # KHÔNG bật `--options runtime` (Hardened Runtime) trên chứng chỉ tự ký: macOS Sonoma/Sequoia
    # đánh dấu app tự ký có Hardened Runtime là "damaged / Move to Trash" trên máy chưa tin cậy cert.
    codesign --force --deep --timestamp=none --sign "$SIGN_ID" --entitlements "$ROOT_DIR/macos/EnViMenuBarApp/EnVi.entitlements" "$APP_DIR"
else
    codesign --force --deep --options runtime --timestamp --sign "$SIGN_ID" --entitlements "$ROOT_DIR/macos/EnViMenuBarApp/EnVi.entitlements" "$APP_DIR"
fi
codesign --verify --deep "$APP_DIR"
# Công chứng với Apple (cần tài khoản trả phí): đặt CODESIGN_IDENTITY="Developer ID Application: ..."
# và NOTARY_PROFILE (tạo một lần bằng `xcrun notarytool store-credentials`). Không đặt thì bỏ qua.
if [ -n "${NOTARY_PROFILE:-}" ]; then
    NOTARY_TMP="$(mktemp -d)"
    ditto -c -k --keepParent "$APP_DIR" "$NOTARY_TMP/EnVi.zip"
    xcrun notarytool submit "$NOTARY_TMP/EnVi.zip" --keychain-profile "$NOTARY_PROFILE" --wait
    xcrun stapler staple "$APP_DIR"
    spctl -a -vv "$APP_DIR"
    rm -rf "$NOTARY_TMP"
fi
codesign -dr - "$APP_DIR" 2>&1 | tail -1

echo "SUCCESS: Built Menu-Bar $APP_DIR"
