#!/usr/bin/env python3
# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
"""Cầu nối nhẹ cho fcitx5 gọi chung tiến trình `ev-ime-daemon` (100% offline, 0 phụ thuộc ngoài).

Hỗ trợ kiểm chứng độc lập bằng `python3 packaging/linux/fcitx5/fcitx5_envi_bridge.py --self-test`.
"""

from __future__ import annotations

import os
import shutil
import subprocess
import sys
from dataclasses import dataclass

KEY_BACKSPACE = 0xFF08
KEY_SPACE = 0x0020
KEY_RETURN = 0xFF0D
KEY_TAB = 0xFF09
KEY_ESCAPE = 0xFF1B
MOD_CTRL = 1 << 2
MOD_ALT = 1 << 3
MOD_SUPER = 1 << 6


@dataclass(frozen=True)
class Fcitx5Action:
    kind: str  # PASS | NOOP | HIDE | PREEDIT | COMMIT
    text: str = ""


def parse_daemon_line(line: str) -> Fcitx5Action:
    """Giải mã 1 dòng phản hồi từ `ev-ime-daemon` thành hành động fcitx5."""
    raw = line.rstrip("\r\n")
    if raw.startswith("PREEDIT|"):
        return Fcitx5Action("PREEDIT", raw[8:])
    if raw.startswith("COMMIT|"):
        return Fcitx5Action("COMMIT", raw[7:])
    if raw in ("PASS", "NOOP", "HIDE"):
        return Fcitx5Action(raw, "")
    return Fcitx5Action("PASS", "")


def find_daemon_binary() -> str | None:
    """Tìm tệp thực thi `ev-ime-daemon` theo thứ tự ưu tiên cài cục bộ -> hệ thống."""
    home = os.path.expanduser("~")
    for cand in (
        os.path.join(home, ".local", "bin", "ev-ime-daemon"),
        "/usr/bin/ev-ime-daemon",
        "/usr/local/bin/ev-ime-daemon",
        shutil.which("ev-ime-daemon") or "",
    ):
        if cand and os.path.isfile(cand) and os.access(cand, os.X_OK):
            return cand
    return None


class Fcitx5EnViBridge:
    """Quản lý vòng đời kết nối dòng tới `ev-ime-daemon` cho mỗi phiên nhập fcitx5."""

    def __init__(self, daemon_cmd: list[str] | None = None) -> None:
        self._daemon_cmd = daemon_cmd
        self._proc: subprocess.Popen[str] | None = None
        self._is_password = False
        self._is_remote = False

    def _ensure_daemon(self) -> subprocess.Popen[str] | None:
        if self._proc is not None and self._proc.poll() is None:
            return self._proc
        cmd = self._daemon_cmd
        if cmd is None:
            bin_path = find_daemon_binary()
            if not bin_path:
                return None
            cmd = [bin_path]
        self._proc = subprocess.Popen(
            cmd,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,
            text=True,
            encoding="utf-8",
            bufsize=1,
        )
        return self._proc

    def _send(self, line: str) -> str:
        proc = self._ensure_daemon()
        if proc is None or proc.stdin is None or proc.stdout is None:
            return "PASS"
        try:
            proc.stdin.write(line + "\n")
            proc.stdin.flush()
            resp = proc.stdout.readline()
            return resp if resp else "PASS"
        except OSError:
            self.close()
            return "PASS"

    def focus_in(self, app_id: str, is_password: bool = False, is_remote: bool = False) -> None:
        self._is_password = is_password
        self._is_remote = is_remote
        safe_app = (app_id or "fcitx5").replace(" ", "_")
        self._send(f"FOCUS {safe_app} {1 if is_password else 0} {1 if is_remote else 0}")

    def reset(self) -> None:
        self._send("RESET")

    def reload_config(self) -> None:
        self._send("RELOAD")

    def process_key(self, keysym: int, state: int, unicode_char: str = "") -> Fcitx5Action:
        # Ô mật khẩu hoặc tổ hợp phím tắt hệ thống: luôn PassThrough tuyệt đối.
        if self._is_password or self._is_remote:
            return Fcitx5Action("PASS")
        if state & (MOD_CTRL | MOD_ALT | MOD_SUPER):
            self.reset()
            return Fcitx5Action("PASS")
        if keysym == KEY_BACKSPACE:
            return parse_daemon_line(self._send("BACKSPACE"))
        if keysym == KEY_SPACE:
            return parse_daemon_line(self._send("SPACE"))
        if keysym in (KEY_RETURN, KEY_TAB, KEY_ESCAPE):
            self.reset()
            return Fcitx5Action("PASS")
        if len(unicode_char) == 1 and unicode_char.isprintable():
            return parse_daemon_line(self._send(f"CHAR {unicode_char}"))
        return Fcitx5Action("PASS")

    def close(self) -> None:
        if self._proc is not None:
            try:
                if self._proc.stdin:
                    self._proc.stdin.write("QUIT\n")
                    self._proc.stdin.flush()
            except OSError:
                pass
            try:
                self._proc.terminate()
                self._proc.wait(timeout=1)
            except Exception:
                pass
            self._proc = None


