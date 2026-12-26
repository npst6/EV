# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
"""Tự cập nhật ngầm trên Linux khi EnVi đang chạy và người dùng ngơi tay.

Mọi bản tải về bắt buộc qua kiểm chữ ký Ed25519 + SHA-256 bằng `ev-ime-daemon --verify-update`.
Chỉ tự cài cho bản cài trong thư mục người dùng (`~/.local`); bản cài toàn máy không bật hộp hỏi root."""

from __future__ import annotations

import hashlib
import json
import os
import pathlib
import platform
import re
import shutil
import ssl
import subprocess
import sys
import tarfile
import tempfile
import threading
import time
import urllib.request
from typing import Callable

REPO = "npst6/EnVi"
ARCHIVE_NAME = "EnVi-linux-x86_64.tar.gz"
TAG_RE = re.compile(r"^v([0-9]+)\.([0-9]+)\.([0-9]+)$")
CHECK_DELAY_S = 5.0
CHECK_INTERVAL_S = 900.0
IDLE_THRESHOLD_S = 15.0
RETRY_BACKOFF_S = 600.0


SUPPORTED_ARCHES = ("x86_64", "amd64", "aarch64", "arm64")


def archive_name_for_arch(machine: str | None = None) -> str | None:
    """Trả về tên gói `.tar.gz` khớp kiến trúc hiện tại (x86_64 hoặc aarch64), từ chối kiến trúc lạ."""
    arch = (machine if machine is not None else platform.machine()).strip().lower()
    if arch in ("x86_64", "amd64"):
        return "EnVi-linux-x86_64.tar.gz"
    if arch in ("aarch64", "arm64"):
        return "EnVi-linux-aarch64.tar.gz"
    return None


def is_supported_arch(machine: str | None = None) -> bool:
    return archive_name_for_arch(machine) is not None


def parse_version(tag: str) -> tuple[int, int, int] | None:
    m = TAG_RE.match(tag.strip())
    if not m:
        return None
    return (int(m.group(1)), int(m.group(2)), int(m.group(3)))


def is_newer_version(remote_tag: str, current_version: str) -> bool:
    remote = parse_version(remote_tag)
    cur_norm = current_version.strip()
    if not cur_norm.startswith("v"):
        cur_norm = f"v{cur_norm}"
    local = parse_version(cur_norm)
    return remote is not None and local is not None and remote > local


def _tls_context() -> ssl.SSLContext:
    ctx = ssl.create_default_context()
    ctx.minimum_version = ssl.TLSVersion.TLSv1_2
    return ctx


def _http_get(
    url: str, timeout: float = 20.0, max_bytes: int = 32 * 1024 * 1024, accept: str | None = None
) -> bytes | None:
    headers = {"User-Agent": "EnVi-AutoUpdater"}
    if accept:
        headers["Accept"] = accept
    req = urllib.request.Request(url, headers=headers)
    try:
        with urllib.request.urlopen(req, timeout=timeout, context=_tls_context()) as resp:
            if getattr(resp, "status", 200) != 200:
                return None
            data = resp.read(max_bytes + 1)
            return None if len(data) > max_bytes else data
    except Exception:
        return None


def log_update(line: str, home: pathlib.Path | None = None) -> None:
    root = (home or pathlib.Path.home()) / ".config" / "ev"
    try:
        root.mkdir(parents=True, exist_ok=True)
        with (root / "update.log").open("a", encoding="utf-8") as fh:
            fh.write(f"unix={int(time.time())} {line}\n")
    except OSError:
        pass


