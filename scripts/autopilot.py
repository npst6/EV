#!/usr/bin/env python3
# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
"""EnVi Autopilot — Self-Healing, Adversarial Deep Audit & Roadmap Generator.

Usage:
  python3 scripts/autopilot.py --audit-only   # Deep 14-shield scan + regenerate OPTIMIZATION_PROPOSALS.md
  python3 scripts/autopilot.py --fix          # Auto-heal (fmt, BOM, cache, README/proposals) + 14-shield scan + 10-gate verify.sh
"""

from __future__ import annotations

import argparse
import datetime
import os
import pathlib
import re
import shutil
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent


def find_bash() -> str:
    # Trên Windows ưu tiên Git Bash trước shutil.which (tránh dính WSL System32\bash.exe thiếu cargo).
    if sys.platform == "win32":
        for c in (
            pathlib.Path(r"C:\Program Files\Git\bin\bash.exe"),
            pathlib.Path(r"C:\Program Files\Git\usr\bin\bash.exe"),
        ):
            if c.exists():
                return str(c)
    return shutil.which("bash") or "bash"


def run_cmd(cmd: list[str], check: bool = False) -> subprocess.CompletedProcess[str]:
    env = os.environ.copy()
    cargo_bin = os.path.expanduser("~/.cargo/bin")
    if cargo_bin not in env.get("PATH", ""):
        env["PATH"] = f"{cargo_bin}{os.pathsep}{env.get('PATH', '')}"
    return subprocess.run(
        cmd, cwd=ROOT, text=True, encoding="utf-8", errors="replace",
        capture_output=True, env=env, check=check,
    )


def read_version() -> str:
    txt = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    m = re.search(r'^version\s*=\s*"([^"]+)"', txt, re.M)
    return m.group(1) if m else "0.0.0"


