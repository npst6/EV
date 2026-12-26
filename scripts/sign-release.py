#!/usr/bin/env python3
# SPDX-License-Identifier: MIT OR Apache-2.0
"""Ký SHA256SUMS của một release bằng khóa giữ ngoài GitHub: python3 scripts/sign-release.py vX.Y.Z

Vì sao: ai chiếm được GitHub thì thay được cả bộ cài lẫn SHA256SUMS. Ký là xác nhận bản CI vừa
dựng từ đúng commit của máy này; nghi tài khoản GitHub bị chiếm thì ĐỪNG ký.
"""

from __future__ import annotations

import hashlib
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
KEY = pathlib.Path.home() / ".vnkey-signing" / "update.key"
REPO = "npst6/EnVi"
# Bắt buộc đủ cả 3 nền tảng trước khi ký phát hành để không bao giờ ký thiếu bản Linux.
REQUIRED = (
    "EnVi-Setup.exe",
    "EnVi-macos-arm64.dmg",
    "EnVi-linux-x86_64.tar.gz",
    "EnVi-linux-x86_64.deb",
)


def out(*cmd: str) -> bytes:
    return subprocess.run(cmd, cwd=ROOT, check=True, capture_output=True).stdout


def openssl() -> str:
    # macOS: LibreSSL không ký được Ed25519, ưu tiên OpenSSL 3 (Homebrew).
    # Windows: ưu tiên openssl.exe đi kèm Git for Windows.
    candidates = [
        pathlib.Path("/opt/homebrew/opt/openssl/bin/openssl"),
        pathlib.Path(r"C:\Program Files\Git\usr\bin\openssl.exe"),
        pathlib.Path(r"C:\Program Files\Git\mingw64\bin\openssl.exe"),
        pathlib.Path(r"C:\Program Files (x86)\Git\usr\bin\openssl.exe"),
    ]
    for path in candidates:
        if path.exists():
            return str(path)
    return shutil.which("openssl") or "openssl"


def gh_cli() -> str:
    candidates = [
        pathlib.Path("/opt/homebrew/bin/gh"),
        pathlib.Path(r"C:\Program Files\GitHub CLI\gh.exe"),
        pathlib.Path(r"C:\Program Files (x86)\GitHub CLI\gh.exe"),
    ]
    for path in candidates:
        if path.exists():
            return str(path)
    return shutil.which("gh") or "gh"


def check_key() -> None:
    """Khóa trên máy phải khớp khóa công khai nhúng trong app, nếu lệch thì không ai cập nhật được."""
    if not KEY.exists():
        sys.exit(f"Thiếu khóa ký {KEY} (khôi phục từ bản sao lưu; đừng tạo khóa mới).")
    public = out(openssl(), "pkey", "-in", str(KEY), "-pubout", "-outform", "DER")[-32:]
    source = (ROOT / "crates/envi-runtime/src/update.rs").read_text(encoding="utf-8")
    block = re.search(r"UPDATE_PUBLIC_KEY: \[u8; 32\] = \[(.*?)\];", source, re.S)
    embedded = bytes(int(x, 16) for x in re.findall(r"0x([0-9a-f]{2})", block.group(1))) if block else b""
    if public != embedded:
        sys.exit("Khóa trên máy không khớp UPDATE_PUBLIC_KEY trong update.rs.")


def main() -> int:
    if sys.argv[1:] == ["--self-test"]:
        assert openssl(), "openssl path must not be empty"
        assert gh_cli(), "gh path must not be empty"
        assert len(REQUIRED) == 4
        print(f"sign-release self-test: PASS (openssl={openssl()}, gh={gh_cli()})")
        return 0
    if sys.argv[1:] == ["--check-key"]:
        check_key()
        return 0
    if len(sys.argv) != 2 or not re.fullmatch(r"v\d+\.\d+\.\d+", sys.argv[1]):
        sys.exit("Dùng: python3 scripts/sign-release.py vX.Y.Z")
    tag = sys.argv[1]
    check_key()
    local = out("git", "rev-parse", f"{tag}^{{commit}}").decode().strip()
    remote = out("git", "ls-remote", "origin", f"refs/tags/{tag}^{{}}", f"refs/tags/{tag}").decode()
    refs = dict(reversed(line.split()) for line in remote.splitlines())
    if refs.get(f"refs/tags/{tag}^{{}}", refs.get(f"refs/tags/{tag}")) != local:
        sys.exit(f"Tag {tag} trên GitHub không trỏ đúng commit ở máy này, không ký.")

    gh = gh_cli()
    with tempfile.TemporaryDirectory(prefix="envi-sign-") as tmp:
        work = pathlib.Path(tmp)
        out(gh, "release", "download", tag, "--repo", REPO, "-D", tmp)
        sums = (work / "SHA256SUMS.txt").read_bytes()
        listed = set()
        for line in sums.decode().splitlines():
            stripped = line.strip()
            if not stripped:
                continue
            digest, name = stripped.split(maxsplit=1)
            name = pathlib.Path(name.lstrip("*")).name
            if hashlib.sha256((work / name).read_bytes()).hexdigest() != digest.lower():
                sys.exit(f"Mã băm của {name} không khớp, không ký.")
            listed.add(name)
        missing = [n for n in REQUIRED if n not in listed]
        if missing:
            sys.exit(f"Release chưa đủ tệp ({', '.join(missing)}), đợi CI xong rồi chạy lại.")
        message = work / "message"
        message.write_bytes(f"EnVi {tag}\n".encode() + sums)
        signature = work / "SHA256SUMS.sig"
        out(openssl(), "pkeyutl", "-sign", "-rawin", "-inkey", str(KEY), "-in", str(message), "-out", str(signature))
        out(gh, "release", "upload", tag, "--repo", REPO, str(signature), "--clobber")
    print(f"Đã ký {tag}.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
