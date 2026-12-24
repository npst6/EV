#!/usr/bin/env bash
# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
# One-command VnKey health diagnostic (local app, Accessibility, config, live website & GitHub Release).
set -euo pipefail

echo "=== VnKey Doctor ==="
if [ -d "/Applications/VnKey.app" ]; then
    VER="$(defaults read /Applications/VnKey.app/Contents/Info.plist CFBundleShortVersionString 2>/dev/null || echo "?")"
    SIZE="$(du -sh /Applications/VnKey.app | awk '{print $1}')"
    PID="$(pgrep -x VnKey | head -n1 || true)"
    echo "macOS App : /Applications/VnKey.app (v${VER}, ${SIZE})"
    if [ -n "$PID" ]; then
        ps -o pid,%cpu,rss,comm -p "$PID" | tail -n1 | awk '{printf "Process   : PID=%s CPU=%s%% RSS=%.1f MB\n", $1, $2, $3/1024}'
    else
        echo "Process   : NOT RUNNING"
    fi
fi

CFG="$HOME/Library/Application Support/EV/config.json"
if [ -f "$CFG" ]; then
    python3 -c "import json,pathlib; d=json.loads(pathlib.Path('$CFG').read_text()); print(f'Config    : OK (vn={d.get(\"vietnameseEnabled\")}, method={d.get(\"method\")}, remoteMode={d.get(\"remoteMode\")}, hotkey={d.get(\"toggleHotkey\")})')"
else
    echo "Config    : default (no config.json yet)"
fi

LATEST="$(curl -fsSL -H 'User-Agent: VnKey-Doctor' https://api.github.com/repos/npst6/VnKey/releases/latest 2>/dev/null | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n1 || echo "offline")"
WEB_CODE="$(curl -sI -o /dev/null -w '%{http_code}' https://npst6.github.io/VnKey/ || echo "000")"
WIN_CODE="$(curl -sI -L -o /dev/null -w '%{http_code}' https://github.com/npst6/VnKey/releases/latest/download/VnKey-Setup.exe || echo "000")"
echo "GitHub    : latest=${LATEST} | website=HTTP ${WEB_CODE} | VnKey-Setup.exe=HTTP ${WIN_CODE}"
echo "=== Doctor OK ==="