def auto_heal() -> list[str]:
    """Perform safe, deterministic self-healing fixes across the workspace."""
    actions: list[str] = []

    # 1. Enforce UTF-8 BOM on local PowerShell scripts containing Vietnamese;
    # keep `install-windows.ps1` WITHOUT BOM so `irm ... | iex` works cleanly in PowerShell 5.1.
    for rel in ("scripts/verify.ps1",):
        p = ROOT / rel
        if p.exists():
            raw = p.read_bytes()
            if not raw.startswith(b"\xef\xbb\xbf"):
                p.write_bytes(b"\xef\xbb\xbf" + raw)
                actions.append(f"Tự vá UTF-8 BOM cho `{rel}`")
    inst_ps1 = ROOT / "scripts/install-windows.ps1"
    if inst_ps1.exists():
        raw = inst_ps1.read_bytes()
        if raw.startswith(b"\xef\xbb\xbf"):
            inst_ps1.write_bytes(raw[3:])
            actions.append("Tự gỡ UTF-8 BOM trên `scripts/install-windows.ps1`")

    # 1b. Single-source version & URL sync from Cargo.toml across all platform manifests
    ver = read_version()
    ver_targets = [
        ("docs/index.html", r'"softwareVersion":\s*"[0-9]+\.[0-9]+\.[0-9]+"', f'"softwareVersion": "{ver}"'),
        ("docs/index.html", r'EnVi v[0-9]+\.[0-9]+\.[0-9]+', f'EnVi v{ver}'),
        ("docs/index.html", r'envi_wasm\.wasm\?v=[0-9]+\.[0-9]+\.[0-9]+', f'envi_wasm.wasm?v={ver}'),
        ("docs/index.html", r'\(v[0-9]+\.[0-9]+\.[0-9]+\)', f'(v{ver})'),
        ("docs/index.html", r'Phiên bản mới nhất: v[0-9]+\.[0-9]+\.[0-9]+', f'Phiên bản mới nhất: v{ver}'),
        ("docs/index.html", r'Latest release: v[0-9]+\.[0-9]+\.[0-9]+', f'Latest release: v{ver}'),
        ("macos/EnViMenuBarApp/Info.plist", r'<key>CFBundleShortVersionString</key>\s*<string>[0-9]+\.[0-9]+\.[0-9]+</string>', f'<key>CFBundleShortVersionString</key>\n    <string>{ver}</string>'),
        ("packaging/macos/ev.rb", r'version\s+"[0-9]+\.[0-9]+\.[0-9]+"', f'version "{ver}"'),
        ("packaging/windows/EnVi.iss", r'#define ENVI_VERSION "[0-9]+\.[0-9]+\.[0-9]+"', f'#define ENVI_VERSION "{ver}"'),
        ("packaging/windows/AppxManifest.xml", r'(?<!\w)Version="[0-9]+\.[0-9]+\.[0-9]+\.0"', f'Version="{ver}.0"'),
        ("packaging/linux/build_deb.sh", r'VERSION="[0-9]+\.[0-9]+\.[0-9]+"', f'VERSION="{ver}"'),
        ("packaging/linux/ev.xml", r'<version>[0-9]+\.[0-9]+\.[0-9]+</version>', f'<version>{ver}</version>'),
        ("packaging/linux/ev.xml", r'https://npst6\.github\.io/VnKey/', 'https://npst6.github.io/EnVi/'),
        ("packaging/linux/ibus-engine-ev", r'"[0-9]+\.[0-9]+\.[0-9]+",\s*\n(\s*"MIT)', f'"{ver}",\n\\1'),
        ("packaging/linux/ev_settings_data.py", r'^VERSION = "[0-9]+\.[0-9]+\.[0-9]+"', f'VERSION = "{ver}"'),
        ("packaging/linux/io.github.npst6.EV.metainfo.xml", r'release version="[0-9]+\.[0-9]+\.[0-9]+"', f'release version="{ver}"'),
        ("packaging/linux/snapcraft.yaml", r'version:\s*"[0-9]+\.[0-9]+\.[0-9]+"', f'version: "{ver}"'),
        ("packaging/android/build.gradle.kts", r'versionName\s*=\s*"[0-9]+\.[0-9]+\.[0-9]+"', f'versionName = "{ver}"'),
        ("packaging/ios/EnViOnboardingViewController.swift", r'\?\?\s*"[0-9]+\.[0-9]+\.[0-9]+"', f'?? "{ver}"'),
    ]
    synced = 0
    for rel, pat, repl in ver_targets:
        p = ROOT / rel
        if not p.exists():
            continue
        raw = p.read_bytes()
        has_bom = raw.startswith(b"\xef\xbb\xbf") or rel.endswith(".ps1")
        txt = raw[3:].decode("utf-8") if raw.startswith(b"\xef\xbb\xbf") else raw.decode("utf-8")
        new_txt = re.sub(pat, repl, txt, flags=re.M)
        if new_txt != txt:
            p.write_bytes((b"\xef\xbb\xbf" if has_bom else b"") + new_txt.encode("utf-8"))
            synced += 1
    if synced:
        actions.append(f"Tự đồng bộ phiên bản `v{ver}` & URL trên {synced} manifest đa nền tảng")

    # 2. Clean stray Python bytecode / macOS Finder clutter
    cleaned = 0
    for pattern in ("__pycache__", ".DS_Store"):
        for hit in ROOT.rglob(pattern):
            if ".git" in hit.parts or "target" in hit.parts:
                continue
            if hit.is_dir():
                shutil.rmtree(hit, ignore_errors=True)
            else:
                hit.unlink(missing_ok=True)
            cleaned += 1
    if cleaned:
        actions.append(f"Tự dọn {cleaned} mục rác (`__pycache__` / `.DS_Store`)")

    # 3. Auto-format Rust workspace if cargo fmt is available
    if shutil.which("cargo") or os.path.isfile(os.path.expanduser("~/.cargo/bin/cargo")):
        res = run_cmd(["cargo", "fmt", "--all"])
        if res.returncode == 0:
            actions.append("Đã chuẩn hóa định dạng Rust (`cargo fmt --all`)")

    # 4. Sync README.md, CITATION.cff & CHANGELOG.md
    sync_script = ROOT / "scripts/update-readme.py"
    if sync_script.exists():
        res = run_cmd([sys.executable, str(sync_script)])
        if res.returncode == 0:
            actions.append("Đã đồng bộ `README.md` & `docs/legal/CITATION.cff`")
    changelog_script = ROOT / "scripts/update-changelog.py"
    if changelog_script.exists():
        res = run_cmd([sys.executable, str(changelog_script)])
        if res.returncode == 0:
            actions.append("Đã sinh tự động `CHANGELOG.md` từ Git tags")

    return actions


