$ErrorActionPreference = "Stop"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$Repo = "npst6/EV"
$Archive = "EV-windows-x64.zip"
$InstallDir = Join-Path $env:LOCALAPPDATA "EV"
$TmpZip = Join-Path $env:TEMP $Archive

# Stop any existing EV.exe instance cleanly before replacing binary
Get-Process -Name "EV" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 300

Write-Host "==> Downloading $Archive from GitHub Releases ($Repo)..."
Invoke-WebRequest -Uri "https://github.com/$Repo/releases/latest/download/$Archive" -OutFile $TmpZip -UseBasicParsing

Write-Host "==> Extracting to $InstallDir..."
New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
Expand-Archive -Path $TmpZip -DestinationPath $InstallDir -Force
Remove-Item -Force $TmpZip

# Ensure Windows Settings GUI & App Icon are present
$GuiPath = Join-Path $InstallDir "ev-settings.ps1"
if (-not (Test-Path $GuiPath)) {
    Invoke-WebRequest -Uri "https://raw.githubusercontent.com/$Repo/main/packaging/windows/ev-settings.ps1" -OutFile $GuiPath -UseBasicParsing
}
$IcoPath = Join-Path $InstallDir "EV.ico"
if (-not (Test-Path $IcoPath)) {
    Invoke-WebRequest -Uri "https://raw.githubusercontent.com/$Repo/main/packaging/windows/EV.ico" -OutFile $IcoPath -UseBasicParsing
}

# Create Start Menu & Desktop shortcuts with real EV.ico icon so EV shows in Windows Search
$ExePath = Join-Path $InstallDir "EV.exe"
if (Test-Path $ExePath) {
    $WshShell = New-Object -ComObject WScript.Shell
    foreach ($lnkPath in @(
        (Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\EV.lnk"),
        (Join-Path ([Environment]::GetFolderPath("Desktop")) "EV.lnk")
    )) {
        $Shortcut = $WshShell.CreateShortcut($lnkPath)
        $Shortcut.TargetPath = $ExePath
        $Shortcut.WorkingDirectory = $InstallDir
        $Shortcut.IconLocation = "$IcoPath,0"
        $Shortcut.Description = "EV — Bộ gõ Tiếng Việt (Rust)"
        $Shortcut.Save()
    }
    Write-Host "==> Created Start Menu & Desktop shortcuts with EV icon"

    # Register auto-start with Windows (current user, no Admin needed)
    Set-ItemProperty -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" -Name "EV" -Value "`"$ExePath`""
    Write-Host "==> Registered auto-start with Windows (HKCU Run)"

    & $ExePath --self-test
    Start-Process -FilePath $ExePath -WorkingDirectory $InstallDir
    Write-Host "==> Started EV in Windows System Tray (Alt+Z to toggle V/E)!"
}

Write-Host ""
Write-Host "Installed & Running EV -> $InstallDir"