def fetch_signed_release_tag(
    current_version: str,
    fetcher: Callable[[str], bytes | None] = _http_get,
    machine: str | None = None,
) -> str | None:
    archive_name = archive_name_for_arch(machine)
    if not archive_name:
        return None
    # Tránh giới hạn 60 req/giờ của api.github.com khi dùng fetcher thật.
    if fetcher is _http_get:
        raw = _http_get(f"https://github.com/{REPO}/releases/latest", accept="application/json")
        if not raw:
            return None
        try:
            tag = json.loads(raw.decode("utf-8")).get("tag_name")
        except Exception:
            return None
        if not isinstance(tag, str) or not is_newer_version(tag, current_version):
            return None
        base = f"https://github.com/{REPO}/releases/download/{tag}"
        sums = _http_get(f"{base}/SHA256SUMS.txt", max_bytes=64 * 1024)
        sig = _http_get(f"{base}/SHA256SUMS.sig", max_bytes=4 * 1024)
        if sums and sig and len(sig) == 64 and archive_name in sums.decode("utf-8", errors="ignore"):
            return tag
        return None
    raw = fetcher(f"https://api.github.com/repos/{REPO}/releases/latest")
    if not raw:
        return None
    try:
        payload = json.loads(raw.decode("utf-8"))
    except Exception:
        return None
    tag = payload.get("tag_name")
    if not isinstance(tag, str) or not is_newer_version(tag, current_version):
        return None
    assets = {a.get("name") for a in payload.get("assets", []) if isinstance(a, dict)}
    if {archive_name, "SHA256SUMS.txt", "SHA256SUMS.sig"}.issubset(assets):
        return tag
    return None


def is_user_install_writable(home: pathlib.Path | None = None) -> bool:
    """Cho phép tự cập nhật ngầm cho cả bản cài `~/.local` lẫn bản cài `.deb` (`/usr/bin`):
    khi cài từ `.deb`, bản cập nhật sẽ ghi vào `~/.local` và IBus tự ưu tiên `~/.local/share/ibus/component/ev.xml`
    mà không bao giờ cần `sudo` hay hỏi mật khẩu."""
    h = home or pathlib.Path.home()
    local_bin = h / ".local" / "bin"
    daemon = local_bin / "ev-ime-daemon"
    engine = local_bin / "ibus-engine-ev"
    if daemon.is_file() and engine.is_file():
        return os.access(local_bin, os.W_OK) and os.access(daemon, os.W_OK) and os.access(engine, os.W_OK)
    # Bản cài .deb toàn hệ thống: chỉ cần thư mục ~/.local hoặc $HOME ghi được.
    local_dir = h / ".local"
    if local_dir.exists():
        return os.access(local_dir, os.W_OK)
    return h.is_dir() and os.access(h, os.W_OK)


def verify_signature(
    daemon_bin: str,
    tag: str,
    sums_path: pathlib.Path,
    sig_path: pathlib.Path,
    actual_sha: str,
    archive_name: str = ARCHIVE_NAME,
) -> bool:
    try:
        res = subprocess.run(
            [daemon_bin, "--verify-update", tag, str(sums_path), str(sig_path), archive_name, actual_sha],
            capture_output=True,
            timeout=10,
            check=False,
        )
        return res.returncode == 0
    except Exception:
        return False


def _safe_extract_tar(archive: pathlib.Path, dest: pathlib.Path) -> pathlib.Path:
    root = dest.resolve()
    with tarfile.open(archive, "r:gz") as tf:
        for member in tf.getmembers():
            if member.issym() or member.islnk() or member.isdev():
                raise ValueError("unsafe tar member type")
            target = (root / member.name).resolve()
            if target != root and root not in target.parents:
                raise ValueError("tar path traversal")
        tf.extractall(root)
    return root / "EnVi-linux"


def _atomic_install(src: pathlib.Path, dst: pathlib.Path, mode: int) -> None:
    dst.parent.mkdir(parents=True, exist_ok=True)
    tmp = dst.parent / f".{dst.name}.envi-new.{os.getpid()}"
    try:
        shutil.copyfile(src, tmp)
        os.chmod(tmp, mode)
        os.replace(tmp, dst)
    finally:
        if tmp.exists():
            try:
                tmp.unlink()
            except OSError:
                pass