def adversarial_shield_audit() -> tuple[list[tuple[str, bool, str]], list[str]]:
    """Verify all 14 real-world worst-case shields and collect live weaknesses."""
    shields: list[tuple[str, bool, str]] = []
    findings: list[str] = []

    def check_contains(name: str, rel: str, needle: str, fix_hint: str) -> None:
        p = ROOT / rel
        ok = p.exists() and needle in p.read_text(encoding="utf-8")
        shields.append((name, ok, rel))
        if not ok:
            findings.append(f"**[THIẾU LÁ CHẮN]** {name} (`{rel}`): {fix_hint}")

    def check_absent(name: str, rel: str, needle: str, fix_hint: str) -> None:
        p = ROOT / rel
        ok = p.exists() and needle not in p.read_text(encoding="utf-8")
        shields.append((name, ok, rel))
        if not ok:
            findings.append(f"**[RỦI RO TÁI DIỄN]** {name} (`{rel}`): {fix_hint}")

    # 14 Adversarial Shields across Security, Stability, Anti-Conflict, Performance & UX
    check_contains("macOS AX 50ms Freeze Shield", "macos/EnViMenuBarApp/Sources/EnViFocusAndRemote.swift", "AXUIElementSetMessagingTimeout", "Thêm AXUIElementSetMessagingTimeout(0.05) chống treo khi app đích đứng.")
    check_contains("macOS Chrome Remote Desktop URL Shield", "macos/EnViMenuBarApp/Sources/RemoteTab.swift", "remotedesktop.google", "Khôi phục nhận diện URL Chrome Remote Desktop.")
    check_contains("macOS RustDesk Bundle Shield", "crates/adapter-mac/src/imk_controller.rs", "com.carriez.rustdesk", "Thêm lại com.carriez.rustdesk.")
    check_contains("macOS Game Auto-Repeat Shield", "macos/EnViMenuBarApp/Sources/EnViEventTap.swift", "keyboardEventAutorepeat", "Thêm lại bypass auto-repeat cho game/Press-and-Hold.")
    check_contains("macOS Config Atomic Backup Shield", "macos/EnViMenuBarApp/Sources/EnViConfig.swift", "config.json.bak", "Khôi phục sao lưu config.json.bak 0600.")
    check_contains("macOS Clipboard Privacy Shield", "macos/EnViMenuBarApp/Sources/EnViUpdaterAndActions.swift", "org.nspasteboard.TransientType", "Đánh dấu TransientType khi ghi Clipboard.")
    check_absent("Chromium ConcealedType Anti-Regression", "macos/EnViMenuBarApp/Sources/EnViUpdaterAndActions.swift", "org.nspasteboard.ConcealedType", "Xóa ConcealedType để tránh Chromium chặn đọc clipboard.")
    check_contains("macOS Quiet Menu-Bar Startup", "macos/EnViMenuBarApp/Sources/EnViMenuBarMain.swift", "applicationShouldHandleReopen", "Giữ EnVi chạy gọn trên menu bar khi khởi động.")
    check_contains("Windows Browser Remote Title Shield", "crates/adapter-win/src/win32_tray/tray_helpers.rs", "GetWindowTextW", "Dùng GetWindowTextW đọc trực tiếp từ kernel (~1µs, 0 IPC) để nhận diện tab Remote trên Windows mà không bao giờ treo hook.")
    check_contains("Windows Password Window Class Shield", "crates/adapter-win/src/win32_tray/tray_helpers.rs", "GetClassNameW", "Thêm lại GetClassNameW để phát hiện ô mật khẩu trên Windows.")
    check_absent("Windows Installer Zero Unverified Fallback", "scripts/install-windows.ps1", "raw.githubusercontent.com", "Xóa nhánh tải không kiểm tra SHA-256 trong install-windows.ps1.")
    check_contains("Linux Remote Desktop Probe Shield", "packaging/linux/ibus-engine-ev", "detect_linux_remote_session", "Khôi phục detect_linux_remote_session trên Linux IBus.")
    check_contains("Android Remote Desktop Anti-Conflict", "packaging/android/EnViInputMethodService.kt", "isRemoteDesktopApp", "Khôi phục isRemoteDesktopApp trong EnViInputMethodService.kt.")
    check_contains("macOS Universal Binary Release", ".github/workflows/release.yml", "x86_64-apple-darwin", "Giữ target Universal arm64 + x86_64 trong release.yml.")

    # Check source bloat (warn if any Swift/Rust source file exceeds 1400 lines)
    for ext in ("*.rs", "*.swift"):
        for p in ROOT.rglob(ext):
            if "target" in p.parts or "generated" in p.name:
                continue
            lines = len(p.read_text(encoding="utf-8").splitlines())
            if lines > 1400:
                rel = p.relative_to(ROOT)
                findings.append(f"**[TỆP DÀI]** `{rel}` có {lines} dòng (>1400) — nên tách nhỏ module để dễ bảo trì.")

    return shields, findings


def measure_metrics() -> dict[str, str]:
    en_bin = ROOT / "crates/core-ime/src/en_dict.bin"
    vn_bin = ROOT / "crates/core-ime/src/vn_dict.bin"
    wasm_bin = ROOT / "docs/envi_wasm.wasm"
    lessons_md = ROOT / "docs/guides/LESSONS.md"

    dict_kb = ((en_bin.stat().st_size if en_bin.exists() else 0) + (vn_bin.stat().st_size if vn_bin.exists() else 0)) / 1024
    wasm_kb = (wasm_bin.stat().st_size if wasm_bin.exists() else 0) / 1024
    rust_files = sum(1 for _ in (ROOT / "crates").rglob("*.rs"))
    lesson_rows = sum(1 for ln in lessons_md.read_text(encoding="utf-8").splitlines() if ln.startswith("| 202")) if lessons_md.exists() else 0
    return {
        "version": read_version(),
        "rust_files": str(rust_files),
        "dict_kb": f"{dict_kb:.1f} KiB",
        "wasm_kb": f"{wasm_kb:.1f} KiB",
        "lessons": str(lesson_rows),
    }


