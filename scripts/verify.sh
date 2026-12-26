#!/usr/bin/env bash
# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
# Bộ kiểm chứng 10 cổng tối ưu song song cho EnVi (`--fast` ~3s, mặc định ~15s, `--cov` đo phủ toàn dự án).
set -euo pipefail

export PATH="$HOME/.cargo/bin:$PATH"
ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT_DIR"

T_START="$(python3 -c 'import time; print(time.time())')"
FAST_MODE=0
COV_MODE=0
ONLY_TARGET=""
while [ $# -gt 0 ]; do
    case "$1" in
        --fast) FAST_MODE=1; shift ;;
        --cov)  COV_MODE=1; shift ;;
        --only) ONLY_TARGET="${2:-}"; shift 2 ;;
        *)      shift ;;
    esac
done

WORK_TMP="$(mktemp -d)"
trap 'rm -rf "$WORK_TMP"' EXIT

# Chế độ `--only <mục>`: chạy lại ĐÚNG phần vừa sửa trong 1–3 giây để tiết kiệm thời gian.
if [ -n "$ONLY_TARGET" ]; then
    case "$ONLY_TARGET" in
        static)
            cargo fmt --all -- --check
            python3 scripts/check-layout.py
            python3 scripts/check-lessons-guard.py
            python3 scripts/autopilot.py --audit-only
            ;;
        core)   cargo test -p ime-protocol -p core-ime -p envi-runtime --quiet ;;
        clippy)
            cargo clippy --workspace --all-targets --quiet -- -D warnings
            if rustup target list --installed 2>/dev/null | grep -qx "x86_64-pc-windows-gnu"; then
                cargo check --target x86_64-pc-windows-gnu -p adapter-win --bins --lib --quiet
            fi
            ;;
        linux)
            cargo test -p adapter-linux --quiet
            python3 packaging/linux/ev-settings --self-test
            python3 packaging/linux/ev_updater.py --self-test
            ;;
        win)
            cargo test -p adapter-win --quiet
            if rustup target list --installed 2>/dev/null | grep -qx "x86_64-pc-windows-gnu"; then
                cargo clippy --target x86_64-pc-windows-gnu -p adapter-win --bin EnVi --quiet -- -D warnings
            fi
            ;;
        swift)
            SWIFT_PIDS=()
            run_swift_one() { local bin="$WORK_TMP/$1"; shift; swiftc -parse-as-library "$@" -o "$bin" && "$bin"; }
            run_swift_one t1 macos/EnViMenuBarApp/Sources/SuggestionField.swift macos/EnViMenuBarApp/Tests/SuggestionFieldTests.swift & SWIFT_PIDS+=($!)
            run_swift_one t2 macos/EnViMenuBarApp/Sources/RivalInputMethod.swift macos/EnViMenuBarApp/Tests/RivalInputMethodTests.swift & SWIFT_PIDS+=($!)
            run_swift_one t3 macos/EnViMenuBarApp/Sources/SecretBox.swift macos/EnViMenuBarApp/Tests/SecretBoxTests.swift & SWIFT_PIDS+=($!)
            run_swift_one t4 macos/EnViMenuBarApp/Sources/RemoteTab.swift macos/EnViMenuBarApp/Tests/RemoteTabTests.swift & SWIFT_PIDS+=($!)
            run_swift_one t5 macos/EnViMenuBarApp/Sources/CaretContext.swift macos/EnViMenuBarApp/Tests/CaretContextTests.swift & SWIFT_PIDS+=($!)
            run_swift_one t6 macos/EnViMenuBarApp/Sources/KeyDeliveryWatch.swift macos/EnViMenuBarApp/Tests/KeyDeliveryWatchTests.swift & SWIFT_PIDS+=($!)
            run_swift_one t7 macos/EnViMenuBarApp/Sources/PreferencesWindow.swift macos/EnViMenuBarApp/Sources/SettingsPages.swift macos/EnViMenuBarApp/Tests/SettingsLayoutTests.swift & SWIFT_PIDS+=($!)
            run_swift_one t8 macos/EnViMenuBarApp/Sources/SecretBox.swift macos/EnViMenuBarApp/Sources/EnViConfig.swift macos/EnViMenuBarApp/Tests/EnViConfigTests.swift & SWIFT_PIDS+=($!)
            for sp in "${SWIFT_PIDS[@]}"; do wait "$sp"; done
            ;;
        cov)    ./scripts/coverage.sh ;;
        *)      cargo test --workspace "$ONLY_TARGET" --quiet ;;
    esac
    ELAPSED="$(python3 -c "import time; print(f'{time.time() - float(${T_START}):.1f}s')")"
    echo "PASS: --only ${ONLY_TARGET} (${ELAPSED})."
    exit 0
