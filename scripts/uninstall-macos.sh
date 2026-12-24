#!/usr/bin/env bash
# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
# Clean 1-command uninstaller for EnVi on macOS.
set -euo pipefail

echo "==> Stopping EnVi..."
pkill -x EnVi 2>/dev/null || true
pkill -x EV 2>/dev/null || true
pkill -x VnKey 2>/dev/null || true

echo "==> Removing LaunchAgents..."
for lbl in "io.github.npst6.VnKey.plist" "io.github.npst6.vnkey.plist" "io.github.npst6.EnVi.plist" "io.github.npst6.EV.plist" "io.github.npst6.ev.plist"; do
    PLIST="$HOME/Library/LaunchAgents/$lbl"
    if [ -f "$PLIST" ]; then
        launchctl bootout "gui/$(id -u)" "$PLIST" 2>/dev/null || true
        rm -f "$PLIST"
    fi
done

echo "==> Removing /Applications/EnVi.app..."
rm -rf "/Applications/EnVi.app" "/Applications/EnVi.app.prev" "/Applications/EV.app" "/Applications/VnKey.app"

# Gỡ luôn quyền đã cấp, không để mục "ma" trong Cài đặt hệ thống.
tccutil reset Accessibility io.github.npst6.EV >/dev/null 2>&1 || true
tccutil reset ListenEvent io.github.npst6.EV >/dev/null 2>&1 || true

if [ "${1:-}" = "--purge-config" ]; then
    echo "==> Purging user configuration..."
    rm -rf "$HOME/Library/Application Support/EV" "$HOME/Library/Application Support/EnVi"
fi

echo "UNINSTALL_OK: EnVi cleanly removed from macOS."