def write_proposals(metrics: dict[str, str], shields: list[tuple[str, bool, str]], findings: list[str], heal_actions: list[str]) -> None:
    today = datetime.date.today().isoformat()
    passed = sum(1 for _, ok, _ in shields if ok)
    total = len(shields)

    shield_rows = "\n".join(
        f"| {'PASS' if ok else 'FAIL'} | {name} | `{rel}` |"
        for name, ok, rel in shields
    )
    findings_md = (
        "\n".join(f"- {item}" for item in findings)
        if findings
        else "- **0 phát hiện nghiêm trọng** — Toàn bộ 14 lá chắn tình huống xấu và chuẩn kích thước đều XANH."
    )
    heal_md = (
        "\n".join(f"- {act}" for act in heal_actions)
        if heal_actions
        else "- Chạy ở chế độ chỉ kiểm toán (`--audit-only`)."
    )

    content = f"""# EnVi Autopilot — Báo cáo Tự động hóa & Đề xuất Nâng cấp (`v{metrics['version']}`)

*Tự động sinh ngày {today} bởi `scripts/autopilot.py` (tuân thủ `docs/guides/AUTOPILOT.md`).*

## 1. Chỉ số Sức khỏe Hệ thống

| Chỉ số | Giá trị đo thực tế | Ngưỡng chuẩn |
|---|---|---|
| Phiên bản hiện tại | `v{metrics['version']}` | Đồng bộ 16 manifest |
| Lá chắn tình huống xấu (Adversarial Shields) | **{passed}/{total} PASS** | 14/14 (100%) |
| Số bài học chống tái diễn (`docs/guides/LESSONS.md`) | `{metrics['lessons']}` bài học | Tăng dần, 0 tái diễn |
| Số tệp nguồn Rust (`crates/`) | `{metrics['rust_files']}` tệp | 0 `unwrap`/`panic` |
| Dung lượng từ điển nhị phân (`en + vn`) | `{metrics['dict_kb']}` | ≤ 300 KiB |
| Dung lượng lõi WebAssembly (`docs/envi_wasm.wasm`) | `{metrics['wasm_kb']}` | ≤ 450 KiB |

## 2. Hành động Tự chữa lành vừa thực hiện

{heal_md}

## 3. Phát hiện Bất thường (Tự động rà soát)

{findings_md}

## 4. Bảng kiểm 14 Lá chắn Tình huống Xấu (Đa nền tảng)

| Trạng thái | Lá chắn | Vị trí |
|---|---|---|
{shield_rows}

## 5. Việc cần làm

Xem `docs/guides/TASKS.md` (bảng việc duy nhất).
"""
    (ROOT / "docs/guides/OPTIMIZATION_PROPOSALS.md").write_text(content, encoding="utf-8")


def main() -> int:
    parser = argparse.ArgumentParser(description="EnVi Autopilot self-healing & deep audit engine")
    parser.add_argument("--fix", action="store_true", help="Auto-heal formatting, BOM, caches, docs, and run 10-gate verify.sh")
    parser.add_argument("--audit-only", action="store_true", help="Run adversarial 14-shield audit and regenerate OPTIMIZATION_PROPOSALS.md")
    args = parser.parse_args()

    heal_actions = auto_heal() if args.fix else []
    shields, findings = adversarial_shield_audit()
    metrics = measure_metrics()
    write_proposals(metrics, shields, findings, heal_actions)

    passed = sum(1 for _, ok, _ in shields if ok)
    print(f"EnVi Autopilot v{metrics['version']}: {passed}/{len(shields)} adversarial shields PASS, {len(findings)} findings.")
    for act in heal_actions:
        print(f"  [HEAL] {act}")
    for f in findings:
        print(f"  [FIND] {f}")

    if passed < len(shields):
        return 1

    if args.fix and not args.audit_only:
        print("==> Running 10-gate ./scripts/verify.sh ...")
        v = run_cmd([find_bash(), "scripts/verify.sh"])
        if v.stdout:
            print(v.stdout.strip().splitlines()[-1])
        if v.returncode != 0:
            sys.stderr.write(v.stderr)
            return v.returncode

    print("AUTOPILOT_OK: All self-healing, adversarial shields, and proposals are green.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
