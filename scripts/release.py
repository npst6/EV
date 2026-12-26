#!/usr/bin/env python3
# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
"""One-command end-to-end release automation for EnVi.

Usage:
  python3 scripts/release.py patch "Mô tả thay đổi"
  python3 scripts/release.py minor "Mô tả thay đổi"
  python3 scripts/release.py 1.2.0 "Mô tả thay đổi"
"""

from __future__ import annotations

import hashlib
import os
import pathlib
import platform
import re
import shutil
import subprocess
import sys
import tempfile
import time

ROOT = pathlib.Path(__file__).resolve().parent.parent
REQUIRED_RELEASE_ASSETS = (
    "EnVi-Setup.exe",
    "EnVi-macos-arm64.dmg",
    "EnVi-linux-x86_64.tar.gz",
    "EnVi-linux-x86_64.deb",
    "SHA256SUMS.txt",
)


def find_gh() -> str:
    for path in (
        pathlib.Path("/opt/homebrew/bin/gh"),
        pathlib.Path(r"C:\Program Files\GitHub CLI\gh.exe"),
        pathlib.Path(r"C:\Program Files (x86)\GitHub CLI\gh.exe"),
    ):
        if path.exists():
            return str(path)
    return shutil.which("gh") or "gh"


def find_bash() -> str:
    # Trên Windows ưu tiên Git Bash (tránh WSL C:\Windows\System32\bash.exe).
    if os.name == "nt":
        for path in (
            pathlib.Path(r"C:\Program Files\Git\bin\bash.exe"),
            pathlib.Path(r"C:\Program Files\Git\usr\bin\bash.exe"),
            pathlib.Path(r"C:\Program Files (x86)\Git\bin\bash.exe"),
        ):
            if path.exists():
                return str(path)
    return shutil.which("bash") or "bash"


def wait_for_release_assets(gh: str, tag: str, required: tuple[str, ...], max_wait_s: int = 1500) -> bool:
    """Chờ GitHub Actions dựng xong đủ toàn bộ tệp phát hành của 3 hệ điều hành + SHA256SUMS.txt."""
    deadline = time.time() + max_wait_s
    last_log = 0.0
    while time.time() < deadline:
        probe = subprocess.run(
            [gh, "release", "view", tag, "--repo", "npst6/EnVi", "--json", "assets", "--jq", ".assets[].name"],
            cwd=ROOT,
            text=True,
            capture_output=True,
            check=False,
        )
        present = set(probe.stdout.splitlines()) if probe.returncode == 0 else set()
        missing = [name for name in required if name not in present]
        if not missing:
            return True
        now = time.time()
        if now - last_log >= 30:
            print(f"==> Đang đợi CI tải lên {tag}, còn thiếu: {', '.join(missing)}")
            last_log = now
        time.sleep(10)
    return False


def run(
    cmd: list[str],
    check: bool = True,
    env: dict[str, str] | None = None,
) -> subprocess.CompletedProcess[str]:
    print(f"==> {' '.join(cmd)}")
    return subprocess.run(cmd, cwd=ROOT, text=True, check=check, env=env)


def next_version(current: str, spec: str) -> str:
    if re.fullmatch(r"\d+\.\d+\.\d+", spec):
        return spec
    major, minor, patch = (int(x) for x in current.split("."))
    if spec == "major":
        return f"{major + 1}.0.0"
    if spec == "minor":
        return f"{major}.{minor + 1}.0"
    if spec == "patch":
        return f"{major}.{minor}.{patch + 1}"
    sys.exit(f"Invalid version spec '{spec}' (use patch|minor|major|X.Y.Z)")


