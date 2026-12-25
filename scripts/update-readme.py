#!/usr/bin/env python3
# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
"""Automatically regenerate README.md and sync version metadata across EnVi."""

from __future__ import annotations

import pathlib
import re
import subprocess
from datetime import datetime, timezone

ROOT = pathlib.Path(__file__).resolve().parent.parent


def run_git(args: list[str], default: str = "") -> str:
    try:
        out = subprocess.check_output(
            ["git", *args], cwd=ROOT, stderr=subprocess.DEVNULL, text=True
        )
        return out.strip()
    except Exception:
        return default


def _semver_tuple(v: str) -> tuple[int, ...]:
    nums = [int(p) for p in re.findall(r"\d+", v)]
    return tuple(nums) if nums else (0,)


def latest_version() -> str:
    candidates: list[str] = []
    tag = run_git(["describe", "--tags", "--abbrev=0"])
    if tag:
        candidates.append(tag.lstrip("vV"))
    cargo = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    m = re.search(r'^version\s*=\s*"([^"]+)"', cargo, re.MULTILINE)
    if m:
        candidates.append(m.group(1))
    if not candidates:
        return "0.9.15"
    return max(candidates, key=_semver_tuple)


def recent_tags(limit: int = 5) -> list[tuple[str, str]]:
    raw = run_git(
        [
            "for-each-ref",
            f"--count={limit}",
            "--sort=-creatordate",
            "--format=%(refname:short)|%(creatordate:short)",
            "refs/tags",
        ]
    )
    rows: list[tuple[str, str]] = []
    for line in raw.splitlines():
        if "|" in line:
            t, d = line.split("|", 1)
            rows.append((t.strip(), d.strip()))
    return rows


def workspace_crates() -> list[tuple[str, str]]:
    cargo = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    members = re.findall(r'"(crates/[^"]+)"', cargo)
    descriptions = {
        "ime-protocol": "Giao thức chuẩn hóa sự kiện phím, `focus_epoch`, `CommitMode`, `LayoutConfig`",
        "core-ime": "Lõi bộ gõ tiếng Việt zero-dep (Telex/VNI/VIQR, Snapshot Undo, Smart Restore, chuyển mã)",
        "diag-harness": "Bộ mô phỏng replay lag 50–400ms, mất focus, race condition & xuất log ẩn danh",
        "adapter-mac": "Adapter macOS (CGEventTap / IMK, `IsSecureEventInputEnabled`, C-ABI an toàn)",
        "adapter-win": "Adapter Windows (TSF / Win32, chống UIPI, RDP SafeCommit, Clipboard guard)",
        "adapter-linux": "Adapter Linux (IBus / fcitx5 cho X11 & Wayland + `ev-ime-daemon`)",
        "adapter-mobile": "Adapter iOS / Android (trần RAM cứng 256 KiB, không đòi Full Access)",
        "envi-wasm": "Biên dịch lõi Rust sang WebAssembly cho bản gõ thử trực tiếp 100% offline",
    }
    out: list[tuple[str, str]] = []
    for rel in members:
        name = pathlib.Path(rel).name
        out.append((name, descriptions.get(name, f"Workspace crate `{rel}`")))
    return out


