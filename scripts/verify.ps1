# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
# Bộ kiểm chứng nhanh cho Windows PowerShell 5.1+ (tương đương scripts/verify.sh --only).
#   powershell -ExecutionPolicy Bypass -File scripts/verify.ps1
#   powershell -ExecutionPolicy Bypass -File scripts/verify.ps1 -Only win
param(
    [ValidateSet("all", "static", "core", "clippy", "win", "cov")]
    [string]$Only = "all"
)
$ErrorActionPreference = "Stop"

function Run-Step([string]$Label, [scriptblock]$Block) {
    Write-Host "==> $Label"
    & $Block
    if ($LASTEXITCODE -ne 0) { throw "HONG: $Label (exit $LASTEXITCODE)" }
}

$py = if (Get-Command python -ErrorAction SilentlyContinue) { "python" } else { "python3" }

switch ($Only) {
    "static" {
        Run-Step "cargo fmt --check" { cargo fmt --all -- --check }
        Run-Step "check-layout.py" { & $py scripts/check-layout.py }
        Run-Step "check-lessons-guard.py" { & $py scripts/check-lessons-guard.py }
        Run-Step "autopilot --audit-only" { & $py scripts/autopilot.py --audit-only }
    }
    "core" {
        Run-Step "core-ime & envi-runtime tests" { cargo test -p ime-protocol -p core-ime -p envi-runtime --quiet }
    }
    "clippy" {
        Run-Step "cargo clippy --workspace -D warnings" { cargo clippy --workspace --all-targets --quiet -- -D warnings }
    }
    "win" {
        Run-Step "adapter-win tests" { cargo test -p adapter-win --quiet }
        Run-Step "adapter-win clippy -D warnings" { cargo clippy -p adapter-win --all-targets --quiet -- -D warnings }
    }
    "cov" {
        Run-Step "cargo llvm-cov adapter-win" { cargo llvm-cov -p adapter-win --summary-only }
    }
    "all" {
        Run-Step "cargo fmt --check" { cargo fmt --all -- --check }
        Run-Step "check-layout.py" { & $py scripts/check-layout.py }
        Run-Step "check-lessons-guard.py" { & $py scripts/check-lessons-guard.py }
        Run-Step "cargo clippy --workspace -D warnings" { cargo clippy --workspace --all-targets --quiet -- -D warnings }
        Run-Step "cargo test --workspace" { cargo test --workspace --quiet }
    }
}
Write-Host "VERIFY_WIN_OK ($Only)"
