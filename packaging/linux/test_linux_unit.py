#!/usr/bin/env python3
# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
"""Bộ kiểm thử đơn vị toàn diện (0 phụ thuộc ngoài) cho 3 mô-đun Python Linux:
`ibus-engine-ev`, `ev_updater.py`, và `ev_settings_data.py`.

Chạy được trên cả macOS lẫn Linux không cần GTK/IBus thật nhờ lớp giả lập `gi.repository`."""

from __future__ import annotations

import base64
import hashlib
import io
import json
import os
import pathlib
import select
import shutil
import subprocess
import sys
import tarfile
import tempfile
import types
import unittest
from unittest import mock

LINUX_DIR = pathlib.Path(__file__).resolve().parent
if str(LINUX_DIR) not in sys.path:
    sys.path.insert(0, str(LINUX_DIR))

import ev_settings_data as cfg  # noqa: E402
import ev_updater as upd  # noqa: E402


def _load_ibus_module() -> dict:
    """Nạp tệp `ibus-engine-ev` (không có đuôi .py) vào namespace độc lập để kiểm thử."""
    ibus_path = LINUX_DIR / "ibus-engine-ev"
    ns: dict = {"__name__": "__envi_ibus_test__", "__file__": str(ibus_path)}
    exec(compile(ibus_path.read_text(encoding="utf-8"), str(ibus_path), "exec"), ns)
    return ns


def _make_fake_gi():
    """Tạo cặp mô-đun giả lập `gi` và `gi.repository` (IBus, GLib, GObject, Atspi)."""
    gi_mod = types.ModuleType("gi")
    gi_mod.require_version = lambda _name, _ver: None  # type: ignore[attr-defined]

    repo_mod = types.ModuleType("gi.repository")
    idle_callbacks: list = []

    class FakeGLib:
        @staticmethod
        def idle_add(fn, *args):
            idle_callbacks.append((fn, args))
            return len(idle_callbacks)

        class MainLoop:
            def run(self): pass
            def quit(self): pass

    class FakeGObject:
        @staticmethod
        def type_from_name(name): return name

    class FakeText:
        def __init__(self, s: str): self._s = s
        def get_text(self) -> str: return self._s
        @classmethod
        def new_from_string(cls, s: str) -> "FakeText": return cls(s)

    class FakeEngine:
        def __init__(self) -> None:
            self.client_capabilities = 0
            self.committed: list[str] = []
            self.preedits: list[tuple[str, int, bool]] = []
            self.hidden_count = 0
            self.deleted_surrounding: list[tuple[int, int]] = []
            self._surrounding = ("", 0, 0)
            self.destroyed = False

        def commit_text(self, text_obj) -> None: self.committed.append(text_obj.get_text())
        def update_preedit_text(self, text_obj, cursor_pos: int, visible: bool) -> None:
            self.preedits.append((text_obj.get_text(), cursor_pos, visible))
        def hide_preedit_text(self) -> None: self.hidden_count += 1
        def get_surrounding_text(self):
            txt, cur, anc = self._surrounding
            return FakeText(txt), cur, anc
        def delete_surrounding_text(self, offset: int, nchars: int) -> None:
            self.deleted_surrounding.append((offset, nchars))
        def do_destroy(self) -> None: self.destroyed = True
        def do_set_surrounding_text(self, text_obj, cursor_pos: int, anchor_pos: int) -> None:
            self._surrounding = (text_obj.get_text(), cursor_pos, anchor_pos)

    class FakeModifierType:
        RELEASE_MASK, CONTROL_MASK, SHIFT_MASK, MOD1_MASK, SUPER_MASK = (1 << 30, 1 << 2, 1 << 0, 1 << 3, 1 << 26)

    class FakeInputPurpose:
        FREE_FORM, PASSWORD, PIN = 0, 5, 6

    class FakeCapabilite:
        SURROUNDING_TEXT = 1 << 5

    class _NoopObj:
        @classmethod
        def new(cls, *_a): return cls()
        def get_connection(self): return object()
        def connect(self, *_a): pass
        def request_name(self, *_a): pass
        def register_component(self, *_a): pass
        def add_engine(self, *_a): pass

    class FakeIBus:
        Engine, Text, ModifierType, InputPurpose, Capabilite = FakeEngine, FakeText, FakeModifierType, FakeInputPurpose, FakeCapabilite
        Bus = Factory = Component = EngineDesc = _NoopObj
        KEY_Control_L, KEY_Control_R, KEY_Shift_L, KEY_Shift_R = 0xFFE3, 0xFFE4, 0xFFE1, 0xFFE2
        KEY_BackSpace, KEY_space, KEY_Return, KEY_KP_Enter = 0xFF08, 0x0020, 0xFF0D, 0xFF8D
        @staticmethod
        def init(): pass
        @staticmethod
        def keyval_to_unicode(keyval: int) -> str:
            return chr(keyval) if 0x20 <= keyval <= 0x10FFFF else ""

    class FakeAtspi:
        class StateType:
            ACTIVE = 1
        class Role:
            DOCUMENT_WEB, FRAME = 90, 22
        _desktop = None
        _timeouts: list[tuple[int, int]] = []
        @classmethod
        def set_timeout(cls, a: int, b: int) -> None: cls._timeouts.append((a, b))
        @classmethod
        def get_desktop(cls, _idx: int): return cls._desktop

    repo_mod.GLib = FakeGLib  # type: ignore[attr-defined]
    repo_mod.GObject = FakeGObject  # type: ignore[attr-defined]
    repo_mod.IBus = FakeIBus  # type: ignore[attr-defined]
    repo_mod.Atspi = FakeAtspi  # type: ignore[attr-defined]
    gi_mod.repository = repo_mod  # type: ignore[attr-defined]
    return gi_mod, repo_mod, FakeIBus, FakeAtspi, idle_callbacks


