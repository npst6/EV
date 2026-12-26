# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
"""Phần dữ liệu của cửa sổ Cài đặt Linux: đọc, ghi, chữ, danh sách hàng.

Không nạp GTK để `ev-settings --self-test` chạy được khi không có màn hình (kể cả trên macOS)."""

from __future__ import annotations

import base64
import hashlib
import hmac
import json
import os
import pathlib
import re
import secrets
import subprocess
import tempfile
from dataclasses import dataclass

VERSION = "1.0.55"
RELEASES_URL = "https://github.com/npst6/EnVi/releases/latest"
ISSUES_URL = "https://github.com/npst6/EnVi/issues"
# Bộ lõi bỏ qua tệp lớn hơn mức này (crates/envi-runtime), nên không được ghi quá.
MAX_CONFIG_BYTES = 1_048_576
MAX_IMPORT_BYTES = 1_000_000
# Định dạng mã hóa xác thực cho gõ tắt và danh sách ứng dụng (khớp linux_secret.rs).
SEALED_PREFIX = "v1:"
SECRET_KEY_LEN = 32
_NONCE_LEN = 16
_TAG_LEN = 32
_DOMAIN_ENC = b"envi-enc-v1"
_DOMAIN_MAC = b"envi-mac-v1"
_DOMAIN_TAG = b"envi-sealed-v1"

# Đúng thứ tự "Trang" trong docs/guides/GIAO-DIEN.md: (mã, vi, en, biểu tượng, ô màu).
PAGES = (
    ("typing", "Gõ phím", "Typing", "input-keyboard-symbolic", "blue"),
    ("macros", "Gõ tắt", "Macros", "insert-text-symbolic", "indigo"),
    ("apps", "Ứng dụng", "Apps", "view-grid-symbolic", "green"),
    ("system", "Hệ thống", "System", "emblem-system-symbolic", "gray"),
    ("about", "Thông tin", "About", "dialog-information-symbolic", "teal"),
)

_BLACK = "rgba(0,0,0,{})"
_WHITE = "rgba(255,255,255,{})"
# (sáng, tối) theo bảng màu của GIAO-DIEN.md (thẻ trắng nổi trên nền xám nhẹ khớp macOS).
PALETTE = {
    "window": ("#F5F5F7", "#1E1E1E"),
    "side": ("#EFEFF2", "#2A2A2C"),
    "card": ("#FFFFFF", "#282828"),
    "line": (_BLACK.format("0.10"), _WHITE.format("0.12")),
    "text": (_BLACK.format("0.85"), _WHITE.format("0.85")),
    "text2": (_BLACK.format("0.55"), _WHITE.format("0.60")),
    "hover": (_BLACK.format("0.03"), _WHITE.format("0.045")),
    "button": (_BLACK.format("0.06"), _WHITE.format("0.10")),
    "off": (_BLACK.format("0.12"), _WHITE.format("0.18")),
    "accent": ("#0088FF", "#0091FF"),
    "blue": ("#0088FF", "#0091FF"),
    "indigo": ("#6155F5", "#6D7CFF"),
    "green": ("#34C759", "#30D158"),
    "gray": ("#8E8E93", "#98989D"),
    "teal": ("#00C3D0", "#00D2E0"),
}


@dataclass(frozen=True)
class Row:
    """Một hàng cài đặt. `key` là tên khóa JSON, trùng bản Mac."""

    key: str
    kind: str  # "switch" | "segment" | "choice"
    title: tuple[str, str]
    subtitle: tuple[str, str] | None = None
    options: tuple[tuple[str, str], ...] = ()


# Chỉ liệt kê thứ bộ gõ Linux thật sự đọc (envi_runtime::parse_config_json + ev-ime-daemon).
ENABLED = Row(
    "vietnameseEnabled", "switch", ("Gõ tiếng Việt", "Vietnamese Input"),
    ("Bộ gõ chạy hoàn toàn trên máy này, không gửi phím đi đâu", "Runs entirely on this computer; no keys are ever sent"),
)

