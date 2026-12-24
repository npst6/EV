#!/usr/bin/env bash
# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
# Background Auto-Updater for EV on Linux (can be triggered via systemd --user timer or autostart).
set -euo pipefail

CFG_DIR="$HOME/.config/ev"
VER_FILE="$CFG_DIR/version.txt"
CURRENT="$(cat "$VER_FILE" 2>/dev/null || echo "v0.0.0")"
LATEST="$(curl --proto '=https' --tlsv1.2 -fsSL -H "User-Agent: EV-Linux-Updater" https://api.github.com/repos/npst6/VnKey/releases/latest | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n1)"

if [[ "$LATEST" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] && [ "$LATEST" != "$CURRENT" ]; then
  echo "Đang tự động cập nhật EV từ $CURRENT -> $LATEST..."
  curl --proto '=https' --tlsv1.2 -fsSL "https://raw.githubusercontent.com/npst6/VnKey/${LATEST}/scripts/install-linux.sh" | bash
  mkdir -p "$CFG_DIR"
  echo "$LATEST" >"$VER_FILE"
  echo "Đã cập nhật EV lên $LATEST."
else
  echo "EV đang ở bản mới nhất ($CURRENT)."
fi