fi

echo "==> [1/10] cargo fmt + khởi chạy song song các cổng tĩnh, Python và Swift..."
cargo fmt --all -- --check

# Gom toàn bộ các cổng không phụ thuộc build Rust (4..10 + Python) chạy song song ở nền.
run_static_gates() {
    if grep -rnE '\.(unwrap|expect)\(|panic!\(' crates/*/src/; then
        echo "FAIL: Found forbidden unwrap/expect/panic in crates/*/src/"
        return 1
    fi
    if grep -rnE 'reqwest|hyper|tokio|ureq|curl|telemetry|sentry' Cargo.toml crates/*/Cargo.toml; then
        echo "FAIL: Found network/telemetry dependency"
        return 1
    fi
    python3 packaging/linux/ev-settings --self-test >/dev/null
    python3 packaging/linux/ev_updater.py --self-test >/dev/null
    python3 packaging/linux/fcitx5/fcitx5_envi_bridge.py --self-test >/dev/null
    python3 packaging/linux/test_linux_unit.py >/dev/null
    python3 packaging/linux/test_linux_ibus_unit.py >/dev/null
    python3 -m py_compile packaging/linux/ibus-engine-ev packaging/linux/ev-settings \
        packaging/linux/ev_settings_data.py packaging/linux/ev_settings_gtk.py \
        packaging/linux/ev_updater.py packaging/linux/test_linux_unit.py \
        packaging/linux/test_linux_ibus_unit.py \
        packaging/linux/fcitx5/fcitx5_envi_bridge.py \
        scripts/autopilot.py scripts/check-lessons-guard.py \
        scripts/check-layout.py scripts/release.py scripts/sign-release.py
    python3 -c "import xml.etree.ElementTree as ET; ET.parse('packaging/linux/io.github.npst6.EV.metainfo.xml'); ET.parse('packaging/windows/AppxManifest.xml')"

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
        [ -f "$req" ] || { echo "FAIL: Missing required 3-OS release asset: $req"; return 1; }
    done

    grep -q "releases/latest/download/EnVi-Setup.exe" docs/index.html || { echo "FAIL: missing Windows link"; return 1; }
    grep -q "releases/latest/download/EnVi-macos-arm64.dmg" docs/index.html || { echo "FAIL: missing macOS link"; return 1; }
    grep -q "releases/latest/download/EnVi-linux-x86_64.deb" docs/index.html || { echo "FAIL: missing Linux link"; return 1; }
    grep -q "Tls12" scripts/install-windows.ps1 || { echo "FAIL: install-windows.ps1 missing TLS 1.2"; return 1; }
    for sc in scripts/install-macos.sh scripts/install-windows.ps1 scripts/install-linux.sh; do
        grep -q "SHA256SUMS.txt" "$sc" || { echo "FAIL: $sc missing SHA-256 check"; return 1; }
    done

    if git grep -i -w -E "(unikey|evkey|openkey|gboard|labankey|vietkey)" -- ':!*.wasm' ':!*.bin' ':!*.png' ':!*.icns' ':!*.ico' ':!*.dmg' ':!scripts/verify.sh' ':!docs/DEVELOPMENT_RULES.md' ':!packaging/ios/EnViKeyboardViewController.swift' ':!packaging/ios/Info.plist' >/dev/null 2>&1; then
        echo "FAIL: Found external IME reference in repository"
        return 1
    fi
    python3 scripts/check-layout.py >/dev/null
    python3 - <<'PY'
import pathlib, sys
en_sz = pathlib.Path("crates/core-ime/src/en_dict.bin").stat().st_size
vn_sz = pathlib.Path("crates/core-ime/src/vn_dict.bin").stat().st_size
wasm_sz = pathlib.Path("docs/envi_wasm.wasm").stat().st_size
if en_sz + vn_sz > 300 * 1024:
    sys.exit(f"FAIL: Dictionary blobs too large ({en_sz + vn_sz} > 300 KB)")
if wasm_sz > 450 * 1024:
    sys.exit(f"FAIL: docs/envi_wasm.wasm too large ({wasm_sz} > 450 KB)")
PY
    python3 scripts/check-lessons-guard.py
}

run_static_gates > "$WORK_TMP/static.log" 2>&1 &
PID_STATIC=$!

# Biên dịch & chạy song song cả 7 bộ test Swift macOS (giảm từ ~20s xuống ~3.5s).
PID_SWIFT=""
if [ "$(uname)" = "Darwin" ] && [ "$FAST_MODE" = "0" ]; then
    (
        SWIFT_PIDS=()
        run_swift_suite() {
            local bin="$WORK_TMP/$1"; shift
            swiftc -parse-as-library "$@" -o "$bin" && "$bin"
        }
        run_swift_suite t1 macos/EnViMenuBarApp/Sources/SuggestionField.swift macos/EnViMenuBarApp/Tests/SuggestionFieldTests.swift & SWIFT_PIDS+=($!)
        run_swift_suite t2 macos/EnViMenuBarApp/Sources/RivalInputMethod.swift macos/EnViMenuBarApp/Tests/RivalInputMethodTests.swift & SWIFT_PIDS+=($!)
        run_swift_suite t3 macos/EnViMenuBarApp/Sources/SecretBox.swift macos/EnViMenuBarApp/Tests/SecretBoxTests.swift & SWIFT_PIDS+=($!)
        run_swift_suite t4 macos/EnViMenuBarApp/Sources/RemoteTab.swift macos/EnViMenuBarApp/Tests/RemoteTabTests.swift & SWIFT_PIDS+=($!)
        run_swift_suite t5 macos/EnViMenuBarApp/Sources/CaretContext.swift macos/EnViMenuBarApp/Tests/CaretContextTests.swift & SWIFT_PIDS+=($!)
        run_swift_suite t6 macos/EnViMenuBarApp/Sources/KeyDeliveryWatch.swift macos/EnViMenuBarApp/Tests/KeyDeliveryWatchTests.swift & SWIFT_PIDS+=($!)
        run_swift_suite t7 macos/EnViMenuBarApp/Sources/PreferencesWindow.swift macos/EnViMenuBarApp/Sources/SettingsPages.swift macos/EnViMenuBarApp/Tests/SettingsLayoutTests.swift & SWIFT_PIDS+=($!)
        run_swift_suite t8 macos/EnViMenuBarApp/Sources/SecretBox.swift macos/EnViMenuBarApp/Sources/EnViConfig.swift macos/EnViMenuBarApp/Tests/EnViConfigTests.swift & SWIFT_PIDS+=($!)
        for sp in "${SWIFT_PIDS[@]}"; do wait "$sp"; done
    ) > "$WORK_TMP/swift.log" 2>&1 &
    PID_SWIFT=$!
fi

echo "==> [2/10] cargo test --workspace"
if [ "$FAST_MODE" = "1" ]; then
    cargo test -p core-ime -p ime-protocol --quiet
else
    cargo test --workspace --quiet
fi

if [ "$FAST_MODE" = "0" ]; then
    echo "==> [3/10] cargo clippy --workspace --all-targets -- -D warnings"
    cargo clippy --workspace --all-targets --quiet -- -D warnings
    if rustup target list --installed 2>/dev/null | grep -qx "x86_64-pc-windows-gnu"; then
        echo "==> [3b/10] Local cross-compile check for Windows (x86_64-pc-windows-gnu)"
        cargo check --target x86_64-pc-windows-gnu -p adapter-win --bins --lib --quiet
    fi
fi

# Thu kết quả các luồng song song (static + 7 bộ Swift).
if ! wait "$PID_STATIC"; then
    cat "$WORK_TMP/static.log"
    exit 1
fi
cat "$WORK_TMP/static.log"

if [ -n "$PID_SWIFT" ]; then
    echo "==> [4..10/10] Kết quả 7 bộ test Swift macOS (chạy song song):"
    if ! wait "$PID_SWIFT"; then
        cat "$WORK_TMP/swift.log"
        exit 1
    fi
    cat "$WORK_TMP/swift.log"
fi

if [ "$COV_MODE" = "1" ]; then
    ./scripts/coverage.sh
fi

ELAPSED="$(python3 -c "import time; print(f'{time.time() - float(${T_START}):.1f}s')")"
echo "PASS: All 10 EnVi verification gates green (${ELAPSED})."
