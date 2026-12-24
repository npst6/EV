$ErrorActionPreference = "Stop"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$Repo = "npst6/EV"
$Archive = "EV-windows-x64.zip"
$InstallDir = Join-Path $env:LOCALAPPDATA "EV"
$TmpZip = Join-Path $env:TEMP $Archive
$TmpSums = Join-Path $env:TEMP "EV-SHA256SUMS.txt"

Write-Host "==> Downloading $Archive & SHA256SUMS.txt from GitHub Releases ($Repo)..."
Invoke-WebRequest -Uri "https://github.com/$Repo/releases/latest/download/$Archive" -OutFile $TmpZip -UseBasicParsing -TimeoutSec 30
Invoke-WebRequest -Uri "https://github.com/$Repo/releases/latest/download/SHA256SUMS.txt" -OutFile $TmpSums -UseBasicParsing -TimeoutSec 15

Write-Host "==> Verifying SHA-256 checksum..."
$ExpectedLine = (Get-Content $TmpSums) | Where-Object { $_ -match "\s+\*?$([regex]::Escape($Archive))$" } | Select-Object -First 1
if (-not $ExpectedLine) {
    Remove-Item -Force $TmpZip, $TmpSums -ErrorAction SilentlyContinue
    throw "SHA-256 entry missing for $Archive in SHA256SUMS.txt. Aborting safely."
}
$ExpectedSha = ($ExpectedLine -split '\s+')[0].Trim().ToLowerInvariant()
$ActualSha = (Get-FileHash -Path $TmpZip -Algorithm SHA256).Hash.ToLowerInvariant()
if ($ExpectedSha -ne $ActualSha) {
    Remove-Item -Force $TmpZip, $TmpSums -ErrorAction SilentlyContinue
    throw "SHA-256 mismatch for $Archive (expected=$ExpectedSha actual=$ActualSha). Aborting safely."
}
Remove-Item -Force $TmpSums -ErrorAction SilentlyContinue
Write-Host "SHA-256 OK ($ActualSha)"

# Stop any existing EV.exe instance cleanly ONLY after archive integrity is verified
Get-Process -Name "EV" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 300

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

    # Register auto-start with Windows: prefer Scheduled Task with RunLevel Highest (Admin, 0 UAC on reboot),
    # falling back cleanly to HKCU Run if user declines UAC.
    $IsAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
    $TaskName = "EV-AutoStart-Admin"
    $AdminTaskRegistered = $false
    if ($IsAdmin) {
        try {
            $Action = New-ScheduledTaskAction -Execute $ExePath -WorkingDirectory $InstallDir
            $Trigger = New-ScheduledTaskTrigger -AtLogOn -User $env:USERNAME
            $Principal = New-ScheduledTaskPrincipal -UserId $env:USERNAME -LogonType Interactive -RunLevel Highest
            $Settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit (New-TimeSpan -Seconds 0)
            Register-ScheduledTask -TaskName $TaskName -Action $Action -Trigger $Trigger -Principal $Principal -Settings $Settings -Force | Out-Null
            Remove-ItemProperty -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" -Name "EV" -ErrorAction SilentlyContinue
            $AdminTaskRegistered = $true
            Write-Host "==> Registered Admin Auto-Start Task ($TaskName, RunLevel Highest)"
        } catch {
            Write-Warning "Could not register Scheduled Task; falling back to HKCU Run: $_"
        }
    } else {
        try {
            $SafeExe  = $ExePath -replace "'", "''"
            $SafeDir  = $InstallDir -replace "'", "''"
            $SafeUser = $env:USERNAME -replace "'", "''"
            $RegCmd = "`$a=New-ScheduledTaskAction -Execute '$SafeExe' -WorkingDirectory '$SafeDir'; `$t=New-ScheduledTaskTrigger -AtLogOn -User '$SafeUser'; `$p=New-ScheduledTaskPrincipal -UserId '$SafeUser' -LogonType Interactive -RunLevel Highest; `$s=New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit (New-TimeSpan -Seconds 0); Register-ScheduledTask -TaskName '$TaskName' -Action `$a -Trigger `$t -Principal `$p -Settings `$s -Force | Out-Null; Start-ScheduledTask -TaskName '$TaskName'"
            $proc = Start-Process powershell -Verb RunAs -ArgumentList "-NoProfile -ExecutionPolicy Bypass -Command `"$RegCmd`"" -Wait -PassThru
            if ($proc.ExitCode -eq 0) {
                Remove-ItemProperty -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" -Name "EV" -ErrorAction SilentlyContinue
                $AdminTaskRegistered = $true
                Write-Host "==> Registered & Started EV with Admin privileges (RunLevel Highest)"
            }
        } catch {
            Write-Host "==> UAC declined; registering standard user auto-start (HKCU Run)"
        }
    }

    & $ExePath --self-test
    if (-not $AdminTaskRegistered) {
        Set-ItemProperty -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" -Name "EV" -Value "`"$ExePath`""
        Write-Host "==> Registered auto-start with Windows (HKCU Run)"
        Start-Process -FilePath $ExePath -WorkingDirectory $InstallDir
    } elseif ($IsAdmin) {
        Start-ScheduledTask -TaskName $TaskName -ErrorAction SilentlyContinue
    }
    Write-Host "==> Started EV in Windows System Tray (Alt+Z to toggle V/E)!"
}

Write-Host ""
Write-Host "Installed & Running EV -> $InstallDir"
