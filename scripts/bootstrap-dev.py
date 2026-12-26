#!/usr/bin/env python3
"""Kiểm tra nhanh môi trường deploy EnVi trên bất kỳ máy nào (Windows / macOS / Linux)."""

from __future__ import annotations

import platform
import shutil
import subprocess
import sys


def check_cmd(name: str, args: list[str], hint: str) -> bool:
    exe = shutil.which(name)
    if not exe:
        print(f"[THIẾU] {name} — cài bằng: {hint}")
        return False
    res = subprocess.run([exe, *args], capture_output=True, text=True, check=False)
    if res.returncode != 0:
        print(f"[LỖI]   {name}: {(res.stderr or res.stdout).strip().splitlines()[0:1]}")
        return False
    ver = (res.stdout or res.stderr).strip().splitlines()[0]
    print(f"[OK]    {name}: {ver}")
    return True


def main() -> int:
    os_name = platform.system()
    print(f"==> EnVi Multi-Machine Deploy Check ({os_name} {platform.machine()})")
    ok = True
    ok &= check_cmd("git", ["--version"], "https://git-scm.com/downloads")
    ok &= check_cmd("gh", ["auth", "status"], "gh auth login")
    ok &= check_cmd("rustc", ["--version"], "https://rustup.rs")

    rustup = shutil.which("rustup")
    if rustup:
        targets = subprocess.run([rustup, "target", "list", "--installed"], capture_output=True, text=True, check=False)
        if "wasm32-unknown-unknown" in targets.stdout:
            print("[OK]    rustup target: wasm32-unknown-unknown")
        else:
            print("[THIẾU] rustup target wasm32-unknown-unknown — chạy: rustup target add wasm32-unknown-unknown")
            ok = False

    gh = shutil.which("gh")
    if gh:
        sec = subprocess.run(
            [gh, "secret", "list", "--repo", "npst6/EnVi"],
            capture_output=True,
            text=True,
            check=False,
        )
        if sec.returncode == 0 and "ENVI_SIGNING_KEY_PEM" in sec.stdout:
            print("[OK]    GitHub Secret ENVI_SIGNING_KEY_PEM đã sẵn sàng (deploy từ mọi máy không cần khóa local)")
        else:
            print("[CẢNH BÁO] Chưa thấy GitHub Secret ENVI_SIGNING_KEY_PEM — cần nạp khóa hoặc dùng ~/.vnkey-signing/update.key")
            ok = False

    if ok:
        print('READY_TO_DEPLOY: Chạy `python scripts/release.py patch "Mô tả thay đổi"` từ máy này là xong!')
        return 0
    print("NOT_READY: Cài nốt các mục [THIẾU] ở trên rồi chạy lại `python scripts/bootstrap-dev.py`.")
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