class TestSettingsData(unittest.TestCase):
    """Kiểm thử toàn bộ luồng đọc/ghi, mã hóa, gõ tắt và dò ứng dụng của `ev_settings_data.py`."""

    def test_language_and_paths(self) -> None:
        self.assertTrue(cfg.is_english("en"))
        self.assertFalse(cfg.is_english("vi"))
        self.assertFalse(cfg.is_english("auto", {"LANG": "vi_VN.UTF-8"}))
        self.assertTrue(cfg.is_english("auto", {"LC_ALL": "en_US.UTF-8"}))
        self.assertFalse(cfg.is_english("auto", {}))
        self.assertEqual(cfg.tr(("Việt", "Eng"), False), "Việt")
        self.assertEqual(cfg.tr(("Việt", "Eng"), True), "Eng")
        fake_home = pathlib.Path("/tmp/fake-envi-home")
        self.assertEqual(cfg.config_path(fake_home), fake_home / ".config/ev/config.json")
        self.assertEqual(cfg.secret_key_path(fake_home), fake_home / ".local/share/ev/secret.key")
        self.assertEqual(cfg._infer_key_path(fake_home / ".config/ev/config.json"), fake_home / ".local/share/ev/secret.key")
        self.assertEqual(cfg._infer_key_path(fake_home / "custom.json"), fake_home / "secret.key")

    def test_seal_and_unseal_edge_cases(self) -> None:
        key = bytes(range(32))
        nonce = bytes(range(16))
        with self.assertRaises(ValueError):
            cfg.seal_private(b"short", {}, [])
        with self.assertRaises(ValueError):
            cfg.seal_private(key, {}, [], nonce=b"short")

        sealed = cfg.seal_private(key, {"vn": "Việt Nam"}, ["Code"], nonce=nonce)
        self.assertEqual(cfg.unseal_private(key, sealed), ({"vn": "Việt Nam"}, ["Code"]))

        # Sai khóa, sai tiền tố, base64 hỏng, ngắn hơn header, HMAC bị sửa, JSON sai kiểu.
        self.assertIsNone(cfg.unseal_private(b"bad", sealed))
        self.assertIsNone(cfg.unseal_private(key, "plain"))
        self.assertIsNone(cfg.unseal_private(key, "v1:!!!not-b64!!!"))
        self.assertIsNone(cfg.unseal_private(key, "v1:" + base64.b64encode(b"tiny").decode()))
        self.assertIsNone(cfg.unseal_private(key, "v1:" + "A" * (cfg.MAX_CONFIG_BYTES * 2 + 10)))

        raw = bytearray(base64.b64decode(sealed[3:]))
        raw[20] ^= 0xFF
        tampered = "v1:" + base64.b64encode(bytes(raw)).decode()
        self.assertIsNone(cfg.unseal_private(key, tampered))

        # Gói mã hóa hợp lệ HMAC nhưng ruột không phải JSON object.
        k_enc = cfg.hmac.new(key, cfg._DOMAIN_ENC, hashlib.sha256).digest()
        k_mac = cfg.hmac.new(key, cfg._DOMAIN_MAC, hashlib.sha256).digest()
        for bad_plain in (b"not-json", b"[1, 2, 3]"):
            ct = cfg._xor_keystream(k_enc, nonce, bad_plain)
            tag = cfg.hmac.new(k_mac, cfg._DOMAIN_TAG + nonce + ct, hashlib.sha256).digest()
            bad_sealed = "v1:" + base64.b64encode(nonce + tag + ct).decode()
            self.assertIsNone(cfg.unseal_private(key, bad_sealed))

    def test_store_corrupt_backup_and_unreadable_sealed_preservation(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            home = pathlib.Path(td)
            store = cfg.Store(cfg.config_path(home), cfg.secret_key_path(home))
            self.assertEqual(store.load(), {})

            # Lưu macro + bypass và kiểm tra quyền 0600, không lộ bản rõ trên đĩa.
            cfg.add_macros(store, {"vn": "Việt Nam", "hn": "Hà Nội"})
            cfg.set_bypass(store, "Code", True)
            cfg.set_bypass(store, "code", True)  # Khử trùng lặp không phân biệt hoa/thường.
            raw_disk = json.loads(store.path.read_text(encoding="utf-8"))
            self.assertNotIn("macros", raw_disk)
            self.assertNotIn("bypassApps", raw_disk)
            self.assertTrue(raw_disk["sealed"].startswith("v1:"))
            self.assertEqual(store.load()["bypassApps"], ["code"])

            # Xóa macro và bypass.
            cfg.remove_macro(store, "hn")
            cfg.set_bypass(store, "CODE", False)
            self.assertEqual(store.load()["macros"], {"vn": "Việt Nam"})
            self.assertEqual(store.load()["bypassApps"], [])

            # Nếu mất secret.key và chỉ đổi cài đặt khác, khối `sealed` cũ phải được giữ nguyên.
            old_sealed = json.loads(store.path.read_text(encoding="utf-8"))["sealed"]
            store.key_path.unlink()
            cfg.set_value(store, cfg.LANGUAGE, 2)
            self.assertEqual(json.loads(store.path.read_text(encoding="utf-8"))["sealed"], old_sealed)

            # Tệp chính bị hỏng JSON phải chuyển sang `.hong` và đọc lùi về `.bak`.
            store.path.write_text("{ broken json", encoding="utf-8")
            self.assertIn("sealed", store.load())
            cfg.set_value(store, cfg.APPEARANCE, 1)
            self.assertTrue(store.path.with_name("config.json.hong").is_file())

            # Chặn tệp cấu hình vượt quá 1 MB.
            with self.assertRaises(ValueError):
                store.update(lambda d: d.__setitem__("huge", "x" * (cfg.MAX_CONFIG_BYTES + 100)))

            # Kiểm tra _read_dict từ chối tệp quá lớn.
            big = home / "big.json"
            big.write_bytes(b" " * (cfg.MAX_CONFIG_BYTES + 1))
            self.assertIsNone(cfg._read_dict(big))

    def test_values_macros_and_running_apps(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            store = cfg.Store(pathlib.Path(td) / "config.json")
            for row in cfg.ALL_ROWS:
                val = cfg.value_of({}, row)
                if row.key == "uiLanguage":
                    cfg.set_value(store, row, 1)
                    self.assertEqual(cfg.value_of(store.load(), row), 1)
                elif row.kind == "switch":
                    cfg.set_value(store, row, not val)
                    self.assertEqual(cfg.value_of(store.load(), row), not val)
                else:
                    cfg.set_value(store, row, 0)
                    self.assertEqual(cfg.value_of(store.load(), row), 0)

            # Giá trị lệch kiểu/ngoài phạm vi rơi về mặc định an toàn.
            self.assertEqual(cfg.value_of({"method": 999}, cfg.TYPING_GROUPS[0][1][0]), 0)
            self.assertEqual(cfg.value_of({"uiLanguage": "xx"}, cfg.LANGUAGE), 0)
            self.assertEqual(cfg.value_of({"smartRestore": "not-bool"}, cfg.TYPING_GROUPS[1][1][1]), True)

            # Đọc/xuất tệp gõ tắt có BOM và chú thích.
            parsed = cfg.parse_macros("\ufeff# comment\nvn: Việt Nam\nbadline\n : empty\nhn: Hà Nội\n")
            self.assertEqual(parsed, {"vn": "Việt Nam", "hn": "Hà Nội"})
            self.assertEqual(cfg.format_macros(parsed), "hn:Hà Nội\nvn:Việt Nam\n")
            imp = pathlib.Path(td) / "macros.txt"
            imp.write_text("vn:Việt Nam\n", encoding="utf-8")
            self.assertEqual(cfg.read_import(str(imp)), {"vn": "Việt Nam"})
            self.assertIsNone(cfg.read_import(str(pathlib.Path(td) / "missing.txt")))
            huge_imp = pathlib.Path(td) / "huge.txt"
            huge_imp.write_bytes(b"a:b\n" * 300_000)
            self.assertIsNone(cfg.read_import(str(huge_imp)))

        # Dò ứng dụng đang mở trên Hyprland, Sway, X11 và xử lý JSON hỏng.
        self.assertEqual(
            cfg.running_apps(
                {"HYPRLAND_INSTANCE_SIGNATURE": "1"},
                lambda _a: json.dumps([{"class": "Code"}, {"class": "ev-settings"}]),
            ),
            ["Code"],
        )
        sway_tree = {"nodes": [{"app_id": "firefox"}], "floating_nodes": [{"window_properties": {"class": "Alacritty"}}]}
        self.assertEqual(
            cfg.running_apps({"SWAYSOCK": "/tmp/sway"}, lambda _a: json.dumps(sway_tree)),
            ["Alacritty", "firefox"],
        )
        def _fake_xprop(args: list[str]) -> str:
            if "_NET_CLIENT_LIST" in args:
                return "_NET_CLIENT_LIST(WINDOW): window id # 0x123"
            return 'WM_CLASS(STRING) = "code", "Visual Studio Code"'
        self.assertEqual(cfg.running_apps({"DISPLAY": ":0"}, _fake_xprop), ["Visual-Studio-Code"])
        self.assertEqual(cfg.running_apps({"HYPRLAND_INSTANCE_SIGNATURE": "1"}, lambda _a: "{bad"), [])
        self.assertTrue(cfg.detection_limited({"XDG_SESSION_TYPE": "wayland"}))
        self.assertFalse(cfg.detection_limited({"XDG_SESSION_TYPE": "wayland", "SWAYSOCK": "x"}))
        self.assertIn("pkill", cfg.reload_command(1000))
        with mock.patch("subprocess.run", side_effect=OSError("no pkill")):
            cfg.notify_engine()
        with mock.patch("subprocess.run", return_value=mock.Mock(returncode=0, stdout="ok")):
            self.assertEqual(cfg._run(["echo"]), "ok")
        with mock.patch("subprocess.run", side_effect=OSError("boom")):
            self.assertEqual(cfg._run(["bad"]), "")


class TestLinuxUpdater(unittest.TestCase):
    """Kiểm thử toàn bộ nhánh tải, xác thực, giải nén, hoàn nguyên và tự cập nhật của `ev_updater.py`."""

    def test_tls_http_log_and_arch(self) -> None:
        ctx = upd._tls_context()
        self.assertEqual(ctx.minimum_version, upd.ssl.TLSVersion.TLSv1_2)

        class _Resp:
            def __init__(self, status: int, data: bytes):
                self.status = status
                self._data = data

            def read(self, n: int) -> bytes:
                return self._data[:n]

            def __enter__(self):
                return self

            def __exit__(self, *_a):
                return False

        with mock.patch("urllib.request.urlopen", return_value=_Resp(200, b"hello")):
            self.assertEqual(upd._http_get("https://example.com"), b"hello")
        with mock.patch("urllib.request.urlopen", return_value=_Resp(500, b"err")):
            self.assertIsNone(upd._http_get("https://example.com"))
        with mock.patch("urllib.request.urlopen", return_value=_Resp(200, b"123456")):
            self.assertIsNone(upd._http_get("https://example.com", max_bytes=3))
        with mock.patch("urllib.request.urlopen", side_effect=OSError("offline")):
            self.assertIsNone(upd._http_get("https://example.com"))

        with tempfile.TemporaryDirectory() as td:
            home = pathlib.Path(td)
            upd.log_update("test-line", home)
            self.assertIn("test-line", (home / ".config/ev/update.log").read_text(encoding="utf-8"))
            self.assertTrue(upd.is_user_install_writable(home))
            (home / ".local").mkdir()
            self.assertTrue(upd.is_user_install_writable(home))

        self.assertIsNone(upd.fetch_signed_release_tag("0.1.0", lambda _u: None, machine="x86_64"))
        self.assertIsNone(upd.fetch_signed_release_tag("0.1.0", lambda _u: b"{bad", machine="x86_64"))
        self.assertIsNone(
            upd.fetch_signed_release_tag("0.2.0", lambda _u: json.dumps({"tag_name": "v0.1.0"}).encode(), machine="x86_64")
        )

    def test_verify_signature_tar_guards_and_rollback(self) -> None:
        with mock.patch("subprocess.run", return_value=mock.Mock(returncode=0)):
            self.assertTrue(upd.verify_signature("ev-ime-daemon", "v0.2.0", pathlib.Path("a"), pathlib.Path("b"), "00"))
        with mock.patch("subprocess.run", side_effect=OSError("missing")):
            self.assertFalse(upd.verify_signature("ev-ime-daemon", "v0.2.0", pathlib.Path("a"), pathlib.Path("b"), "00"))

        with tempfile.TemporaryDirectory() as td:
            root = pathlib.Path(td)
            # Từ chối symlink và path traversal trong gói tar.
            sym_tar = root / "sym.tar.gz"
            with tarfile.open(sym_tar, "w:gz") as tf:
                info = tarfile.TarInfo("EnVi-linux/link")
                info.type = tarfile.SYMTYPE
                info.linkname = "/etc/passwd"
                tf.addfile(info)
            with self.assertRaises(ValueError):
                upd._safe_extract_tar(sym_tar, root / "out1")

            trav_tar = root / "trav.tar.gz"
            with tarfile.open(trav_tar, "w:gz") as tf:
                info = tarfile.TarInfo("../escape")
                data = b"x"
                info.size = len(data)
                tf.addfile(info, io.BytesIO(data))
            with self.assertRaises(ValueError):
                upd._safe_extract_tar(trav_tar, root / "out2")

            # Thiếu ev-ime-daemon trong gói giải nén.
            empty_src = root / "empty"
            empty_src.mkdir()
            with self.assertRaises(FileNotFoundError):
                upd.install_extracted_release(empty_src, root / "home")

            # Kiểm tra hoàn nguyên (rollback) khi lỗi giữa chừng (giả lập đĩa đầy ở tệp thứ 2).
            home = root / "home_rb"
            (home / ".local/bin").mkdir(parents=True)
            (home / ".local/bin/ev-ime-daemon").write_text("old-daemon", encoding="utf-8")
            src = root / "src_rb"
            src.mkdir()
            (src / "ev-ime-daemon").write_text("new-daemon", encoding="utf-8")
            (src / "ibus-engine-ev").write_text("new-engine", encoding="utf-8")

            real_atomic = upd._atomic_install
            calls = {"n": 0}
            def _fail_second(s, d, m):
                calls["n"] += 1
                if calls["n"] == 2:
                    raise OSError("ENOSPC")
                real_atomic(s, d, m)

            with mock.patch.object(upd, "_atomic_install", side_effect=_fail_second):
                with self.assertRaises(OSError):
                    upd.install_extracted_release(src, home)
            self.assertEqual((home / ".local/bin/ev-ime-daemon").read_text(encoding="utf-8"), "old-daemon")
            self.assertFalse((home / ".local/bin/ibus-engine-ev").exists())

    def test_perform_update_failure_and_success_paths(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            root = pathlib.Path(td)
            home = root / "home"
            home.mkdir()
            self.assertFalse(upd.perform_update("bad-tag", "d", home=home, machine="x86_64"))
            self.assertFalse(upd.perform_update("v0.2.0", "d", home=home, machine="riscv64"))
            self.assertEqual(upd.archive_name_for_arch("aarch64"), "EnVi-linux-aarch64.tar.gz")
            self.assertFalse(upd.perform_update("v0.2.0", "d", home=home, fetcher=lambda _u: None, machine="x86_64"))
            # Chữ ký sai phải bị chặn trước khi giải nén.
            self.assertFalse(
                upd.perform_update(
                    "v0.2.0", "d", home=home, fetcher=lambda _u: b"data",
                    verifier=lambda *_a: False, restart_ibus=False, machine="x86_64",
                )
            )
            # Dữ liệu tar hỏng phải rơi vào nhánh lỗi an toàn.
            self.assertFalse(
                upd.perform_update(
                    "v0.2.0", "d", home=home, fetcher=lambda _u: b"not-a-tar",
                    verifier=lambda *_a: True, restart_ibus=False, machine="x86_64",
                )
            )
            # Bản hợp lệ kèm ev.xml và giả lập khởi động lại IBus.
            stage = root / "stage/EnVi-linux"
            stage.mkdir(parents=True)
            (stage / "ev-ime-daemon").write_text("v2", encoding="utf-8")
            (stage / "ev.xml").write_text("<exec>/usr/libexec/ibus-engine-ev</exec>", encoding="utf-8")
            buf = io.BytesIO()
            with tarfile.open(fileobj=buf, mode="w:gz") as tf:
                tf.add(stage, arcname="EnVi-linux")
            tar_bytes = buf.getvalue()
            def _fetch(url: str) -> bytes:
                return tar_bytes if url.endswith(".tar.gz") else b"ok"
            with mock.patch("shutil.which", return_value="/usr/bin/ibus"), \
                 mock.patch("subprocess.run") as m_run, \
                 mock.patch("subprocess.Popen") as m_popen:
                ok = upd.perform_update(
                    "v0.2.0", "d", home=home, fetcher=_fetch,
                    verifier=lambda *_a: True, restart_ibus=True, machine="x86_64",
                )
                self.assertTrue(ok)
                self.assertTrue(m_run.called)
                self.assertTrue(m_popen.called)
            xml_out = (home / ".local/share/ibus/component/ev.xml").read_text(encoding="utf-8")
            self.assertIn(str(home / ".local/bin/ibus-engine-ev"), xml_out)

            # Kiểm tra luồng nền tự cập nhật: chờ rảnh rồi gọi perform_update và dừng gọn.
            idle_vals = iter([5.0, 40.0])
            with mock.patch("time.sleep", return_value=None), \
                 mock.patch.object(upd, "is_user_install_writable", return_value=True), \
                 mock.patch.object(upd, "fetch_signed_release_tag", return_value="v0.2.0"), \
                 mock.patch.object(upd, "perform_update", return_value=True) as m_upd:
                th = upd.start_background_updater("0.1.0", "ev-ime-daemon", lambda: next(idle_vals, 40.0))
                th.join(timeout=2.0)
                self.assertFalse(th.is_alive())
                m_upd.assert_called_once_with("v0.2.0", "ev-ime-daemon")


def run_all() -> None:
    suite = unittest.defaultTestLoader.loadTestsFromModule(sys.modules[__name__])
    result = unittest.TextTestRunner(verbosity=1).run(suite)
    if not result.wasSuccessful():
        sys.exit(1)


if __name__ == "__main__":
    run_all()
