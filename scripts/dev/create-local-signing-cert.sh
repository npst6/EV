#!/usr/bin/env bash
# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
#
# One-time setup: create a stable self-signed code-signing identity "EV Local Dev" in the login
# keychain. `macos/EVMenuBarApp/build_menubar_app.sh` signs with it automatically, so the app's
# designated requirement stays identical across rebuilds and macOS keeps the Accessibility
# permission (ad-hoc `codesign -s -` changes the CDHash on every build and silently breaks it).
#
# Usage: bash scripts/dev/create-local-signing-cert.sh   (macOS asks for your login password once)
set -euo pipefail

NAME="EV Local Dev"
if security find-identity -v -p codesigning 2>/dev/null | grep -q "\"$NAME\""; then
    echo "OK: '$NAME' already exists — nothing to do."
    exit 0
fi

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
PASS="vnkey-$(date +%s)"

openssl req -x509 -newkey rsa:2048 -nodes -days 3650 \
    -subj "/CN=$NAME" \
    -addext "keyUsage=critical,digitalSignature" \
    -addext "extendedKeyUsage=critical,codeSigning" \
    -keyout "$TMP/key.pem" -out "$TMP/cert.pem" >/dev/null 2>&1

openssl pkcs12 -export -inkey "$TMP/key.pem" -in "$TMP/cert.pem" \
    -name "$NAME" -out "$TMP/ev.p12" -passout "pass:$PASS" >/dev/null 2>&1 \
  || openssl pkcs12 -legacy -export -inkey "$TMP/key.pem" -in "$TMP/cert.pem" \
    -name "$NAME" -out "$TMP/ev.p12" -passout "pass:$PASS" >/dev/null 2>&1

KEYCHAIN="$HOME/Library/Keychains/login.keychain-db"
security import "$TMP/ev.p12" -k "$KEYCHAIN" -P "$PASS" -T /usr/bin/codesign
security add-trusted-cert -r trustRoot -p codeSign -k "$KEYCHAIN" "$TMP/cert.pem"

if security find-identity -v -p codesigning | grep -q "\"$NAME\""; then
    echo "OK: '$NAME' created. Rebuild VnKey.app, then re-toggle VnKey ONCE in"
    echo "    System Settings > Privacy & Security > Accessibility — it will now persist across rebuilds."
else
    echo "FAIL: identity not visible to codesign." >&2
    exit 1
fi
