#!/usr/bin/env python3
# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
"""Giữ dự án gọn: chặn tệp để sai chỗ, tệp rác và tệp nguồn phình to."""
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
ROOT_FILES = {
    ".gitignore", "AGENTS.md", "CHANGELOG.md", "CONTRIBUTING.md", "Cargo.lock",
    "Cargo.toml", "LICENSE-APACHE", "LICENSE-MIT", "README.md",
}
ROOT_DIRS = {".agents", ".github", "assets", "crates", "data", "docs", "macos", "packaging", "scripts"}
JUNK = (".bak", ".orig", ".rej", ".tmp", ".log", ".swp", ".pyc", ".DS_Store")
SOURCE = (".rs", ".swift", ".py", ".sh", ".ps1", ".kt", ".cpp")
MAX_LINES = 800
# Tệp lớn có từ trước: chỉ được nhỏ đi. Kế hoạch tách nằm ở docs/guides/TASKS.md.
CEILING = {
    "crates/adapter-win/src/win32_tray.rs": 2950,
    "crates/adapter-win/src/win32_settings.rs": 2650,
    "macos/EnViMenuBarApp/Sources/EnViMenuBarMain.swift": 2450,
    "macos/EnViMenuBarApp/Sources/PreferencesWindow.swift": 1450,
    "crates/core-ime/src/engine.rs": 1600,
    "crates/envi-runtime/src/lib.rs": 1350,
    "crates/core-ime/tests/vietnamese_exhaustive_tests.rs": 900,
}


def problems(files: list[str], lines, guides_index: str) -> list[str]:
    out = []
    for f in files:
        top, _, rest = f.partition("/")
        if not rest and top not in ROOT_FILES:
            out.append(f"{f}: không để tệp mới ở thư mục gốc")
        if rest and top not in ROOT_DIRS:
            out.append(f"{f}: thư mục gốc '{top}' chưa có trong bản đồ dự án")
        if f.endswith(JUNK):
            out.append(f"{f}: tệp rác")
        if f.startswith("docs/guides/") and pathlib.PurePath(f).name not in guides_index:
            out.append(f"{f}: chưa được nhắc trong AGENTS.md hoặc PROJECT_MAP.md")
        if f.endswith(SOURCE):
            limit = CEILING.get(f, MAX_LINES)
            count = lines(f)
            if count > limit:
                out.append(f"{f}: {count} dòng, trần {limit}; hãy tách tệp")
    return out


def self_test() -> None:
    sizes = {"crates/a.rs": MAX_LINES + 1}
    bad = ["note.txt", "tmp/x.md", "docs/x.log", "docs/guides/LA.md", "crates/a.rs"]
    for f in bad:
        assert len(problems([f], lambda p: sizes.get(p, 1), "")) == 1, f
    assert not problems(["README.md", "crates/b.rs"], lambda _: 1, "")


def main() -> int:
    self_test()
    listed = subprocess.run(
        ["git", "ls-files", "-co", "--exclude-standard"],
        cwd=ROOT, check=True, capture_output=True, text=True,
    ).stdout.splitlines()
    files = [f for f in listed if (ROOT / f).is_file()]
    index = "".join((ROOT / p).read_text(encoding="utf-8") for p in ("AGENTS.md", "docs/guides/PROJECT_MAP.md"))
    found = problems(
        files, lambda f: len((ROOT / f).read_text(encoding="utf-8").splitlines()), index
    )
    for item in found:
        print(f"FAIL: {item}")
    if not found:
        print("LAYOUT_OK")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