def self_test() -> None:
    assert parse_daemon_line("PREEDIT|tiếng\n") == Fcitx5Action("PREEDIT", "tiếng")
    assert parse_daemon_line("COMMIT|việt \n") == Fcitx5Action("COMMIT", "việt ")
    assert parse_daemon_line("PASS\n") == Fcitx5Action("PASS")
    assert parse_daemon_line("HIDE\n") == Fcitx5Action("HIDE")
    assert parse_daemon_line("UNKNOWN\n") == Fcitx5Action("PASS")

    # Kiểm tra cầu nối giả lập đầy đủ: ô mật khẩu luôn PASS, gõ thường ra PREEDIT/COMMIT.
    stub_code = (
        "import sys\n"
        "for line in sys.stdin:\n"
        "    s = line.strip()\n"
        "    if s.startswith('FOCUS'): print('EPOCH|1', flush=True)\n"
        "    elif s == 'CHAR a': print('PREEDIT|a', flush=True)\n"
        "    elif s == 'SPACE': print('COMMIT|a ', flush=True)\n"
        "    elif s == 'BACKSPACE': print('HIDE', flush=True)\n"
        "    elif s == 'QUIT': break\n"
        "    else: print('PASS', flush=True)\n"
    )
    bridge = Fcitx5EnViBridge(daemon_cmd=[sys.executable, "-c", stub_code])
    try:
        bridge.focus_in("firefox", is_password=False, is_remote=False)
        assert bridge.process_key(ord("a"), 0, "a") == Fcitx5Action("PREEDIT", "a")
        assert bridge.process_key(KEY_SPACE, 0, " ") == Fcitx5Action("COMMIT", "a ")
        assert bridge.process_key(KEY_BACKSPACE, 0) == Fcitx5Action("HIDE")
        assert bridge.process_key(ord("c"), MOD_CTRL, "c") == Fcitx5Action("PASS")

        # Ô mật khẩu tuyệt đối không chặn hay xử lý.
        bridge.focus_in("firefox", is_password=True, is_remote=False)
        assert bridge.process_key(ord("a"), 0, "a") == Fcitx5Action("PASS")

        # Phiên điều khiển từ xa tự nhường.
        bridge.focus_in("rustdesk", is_password=False, is_remote=True)
        assert bridge.process_key(ord("a"), 0, "a") == Fcitx5Action("PASS")
    finally:
        bridge.close()
    print("FCITX5_BRIDGE_SELF_TEST_OK")


if __name__ == "__main__":
    if "--self-test" in sys.argv:
        self_test()
    else:
        print("Dùng: python3 fcitx5_envi_bridge.py --self-test")