HOTKEY_VALUES = ("ctrl+shift", "alt+z", "ctrl+shift+z", "ctrl+shift+e", "ctrl+alt+e")

TYPING_GROUPS: tuple[tuple[tuple[str, str], tuple[Row, ...]], ...] = (
    (("Cơ bản", "Basics"), (
        Row("method", "segment", ("Kiểu gõ", "Input Method"),
            ("Telex: aa → â, s → sắc · VNI: a6 → â, 1 → sắc", "Telex: aa → â, s → acute · VNI: a6 → â, 1 → acute"),
            (("Telex", "Telex"), ("VNI", "VNI"), ("VIQR", "VIQR"))),
        Row("toggleHotkey", "choice", ("Phím chuyển Việt – Anh", "Switch Shortcut"),
            ("Bấm rồi nhả cùng lúc để đổi nhanh giữa tiếng Việt và tiếng Anh",
             "Press and release together to switch between Vietnamese and English"),
            (
                ("Ctrl + Shift (Mặc định)", "Ctrl + Shift (Default)"),
                ("Alt + Z", "Alt + Z"),
                ("Ctrl + Shift + Z", "Ctrl + Shift + Z"),
                ("Ctrl + Shift + E", "Ctrl + Shift + E"),
                ("Ctrl + Alt + E", "Ctrl + Alt + E"),
            )),
    )),
    (("Đặt dấu và chính tả", "Tones and spelling"), (
        Row("modernTone", "switch", ("Đặt dấu kiểu mới (hoà, thuý)", "Modern Tone Marks (hoà, thuý)"),
            ("Tắt thì gõ ra hòa, thúy", "Turn off for hòa, thúy")),
        Row("smartRestore", "switch", ("Giữ nguyên từ tiếng Anh", "Keep English Words"),
            ("Không đặt dấu vào từ tiếng Anh và địa chỉ web", "No tone marks on English words and web addresses")),
        Row("autoCorrect", "switch", ("Tự sửa lỗi gõ nhầm", "Fix Typos"),
            ("Sửa khi gõ đảo phím, nhầm g và gh", "Fixes swapped keys and g / gh mix-ups")),
    )),
    (("Nâng cao", "Advanced"), (
        Row("autoCapitalize", "switch", ("Viết hoa đầu câu", "Capitalize sentences"),
            ("Sau . ! ? và dấu cách, hoặc sau Enter", "After . ! ? plus space, or after Enter")),
        Row("quickTyping", "switch", ("Gõ nhanh phụ âm", "Quick consonants"),
            ("cc → ch, nn → ng, f → ph, j → gi; cuối từ g → ng, h → nh",
             "cc → ch, nn → ng, f → ph, j → gi; final g → ng, h → nh")),
        Row("escRestoreRaw", "switch", ("Bấm ESC khôi phục chữ gốc", "Press ESC to Restore Raw Text"),
            ("Hoàn tác 1 chạm về phím gốc khi đang gõ từ có dấu",
             "One-tap restore to raw ASCII while typing an accented word")),
        Row("wStandaloneUHorn", "switch", ("Gõ W đứng riêng ra chữ ư", "Standalone W → ư (Telex)"),
            ("Bật: gõ w hoặc tw ra ư/tư · Tắt: chỉ dùng uw", "On: w / tw → ư / tư · Off: require uw")),
        Row("remoteMode", "choice", ("Điều khiển từ xa", "Remote Desktop"),
            ("Chọn gõ trực tiếp nếu máy từ xa chưa cài bộ gõ Việt", "Choose direct typing if the remote PC has no VN IME"),
            (("Tự nhường máy từ xa", "Yield to remote IME"), ("Gõ trực tiếp từ máy này", "Type directly from here"))),
    )),
)

MACRO_ENABLED = Row("macroEnabled", "switch", ("Bật gõ tắt", "Text Shortcuts"),
                    ("Gõ từ tắt rồi bấm phím cách", "Type a shortcut, then press Space"))

