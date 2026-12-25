#!/usr/bin/env bash
# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
# Đo độ phủ kiểm thử (Code Coverage) toàn dự án EnVi — 0 phụ thuộc crate/pip ngoài:
#   - Rust workspace: `-C instrument-coverage` + `llvm-profdata` / `llvm-cov`
#   - Python (Linux settings & updater): thư viện chuẩn `trace`
#   - Swift (macOS, 7 bộ test): `swiftc -profile-generate -profile-coverage-mapping` + `xcrun llvm-cov`
#
# Cách dùng:
#   ./scripts/coverage.sh                  # Chạy tại máy và in bảng tóm tắt
#   ./scripts/coverage.sh --min-core 75    # Bắt buộc độ phủ dòng của `core-ime` >= 75% (dùng cho CI)
set -euo pipefail

export PATH="$HOME/.cargo/bin:$PATH"
ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT_DIR"

MIN_CORE=0
while [ $# -gt 0 ]; do
    case "$1" in
        --min-core)
            MIN_CORE="${2:-0}"
            shift 2
            ;;
        *)
            echo "Tham số không hỗ trợ: $1" >&2
            exit 2
            ;;
    esac
done

COV_DIR="$(mktemp -d)"
COV_TARGET="$COV_DIR/target"
trap 'rm -rf "$COV_DIR"' EXIT

# Tìm bộ công cụ llvm-profdata & llvm-cov (ưu tiên rustup llvm-tools, fallback xcrun trên macOS hoặc hệ thống).
find_llvm_tool() {
    local name="$1"
    local sysroot
    sysroot="$(rustc --print sysroot 2>/dev/null || true)"
    if [ -n "$sysroot" ]; then
        local found
        found="$(find "$sysroot/lib/rustlib" -name "$name" -type f 2>/dev/null | head -n 1 || true)"
        if [ -n "$found" ]; then
            echo "$found"
            return 0
        fi
    fi
    if [ "$(uname)" = "Darwin" ] && xcrun --find "$name" >/dev/null 2>&1; then
        xcrun --find "$name"
        return 0
    fi
    command -v "$name" 2>/dev/null || true
}

LLVM_PROFDATA="$(find_llvm_tool llvm-profdata)"
LLVM_COV="$(find_llvm_tool llvm-cov)"
if [ -z "$LLVM_PROFDATA" ] || [ -z "$LLVM_COV" ]; then
    echo "CẢNH BÁO: thiếu llvm-tools; chạy 'rustup component add llvm-tools-preview' để đo phủ Rust." >&2
    exit 1
fi

SUMMARY_MD="$COV_DIR/summary.md"
{
    echo "## Báo cáo độ phủ kiểm thử (EnVi Coverage)"
    echo ""
    echo "| Thành phần | Độ phủ dòng (Lines) | Độ phủ hàm (Functions) |"
    echo "|---|---:|---:|"
} > "$SUMMARY_MD"

echo "==> [1/3] Đo phủ Rust (workspace)..."
RUST_PROF_DIR="$COV_DIR/rust-prof"
mkdir -p "$RUST_PROF_DIR"
CARGO_TARGET_DIR="$COV_TARGET" \
RUSTFLAGS="-C instrument-coverage" \
LLVM_PROFILE_FILE="$RUST_PROF_DIR/envi-%p-%m.profraw" \
cargo test --workspace --quiet