def sync_citation_version(ver: str) -> None:
    cff = ROOT / "docs" / "legal" / "CITATION.cff"
    if cff.exists():
        text = cff.read_text(encoding="utf-8")
        today = datetime.now(timezone.utc).strftime("%Y-%m-%d")
        text = re.sub(r'^version:\s*"[^"]+"', f'version: "{ver}"', text, flags=re.MULTILINE)
        text = re.sub(
            r'^date-released:\s*"[^"]+"', f'date-released: "{today}"', text, flags=re.MULTILINE
        )
        cff.write_text(text, encoding="utf-8")
    cargo = ROOT / "Cargo.toml"
    if cargo.exists():
        ctext = cargo.read_text(encoding="utf-8")
        updated = re.sub(
            r'(?m)^version\s*=\s*"[^"]+"',
            f'version = "{ver}"',
            ctext,
            count=1,
        )
        if updated != ctext:
            cargo.write_text(updated, encoding="utf-8")
    for rel in ("macos/EnViMenuBarApp/Info.plist",):
        plist = ROOT / rel
        if plist.exists():
            ptext = plist.read_text(encoding="utf-8")
            updated = re.sub(
                r"(<key>CFBundleShortVersionString</key>\s*<string>)[^<]+(</string>)",
                rf"\g<1>{ver}\g<2>",
                ptext,
            )
            if updated != ptext:
                plist.write_text(updated, encoding="utf-8")
    idx = ROOT / "docs/index.html"
    if idx.exists():
        itext = idx.read_text(encoding="utf-8")
        updated = re.sub(r"EnVi v\d+\.\d+\.\d+", f"EnVi v{ver}", itext)
        updated = re.sub(r'"softwareVersion":\s*"[^"]+"', f'"softwareVersion": "{ver}"', updated)
        updated = re.sub(r"envi_wasm\.wasm(\?v=[\d.]+)?", f"envi_wasm.wasm?v={ver}", updated)
        if updated != itext:
            idx.write_text(updated, encoding="utf-8")
    sm = ROOT / "docs/sitemap.xml"
    if sm.exists():
        stext = sm.read_text(encoding="utf-8")
        updated = re.sub(r"<lastmod>[^<]+</lastmod>", f"<lastmod>{today}</lastmod>", stext)
        if updated != stext:
            sm.write_text(updated, encoding="utf-8")


