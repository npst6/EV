#!/usr/bin/env bash
# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
# Install VnKey local Git pre-commit guard (UTF-8 BOM, WPF XAML XML, cargo fmt, anti-junk).
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
HOOK_PATH="$ROOT_DIR/.git/hooks/pre-commit"

cat >"$HOOK_PATH" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail

export PATH="$HOME/.cargo/bin:$PATH"

# 1. Verify UTF-8 BOM on PowerShell scripts & valid WPF XAML XML
python3 - <<'PY'
import pathlib, re, sys, xml.etree.ElementTree as ET
for rel in ("packaging/windows/ev-settings.ps1", "scripts/install-windows.ps1"):
    p = pathlib.Path(rel)
    if p.exists() and not p.read_bytes().startswith(b"\xef\xbb\xbf"):
        sys.exit(f"PRE-COMMIT FAIL: Missing UTF-8 BOM on {rel}")
ps = pathlib.Path("packaging/windows/ev-settings.ps1")
if ps.exists():
    txt = ps.read_bytes()[3:].decode("utf-8")
    m = re.search(r'\[xml\]\$xaml\s*=\s*@"\r?\n(.*?)\r?\n"@', txt, re.S)
    if not m:
        sys.exit("PRE-COMMIT FAIL: Missing WPF XAML block in ev-settings.ps1")
    ET.fromstring(m.group(1))
PY

# 2. Enforce Rust formatting
cargo fmt --all -- --check

# 3. Block accidental target/ or dist/ commits
if git diff --cached --name-only | grep -qE '^(target|dist)/'; then
    echo "PRE-COMMIT FAIL: Never commit target/ or dist/ artifacts." >&2
    exit 1
fi
EOF

chmod +x "$HOOK_PATH"
echo "Installed VnKey pre-commit hook at $HOOK_PATH"
