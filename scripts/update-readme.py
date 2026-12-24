#!/usr/bin/env python3
# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
"""Automatically regenerate README.md and sync version metadata across EV."""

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


def latest_version() -> str:
    tag = run_git(["describe", "--tags", "--abbrev=0"])
    if tag.startswith("v"):
        return tag[1:]
    if tag:
        return tag
    cargo = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    m = re.search(r'^version\s*=\s*"([^"]+)"', cargo, re.MULTILINE)
    return m.group(1) if m else "0.6.6"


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
        "ev-wasm": "Biên dịch lõi Rust sang WebAssembly cho bản gõ thử trực tiếp 100% offline",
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
    for rel in ("macos/EVMenuBarApp/Info.plist",):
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
        updated = re.sub(r"EV v\d+\.\d+\.\d+", f"EV v{ver}", itext)
        if updated != itext:
            idx.write_text(updated, encoding="utf-8")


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
            f"- [`{tag}`](https://github.com/npst6/EV/releases/tag/{tag}) ({date})"
            for tag, date in tags
        )
        if tags
        else f"- [`v{ver}`](https://github.com/npst6/EV/releases/latest)"
    )

    return f"""# EV

[![CI](https://github.com/npst6/EV/actions/workflows/ci.yml/badge.svg)](https://github.com/npst6/EV/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/npst6/EV?display_name=tag&color=e53935)](https://github.com/npst6/EV/releases/latest)
[![License](https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-blue.svg)](docs/legal/COPYRIGHT)
[![Website](https://img.shields.io/badge/web-npst6.github.io%2FEV-success.svg)](https://npst6.github.io/EV/)

Bộ gõ tiếng Việt đa nền tảng viết bằng **Rust** (`zero-dependency` core, **100% offline**, không telemetry, không quảng cáo).

- **Phiên bản mới nhất:** `v{ver}` · [Tải bản phát hành](https://github.com/npst6/EV/releases/latest) · [Gõ thử trực tiếp (WebAssembly)](https://npst6.github.io/EV/)
- **Tác giả duy nhất:** [Nguyen Phuc Son Tung](docs/legal/AUTHORS.md) (`npst66@gmail.com`)
- **Bản quyền:** Copyright © {year} Nguyen Phuc Son Tung — Dual-licensed under [MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE) ([COPYRIGHT](docs/legal/COPYRIGHT) · [NOTICE](docs/legal/NOTICE) · [CITATION.cff](docs/legal/CITATION.cff)).

## Cài đặt nhanh bằng 1 lệnh

### macOS (Apple Silicon / Intel)
```bash
curl -fsSL https://raw.githubusercontent.com/npst6/EV/main/scripts/install-macos.sh | bash
```
Tự cài vào `/Applications/EV.app` và hiển thị ngay biểu tượng **V / E** trên thanh menu (hoặc tải [EV-macos-arm64.dmg](https://github.com/npst6/EV/releases/latest) kéo vào `Applications`).

### Windows (PowerShell)
```powershell
irm https://raw.githubusercontent.com/npst6/EV/main/scripts/install-windows.ps1 | iex
```
Hoặc tải trực tiếp `EV-windows-x64.zip` từ [Releases](https://github.com/npst6/EV/releases/latest).

### Linux (x86_64)
```bash
curl -fsSL https://raw.githubusercontent.com/npst6/EV/main/scripts/install-linux.sh | bash
```
Hoặc tải trực tiếp `EV-linux-x86_64.tar.gz` từ [Releases](https://github.com/npst6/EV/releases/latest).

## Tính năng chính

- **Kiểu gõ & Bảng mã:** Telex (mở rộng `w`/`]`→`ư`, `[`→`ơ`, hoàn tác `ww`/`aaa`/`eee`/`ooo`/`ddd`/`aww`/`oww`/`uww`), VNI, VIQR · đặt dấu kiểu mới (`hoà/khoẻ/thuý`) & kiểu cũ (`hòa/khỏe/thúy`) · chuyển mã Unicode ↔ TCVN3 ↔ VNI Windows.
- **Snapshot Undo & Smart Restore:** Hoàn nguyên chính xác theo ngăn xếp snapshot; tự bảo toàn tiếng Anh, code, URL + phím `RevertRaw`.
- **Chống xóa lan & xung đột:** Đồng bộ 2 chiều `focus_epoch + seq`, trần cứng `max_backspaces_cap`, tự nhận diện ứng dụng điều khiển từ xa (`SafeCommit`) và loại trừ theo từng ứng dụng.
- **Bảo mật & Riêng tư tuyệt đối:** 100% offline, không quyền mạng, tự động `PassThrough` ở ô mật khẩu (`IsSecureEventInputEnabled` / `ES_PASSWORD` / `isSecureTextEntry`), `RedactedRingBuffer` ẩn ký tự, `BoundedDictionary` trần RAM cứng (`256 KiB` trên di động).

## Kiến trúc Workspace (`{len(crates)}` crates)

| Crate | Vai trò |
|---|---|
{crate_rows}

## Build & Kiểm chứng từ mã nguồn

```bash
./scripts/verify.sh
./scripts/mutate-core.sh
./macos/EVMenuBarApp/build_menubar_app.sh
./packaging/macos/build_dmg.sh
```

## Bản phát hành gần đây

{release_rows}

## Ủng hộ tác giả (Donate)

Nếu **EV** giúp bạn gõ tiếng Việt mượt hơn mỗi ngày, bạn có thể mời tác giả một ly cà phê để duy trì và phát triển dự án mã nguồn mở này:

- **Ngân hàng:** Cake by VPBank (Cake Bank)
- **Số tài khoản:** `0964401998`
- **Chủ tài khoản:** `NGUYEN PHUC SON TUNG`

<img src="https://img.vietqr.io/image/CAKE-0964401998-compact2.png?addInfo=Ung%20ho%20EV&accountName=NGUYEN%20PHUC%20SON%20TUNG" alt="VietQR Donate EV - Cake Bank 0964401998" width="220" />

## Bản quyền & Pháp lý

- [COPYRIGHT](docs/legal/COPYRIGHT) — Tuyên bố quyền tác giả đầy đủ (`Copyright © {year} Nguyen Phuc Son Tung`)
- [LICENSE-MIT](LICENSE-MIT) / [LICENSE-APACHE](LICENSE-APACHE) — Giấy phép mã nguồn mở kép `MIT OR Apache-2.0`
- [NOTICE](docs/legal/NOTICE) · [AUTHORS.md](docs/legal/AUTHORS.md) · [CITATION.cff](docs/legal/CITATION.cff) · [SECURITY.md](.github/SECURITY.md)

<!-- Auto-generated by scripts/update-readme.py -->
"""


def main() -> None:
    ver = latest_version()
    sync_citation_version(ver)
    readme = ROOT / "README.md"
    readme.write_text(generate_readme(), encoding="utf-8")
    print(f"Updated README.md & CITATION.cff for EV v{ver}")


if __name__ == "__main__":
    main()
