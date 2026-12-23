#!/usr/bin/env python3
# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
"""Automated project health audit & optimization proposal generator for EV."""

from __future__ import annotations

import pathlib
import subprocess
from datetime import datetime, timezone

ROOT = pathlib.Path(__file__).resolve().parent.parent


def count_lines(path: pathlib.Path) -> int:
    if not path.exists():
        return 0
    return sum(
        1
        for line in path.read_text(encoding="utf-8").splitlines()
        if line.strip() and not line.strip().startswith("#")
    )


def file_kb(path: pathlib.Path) -> str:
    if not path.exists():
        return "N/A"
    return f"{path.stat().st_size / 1024:.1f} KiB"


def rust_source_files() -> int:
    return sum(1 for _ in (ROOT / "crates").rglob("*.rs"))


def latest_tag() -> str:
    try:
        return subprocess.check_output(
            ["git", "describe", "--tags", "--abbrev=0"],
            cwd=ROOT,
            stderr=subprocess.DEVNULL,
            text=True,
        ).strip()
    except Exception:
        return "v0.9.2"


def main() -> None:
    now = datetime.now(timezone.utc).strftime("%Y-%m-%d")
    ver = latest_tag()
    en_count = count_lines(ROOT / "data/corpus/english_exceptions.txt")
    vn_lines = count_lines(ROOT / "data/corpus/vietnamese_corpus.txt")
    wasm_sz = file_kb(ROOT / "docs/ev_wasm.wasm")
    dmg_sz = file_kb(ROOT / "dist/EV-macos-arm64.dmg")
    rs_files = rust_source_files()

    report = f"""# Đề xuất Tối ưu & Tự học hỏi — EV (`{ver}`)

*Cập nhật tự động ngày {now} bởi `scripts/project-audit.py`.*

## 1. Chỉ số sức khỏe hiện tại
| Chỉ số | Giá trị đo được |
|---|---|
| Phiên bản mới nhất | `{ver}` |
| Số tệp nguồn Rust (`crates/`) | `{rs_files}` tệp |
| Từ điển ngoại lệ Tiếng Anh (`O(log N)`) | `{en_count}` từ |
| Ngữ liệu văn/thơ/từ láy Tiếng Việt | `{vn_lines}` câu kiểm chứng |
| Kích thước lõi WebAssembly (`docs/ev_wasm.wasm`) | `{wasm_sz}` |
| Kích thước bộ cài macOS (`dist/EV-macos-arm64.dmg`) | `{dmg_sz}` |

## 2. Top 3 đề xuất tối ưu ưu tiên tiếp theo
1. **Giữ quyền Accessibility cố định qua mọi bản build macOS (Loại bỏ phiền toái bật lại quyền):**
   - *Nguyên nhân:* Ký ad-hoc (`codesign --sign -`) đổi `CDHash` mỗi lần biên dịch.
   - *Giải pháp:* Tạo chứng chỉ ký cục bộ `EV Local Dev` 1 lần bằng `./scripts/setup-macos-local-cert.sh` (hoặc Apple Developer ID khi phát hành rộng).
   - *Lợi ích:* 0 lần phải bật lại Accessibility khi nâng cấp EV.
2. **Tự phát hiện chuyển tab Chrome Remote Desktop theo thời gian thực (0ms lag):**
   - *Nguyên nhân:* Hiện EV mới cập nhật tiêu đề tab Chrome khi chuyển ứng dụng; nếu chuyển tab ngay bên trong 1 cửa sổ Chrome thì cần click nhẹ.
   - *Giải pháp:* Dùng `AXObserver` đăng ký sự kiện `kAXTitleChangedNotification` trên cửa sổ trình duyệt (hoàn toàn event-driven, 0 polling, 0 IPC trong `CGEventTap`).
   - *Lợi ích:* Chuyển qua lại giữa tab làm việc thường và tab Chrome Remote Desktop tự động 100%.
3. **Nén kích thước `ev_wasm.wasm` xuống < 45 KiB & mở rộng từ điển 1.000+ từ Anh/Việt:**
   - *Nguyên nhân:* Bản WASM hiện tại chưa qua `wasm-opt -Oz` + `lto = true` / `opt-level = "z"`.
   - *Giải pháp:* Thêm profile `[profile.release-wasm]` (`opt-level = "z"`, `lto = true`, `panic = "abort"`) và mở rộng `data/corpus/` lên 1.000+ từ phổ biến.
   - *Lợi ích:* Tải website `https://npst6.github.io/EV/` gần như tức thì, giảm RAM tiêu thụ trên di động.
"""
    out = ROOT / "docs" / "OPTIMIZATION_PROPOSALS.md"
    out.write_text(report, encoding="utf-8")
    print(f"Đã cập nhật báo cáo đề xuất tối ưu tại {out.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
