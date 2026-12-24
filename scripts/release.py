#!/usr/bin/env python3
# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
"""One-command end-to-end release automation for VnKey.

Usage:
  python3 scripts/release.py patch "Mô tả thay đổi"
  python3 scripts/release.py minor "Mô tả thay đổi"
  python3 scripts/release.py 1.2.0 "Mô tả thay đổi"
"""

from __future__ import annotations

import pathlib
import platform
import re
import shutil
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent


def run(cmd: list[str], check: bool = True) -> subprocess.CompletedProcess[str]:
    print(f"==> {' '.join(cmd)}")
    return subprocess.run(cmd, cwd=ROOT, text=True, check=check)


def next_version(current: str, spec: str) -> str:
    if re.fullmatch(r"\d+\.\d+\.\d+", spec):
        return spec
    major, minor, patch = (int(x) for x in current.split("."))
    if spec == "major":
        return f"{major + 1}.0.0"
    if spec == "minor":
        return f"{major}.{minor + 1}.0"
    if spec == "patch":
        return f"{major}.{minor}.{patch + 1}"
    sys.exit(f"Invalid version spec '{spec}' (use patch|minor|major|X.Y.Z)")


def main() -> int:
    if len(sys.argv) < 3:
        sys.exit('Usage: python3 scripts/release.py <patch|minor|major|X.Y.Z> "<commit message>"')

    spec, msg = sys.argv[1], sys.argv[2]
    cargo = ROOT / "Cargo.toml"
    txt = cargo.read_text(encoding="utf-8")
    m = re.search(r'^version\s*=\s*"(\d+\.\d+\.\d+)"', txt, re.M)
    if not m:
        sys.exit("Could not read workspace version from Cargo.toml")
    cur_ver = m.group(1)
    new_ver = next_version(cur_ver, spec)
    print(f"==> Releasing VnKey v{cur_ver} -> v{new_ver}")

    # 1. Bump Cargo.toml (single source of truth)
    cargo.write_text(
        re.sub(r'^(version\s*=\s*")\d+\.\d+\.\d+(")', rf"\g<1>{new_ver}\g<2>", txt, count=1, flags=re.M),
        encoding="utf-8",
    )

    # 2. Run Autopilot (syncs all 15 manifests, UTF-8 BOM, fmt, README, 14 shields, 10-gate verify.sh)
    run(["python3", "scripts/autopilot.py", "--fix"])

    # 3. Run 7-mutant core invariant suite
    run(["./scripts/mutate-core.sh"])

    # 4. On macOS, rebuild & quietly install /Applications/VnKey.app + refresh icon cache
    if platform.system() == "Darwin":
        run(["./macos/EVMenuBarApp/build_menubar_app.sh"])
        subprocess.run(["pkill", "-x", "VnKey"], check=False)
        dst = pathlib.Path("/Applications/VnKey.app")
        if dst.exists():
            shutil.rmtree(dst)
        shutil.copytree(ROOT / "dist" / "VnKey.app", dst)
        run(["touch", str(dst)], check=False)
        run(
            [
                "/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister",
                "-f",
                str(dst),
            ],
            check=False,
        )
        run(["open", "-g", str(dst)], check=False)

    # 5. Clean local build artifacts so repo stays lean
    for d in ("target", "dist"):
        p = ROOT / d
        if p.exists():
            shutil.rmtree(p)

    # 6. Commit, tag & push
    run(["git", "add", "-A"])
    run(["git", "commit", "-m", f"{msg} (v{new_ver})"])
    run(["git", "tag", "-a", f"v{new_ver}", "-m", f"VnKey v{new_ver}"])
    run(["git", "push", "origin", "main", f"v{new_ver}"])
    print(f"RELEASE_OK: VnKey v{new_ver} pushed & building on GitHub Actions.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
