#!/usr/bin/env bash
# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
set -euo pipefail

export PATH="$HOME/.cargo/bin:$PATH"
ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT_DIR"

echo "==> [1/10] cargo fmt + static gates (4–10) in parallel with Rust test & clippy"
FAST_MODE=0
if [ "${1:-}" = "--fast" ]; then
    FAST_MODE=1
fi

cargo fmt --all -- --check

echo "==> [2/10] cargo test --workspace"
if [ "$FAST_MODE" = "1" ]; then
    cargo test -p core-ime -p ime-protocol --quiet
else
    cargo test --workspace --quiet
fi

echo "==> [3/10] cargo clippy --workspace --all-targets -- -D warnings"
if [ "$FAST_MODE" = "0" ]; then
    cargo clippy --workspace --all-targets --quiet -- -D warnings
    if rustup target list --installed 2>/dev/null | grep -q "x86_64-pc-windows-gnu"; then
        echo "==> [3b/10] Local cross-compile check for Windows (x86_64-pc-windows-gnu)"
        cargo check --target x86_64-pc-windows-gnu -p adapter-win --bins --lib --quiet
    fi
fi

echo "==> [4/8] Runtime invariant check (zero unwrap/expect/panic, zero network deps)"
if grep -rnE '\.(unwrap|expect)\(|panic!\(' crates/*/src/; then
    echo "FAIL: Found forbidden unwrap/expect/panic in crates/*/src/"
    exit 1