def generate_readme() -> str:
    ver = latest_version()
    year = datetime.now(timezone.utc).year
    crates = workspace_crates()
    tags = recent_tags(5)

    crate_rows = "\n".join(
        f"| `{name}` | {desc} |" for name, desc in crates
    )
    release_rows = (
        "\n".join(
            f"- [`{tag}`](https://github.com/npst6/VnKey/releases/tag/{tag}) ({date})"
            for tag, date in tags
        )
        if tags
        else f"- [`v{ver}`](https://github.com/npst6/VnKey/releases/latest)"
    )

    return f"""<div align="center">

<img src="docs/favicon.png" alt="EnVi Logo" width="84" height="84" />

# EnVi

**Bộ gõ Tiếng Việt đa nền tảng viết bằng Rust — Siêu nhẹ, siêu nhanh, 100% Offline.**

[![CI](https://github.com/npst6/VnKey/actions/workflows/ci.yml/badge.svg)](https://github.com/npst6/VnKey/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/npst6/VnKey?display_name=tag&color=007AFF)](https://github.com/npst6/VnKey/releases/latest)
[![License](https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-34C759.svg)](docs/legal/COPYRIGHT)
[![Website](https://img.shields.io/badge/Try%20Live-WebAssembly-111111.svg)](https://npst6.github.io/VnKey/)

[Tải bản mới nhất `v{ver}`](https://github.com/npst6/VnKey/releases/latest) · [Gõ thử trực tiếp (WASM)](https://npst6.github.io/VnKey/) · [Quy tắc & Autopilot](docs/guides/AUTOPILOT.md) · [Báo cáo bảo mật](.github/SECURITY.md)

</div>

---

## Cài đặt nhanh (1 lệnh · Xác thực SHA-256)

| Nền tảng | Lệnh cài đặt tự động | Tải trực tiếp |
|---|---|---|
| **macOS** *(Universal Apple Silicon + Intel)* | `curl -fsSL https://raw.githubusercontent.com/npst6/VnKey/main/scripts/install-macos.sh \| bash` | [EnVi-macos-arm64.dmg](https://github.com/npst6/VnKey/releases/latest/download/EnVi-macos-arm64.dmg) |
| **Windows** *(Universal 64-bit + 32-bit)* | `irm https://raw.githubusercontent.com/npst6/VnKey/main/scripts/install-windows.ps1 \| iex` | [EnVi-Setup.exe](https://github.com/npst6/VnKey/releases/latest/download/EnVi-Setup.exe) |
| **Linux** *(x86_64 · IBus X11/Wayland)* | `curl -fsSL https://raw.githubusercontent.com/npst6/VnKey/main/scripts/install-linux.sh \| bash` | [EnVi-linux-x86_64.deb](https://github.com/npst6/VnKey/releases/latest/download/EnVi-linux-x86_64.deb) |

> **macOS:** Tự cài vào `/Applications/EnVi.app`, chạy im lặng trên thanh menu (`V / E`) và tự khởi động lại cùng máy.  
> **Windows:** Cài đặt 1 chạm (0 nút Next), tự tạo lối tắt Start Menu/Desktop, tự chạy quyền Admin & khởi động cùng Windows dưới System Tray.

---

## Điểm nổi bật

| Hạng mục | Chi tiết |
|---|---|
| **Gõ chuẩn xác & thông minh** | Telex mở rộng (`w`/`]`→`ư`, `[`→`ơ`, hoàn tác `ww`/`aaa`/`ddd`…), VNI, VIQR · đặt dấu kiểu mới (`hoà/khoẻ/thuý`) & kiểu cũ · từ điển `O(1)` Bloom Filter (**197.394 từ**, chỉ ~251 KiB) · Smart Restore tự bảo toàn tiếng Anh, URL, CLI/code (`--flag`, `$VAR`). |
| **Điều khiển từ xa mượt mà (4 OS)** | Tự động nhận diện & nhường (`PassThrough` 0ms) khi điều khiển máy khác qua **Chrome Remote Desktop, RustDesk, AnyDesk, TeamViewer, RDP, noVNC, Guacamole, Parsec** trên macOS, Windows, Linux và Android. |
| **Siêu nhẹ & độ trễ cực thấp** | Lõi Rust `p99 < 50 µs/phím`, thích ứng phần cứng (`HardwareTuning`), chống giật phím giữ trong game (`WASD`), trần 50ms AX IPC chống treo khi trình duyệt đứng. |
| **Bảo mật & Riêng tư tuyệt đối** | **100% Offline** (0 thư viện mạng, 0 telemetry), tự động `PassThrough` ở ô mật khẩu trên mọi OS, sao lưu nguyên tử `config.json.bak` (`0600`), nhật ký chẩn đoán `RedactedRingBuffer` che toàn bộ ký tự. |
| **Giao diện & Công cụ** | Giao diện tối giản, trong suốt hiện đại (Sáng/Tối tự theo hệ thống, song ngữ Việt/Anh), Gõ tắt (Macro), loại trừ theo ứng dụng, chuyển mã Clipboard **Unicode ↔ TCVN3 ↔ VNI**. |

---

## Phím tắt mặc định

| Thao tác | macOS | Windows |
|---|---|---|
| Đổi Tiếng Việt `[V]` ↔ Tiếng Anh `[E]` | `Option + Z` *(tùy chỉnh được)* | `Alt + Z` |
| Khôi phục từ gốc tiếng Anh (`RevertRaw`) | `Ctrl + Option + Z` | `Ctrl + Alt + Z` |
| Xả bộ đệm tức thì (`Panic Reset`) | `Ctrl + Option + Esc` | `Ctrl + Alt + Esc` |

---

<details>
<summary><strong>Kiến trúc Workspace ({len(crates)} crates) & Build từ mã nguồn</strong></summary>

### Các crate trong Workspace

| Crate | Vai trò |
|---|---|
{crate_rows}

### Kiểm chứng & Tự động hóa

```bash
python3 scripts/autopilot.py --fix          # Tự chữa lành + 14 lá chắn + 10 cổng verify
./scripts/verify.sh                         # Kiểm tra 10 cổng CI cục bộ
./scripts/mutate-core.sh                    # Kiểm thử đột biến lõi IME
./macos/EnViMenuBarApp/build_menubar_app.sh   # Build EnVi.app trên macOS
```

</details>

## Bản phát hành gần đây

{release_rows}

---

<div align="center">

Phát triển bởi **[Nguyen Phuc Son Tung](docs/legal/AUTHORS.md)** (`npst66@gmail.com`)  
Copyright © {year} · Giấy phép nguồn mở kép **[MIT](LICENSE-MIT)** OR **[Apache-2.0](LICENSE-APACHE)** · [COPYRIGHT](docs/legal/COPYRIGHT) · [NOTICE](docs/legal/NOTICE) · [CITATION](docs/legal/CITATION.cff)

</div>

<!-- Auto-generated by scripts/update-readme.py -->
"""


def main() -> None:
    ver = latest_version()
    sync_citation_version(ver)
    readme = ROOT / "README.md"
    readme.write_text(generate_readme(), encoding="utf-8")
    print(f"Updated README.md & CITATION.cff for EnVi v{ver}")


if __name__ == "__main__":
    main()
