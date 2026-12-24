#!/usr/bin/env python3
# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
"""Automatically generate CHANGELOG.md from Git tags and commit messages."""

from __future__ import annotations

import pathlib
import subprocess

ROOT = pathlib.Path(__file__).resolve().parent.parent


def git(args: list[str]) -> str:
    res = subprocess.run(["git", *args], cwd=ROOT, text=True, capture_output=True, check=False)
    return res.stdout.strip()


def main() -> int:
    tags = [t for t in git(["tag", "--sort=-v:refname"]).splitlines() if t.startswith("v")][:20]
    lines = [
        "# Lịch sử phiên bản VnKey (Changelog)",
        "",
        "> Tài liệu này được sinh tự động bởi `scripts/update-changelog.py` từ Git tags & commits.",
        "",
    ]
    for i, tag in enumerate(tags):
        date = git(["log", "-1", "--format=%ad", "--date=short", tag])
        prev = tags[i + 1] if i + 1 < len(tags) else None
        rev_range = f"{prev}..{tag}" if prev else tag
        commits = [
            c for c in git(["log", rev_range, "--no-merges", "--format=- %s (`%h`)", "-n", "12"]).splitlines() if c
        ]
        lines.append(f"## [{tag}](https://github.com/npst6/VnKey/releases/tag/{tag}) — {date}")
        lines.append("")
        if commits:
            lines.extend(commits)
        else:
            lines.append("- Bản phát hành đồng bộ đa nền tảng.")
        lines.append("")

    out = ROOT / "CHANGELOG.md"
    out.write_text("\n".join(lines).rstrip() + "\n", encoding="utf-8")
    print(f"Updated {out.name} ({len(tags)} releases)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
