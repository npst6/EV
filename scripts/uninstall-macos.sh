#!/usr/bin/env bash
# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
# Clean 1-command uninstaller for VnKey on macOS.
set -euo pipefail

echo "==> Stopping VnKey..."
pkill -x VnKey 2>/dev/null || true
pkill -x EV 2>/dev/null || true

echo "==> Removing LaunchAgents..."
for lbl in "io.github.npst6.VnKey.plist" "io.github.npst6.EV.plist" "io.github.npst6.ev.plist"; do
    PLIST="$HOME/Library/LaunchAgents/$lbl"
    if [ -f "$PLIST" ]; then
        launchctl bootout "gui/$(id -u)" "$PLIST" 2>/dev/null || true
        rm -f "$PLIST"
    fi
done

echo "==> Removing /Applications/VnKey.app..."
rm -rf "/Applications/VnKey.app" "/Applications/VnKey.app.prev" "/Applications/EV.app"

if [ "${1:-}" = "--purge-config" ]; then
    echo "==> Purging user configuration..."
    rm -rf "$HOME/Library/Application Support/EV" "$HOME/Library/Application Support/VnKey"
fi

echo "UNINSTALL_OK: VnKey cleanly removed from macOS."