APPEARANCE = Row("appearanceMode", "segment", ("Giao diện", "Appearance"),
                 ("Mặc định theo máy tính", "Follows this computer by default"),
                 (("Hệ thống", "System"), ("Sáng", "Light"), ("Tối", "Dark")))
LANGUAGE = Row("uiLanguage", "choice", ("Ngôn ngữ ứng dụng", "App Language"), None,
               (("Hệ thống", "System"), ("Tiếng Việt", "Tiếng Việt"), ("English", "English")))
LANGUAGE_VALUES = ("auto", "vi", "en")

ALL_ROWS = (ENABLED, MACRO_ENABLED, APPEARANCE, LANGUAGE) + tuple(r for _, rows in TYPING_GROUPS for r in rows)

# Mặc định trùng bộ lõi, để công tắc hiện đúng việc bộ gõ đang làm khi tệp chưa có khóa.
DEFAULTS = {
    "vietnameseEnabled": True, "method": 0, "toggleHotkey": "ctrl+shift", "modernTone": 1,
    "smartRestore": True, "autoCorrect": True, "autoCapitalize": False, "quickTyping": False,
    "escRestoreRaw": False,
    "wStandaloneUHorn": True, "remoteMode": 0, "macroEnabled": True, "appearanceMode": 0,
    "uiLanguage": "auto",
}

TEXT = {
    "title": ("Cài đặt EnVi", "EnVi Settings"),
    "macro_list": ("Danh sách từ gõ tắt", "Saved Macros"),
    "import": ("Nhập…", "Import…"),
    "export": ("Xuất…", "Export…"),
    "delete": ("Xóa", "Remove"),
    "add": ("Thêm", "Add"),
    "shortcut": ("Từ tắt (vd: vn)", "Shortcut (vn)"),
    "replacement": ("Nội dung thay thế (vd: Việt Nam)", "Replacement (e.g. Việt Nam)"),
    "macro_empty": ("Chưa có từ gõ tắt. Nhập ở hàng dưới rồi bấm Thêm.", "No macros yet. Add one below."),
    "import_bad": ("Không đọc được tệp (cần tệp chữ UTF-8, dưới 1 MB)", "Could not read the file (UTF-8 text under 1 MB)"),
    "import_none": ("Tệp không có dòng nào dạng từ tắt:nội dung", "No shortcut:text lines found"),
    "imported": ("Đã nhập {} từ gõ tắt", "Imported {} macros"),
    "export_bad": ("Không ghi được tệp", "Could not write the file"),
    "apps_intro": ("Ứng dụng trong danh sách này luôn gõ tiếng Anh. Ô mật khẩu đã tự bỏ qua.",
                   "Apps in this list always type English. Password fields are skipped automatically."),
    "apps_empty": ("Chọn ứng dụng ở hàng dưới rồi bấm Thêm.", "Pick an app below, then press Add."),
    "apps_open": ("Ứng dụng đang mở", "Open app"),
    "apps_installed": ("Ứng dụng đã cài", "Installed app"),
    "apps_limited": (
        "Trên Wayland, hệ thống không cho bộ gõ biết mọi ứng dụng đang dùng, nên danh sách chỉ chắc chắn "
        "có tác dụng với ứng dụng chạy qua X11.",
        "On Wayland the system does not tell the keyboard every active app, so this list only reliably "
        "applies to apps running through X11.",
    ),
    "updates": ("Cập nhật", "Updates"),
    "updates_sub": ("Tự cài khi máy rảnh, luôn kiểm chữ ký", "Installs when idle, always signature-checked"),
    "check": ("Mở trang tải", "Open Page"),
    "version": ("Phiên bản", "Version"),
    "privacy": ("Mọi phím gõ chỉ xử lý trên máy này, không gửi đi đâu",
                "Keystrokes are processed on this computer only, never sent anywhere"),
    "report": ("Gặp lỗi gõ?", "Typing glitch?"),
    "report_sub": ("Ghi lại phím đã bấm và chữ bạn muốn, rồi gửi ở trang báo lỗi",
                   "Note the keys you pressed and the text you wanted, then report it"),
    "report_btn": ("Báo lỗi", "Report"),
    "save_failed": ("Không lưu được cài đặt: {}", "Could not save settings: {}"),
}


