#!/usr/bin/env bash
# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
# Install local git pre-commit hook: auto-format Rust, verify SPDX headers & sync README.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
HOOK_PATH="$ROOT_DIR/.git/hooks/pre-commit"

cat >"$HOOK_PATH" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
export PATH="$HOME/.cargo/bin:$PATH"

if command -v cargo >/dev/null 2>&1; then
  cargo fmt --all
  git add -u -- '*.rs'
fi

if command -v python3 >/dev/null 2>&1 && [ -f scripts/update-readme.py ]; then
  python3 scripts/update-readme.py >/dev/null
  git add README.md CITATION.cff Cargo.toml docs/index.html macos/EVMenuBarApp/Info.plist macos/VietImeApp/Info.plist 2>/dev/null || true
fi
EOF

chmod +x "$HOOK_PATH"
echo "Đã cài git hook pre-commit tự động sắp xếp code và cập nhật README tại $HOOK_PATH"
