#!/usr/bin/env bash
# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
# Helper guide to sign EnVi.app with a persistent local Keychain identity so macOS
# Accessibility TCC permission survives local rebuilds without re-toggling.
set -euo pipefail

echo "Available macOS Code Signing identities:"
security find-identity -v -p codesigning || true
cat <<'EOF'

To keep macOS Accessibility permission across local EnVi rebuilds:
1. Open "Keychain Access" -> Menu "Keychain Access" -> "Certificate Assistant" -> "Create a Certificate..."
2. Name: EV Local Dev | Identity Type: Self Signed Root | Certificate Type: Code Signing -> Create.
3. Build EnVi with:
   CODESIGN_IDENTITY="EV Local Dev" ./macos/EnViMenuBarApp/build_menubar_app.sh

For public distribution / App Store, sign with your Apple Developer ID Application certificate
and notarize with `xcrun notarytool`.
EOF