fi
if grep -rnE 'reqwest|hyper|tokio|ureq|curl|telemetry|sentry' Cargo.toml crates/*/Cargo.toml; then
    echo "FAIL: Found network/telemetry dependency"
    exit 1
fi

echo "==> [4b] Cửa sổ Cài đặt Linux: phần dữ liệu (không cần màn hình)"
python3 packaging/linux/ev-settings --self-test

echo "==> [5/8] Validate Store XML manifests"
python3 -c "import xml.etree.ElementTree as ET; ET.parse('packaging/linux/io.github.npst6.EV.metainfo.xml'); ET.parse('packaging/windows/AppxManifest.xml'); print('XML_OK')"

if [ "$(uname)" = "Darwin" ]; then
    echo "==> [5b] Ô có gợi ý tự điền (thanh địa chỉ, Spotlight)"
    SUGGEST_DIR="$(mktemp -d)"
    trap 'rm -rf "${SUGGEST_DIR:-}"' EXIT
    swiftc -parse-as-library macos/EnViMenuBarApp/Sources/SuggestionField.swift \
        macos/EnViMenuBarApp/Tests/SuggestionFieldTests.swift -o "$SUGGEST_DIR/thu"
    "$SUGGEST_DIR/thu"
    echo "==> [5c] Bộ gõ khác chạy cùng lúc"
    swiftc -parse-as-library macos/EnViMenuBarApp/Sources/RivalInputMethod.swift \
        macos/EnViMenuBarApp/Tests/RivalInputMethodTests.swift -o "$SUGGEST_DIR/thu-bo-go-khac"
    "$SUGGEST_DIR/thu-bo-go-khac"
    echo "==> [5d] Mã hóa gõ tắt và danh sách ứng dụng"
    swiftc -parse-as-library macos/EnViMenuBarApp/Sources/SecretBox.swift \
        macos/EnViMenuBarApp/Tests/SecretBoxTests.swift -o "$SUGGEST_DIR/thu-ma-hoa"
    "$SUGGEST_DIR/thu-ma-hoa"
    echo "==> [5e] Tab đang điều khiển máy khác"
    swiftc -parse-as-library macos/EnViMenuBarApp/Sources/RemoteTab.swift \
        macos/EnViMenuBarApp/Tests/RemoteTabTests.swift -o "$SUGGEST_DIR/thu-tu-xa"
    "$SUGGEST_DIR/thu-tu-xa"
    echo "==> [5g] Đọc chữ trước con trỏ"
    swiftc -parse-as-library macos/EnViMenuBarApp/Sources/CaretContext.swift \
        macos/EnViMenuBarApp/Tests/CaretContextTests.swift -o "$SUGGEST_DIR/thu-con-tro"
    "$SUGGEST_DIR/thu-con-tro"
    echo "==> [5h] Phím hệ thống đếm được mà EnVi không nhận"
    swiftc -parse-as-library macos/EnViMenuBarApp/Sources/KeyDeliveryWatch.swift \
        macos/EnViMenuBarApp/Tests/KeyDeliveryWatchTests.swift -o "$SUGGEST_DIR/thu-nhan-phim"
    "$SUGGEST_DIR/thu-nhan-phim"
    echo "==> [5f] Cửa sổ Cài đặt: Việt / Anh, Sáng / Tối"
    swiftc -parse-as-library macos/EnViMenuBarApp/Sources/PreferencesWindow.swift \
        macos/EnViMenuBarApp/Sources/SettingsPages.swift \
        macos/EnViMenuBarApp/Tests/SettingsLayoutTests.swift -o "$SUGGEST_DIR/thu-cai-dat"
    "$SUGGEST_DIR/thu-cai-dat"
fi

echo "==> [6/8] 3-OS Parity Gate (icons, Settings GUIs, installers, tray hosts)"
for req in \
    macos/EnViMenuBarApp/Assets/AppIcon-1024.png \
    macos/EnViMenuBarApp/Sources/PreferencesWindow.swift \
    packaging/windows/EnVi.ico \
    crates/adapter-win/src/win32_tray.rs \
    packaging/linux/ev.png \
    packaging/linux/ev-settings \
    packaging/linux/ev.desktop \
    scripts/install-macos.sh \
    scripts/install-windows.ps1 \
    scripts/install-linux.sh \
    packaging/windows/EnVi.iss \
    packaging/windows/EnVi.exe.manifest \
    docs/legal/COPYRIGHT docs/legal/AUTHORS.md docs/legal/CITATION.cff; do
    if [ ! -f "$req" ]; then
        echo "FAIL: Missing required 3-OS release asset: $req"
        exit 1
    fi
done
echo "PARITY_OK"

echo "==> [7/8] Direct download link, TLS 1.2 & SHA-256 installer check"
grep -q "releases/latest/download/EnVi-Setup.exe" docs/index.html || { echo "FAIL: docs/index.html missing direct Windows 1-click installer link"; exit 1; }
grep -q "releases/latest/download/EnVi-macos-arm64.dmg" docs/index.html || { echo "FAIL: docs/index.html missing direct macOS download link"; exit 1; }
grep -q "releases/latest/download/EnVi-linux-x86_64.deb" docs/index.html || { echo "FAIL: docs/index.html missing direct Linux .deb download link"; exit 1; }
grep -q "Tls12" scripts/install-windows.ps1 || { echo "FAIL: install-windows.ps1 missing TLS 1.2 enforcement"; exit 1; }
grep -q "SHA256SUMS.txt" scripts/install-macos.sh || { echo "FAIL: install-macos.sh missing SHA-256 check"; exit 1; }
grep -q "SHA256SUMS.txt" scripts/install-windows.ps1 || { echo "FAIL: install-windows.ps1 missing SHA-256 check"; exit 1; }
grep -q "SHA256SUMS.txt" scripts/install-linux.sh || { echo "FAIL: install-linux.sh missing SHA-256 check"; exit 1; }
echo "LINKS_OK"

echo "==> [8/9] Zero external competitor references & SPDX header check"
if git grep -i -w -E "(unikey|evkey|openkey|gboard|labankey|vietkey)" -- ':!*.wasm' ':!*.bin' ':!*.png' ':!*.icns' ':!*.ico' ':!*.dmg' ':!scripts/verify.sh' ':!docs/DEVELOPMENT_RULES.md' ':!packaging/ios/EnViKeyboardViewController.swift' ':!packaging/ios/Info.plist' >/dev/null 2>&1; then
    echo "FAIL: Found external IME reference in repository"
    exit 1
fi
echo "CLEAN_OK"
python3 packaging/linux/ev_updater.py --self-test
python3 scripts/check-layout.py

echo "==> [9/10] Resource Size Budget Gate (dicts <= 300 KB, WASM <= 450 KB)"
python3 - <<'PY'
import pathlib, sys
en_sz = pathlib.Path("crates/core-ime/src/en_dict.bin").stat().st_size
vn_sz = pathlib.Path("crates/core-ime/src/vn_dict.bin").stat().st_size
wasm_sz = pathlib.Path("docs/envi_wasm.wasm").stat().st_size
dict_total = en_sz + vn_sz
if dict_total > 300 * 1024:
    sys.exit(f"FAIL: Dictionary blobs too large ({dict_total} bytes > 300 KB)")
if wasm_sz > 450 * 1024:
    sys.exit(f"FAIL: docs/envi_wasm.wasm too large ({wasm_sz} bytes > 450 KB)")
print(f"BUDGET_OK (dicts={dict_total // 1024} KB, wasm={wasm_sz // 1024} KB)")
PY

echo "==> [10/10] Anti-Regression & Lessons Learned Guard (Rule #12)"
python3 - <<'PY'
import pathlib, sys

lessons = pathlib.Path("docs/guides/LESSONS.md")
if not lessons.exists() or len(lessons.read_text(encoding="utf-8").splitlines()) < 15:
    sys.exit("FAIL: docs/guides/LESSONS.md missing or truncated")

checks = [
    ("crates/adapter-mac/src/imk_controller.rs", "com.carriez.rustdesk", "RustDesk macOS bundle ID"),
    ("macos/EnViMenuBarApp/Sources/RemoteTab.swift", "remotedesktop.google", "Chrome Remote Desktop URL marker"),
    ("macos/EnViMenuBarApp/Sources/EnViUpdaterAndActions.swift", "org.nspasteboard.TransientType", "Clipboard History privacy marker"),
    ("macos/EnViMenuBarApp/Sources/EnViEventTap.swift", "keyboardEventAutorepeat", "Game/Press-and-Hold auto-repeat bypass"),
    ("macos/EnViMenuBarApp/Sources/EnViConfig.swift", "config.json.bak", "Rolling config.json.bak recovery"),
    ("packaging/android/EnViInputMethodService.kt", "TYPE_MASK_CLASS", "Android URL vs numeric password class guard"),
    ("packaging/android/EnViInputMethodService.kt", "isRemoteDesktopApp", "Android Remote Desktop anti-conflict guard"),
    ("crates/adapter-win/src/win32_tray/tray_helpers.rs", "SendMessageTimeoutW", "Windows non-blocking 15ms browser title guard"),
    ("packaging/linux/ibus-engine-ev", "detect_linux_remote_session", "Linux X11/Wayland Remote Desktop anti-conflict guard"),
    ("packaging/linux/ibus-engine-ev", "select.select", "Linux IBus bounded daemon read timeout"),
    ("macos/EnViMenuBarApp/Sources/EnViEventTap.swift", "envi_mac_is_key_slip", "macOS drops accidental key repeats"),
    ("crates/adapter-win/src/win32_tray/hook.rs", "KeyPress::Slip", "Windows drops accidental key repeats"),
    ("packaging/linux/ibus-engine-ev", "is_slip(keycode", "Linux drops accidental key repeats"),
    ("scripts/install-linux.sh", 'rm -f "$HOME/.config/autostart/ev.desktop"', "Linux login never opens the Settings window"),
    ("packaging/linux/ibus-engine-ev", "_lost_daemon", "Linux keeps the word being typed when the daemon dies"),
    ("crates/adapter-win/src/win32_tray/updater.rs", "apply_engine_settings", "Windows applies every engine setting"),
    ("crates/adapter-linux/src/bin/ev-ime-daemon.rs", "apply_engine_settings", "Linux applies every engine setting"),
    ("crates/adapter-win/src/win32_tray/hook.rs", "hook_looks_dead", "Windows reconnects a dead keyboard hook"),
    ("macos/EnViMenuBarApp/Sources/EnViMenuBarMain.swift", "checkKeyDelivery", "macOS reconnects a deaf event tap"),
    ("crates/adapter-mac/src/imk_controller.rs", "KVK_ANSI_Z", "macOS Ctrl+Option+Z physical keycode guard"),
    ("macos/EnViMenuBarApp/Sources/EnViFocusAndRemote.swift", "TISCopyCurrentKeyboardInputSource", "macOS built-in VN IME auto-yield"),
    ("crates/adapter-win/src/win32_tray/tray_helpers.rs", "SetProcessDpiAwarenessContext", "Windows High-DPI awareness guard"),
    ("crates/adapter-win/src/settings/win/actions.rs", "win32_secret::save", "Windows Settings encrypted atomic config save"),
    ("crates/adapter-win/src/win32_secret.rs", "save_config_atomic", "Windows Settings atomic config save"),
    ("crates/envi-runtime/src/lib.rs", "disabled_macros_are_still_loaded_and_never_wiped_on_save", "Macros never wiped when disabled"),
    ("macos/EnViMenuBarApp/Sources/EnViFocusAndRemote.swift", "config.appInputStates[bundleId] ?? true", "macOS unknown app never inherits English"),
    ("crates/adapter-win/src/win32_tray/hook.rs", "envi_runtime::vietnamese_for_app", "Windows unknown app never inherits English"),
    ("docs/index.html", "envi_wasm.wasm?v=", "Website WASM cache-busting query string"),
    (".github/workflows/release.yml", "macos-15", "Supported GitHub macOS arm64 runner"),
]
for rel, needle, label in checks:
    txt = pathlib.Path(rel).read_text(encoding="utf-8")
    if needle not in txt:
        sys.exit(f"FAIL: Anti-regression guard missing '{needle}' ({label}) in {rel}")

for ps1 in ("scripts/install-windows.ps1",):
    raw = pathlib.Path(ps1).read_bytes()
    if not raw.startswith(b"\xef\xbb\xbf"):
        sys.exit(f"FAIL: Missing UTF-8 BOM on {ps1} (breaks Vietnamese in Windows PowerShell 5.1)")

print("LESSONS_GUARD_OK (all critical past-bug invariants verified)")
PY

echo "PASS: All 10 EnVi verification gates green."