def is_english(lang: str, env: dict | None = None) -> bool:
    if lang in ("en", "vi"):
        return lang == "en"
    env = os.environ if env is None else env
    for name in ("LC_ALL", "LC_MESSAGES", "LANG"):
        if env.get(name):
            return not env[name].lower().startswith("vi")
    return False


def tr(pair: tuple[str, str], en: bool) -> str:
    return pair[1] if en else pair[0]


def config_path(home: pathlib.Path | None = None) -> pathlib.Path:
    return (home or pathlib.Path.home()) / ".config" / "ev" / "config.json"


def secret_key_path(home: pathlib.Path | None = None) -> pathlib.Path:
    """Đường dẫn tệp khóa 32 byte riêng của người dùng, không cần hộp thoại keyring."""
    return (home or pathlib.Path.home()) / ".local" / "share" / "ev" / "secret.key"


def _infer_key_path(cfg_path: pathlib.Path) -> pathlib.Path:
    """Suy ra vị trí tệp khóa tương ứng với `cfg_path` (tách biệt sạch khi chạy test bằng HOME tạm)."""
    if len(cfg_path.parts) >= 3 and cfg_path.parts[-3:] == (".config", "ev", "config.json"):
        return cfg_path.parents[2] / ".local" / "share" / "ev" / "secret.key"
    return cfg_path.parent / "secret.key"


def _load_secret_key(path: pathlib.Path) -> bytes | None:
    """Đọc khóa gốc 32 byte; trả None nếu thiếu tệp hoặc sai kích thước."""
    try:
        if path.stat().st_size != SECRET_KEY_LEN:
            return None
        raw = path.read_bytes()
    except OSError:
        return None
    return raw if len(raw) == SECRET_KEY_LEN else None


def _load_or_create_secret_key(path: pathlib.Path) -> bytes:
    """Trả về khóa 32 byte hiện có hoặc sinh mới nguyên tử với quyền 0600."""
    existing = _load_secret_key(path)
    if existing is not None:
        return existing
    path.parent.mkdir(parents=True, exist_ok=True)
    try:
        os.chmod(path.parent, 0o700)
    except OSError:
        pass
    key = secrets.token_bytes(SECRET_KEY_LEN)
    _write_private(path, key)
    return key


def _xor_keystream(k_enc: bytes, nonce: bytes, data: bytes) -> bytes:
    """Tạo dòng khóa SHA-256-CTR và XOR với dữ liệu (khớp từng byte với Rust)."""
    out = bytearray(len(data))
    offset = 0
    counter = 0
    while offset < len(data):
        ks = hashlib.sha256(k_enc + nonce + counter.to_bytes(4, "big")).digest()
        chunk = data[offset:offset + 32]
        for idx, byte in enumerate(chunk):
            out[offset + idx] = byte ^ ks[idx]
        offset += len(chunk)
        counter += 1
    return bytes(out)


def seal_private(
    key: bytes,
    macros: dict[str, str],
    bypass_apps: list[str],
    nonce: bytes | None = None,
) -> str:
    """Mã hóa `macros` và `bypassApps` theo chuẩn Encrypt-then-MAC (SHA-256-CTR + HMAC-SHA256)."""
    if len(key) != SECRET_KEY_LEN:
        raise ValueError("secret key must be 32 bytes")
    used_nonce = secrets.token_bytes(_NONCE_LEN) if nonce is None else nonce
    if len(used_nonce) != _NONCE_LEN:
        raise ValueError("nonce must be 16 bytes")
    plaintext = json.dumps(
        {"macros": macros, "bypassApps": bypass_apps},
        ensure_ascii=False,
        separators=(",", ":"),
        sort_keys=False,
    ).encode("utf-8")
    k_enc = hmac.new(key, _DOMAIN_ENC, hashlib.sha256).digest()
    k_mac = hmac.new(key, _DOMAIN_MAC, hashlib.sha256).digest()
    ciphertext = _xor_keystream(k_enc, used_nonce, plaintext)
    tag = hmac.new(k_mac, _DOMAIN_TAG + used_nonce + ciphertext, hashlib.sha256).digest()
    encoded = base64.b64encode(used_nonce + tag + ciphertext).decode("ascii")
    return SEALED_PREFIX + encoded


