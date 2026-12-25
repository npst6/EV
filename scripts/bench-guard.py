#!/usr/bin/env python3
# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
"""Cổng kiểm soát ngân sách dung lượng (từ điển, WASM) và tốc độ tự động cho EnVi."""

from __future__ import annotations

import pathlib
import subprocess
import sys
import time

ROOT = pathlib.Path(__file__).resolve().parent.parent


def main() -> int:
    en_sz = (ROOT / "crates/core-ime/src/en_dict.bin").stat().st_size
    vn_sz = (ROOT / "crates/core-ime/src/vn_dict.bin").stat().st_size
    wasm_sz = (ROOT / "docs/envi_wasm.wasm").stat().st_size
    dict_kb = (en_sz + vn_sz) / 1024.0
    wasm_kb = wasm_sz / 1024.0

    print(f"Budget Check -> dicts={dict_kb:.1f} KB (max 300 KB) | wasm={wasm_kb:.1f} KB (max 200 KB)")
    if dict_kb > 300.0:
        sys.exit(f"FAIL: Dictionary blob exceeded 300 KB ({dict_kb:.1f} KB)")
    if wasm_kb > 200.0:
        sys.exit(f"FAIL: WASM bundle exceeded 200 KB ({wasm_kb:.1f} KB)")

    t0 = time.perf_counter()
    res = subprocess.run(
        ["cargo", "test", "--release", "-p", "core-ime", "--test", "all_lessons_regression_tests", "--", "--nocapture"],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=False,
    )
    elapsed_ms = (time.perf_counter() - t0) * 1000.0
    if res.returncode != 0:
        print(res.stdout)
        print(res.stderr, file=sys.stderr)
        sys.exit("FAIL: core-ime regression & 2100-sequence fuzz suite failed")

    print(f"BENCH_GUARD_OK: release regression + 2,100 fuzz sequences passed in {elapsed_ms:.0f} ms")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
