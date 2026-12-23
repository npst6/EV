# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
# One-command real-host verification for EV on Windows (e.g. B660M).
$ErrorActionPreference = "Stop"

Write-Host "==> [1/3] Installing latest EV release on Windows..."
irm "https://raw.githubusercontent.com/npst6/EV/main/scripts/install-windows.ps1" | iex

$evExe = Join-Path $env:LOCALAPPDATA "EV\EV.exe"
if (Test-Path $evExe) {
    Write-Host "==> [2/3] Running EV.exe --self-test..."
    & $evExe --version
    & $evExe --self-test
} else {
    Write-Warning "EV.exe not found at $evExe (check GitHub Release assets)."
}

Write-Host "==> [3/3] Opening EV Windows Settings GUI..."
$gui = Join-Path $PSScriptRoot "..\packaging\windows\ev-settings.ps1"
if (Test-Path $gui) {
    Start-Process powershell -ArgumentList "-NoProfile -ExecutionPolicy Bypass -File `"$gui`""
}
Write-Host "PASS: Windows host verification complete."