def unseal_private(key: bytes, sealed: str) -> tuple[dict[str, str], list[str]] | None:
    """Kiểm tra thẻ HMAC theo thời gian hằng rồi giải mã `v1:<base64>`; trả None nếu không hợp lệ."""
    if len(key) != SECRET_KEY_LEN or not isinstance(sealed, str) or not sealed.startswith(SEALED_PREFIX):
        return None
    payload = sealed[len(SEALED_PREFIX):]
    if len(payload) > MAX_CONFIG_BYTES * 2:
        return None
    try:
        raw = base64.b64decode(payload, validate=True)
    except ValueError:
        return None
    if len(raw) < _NONCE_LEN + _TAG_LEN or len(raw) > MAX_CONFIG_BYTES:
        return None
    nonce = raw[:_NONCE_LEN]
    given_tag = raw[_NONCE_LEN:_NONCE_LEN + _TAG_LEN]
    ciphertext = raw[_NONCE_LEN + _TAG_LEN:]
    k_mac = hmac.new(key, _DOMAIN_MAC, hashlib.sha256).digest()
    expected_tag = hmac.new(k_mac, _DOMAIN_TAG + nonce + ciphertext, hashlib.sha256).digest()
    if not hmac.compare_digest(given_tag, expected_tag):
        return None
    k_enc = hmac.new(key, _DOMAIN_ENC, hashlib.sha256).digest()
    try:
        decoded = json.loads(_xor_keystream(k_enc, nonce, ciphertext).decode("utf-8"))
    except (UnicodeDecodeError, ValueError):
        return None
    if not isinstance(decoded, dict):
        return None
    raw_macros = decoded.get("macros")
    raw_apps = decoded.get("bypassApps")
    macros = {k: v for k, v in raw_macros.items() if isinstance(k, str) and isinstance(v, str)} if isinstance(raw_macros, dict) else {}
    apps = [a for a in raw_apps if isinstance(a, str)] if isinstance(raw_apps, list) else []
    return macros, apps


def _read_dict(path: pathlib.Path) -> dict | None:
    try:
        if path.stat().st_size > MAX_CONFIG_BYTES:
            return None
        data = json.loads(path.read_text(encoding="utf-8-sig"))
    except (OSError, ValueError, RecursionError):
        return None
    return data if isinstance(data, dict) else None


def _write_private(path: pathlib.Path, payload: bytes) -> None:
    """Ghi nguyên tử, chỉ chủ máy đọc được (danh sách gõ tắt là dữ liệu riêng)."""
    fd, tmp = tempfile.mkstemp(prefix=path.name + ".", suffix=".tmp", dir=str(path.parent))
    try:
        with os.fdopen(fd, "wb") as handle:
            handle.write(payload)
            handle.flush()
            os.fsync(handle.fileno())
        os.chmod(tmp, 0o600)
        os.replace(tmp, path)
    finally:
        if os.path.exists(tmp):
            os.unlink(tmp)