"$LLVM_PROFDATA" merge -sparse "$RUST_PROF_DIR"/*.profraw -o "$COV_DIR/rust.profdata"

# Thu thập chính xác danh sách binary kiểm thử từ Cargo JSON (tương thích mọi phiên bản Rust/HĐH).
RUST_BINS=()
while IFS= read -r bin; do
    [ -x "$bin" ] && RUST_BINS+=("-object" "$bin")
done < <(
    CARGO_TARGET_DIR="$COV_TARGET" RUSTFLAGS="-C instrument-coverage" \
    cargo test --workspace --no-run --message-format=json 2>/dev/null \
    | python3 -c '
import json, sys
seen = set()
for line in sys.stdin:
    try:
        obj = json.loads(line)
    except Exception:
        continue
    exe = obj.get("executable")
    if exe and exe not in seen:
        seen.add(exe)
        print(exe)
'
)

if [ "${#RUST_BINS[@]}" -eq 0 ]; then
    echo "FAIL: Không tìm thấy binary kiểm thử Rust để đo phủ." >&2
    exit 1
fi

"$LLVM_COV" export --summary-only \
    --instr-profile="$COV_DIR/rust.profdata" \
    --ignore-filename-regex='(/\.cargo/|/rustc/|/tests/|vn_dict_generated\.rs|en_dict_generated\.rs)' \
    "${RUST_BINS[@]}" > "$COV_DIR/rust-cov.json"

python3 - "$COV_DIR/rust-cov.json" "$SUMMARY_MD" "$MIN_CORE" <<'PY'
import json, pathlib, sys

data = json.loads(pathlib.Path(sys.argv[1]).read_text(encoding="utf-8"))
summary_path = pathlib.Path(sys.argv[2])
min_core = float(sys.argv[3])

files = data["data"][0]["files"]
crates: dict[str, list[int]] = {}
hotspots: list[tuple[float, int, str]] = []

for f in files:
    fn = f["filename"]
    if "/crates/" not in fn:
        continue
    rel = fn.split("/crates/", 1)[1]
    crate = rel.split("/", 1)[0]
    ls = f["summary"]["lines"]
    fs = f["summary"]["functions"]
    acc = crates.setdefault(crate, [0, 0, 0, 0])
    acc[0] += ls["covered"]
    acc[1] += ls["count"]
    acc[2] += fs["covered"]
    acc[3] += fs["count"]
    if ls["count"] >= 20 and ls["percent"] < 70.0:
        hotspots.append((ls["percent"], ls["count"] - ls["covered"], f"crates/{rel}"))

lines_out = []
total_lc = total_lt = total_fc = total_ft = 0
core_pct = 0.0
for crate in sorted(crates):
    lc, lt, fc, ft = crates[crate]
    total_lc += lc; total_lt += lt; total_fc += fc; total_ft += ft
    lp = (100.0 * lc / lt) if lt else 100.0
    fp = (100.0 * fc / ft) if ft else 100.0
    if crate == "core-ime":
        core_pct = lp
    lines_out.append(f"| Rust `{crate}` | {lp:.1f}% ({lc}/{lt}) | {fp:.1f}% ({fc}/{ft}) |")

tot_lp = (100.0 * total_lc / total_lt) if total_lt else 0.0
tot_fp = (100.0 * total_fc / total_ft) if total_ft else 0.0
lines_out.append(f"| **Rust Tổng (trừ từ điển sinh)** | **{tot_lp:.1f}%** ({total_lc}/{total_lt}) | **{tot_fp:.1f}%** ({total_fc}/{total_ft}) |")

with summary_path.open("a", encoding="utf-8") as fh:
    fh.write("\n".join(lines_out) + "\n")

if hotspots:
    hotspots.sort(key=lambda x: (-x[1], x[0]))
    print("Top tệp Rust cần bổ sung test (phủ < 70%):")
    for pct, missed, rel in hotspots[:6]:
        print(f"  - {rel}: {pct:.1f}% (chưa phủ {missed} dòng)")

if min_core > 0 and core_pct < min_core:
    sys.exit(f"FAIL: Độ phủ core-ime {core_pct:.1f}% < ngưỡng {min_core:.1f}%")
PY

echo "==> [2/3] Đo phủ Python (ev_settings_data, ev_updater, ibus-engine-ev)..."
python3 - "$SUMMARY_MD" <<'PY'
import ast, pathlib, sys, trace

ROOT = pathlib.Path.cwd()
sys.path.insert(0, str(ROOT / "packaging/linux"))

def executable_lines(path: pathlib.Path) -> set[int]:
    tree = ast.parse(path.read_text(encoding="utf-8"), filename=str(path))
    lines: set[int] = set()
    for node in ast.walk(tree):
        if isinstance(node, ast.stmt) and not isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
            if isinstance(node, ast.Expr) and isinstance(node.value, ast.Constant) and isinstance(node.value.value, str):
                continue
            lines.add(node.lineno)
    return lines

import ev_settings_data, ev_updater  # noqa: E402

tracer = trace.Trace(count=True, trace=False)
tracer.runfunc(ev_updater.self_test)

# Chạy kiểm tra dữ liệu cài đặt Linux (`ev-settings`)
ev_settings_path = ROOT / "packaging/linux/ev-settings"
ns_set: dict = {"__name__": "__cov_probe__", "__file__": str(ev_settings_path)}
exec(compile(ev_settings_path.read_text(encoding="utf-8"), str(ev_settings_path), "exec"), ns_set)
if "self_test" in ns_set:
    tracer.runfunc(ns_set["self_test"])

# Chạy kiểm tra các hàm thuần logic của `ibus-engine-ev` (HeldKey, window_class, is_remote_url, hotkey, surrounding-text)
ibus_path = ROOT / "packaging/linux/ibus-engine-ev"
ns_ibus: dict = {"__name__": "__cov_probe__", "__file__": str(ibus_path)}
exec(compile(ibus_path.read_text(encoding="utf-8"), str(ibus_path), "exec"), ns_ibus)
def _probe_ibus_logic() -> None:
    held = ns_ibus["HeldKey"]()
    assert [held.is_slip(5, t) for t in (1.0, 1.25, 1.8)] == [False, True, False]
    held.release(5)
    assert not held.is_slip(5, 1.9)
    assert ns_ibus["window_class"]("xprop", 'WM_CLASS(STRING) = "code", "Ung Dung"') == "Ung-Dung"
    assert ns_ibus["window_class"]("hyprctl", "Window 1:\n\tclass: kitty\n") == "kitty"
    assert ns_ibus["is_remote_url"]("https://remotedesktop.google.com/access/session/1")
    assert not ns_ibus["is_remote_url"]("https://docs.google.com/document/d/1")
    assert ns_ibus["matches_toggle_hotkey"]("alt+z", "z", False, True, False)
    assert not ns_ibus["matches_toggle_hotkey"]("alt+z", "z", True, False, True)
    assert ns_ibus["matches_toggle_hotkey"]("ctrl+shift+z", "z", True, False, True)
    assert ns_ibus["matches_toggle_hotkey"]("ctrl+shift+e", "e", True, False, True)
    assert ns_ibus["matches_toggle_hotkey"]("ctrl+alt+e", "e", True, True, False)
    assert ns_ibus["extract_word_before_caret"]("xin chao ban", 8, 8) == "chao"
    assert ns_ibus["extract_word_before_caret"]("xin chao ban", 8, 4) == ""
    assert ns_ibus["extract_word_before_caret"]("xin chao ", 9, 9) == ""
tracer.runfunc(_probe_ibus_logic)

results = tracer.results()
counts = results.counts
rows = []
for rel in ("packaging/linux/ev_settings_data.py", "packaging/linux/ev_updater.py", "packaging/linux/ibus-engine-ev"):
    p = (ROOT / rel).resolve()
    exec_lines = executable_lines(p)
    hit = {ln for (fname, ln), c in counts.items() if c > 0 and pathlib.Path(fname).resolve() == p and ln in exec_lines}
    pct = (100.0 * len(hit) / len(exec_lines)) if exec_lines else 100.0
    rows.append(f"| Python `{pathlib.Path(rel).name}` | {pct:.1f}% ({len(hit)}/{len(exec_lines)}) | — |")

with pathlib.Path(sys.argv[1]).open("a", encoding="utf-8") as fh:
    fh.write("\n".join(rows) + "\n")
PY

if [ "$(uname)" = "Darwin" ]; then
    echo "==> [3/3] Đo phủ Swift macOS (8 bộ test song song)..."
    SWIFT_COV_DIR="$COV_DIR/swift"
    mkdir -p "$SWIFT_COV_DIR"
    PIDS=()
    run_swift_cov() {
        local name="$1"; shift
        swiftc -parse-as-library -profile-generate -profile-coverage-mapping "$@" -o "$SWIFT_COV_DIR/$name"
        LLVM_PROFILE_FILE="$SWIFT_COV_DIR/$name.profraw" "$SWIFT_COV_DIR/$name" >/dev/null
    }
    run_swift_cov s1 macos/EnViMenuBarApp/Sources/SuggestionField.swift macos/EnViMenuBarApp/Tests/SuggestionFieldTests.swift & PIDS+=($!)
    run_swift_cov s2 macos/EnViMenuBarApp/Sources/RivalInputMethod.swift macos/EnViMenuBarApp/Tests/RivalInputMethodTests.swift & PIDS+=($!)
    run_swift_cov s3 macos/EnViMenuBarApp/Sources/SecretBox.swift macos/EnViMenuBarApp/Tests/SecretBoxTests.swift & PIDS+=($!)
    run_swift_cov s4 macos/EnViMenuBarApp/Sources/RemoteTab.swift macos/EnViMenuBarApp/Tests/RemoteTabTests.swift & PIDS+=($!)
    run_swift_cov s5 macos/EnViMenuBarApp/Sources/CaretContext.swift macos/EnViMenuBarApp/Tests/CaretContextTests.swift & PIDS+=($!)
    run_swift_cov s6 macos/EnViMenuBarApp/Sources/KeyDeliveryWatch.swift macos/EnViMenuBarApp/Tests/KeyDeliveryWatchTests.swift & PIDS+=($!)
    run_swift_cov s7 macos/EnViMenuBarApp/Sources/PreferencesWindow.swift macos/EnViMenuBarApp/Sources/SettingsPages.swift macos/EnViMenuBarApp/Tests/SettingsLayoutTests.swift & PIDS+=($!)
    run_swift_cov s8 macos/EnViMenuBarApp/Sources/SecretBox.swift macos/EnViMenuBarApp/Sources/EnViConfig.swift macos/EnViMenuBarApp/Tests/EnViConfigTests.swift & PIDS+=($!)
    for pid in "${PIDS[@]}"; do wait "$pid"; done

    xcrun llvm-profdata merge -sparse "$SWIFT_COV_DIR"/*.profraw -o "$SWIFT_COV_DIR/swift.profdata"
    xcrun llvm-cov export --summary-only \
        --instr-profile="$SWIFT_COV_DIR/swift.profdata" \
        --ignore-filename-regex='/Tests/' \
        -object "$SWIFT_COV_DIR/s1" -object "$SWIFT_COV_DIR/s2" -object "$SWIFT_COV_DIR/s3" \
        -object "$SWIFT_COV_DIR/s4" -object "$SWIFT_COV_DIR/s5" -object "$SWIFT_COV_DIR/s6" \
        -object "$SWIFT_COV_DIR/s7" -object "$SWIFT_COV_DIR/s8" > "$SWIFT_COV_DIR/swift-cov.json"
    python3 - "$SWIFT_COV_DIR/swift-cov.json" "$SUMMARY_MD" <<'PY'
import json, pathlib, sys
data = json.loads(pathlib.Path(sys.argv[1]).read_text(encoding="utf-8"))
tot = data["data"][0]["totals"]
ls, fs = tot["lines"], tot["functions"]
with pathlib.Path(sys.argv[2]).open("a", encoding="utf-8") as fh:
    fh.write(f"| Swift macOS (8 bộ test) | {ls['percent']:.1f}% ({ls['covered']}/{ls['count']}) | {fs['percent']:.1f}% ({fs['covered']}/{fs['count']}) |\n")
PY
else
    echo "==> [3/3] Bỏ qua Swift macOS trên Linux."
fi

echo ""
cat "$SUMMARY_MD"
if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then
    cat "$SUMMARY_MD" >> "$GITHUB_STEP_SUMMARY"
fi
echo "COVERAGE_OK"
