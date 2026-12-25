#!/usr/bin/env python3
# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
"""Giữ dự án gọn: chặn tệp để sai chỗ, tệp rác và tệp nguồn phình to."""
import pathlib
import re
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
# Nơi chứa số phiên bản phát hành; tệp nào ghi số này phải có trong khâu đồng bộ của autopilot.py.
VERSIONED_DIRS = ("packaging/", "macos/", "scripts/")
CEILING = {
    "crates/adapter-win/src/win32_tray.rs": 2950,
    "macos/EnViMenuBarApp/Sources/EnViMenuBarMain.swift": 2450,
    "macos/EnViMenuBarApp/Sources/PreferencesWindow.swift": 1450,
    "crates/core-ime/src/engine.rs": 1600,
    "crates/envi-runtime/src/lib.rs": 1340,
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


def unsynced_versions(files: list[str], read, version: str, sync_script: str) -> list[str]:
    """Bản 1.0.36 dừng giữa chừng vì một tệp Linux mới ghi số phiên bản mà khâu đồng bộ không biết."""
    literal = re.compile(rf"""["'>]{re.escape(version)}(\.0)?["'<]""")
    return [
        f"{f}: ghi số phiên bản {version} nhưng chưa có trong ver_targets của scripts/autopilot.py"
        for f in files
        if f.startswith(VERSIONED_DIRS) and literal.search(read(f)) and f'"{f}"' not in sync_script
    ]


def self_test() -> None:
    sizes = {"crates/a.rs": MAX_LINES + 1}
    bad = ["note.txt", "tmp/x.md", "docs/x.log", "docs/guides/LA.md", "crates/a.rs"]
    for f in bad:
        assert len(problems([f], lambda p: sizes.get(p, 1), "")) == 1, f
    assert not problems(["README.md", "crates/b.rs"], lambda _: 1, "")
    texts = {"packaging/a.py": 'V = "1.2.3"', "packaging/b.xml": "<v>1.2.3</v>", "packaging/c.py": 'V = "1.2.4"'}
    missed = unsynced_versions(list(texts), texts.__getitem__, "1.2.3", '("packaging/b.xml", ...)')
    assert len(missed) == 1 and missed[0].startswith("packaging/a.py"), missed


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
    cargo = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    version = re.search(r'^version\s*=\s*"([^"]+)"', cargo, re.M)
    if version is None:
        found.append("Cargo.toml: không đọc được số phiên bản")
    else:
        found += unsynced_versions(
            files,
            lambda f: (ROOT / f).read_text(encoding="utf-8", errors="ignore"),
            version.group(1),
            (ROOT / "scripts/autopilot.py").read_text(encoding="utf-8"),
        )
    for item in found:
        print(f"FAIL: {item}")
    if not found:
        print("LAYOUT_OK")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