class Store:
    """Mỗi lần đổi đều đọc lại tệp rồi chỉ sửa đúng khóa đó: khóa lạ và thay đổi từ nơi khác được giữ."""

    def __init__(self, path: pathlib.Path | None = None, key_path: pathlib.Path | None = None) -> None:
        self.path = path or config_path()
        self.backup = self.path.with_name(self.path.name + ".bak")
        self.key_path = key_path or _infer_key_path(self.path)

    def load(self) -> dict:
        data = _read_dict(self.path)
        if data is None:
            data = _read_dict(self.backup)
        if not data:
            return {}
        sealed = data.get("sealed")
        if isinstance(sealed, str) and sealed.startswith(SEALED_PREFIX):
            key = _load_secret_key(self.key_path)
            if key is not None:
                opened = unseal_private(key, sealed)
                if opened is not None:
                    macros, apps = opened
                    data["macros"] = macros
                    data["bypassApps"] = apps
        return data

    def update(self, change) -> dict:
        data = self.load()
        raw_sealed = data.get("sealed")
        had_v1 = isinstance(raw_sealed, str) and raw_sealed.startswith(SEALED_PREFIX)
        # Nếu tệp có khối `v1:` nhưng không mở được (thiếu hoặc sai `secret.key`),
        # giữ nguyên khối cũ khi người dùng chỉ sửa cài đặt khác để tránh xóa mất gõ tắt.
        unreadable_v1 = had_v1 and ("macros" not in data and "bypassApps" not in data)
        change(data)
        disk_data = dict(data)
        touched_private = "macros" in data or "bypassApps" in data
        if (had_v1 and not unreadable_v1) or touched_private:
            key = _load_or_create_secret_key(self.key_path)
            sealed_val = seal_private(key, macros_of(data), bypass_of(data))
            disk_data["sealed"] = sealed_val
            disk_data.pop("macros", None)
            disk_data.pop("bypassApps", None)
            data["sealed"] = sealed_val
        payload = json.dumps(disk_data, indent=2, ensure_ascii=False).encode("utf-8")
        if len(payload) > MAX_CONFIG_BYTES:
            raise ValueError("config > 1 MB")
        self.path.parent.mkdir(parents=True, exist_ok=True)
        if self.path.exists():
            if _read_dict(self.path) is not None:
                _write_private(self.backup, self.path.read_bytes())
            else:
                # Tệp hỏng: cất riêng với quyền 0600 ngay từ đầu để không đè bản sao lưu tốt.
                broken = self.path.with_name(self.path.name + ".hong")
                _write_private(broken, self.path.read_bytes())
        _write_private(self.path, payload)
        return data


def value_of(data: dict, row: Row):
    """Giá trị hiển thị: bool cho công tắc, chỉ số lựa chọn cho các loại còn lại."""
    raw = data.get(row.key, DEFAULTS[row.key])
    if row.key == "uiLanguage":
        return LANGUAGE_VALUES.index(raw) if raw in LANGUAGE_VALUES else 0
    if row.key == "toggleHotkey":
        key = raw.strip().lower() if isinstance(raw, str) else ""
        return HOTKEY_VALUES.index(key) if key in HOTKEY_VALUES else 0
    if row.key == "modernTone":
        return raw != 0
    if row.kind == "switch":
        return raw if isinstance(raw, bool) else DEFAULTS[row.key]
    ok = isinstance(raw, int) and not isinstance(raw, bool) and 0 <= raw < len(row.options)
    return raw if ok else DEFAULTS[row.key]


def set_value(store: Store, row: Row, value) -> dict:
    if row.key == "uiLanguage":
        stored = LANGUAGE_VALUES[value]
    elif row.key == "toggleHotkey":
        stored = HOTKEY_VALUES[value]
    elif row.key == "modernTone":
        stored = 1 if value else 0
    elif row.kind == "switch":
        stored = bool(value)
    else:
        stored = int(value)
    return store.update(lambda data: data.__setitem__(row.key, stored))


def macros_of(data: dict) -> dict[str, str]:
    raw = data.get("macros")
    return {k: v for k, v in raw.items() if isinstance(v, str)} if isinstance(raw, dict) else {}


def bypass_of(data: dict) -> list[str]:
    raw = data.get("bypassApps")
    return [a for a in raw if isinstance(a, str)] if isinstance(raw, list) else []


def add_macros(store: Store, incoming: dict[str, str]) -> dict:
    def change(data: dict) -> None:
        old = data.get("macros")
        data["macros"] = {**(old if isinstance(old, dict) else {}), **incoming}

    return store.update(change)


def remove_macro(store: Store, key: str) -> dict:
    def change(data: dict) -> None:
        if isinstance(data.get("macros"), dict):
            data["macros"].pop(key, None)

    return store.update(change)


