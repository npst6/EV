# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
# Background Auto-Updater for EV on Windows (can be registered in Task Scheduler on logon).
$ErrorActionPreference = "Stop"

$verFile = Join-Path $env:APPDATA "EV\version.txt"
$current = if (Test-Path $verFile) { (Get-Content $verFile -Raw).Trim() } else { "v0.0.0" }
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$rel = Invoke-RestMethod -Uri "https://api.github.com/repos/npst6/VnKey/releases/latest" -Headers @{ "User-Agent" = "EV-Windows-Updater" } -TimeoutSec 10
$latest = [string]$rel.tag_name

if ($latest -match '^v[0-9]+\.[0-9]+\.[0-9]+$' -and $latest -ne $current) {
    Write-Host "Updating EV from $current -> $latest ..."
    irm "https://raw.githubusercontent.com/npst6/VnKey/$latest/scripts/install-windows.ps1" | iex
    New-Item -ItemType Directory -Path (Split-Path $verFile) -Force | Out-Null
    Set-Content -Path $verFile -Value $latest -Encoding UTF8
    Write-Host "EV updated to $latest."
} else {
    Write-Host "EV is up to date ($current)."
}