def install_extracted_release(src_dir: pathlib.Path, home: pathlib.Path) -> None:
    """Cài đặt các tệp bản mới kèm cơ chế hoàn nguyên (rollback) nếu lỗi giữa chừng (ví dụ đĩa đầy)."""
    if not (src_dir / "ev-ime-daemon").is_file():
        raise FileNotFoundError("ev-ime-daemon missing from release archive")
    mapping = [
        ("ev-ime-daemon", home / ".local/bin/ev-ime-daemon", 0o755),
        ("ibus-engine-ev", home / ".local/bin/ibus-engine-ev", 0o755),
        ("ev-settings", home / ".local/bin/ev-settings", 0o755),
        ("ev_settings_data.py", home / ".local/lib/ev-ime/ev_settings_data.py", 0o644),
        ("ev_settings_gtk.py", home / ".local/lib/ev-ime/ev_settings_gtk.py", 0o644),
        ("ev_updater.py", home / ".local/lib/ev-ime/ev_updater.py", 0o644),
        ("libadapter_linux.so", home / ".local/lib/libadapter_linux.so", 0o644),
        ("ev.png", home / ".local/share/icons/hicolor/256x256/apps/ev.png", 0o644),
        ("io.github.npst6.EV.metainfo.xml", home / ".local/share/metainfo/io.github.npst6.EV.metainfo.xml", 0o644),
        ("ev.desktop", home / ".local/share/applications/ev.desktop", 0o644),
    ]
    backups: list[tuple[pathlib.Path, pathlib.Path]] = []
    created_new: list[pathlib.Path] = []
    try:
        for rel, dst, mode in mapping:
            cand = src_dir / rel
            if not cand.is_file():
                continue
            if dst.is_file():
                bak = dst.parent / f".{dst.name}.envi-bak.{os.getpid()}"
                shutil.copy2(dst, bak)
                backups.append((dst, bak))
            else:
                created_new.append(dst)
            _atomic_install(cand, dst, mode)
        ev_xml = src_dir / "ev.xml"
        if ev_xml.is_file():
            xml_dst = home / ".local/share/ibus/component/ev.xml"
            xml_dst.parent.mkdir(parents=True, exist_ok=True)
            if xml_dst.is_file():
                bak = xml_dst.parent / f".ev.xml.envi-bak.{os.getpid()}"
                shutil.copy2(xml_dst, bak)
                backups.append((xml_dst, bak))
            else:
                created_new.append(xml_dst)
            text = ev_xml.read_text(encoding="utf-8")
            text = text.replace("/usr/libexec/ibus-engine-ev", str(home / ".local/bin/ibus-engine-ev"))
            text = text.replace("/usr/share/icons/hicolor/256x256/apps/ev.png", str(home / ".local/share/icons/hicolor/256x256/apps/ev.png"))
            tmp = xml_dst.parent / f".ev.xml.envi-new.{os.getpid()}"
            try:
                tmp.write_text(text, encoding="utf-8")
                os.replace(tmp, xml_dst)
            finally:
                if tmp.exists():
                    try:
                        tmp.unlink()
                    except OSError:
                        pass
    except Exception:
        # Hoàn nguyên toàn bộ các tệp đã ghi đè để không bao giờ để lại bản cài dở dang.
        for dst, bak in reversed(backups):
            try:
                if bak.is_file():
                    os.replace(bak, dst)
            except OSError:
                pass
        for dst in reversed(created_new):
            try:
                if dst.is_file():
                    dst.unlink()
            except OSError:
                pass
        raise
    finally:
        for _dst, bak in backups:
            if bak.is_file():
                try:
                    bak.unlink()
                except OSError:
                    pass


def perform_update(
    tag: str,
    daemon_bin: str,
    home: pathlib.Path | None = None,
    fetcher: Callable[[str], bytes | None] = _http_get,
    verifier: Callable[[str, str, pathlib.Path, pathlib.Path, str], bool] = verify_signature,
    restart_ibus: bool = True,
    machine: str | None = None,
) -> bool:
    archive_name = archive_name_for_arch(machine)
    if not archive_name or parse_version(tag) is None:
        return False
    target_home = home or pathlib.Path.home()
    if not is_user_install_writable(target_home):
        return False
    base = f"https://github.com/{REPO}/releases/download/{tag}"
    sums = fetcher(f"{base}/SHA256SUMS.txt")
    sig = fetcher(f"{base}/SHA256SUMS.sig")
    tar_bytes = fetcher(f"{base}/{archive_name}")
    if not sums or not sig or not tar_bytes:
        log_update(f"loi-tai {tag}", target_home)
        return False
    sha = hashlib.sha256(tar_bytes).hexdigest()
    tmp_dir = pathlib.Path(tempfile.mkdtemp(prefix="envi-update-"))
    os.chmod(tmp_dir, 0o700)
    try:
        sums_path = tmp_dir / "SHA256SUMS.txt"
        sig_path = tmp_dir / "SHA256SUMS.sig"
        tar_path = tmp_dir / archive_name
        sums_path.write_bytes(sums)
        sig_path.write_bytes(sig)
        tar_path.write_bytes(tar_bytes)
        sig_ok = (
            verifier(daemon_bin, tag, sums_path, sig_path, sha, archive_name)
            if verifier is verify_signature
            else verifier(daemon_bin, tag, sums_path, sig_path, sha)
        )
        if not sig_ok:
            log_update(f"chu-ky-khong-hop-le {tag}", target_home)
            return False
        src_dir = _safe_extract_tar(tar_path, tmp_dir / "extract")
        install_extracted_release(src_dir, target_home)
        log_update(f"da-cap-nhat {tag}", target_home)
        if restart_ibus and shutil.which("ibus"):
            subprocess.run(["ibus", "write-cache"], capture_output=True, timeout=10, check=False)
            subprocess.Popen(
                ["ibus", "restart"],
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
                start_new_session=True,
            )
        return True
    except Exception:
        log_update(f"loi-cai {tag}", target_home)
        return False
    finally:
        shutil.rmtree(tmp_dir, ignore_errors=True)