def set_bypass(store: Store, app: str, present: bool) -> dict:
    def change(data: dict) -> None:
        apps = [a for a in bypass_of(data) if a.lower() != app.lower()]
        data["bypassApps"] = apps + [app] if present else apps

    return store.update(change)


def parse_macros(text: str) -> dict[str, str]:
    """Cùng định dạng bản Mac: mỗi dòng `từ tắt:nội dung`, dòng bắt đầu bằng # bỏ qua."""
    result = {}
    for line in text.lstrip(chr(0xFEFF)).splitlines():
        key, colon, value = line.partition(":")
        if line.startswith("#") or not colon:
            continue
        key, value = key.strip(), value.strip()
        if key and value:
            result[key] = value
    return result


def format_macros(macros: dict[str, str]) -> str:
    return "".join(f"{k}:{macros[k]}\n" for k in sorted(macros))


def read_import(path: str) -> dict[str, str] | None:
    try:
        source = pathlib.Path(path)
        if source.stat().st_size > MAX_IMPORT_BYTES:
            return None
        return parse_macros(source.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return None


def app_token(wm_class: str) -> str:
    """Phải trùng ibus-engine-ev: giao thức với bộ lõi ngăn cách bằng dấu cách."""
    return re.sub(r"\s+", "-", wm_class.strip())


def _run(args: list[str]) -> str:
    try:
        done = subprocess.run(args, capture_output=True, text=True, timeout=0.5, check=False)
    except (OSError, subprocess.SubprocessError, ValueError):
        return ""
    return done.stdout if done.returncode == 0 else ""


def _sway_classes(node: dict) -> list[str]:
    own = node.get("app_id") or (node.get("window_properties") or {}).get("class")
    found = [own] if own else []
    for child in list(node.get("nodes", ())) + list(node.get("floating_nodes", ())):
        found += _sway_classes(child)
    return found


def running_apps(env: dict | None = None, run=_run) -> list[str]:
    """Lớp cửa sổ của các app đang mở, đúng tên mà bộ gõ nhìn thấy. Rỗng nếu hệ thống không cho hỏi."""
    env = os.environ if env is None else env
    found: list[str] = []
    try:
        if env.get("HYPRLAND_INSTANCE_SIGNATURE"):
            found = [c.get("class", "") for c in json.loads(run(["hyprctl", "clients", "-j"]) or "[]")]
        elif env.get("SWAYSOCK"):
            found = _sway_classes(json.loads(run(["swaymsg", "-t", "get_tree"]) or "{}"))
        elif env.get("DISPLAY"):
            for wid in re.findall(r"0x[0-9a-fA-F]+", run(["xprop", "-root", "_NET_CLIENT_LIST"])):
                names = re.findall(r'"([^"]*)"', run(["xprop", "-id", wid, "WM_CLASS"]))
                found += names[-1:]
    except (ValueError, AttributeError, TypeError):
        return []
    tokens = {app_token(c) for c in found if c}
    return sorted((t for t in tokens if "ev-settings" not in t.lower()), key=str.lower)


def detection_limited(env: dict | None = None) -> bool:
    env = os.environ if env is None else env
    return (env.get("XDG_SESSION_TYPE") == "wayland"
            and not env.get("HYPRLAND_INSTANCE_SIGNATURE") and not env.get("SWAYSOCK"))


def reload_command(uid: int) -> list[str]:
    # Mẫu neo vào python: `pkill -f ibus-engine-ev` trần sẽ giết cả trình soạn thảo đang mở tệp đó.
    return ["pkill", "-USR1", "-u", str(uid), "-f", r"^([^ ]*/)?python3[0-9.]* ([^ ]*/)?ibus-engine-ev( |$)"]


def notify_engine() -> None:
    try:
        uid = getattr(os, "getuid", lambda: 0)()
        subprocess.run(reload_command(uid), check=False, timeout=2)
    except (OSError, subprocess.SubprocessError):
        pass  # Không có pkill thì bộ gõ đọc cài đặt mới ở lần khởi động sau.
