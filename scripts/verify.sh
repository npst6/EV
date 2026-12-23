#!/usr/bin/env bash
# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
set -euo pipefail

export PATH="$HOME/.cargo/bin:$PATH"
ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT_DIR"

echo "==> [1/8] cargo fmt --all -- --check"
cargo fmt --all -- --check

echo "==> [2/8] cargo test --workspace"
cargo test --workspace

echo "==> [3/8] cargo clippy --workspace --all-targets -- -D warnings"
cargo clippy --workspace --all-targets -- -D warnings

echo "==> [4/8] Runtime invariant check (zero unwrap/expect/panic, zero network deps)"
if grep -rnE '\.(unwrap|expect)\(|panic!\(' crates/*/src/; then
    echo "FAIL: Found forbidden unwrap/expect/panic in crates/*/src/"
    exit 1
fi
if grep -rnE 'reqwest|hyper|tokio|ureq|curl|telemetry|sentry' Cargo.toml crates/*/Cargo.toml; then
    echo "FAIL: Found network/telemetry dependency"
    exit 1
fi

echo "==> [5/8] Validate Store XML manifests"
python3 -c "import xml.etree.ElementTree as ET; ET.parse('packaging/linux/io.github.npst6.EV.metainfo.xml'); ET.parse('packaging/windows/AppxManifest.xml'); print('XML_OK')"

echo "==> [6/8] 3-OS Parity Gate (icons, Settings GUIs, installers, tray hosts)"
for req in \
    macos/EVMenuBarApp/Assets/AppIcon-1024.png \
    macos/VietImeApp/Sources/PreferencesWindow.swift \
    packaging/windows/EV.ico \
    packaging/windows/ev-settings.ps1 \
    crates/adapter-win/src/win32_tray.rs \
    packaging/linux/ev.png \
    packaging/linux/ev-settings \
    packaging/linux/ev.desktop \
    scripts/install-macos.sh \
    scripts/install-windows.ps1 \
    scripts/install-linux.sh \
    COPYRIGHT AUTHORS.md CITATION.cff; do
    if [ ! -f "$req" ]; then
        echo "FAIL: Missing required 3-OS release asset: $req"
        exit 1
    fi
done
echo "PARITY_OK"

echo "==> [7/8] Direct download link, TLS 1.2 & SHA-256 installer check"
grep -q "releases/latest/download/EV-windows-x64.zip" docs/index.html || { echo "FAIL: docs/index.html missing direct Windows download link"; exit 1; }
grep -q "releases/latest/download/EV-macos-arm64.dmg" docs/index.html || { echo "FAIL: docs/index.html missing direct macOS download link"; exit 1; }
grep -q "releases/latest/download/EV-linux-x86_64.tar.gz" docs/index.html || { echo "FAIL: docs/index.html missing direct Linux download link"; exit 1; }
grep -q "Tls12" scripts/install-windows.ps1 || { echo "FAIL: install-windows.ps1 missing TLS 1.2 enforcement"; exit 1; }
grep -q "SHA256SUMS.txt" scripts/install-macos.sh || { echo "FAIL: install-macos.sh missing SHA-256 check"; exit 1; }
grep -q "SHA256SUMS.txt" scripts/install-windows.ps1 || { echo "FAIL: install-windows.ps1 missing SHA-256 check"; exit 1; }
grep -q "SHA256SUMS.txt" scripts/install-linux.sh || { echo "FAIL: install-linux.sh missing SHA-256 check"; exit 1; }
echo "LINKS_OK"

echo "==> [8/9] Zero external competitor references & SPDX header check"
if git grep -i -w -E "(unikey|evkey|openkey|gboard|labankey|vietkey)" -- ':!*.wasm' ':!*.bin' ':!*.png' ':!*.icns' ':!*.ico' ':!*.dmg' ':!scripts/verify.sh' ':!docs/DEVELOPMENT_RULES.md' ':!packaging/ios/EVKeyboardViewController.swift' ':!packaging/ios/Info.plist' >/dev/null 2>&1; then
    echo "FAIL: Found external IME reference in repository"
    exit 1
fi
echo "CLEAN_OK"

echo "==> [9/9] Resource Size Budget Gate (dicts <= 300 KB, WASM <= 450 KB)"
python3 - <<'PY'
import pathlib, sys
en_sz = pathlib.Path("crates/core-ime/src/en_dict.bin").stat().st_size
vn_sz = pathlib.Path("crates/core-ime/src/vn_dict.bin").stat().st_size
wasm_sz = pathlib.Path("docs/ev_wasm.wasm").stat().st_size
dict_total = en_sz + vn_sz
if dict_total > 300 * 1024:
    sys.exit(f"FAIL: Dictionary blobs too large ({dict_total} bytes > 300 KB)")
if wasm_sz > 450 * 1024:
    sys.exit(f"FAIL: docs/ev_wasm.wasm too large ({wasm_sz} bytes > 450 KB)")
print(f"BUDGET_OK (dicts={dict_total // 1024} KB, wasm={wasm_sz // 1024} KB)")
PY

echo "PASS: All 9 EV verification gates green."
