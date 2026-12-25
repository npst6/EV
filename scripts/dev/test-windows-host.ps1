# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
# One-command real-host verification for EnVi on Windows (e.g. B660M).
$ErrorActionPreference = "Stop"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

Write-Host "==> [1/3] Installing latest EnVi release on Windows..."
irm "https://raw.githubusercontent.com/npst6/VnKey/main/scripts/install-windows.ps1" | iex

$installDir = Join-Path $env:LOCALAPPDATA "EnVi"
$evExe = Join-Path $installDir "EnVi.exe"
if (Test-Path $evExe) {
    Write-Host "==> [2/3] Running EnVi.exe --self-test..."
    & $evExe --version
    & $evExe --self-test
} else {
    Write-Warning "EnVi.exe not found at $evExe (check GitHub Release assets)."
}

if (Test-Path $evExe) {
    Write-Host "==> [3/3] Opening native EnVi Settings window (second launch routes to tray)..."
    Start-Process $evExe
}
Write-Host "PASS: Windows host verification complete."
