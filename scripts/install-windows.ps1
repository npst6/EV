$ErrorActionPreference = "Stop"
$Repo = "npst6/EV"
$Archive = "EV-windows-x64.zip"
$InstallDir = Join-Path $env:LOCALAPPDATA "EV"
$TmpZip = Join-Path $env:TEMP $Archive

Write-Host "==> Downloading $Archive from GitHub Releases ($Repo)..."
Invoke-WebRequest -Uri "https://github.com/$Repo/releases/latest/download/$Archive" -OutFile $TmpZip

Write-Host "==> Extracting to $InstallDir..."
New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
Expand-Archive -Path $TmpZip -DestinationPath $InstallDir -Force
Remove-Item -Force $TmpZip

# Create Start Menu shortcut so EV appears immediately in Windows Search / Start Menu
$ExePath = Join-Path $InstallDir "EV.exe"
if (Test-Path $ExePath) {
    $StartMenu = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\EV.lnk"
    $WshShell = New-Object -ComObject WScript.Shell
    $Shortcut = $WshShell.CreateShortcut($StartMenu)
    $Shortcut.TargetPath = $ExePath
    $Shortcut.WorkingDirectory = $InstallDir
    $Shortcut.Description = "EV — Vietnamese Input Method (Rust)"
    $Shortcut.Save()
    Write-Host "==> Created Start Menu shortcut: $StartMenu"
    # Register auto-start with Windows (current user, no Admin needed)
    Set-ItemProperty -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" -Name "EV" -Value "`"$ExePath`""
    Write-Host "==> Registered auto-start with Windows (HKCU Run)"
    & $ExePath --self-test
}

Write-Host ""
Write-Host "Installed EV -> $InstallDir"