def start_background_updater(
    current_version: str,
    daemon_bin: str,
    idle_seconds: Callable[[], float],
) -> threading.Thread:
    def _worker() -> None:
        time.sleep(CHECK_DELAY_S)
        retry_after = 0.0
        while True:
            now = time.monotonic()
            if now >= retry_after and is_user_install_writable():
                tag = fetch_signed_release_tag(current_version)
                if tag:
                    while idle_seconds() < IDLE_THRESHOLD_S:
                        time.sleep(5.0)
                    if not perform_update(tag, daemon_bin):
                        retry_after = time.monotonic() + RETRY_BACKOFF_S
                    else:
                        return
            time.sleep(CHECK_INTERVAL_S)

    thread = threading.Thread(target=_worker, name="envi-linux-updater", daemon=True)
    thread.start()
    return thread


def self_test() -> None:
    assert is_newer_version("v0.2.0", "0.1.0")
    assert not is_newer_version("v0.1.0", "0.1.0")
    assert not is_newer_version("v0.2.0;rm -rf /", "0.1.0")

    ok_json = json.dumps({
        "tag_name": "v0.2.0",
        "assets": [{"name": ARCHIVE_NAME}, {"name": "SHA256SUMS.txt"}, {"name": "SHA256SUMS.sig"}],
    }).encode()
    assert is_supported_arch("x86_64")
    assert is_supported_arch("aarch64")
    assert not is_supported_arch("riscv64")
    assert archive_name_for_arch("aarch64") == "EnVi-linux-aarch64.tar.gz"
    assert fetch_signed_release_tag("0.1.0", lambda _u: ok_json, machine="x86_64") == "v0.2.0"
    assert fetch_signed_release_tag("0.1.0", lambda _u: ok_json, machine="aarch64") is None
    assert fetch_signed_release_tag("0.1.0", lambda _u: ok_json, machine="riscv64") is None
    unsigned_json = json.dumps({
        "tag_name": "v0.2.0",
        "assets": [{"name": ARCHIVE_NAME}, {"name": "SHA256SUMS.txt"}],
    }).encode()
    assert fetch_signed_release_tag("0.1.0", lambda _u: unsigned_json, machine="x86_64") is None

    with tempfile.TemporaryDirectory() as td:
        root = pathlib.Path(td)
        fake_home = root / "home"
        (fake_home / ".local/bin").mkdir(parents=True)
        (fake_home / ".local/bin/ev-ime-daemon").write_text("old", encoding="utf-8")
        (fake_home / ".local/bin/ibus-engine-ev").write_text("old", encoding="utf-8")
        assert is_user_install_writable(fake_home)

        # Build a valid tar.gz in memory.
        stage = root / "stage" / "EnVi-linux"
        stage.mkdir(parents=True)
        (stage / "ev-ime-daemon").write_text("new-daemon", encoding="utf-8")
        (stage / "ibus-engine-ev").write_text("new-engine", encoding="utf-8")
        (stage / "ev_updater.py").write_text("# new", encoding="utf-8")
        tar_file = root / ARCHIVE_NAME
        with tarfile.open(tar_file, "w:gz") as tf:
            tf.add(stage, arcname="EnVi-linux")
        payloads = {
            f"https://github.com/{REPO}/releases/download/v0.2.0/SHA256SUMS.txt": b"abc",
            f"https://github.com/{REPO}/releases/download/v0.2.0/SHA256SUMS.sig": b"sig",
            f"https://github.com/{REPO}/releases/download/v0.2.0/{ARCHIVE_NAME}": tar_file.read_bytes(),
        }

        # Bad signature must NOT overwrite existing binaries.
        assert not perform_update(
            "v0.2.0", "ev-ime-daemon", home=fake_home,
            fetcher=payloads.get, verifier=lambda *_a: False, restart_ibus=False, machine="x86_64",
        )
        assert (fake_home / ".local/bin/ev-ime-daemon").read_text(encoding="utf-8") == "old"

        # Unsupported arch must be skipped cleanly.
        assert not perform_update(
            "v0.2.0", "ev-ime-daemon", home=fake_home,
            fetcher=payloads.get, verifier=lambda *_a: True, restart_ibus=False, machine="riscv64",
        )
        assert (fake_home / ".local/bin/ev-ime-daemon").read_text(encoding="utf-8") == "old"

        # Valid signature atomically installs new binaries.
        assert perform_update(
            "v0.2.0", "ev-ime-daemon", home=fake_home,
            fetcher=payloads.get, verifier=lambda *_a: True, restart_ibus=False, machine="x86_64",
        )
        assert (fake_home / ".local/bin/ev-ime-daemon").read_text(encoding="utf-8") == "new-daemon"
        assert (fake_home / ".local/lib/ev-ime/ev_updater.py").read_text(encoding="utf-8") == "# new"

        # Rollback: nếu lỗi xảy ra khi đang cài tệp thứ 2, tệp thứ 1 phải được hoàn nguyên về bản cũ.
        rb_stage = root / "rb_stage"
        rb_stage.mkdir()
        (rb_stage / "ev-ime-daemon").write_text("v3-daemon", encoding="utf-8")
        (rb_stage / "ibus-engine-ev").write_text("v3-engine", encoding="utf-8")
        orig_atomic = _atomic_install

        def _failing_on_engine(src: pathlib.Path, dst: pathlib.Path, mode: int) -> None:
            if dst.name == "ibus-engine-ev":
                raise OSError("simulated ENOSPC")
            orig_atomic(src, dst, mode)

        globals()["_atomic_install"] = _failing_on_engine
        try:
            try:
                install_extracted_release(rb_stage, fake_home)
                raise AssertionError("expected simulated ENOSPC")
            except OSError:
                pass
        finally:
            globals()["_atomic_install"] = orig_atomic
        assert (fake_home / ".local/bin/ev-ime-daemon").read_text(encoding="utf-8") == "new-daemon"
        assert (fake_home / ".local/bin/ibus-engine-ev").read_text(encoding="utf-8") == "new-engine"

        # Người dùng cài từ `.deb` (/usr/bin) chưa có `~/.local/bin` vẫn tự cập nhật ngầm sang `~/.local` không cần sudo.
        deb_home = root / "deb_home"
        deb_home.mkdir()
        assert is_user_install_writable(deb_home)
        assert perform_update(
            "v0.2.0", "ev-ime-daemon", home=deb_home,
            fetcher=payloads.get, verifier=lambda *_a: True, restart_ibus=False, machine="x86_64",
        )
        assert (deb_home / ".local/bin/ev-ime-daemon").read_text(encoding="utf-8") == "new-daemon"

        # Traversal tar must be rejected.
        bad_tar = root / "bad.tar.gz"
        with tarfile.open(bad_tar, "w:gz") as tf:
            info = tarfile.TarInfo(name="../escape.txt")
            info.size = 1
            import io
            tf.addfile(info, io.BytesIO(b"x"))
        try:
            _safe_extract_tar(bad_tar, root / "out")
            raise AssertionError("traversal tar must fail")
        except ValueError:
            pass


if __name__ == "__main__":
    if "--self-test" in sys.argv:
        self_test()
        print("EV_UPDATER_SELF_TEST_OK")