def main() -> int:
    if len(sys.argv) < 3:
        sys.exit('Usage: python3 scripts/release.py <patch|minor|major|X.Y.Z> "<commit message>"')

    spec, msg = sys.argv[1], sys.argv[2]
    cargo = ROOT / "Cargo.toml"
    txt = cargo.read_text(encoding="utf-8")
    m = re.search(r'^version\s*=\s*"(\d+\.\d+\.\d+)"', txt, re.M)
    if not m:
        sys.exit("Could not read workspace version from Cargo.toml")
    cur_ver = m.group(1)
    new_ver = next_version(cur_ver, spec)
    print(f"==> Releasing EnVi v{cur_ver} -> v{new_ver}")

    # Thiếu khóa ký thì dừng ngay: bản không có chữ ký sẽ không được mời cập nhật.
    run([sys.executable, "scripts/sign-release.py", "--check-key"])

    # 1. Cập nhật phiên bản nguồn gốc trong Cargo.toml
    cargo.write_text(
        re.sub(r'^(version\s*=\s*")\d+\.\d+\.\d+(")', rf"\g<1>{new_ver}\g<2>", txt, count=1, flags=re.M),
        encoding="utf-8",
    )

    # 1b. Dựng lại WebAssembly cho trang gõ thử để web luôn khớp 100% bộ lõi vừa phát hành.
    run(["cargo", "build", "--release", "--target", "wasm32-unknown-unknown", "-p", "envi-wasm"])
    wasm_src = ROOT / "target" / "wasm32-unknown-unknown" / "release" / "envi_wasm.wasm"
    if wasm_src.exists():
        shutil.copy2(wasm_src, ROOT / "docs" / "envi_wasm.wasm")

    # 2. Chạy Autopilot (đồng bộ 16 manifest, UTF-8 BOM, fmt, README, 14 lá chắn, cổng kiểm chứng)
    run([sys.executable, "scripts/autopilot.py", "--fix"])

    # 3. Run 7-mutant core invariant suite (qua Git Bash trên Windows)
    run([find_bash(), "scripts/mutate-core.sh"])

    # 4. On macOS, rebuild & quietly install /Applications/EnVi.app + build local DMG
    #    (so macOS release assets upload immediately even when GitHub's macos-15 queue is congested)
    staged_dmg: pathlib.Path | None = None
    tmp_dmg_dir: pathlib.Path | None = None
    if platform.system() == "Darwin":
        # Luôn dựng bản Universal (arm64 + x86_64) để máy Mac Intel không bị hỏng khi release.py chạy cục bộ.
        build_env = os.environ.copy()
        build_env["UNIVERSAL"] = "1"
        run(["./macos/EnViMenuBarApp/build_menubar_app.sh"], env=build_env)
        run(["./packaging/macos/build_dmg.sh"])
        dmgs = sorted((ROOT / "dist").glob("EnVi-macos-*.dmg"))
        if dmgs:
            tmp_dmg_dir = pathlib.Path(tempfile.mkdtemp(prefix="vnkey-dmg-"))
            staged_dmg = tmp_dmg_dir / dmgs[0].name
            shutil.copy2(dmgs[0], staged_dmg)
        subprocess.run(["pkill", "-x", "EnVi"], check=False)
        time.sleep(0.4)
        dst = pathlib.Path("/Applications/EnVi.app")
        if dst.exists():
            shutil.rmtree(dst)
        shutil.copytree(ROOT / "dist" / "EnVi.app", dst)
        run(["touch", str(dst)], check=False)
        run(
            [
                "/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister",
                "-f",
                str(dst),
            ],
            check=False,
        )
        run(["open", "-g", str(dst)], check=False)

    # 5. Clean local build artifacts so repo stays lean
    for d in ("target", "dist"):
        p = ROOT / d
        if p.exists():
            shutil.rmtree(p)

    # 6. Commit, tag & push
    run(["git", "add", "-A"])
    run(["git", "commit", "-m", f"{msg} (v{new_ver})"])
    run(["git", "tag", "-a", f"v{new_ver}", "-m", f"EnVi v{new_ver}"])
    run(["git", "push", "origin", "main", f"v{new_ver}"])

    gh = find_gh()
    tag = f"v{new_ver}"

    # 7. Trên macOS: tự gắn DMG dựng cục bộ ngay khi Windows/Linux công bố SHA256SUMS.txt.
    if staged_dmg and tmp_dmg_dir:
        print(f"==> Waiting for GitHub Release {tag} (Windows + Linux) to auto-attach {staged_dmg.name}...")
        try:
            if not wait_for_release_assets(gh, tag, ("SHA256SUMS.txt",), max_wait_s=900):
                sys.stderr.write(f"ERROR: Timed out waiting for GitHub Release {tag} (SHA256SUMS.txt).\n")
                return 1
            sums_path = tmp_dmg_dir / "SHA256SUMS.txt"
            run(
                [gh, "release", "download", tag, "--repo", "npst6/EnVi", "-p", "SHA256SUMS.txt", "-D", str(tmp_dmg_dir), "--clobber"],
                check=False,
            )
            lines = [
                ln for ln in (sums_path.read_text(encoding="utf-8").splitlines() if sums_path.exists() else [])
                if not ln.endswith(f" {staged_dmg.name}") and not ln.endswith(f" *{staged_dmg.name}")
            ]
            digest = hashlib.sha256(staged_dmg.read_bytes()).hexdigest()
            lines.append(f"{digest}  {staged_dmg.name}")
            sums_path.write_text("\n".join(lines) + "\n", encoding="utf-8")
            run(
                [gh, "release", "upload", tag, "--repo", "npst6/EnVi", str(staged_dmg), str(sums_path), "--clobber"],
                check=True,
            )
            print(f"==> Auto-attached {staged_dmg.name} + SHA256SUMS.txt to {tag}.")
        finally:
            shutil.rmtree(tmp_dmg_dir, ignore_errors=True)

    # 7b. Trên mọi HĐH (đặc biệt Windows/Linux): tự đợi GitHub Actions dựng đủ cả 4 tệp + SHA256SUMS.txt.
    print(f"==> Đang đợi GitHub Release {tag} đủ cả 3 nền tảng để tự động ký SHA256SUMS.sig...")
    if not wait_for_release_assets(gh, tag, REQUIRED_RELEASE_ASSETS, max_wait_s=1500):
        sys.stderr.write(f"ERROR: Quá hạn chờ CI dựng đủ 4 tệp phát hành cho {tag}.\n")
        return 1

    # 8. Ký SHA256SUMS bằng khóa giữ ngoài GitHub
    run([sys.executable, "scripts/sign-release.py", tag])

    print(f"RELEASE_OK: EnVi v{new_ver} live on Windows, macOS, Linux & Website.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
