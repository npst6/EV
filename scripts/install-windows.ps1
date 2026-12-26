$ErrorActionPreference = "Stop"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$Repo = "npst6/EnVi"
$Archive = if ($env:PROCESSOR_ARCHITECTURE -eq "ARM64") { "EnVi-windows-arm64.zip" } elseif ([Environment]::Is64BitOperatingSystem) { "EnVi-windows-x64.zip" } else { "EnVi-windows-x86.zip" }
$IsAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
# CWE-426 protection: Admin installs MUST live under Program Files (non-writable by standard users);
# standard-user installs stay in LocalAppData and never register an Admin scheduled task.
$InstallDir = if ($IsAdmin) { Join-Path $env:ProgramFiles "EnVi" } else { Join-Path $env:LOCALAPPDATA "EnVi" }
# TOCTOU protection: use an isolated GUID temp directory instead of a predictable path in %TEMP%.
$WorkTmp = Join-Path $env:TEMP ("ev-install-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $WorkTmp | Out-Null
$TmpZip = Join-Path $WorkTmp $Archive
$TmpSums = Join-Path $WorkTmp "SHA256SUMS.txt"
$TmpSig = Join-Path $WorkTmp "SHA256SUMS.sig"

try {
# Chốt đúng tag mới nhất qua chuyển hướng releases/latest (không dính giới hạn 60 req/giờ của api.github.com).
$Req = [System.Net.HttpWebRequest]::Create("https://github.com/$Repo/releases/latest")
$Req.AllowAutoRedirect = $true
$Req.Timeout = 15000
$Req.UserAgent = "EnVi-Installer/1.0"
$Resp = $Req.GetResponse()
$FinalUrl = $Resp.ResponseUri.AbsoluteUri
$Resp.Close()
$Tag = ($FinalUrl.TrimEnd('/') -split '/')[-1]
if ($Tag -notmatch '^v[0-9]+\.[0-9]+\.[0-9]+$') {
    throw "Invalid release tag '$Tag'. Aborting safely."
}
$BaseUrl = "https://github.com/$Repo/releases/download/$Tag"
Write-Host "==> Downloading $Archive, SHA256SUMS.txt & SHA256SUMS.sig ($Tag)..."
Invoke-WebRequest -Uri "$BaseUrl/$Archive" -OutFile $TmpZip -UseBasicParsing -TimeoutSec 30
Invoke-WebRequest -Uri "$BaseUrl/SHA256SUMS.txt" -OutFile $TmpSums -UseBasicParsing -TimeoutSec 15
Invoke-WebRequest -Uri "$BaseUrl/SHA256SUMS.sig" -OutFile $TmpSig -UseBasicParsing -TimeoutSec 15

Write-Host "==> Verifying Ed25519 signature of SHA256SUMS.txt ($Tag)..."
# Xác thực chữ ký Ed25519 thuần .NET (System.Numerics.BigInteger + SHA512), chạy trên mọi PowerShell 5.1+.
Add-Type -ReferencedAssemblies System.Numerics -TypeDefinition @"
using System;
using System.Numerics;
using System.Security.Cryptography;
public static class EnViEd25519 {
    private static readonly BigInteger P = (BigInteger.One << 255) - 19;
    private static readonly BigInteger L = (BigInteger.One << 252) + BigInteger.Parse("27742317777372353535851937790883648493");
    private static readonly BigInteger D = Mod(-121665 * BigInteger.ModPow(121666, P - 2, P));
    private static readonly BigInteger I = BigInteger.ModPow(2, (P - 1) / 4, P);
    private static BigInteger Mod(BigInteger x) { var r = x % P; return r.Sign < 0 ? r + P : r; }
    private static BigInteger FromLe(byte[] b, int off, int len) {
        var tmp = new byte[len + 1];
        Array.Copy(b, off, tmp, 0, len);
        return new BigInteger(tmp);
    }
    private static BigInteger[] Add(BigInteger[] p, BigInteger[] q) {
        var a = Mod((p[1] - p[0]) * (q[1] - q[0]));
        var b = Mod((p[1] + p[0]) * (q[1] + q[0]));
        var c = Mod(2 * D * p[3] * q[3]);
        var d = Mod(2 * p[2] * q[2]);
        var e = Mod(b - a); var f = Mod(d - c); var g = Mod(d + c); var h = Mod(b + a);
        return new[] { Mod(e * f), Mod(g * h), Mod(f * g), Mod(e * h) };
    }
    private static BigInteger[] Mul(BigInteger[] p, BigInteger n) {
        var r = new[] { BigInteger.Zero, BigInteger.One, BigInteger.One, BigInteger.Zero };
        var q = p;
        while (n > 0) {
            if (!n.IsEven) r = Add(r, q);
            q = Add(q, q); n >>= 1;
        }
        return r;
    }
    private static BigInteger[] Dec(byte[] b, int off) {
        var y = FromLe(b, off, 32) & ((BigInteger.One << 255) - 1);
        if (y >= P) return null;
        var y2 = Mod(y * y);
        var x2 = Mod((y2 - 1) * BigInteger.ModPow(Mod(D * y2 + 1), P - 2, P));
        var x = BigInteger.ModPow(x2, (P + 3) / 8, P);
        if (Mod(x * x - x2) != 0) x = Mod(x * I);
        if (Mod(x * x - x2) != 0) return null;
        if (x.IsZero && ((b[off + 31] >> 7) & 1) == 1) return null;
        if ((x.IsEven ? 0 : 1) != ((b[off + 31] >> 7) & 1)) x = Mod(-x);
        return new[] { x, y, BigInteger.One, Mod(x * y) };
    }
    public static bool Verify(byte[] pub, byte[] msg, byte[] sig) {
        if (pub == null || pub.Length != 32 || sig == null || sig.Length != 64) return false;
        var R = Dec(sig, 0); var A = Dec(pub, 0);
        if (R == null || A == null) return false;
        var S = FromLe(sig, 32, 32);
        if (S >= L) return false;
        var By = Mod(4 * BigInteger.ModPow(5, P - 2, P));
        var Bx = BigInteger.Parse("15112221349535400772501151409588531511454012693041857206046113283949847762202");
        var B = new[] { Bx, By, BigInteger.One, Mod(Bx * By) };
        var hIn = new byte[64 + msg.Length];
        Array.Copy(sig, 0, hIn, 0, 32);
        Array.Copy(pub, 0, hIn, 32, 32);
        Array.Copy(msg, 0, hIn, 64, msg.Length);
        byte[] h;
        using (var sha = SHA512.Create()) h = sha.ComputeHash(hIn);
        var k = FromLe(h, 0, 64) % L;
        var lhs = Mul(B, S);
        var rhs = Add(R, Mul(A, k));
        return Mod(lhs[0] * rhs[2] - rhs[0] * lhs[2]) == 0 && Mod(lhs[1] * rhs[2] - rhs[1] * lhs[2]) == 0;
    }
}
"@
[byte[]]$PubKey = @(0x91,0x16,0xb5,0x98,0x8c,0x86,0x8d,0xf9,0x8b,0x87,0x3d,0xa2,0x9a,0x5a,0x28,0x1f,0xf6,0xea,0xf3,0x9c,0xcd,0x65,0xab,0x24,0xc9,0x86,0xef,0x5c,0xd4,0xd2,0xb6,0x3e)
[byte[]]$PrefixBytes = [System.Text.Encoding]::UTF8.GetBytes("EnVi $Tag`n")
[byte[]]$SumsBytes = [System.IO.File]::ReadAllBytes($TmpSums)
[byte[]]$MsgBytes = New-Object byte[] ($PrefixBytes.Length + $SumsBytes.Length)
[Array]::Copy($PrefixBytes, 0, $MsgBytes, 0, $PrefixBytes.Length)
[Array]::Copy($SumsBytes, 0, $MsgBytes, $PrefixBytes.Length, $SumsBytes.Length)
[byte[]]$SigBytes = [System.IO.File]::ReadAllBytes($TmpSig)
if (-not [EnViEd25519]::Verify($PubKey, $MsgBytes, $SigBytes)) {
    throw "Ed25519 signature verification FAILED for $Tag. Aborting safely."
}
Write-Host "Ed25519 signature OK ($Tag)"

Write-Host "==> Verifying SHA-256 checksum..."
$ExpectedLine = (Get-Content $TmpSums) | Where-Object { $_ -match "\s+\*?$([regex]::Escape($Archive))$" } | Select-Object -First 1
if (-not $ExpectedLine) {
    Remove-Item -Force $TmpZip, $TmpSums -ErrorAction SilentlyContinue
    throw "SHA-256 entry missing for $Archive in SHA256SUMS.txt. Aborting safely."
}
$ExpectedSha = ($ExpectedLine -split '\s+')[0].Trim().ToLowerInvariant()
$ShaAlg = [System.Security.Cryptography.SHA256]::Create()
$ZipStream = [System.IO.File]::OpenRead($TmpZip)
try {
    $ActualSha = ([BitConverter]::ToString($ShaAlg.ComputeHash($ZipStream))).Replace("-", "").ToLowerInvariant()
} finally {
    $ZipStream.Dispose()
    $ShaAlg.Dispose()
}
if ($ExpectedSha -ne $ActualSha) {
    Remove-Item -Force $TmpZip, $TmpSums -ErrorAction SilentlyContinue
    throw "SHA-256 mismatch for $Archive (expected=$ExpectedSha actual=$ActualSha). Aborting safely."
}
Remove-Item -Force $TmpSums -ErrorAction SilentlyContinue
Write-Host "SHA-256 OK ($ActualSha)"

# Chỉ dừng EnVi trong phiên người dùng hiện tại, không giết tiến trình của tài khoản khác trên máy dùng chung.
$MySession = (Get-Process -Id $PID).SessionId
Get-Process -Name "EV","VnKey","EnVi" -ErrorAction SilentlyContinue | Where-Object { $_.SessionId -eq $MySession } | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 300

Write-Host "==> Extracting to $InstallDir..."
New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
Add-Type -AssemblyName System.IO.Compression.FileSystem
$ArchiveZip = [System.IO.Compression.ZipFile]::OpenRead($TmpZip)
try {
    foreach ($Entry in $ArchiveZip.Entries) {
        if (-not $Entry.Name) { continue }
        $DestFile = Join-Path $InstallDir $Entry.Name
        [System.IO.Compression.ZipFileExtensions]::ExtractToFile($Entry, $DestFile, $true)
    }
} finally {
    $ArchiveZip.Dispose()
}
Remove-Item -Force $TmpZip

# Dọn tệp rời thừa từ bản cũ (EnVi.exe nay đã tự mang biểu tượng & Cài đặt tất cả trong 1).
foreach ($Legacy in "ev-settings.ps1", "adapter_win.dll", "EnVi.ico") {
    Remove-Item -Force -ErrorAction SilentlyContinue (Join-Path $InstallDir $Legacy)
}

# Tên cũ "EV", "VnKey": gỡ hết mục khởi động và lối tắt để không chạy hai bản.
foreach ($Old in "EV", "VnKey") {
    if (Get-Command Unregister-ScheduledTask -ErrorAction SilentlyContinue) {
        Unregister-ScheduledTask -TaskName "$Old-AutoStart" -Confirm:$false -ErrorAction SilentlyContinue
    }
    Remove-ItemProperty -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" -Name $Old -ErrorAction SilentlyContinue
    Remove-Item -Force -ErrorAction SilentlyContinue (Join-Path $InstallDir "$Old.exe")
    foreach ($Folder in "Desktop", "Programs") {
        Remove-Item -Force -ErrorAction SilentlyContinue (Join-Path ([Environment]::GetFolderPath($Folder)) "$Old.lnk")
    }
}

# Tạo lối tắt Start Menu & Desktop trỏ thẳng biểu tượng nhúng trong EnVi.exe
$ExePath = Join-Path $InstallDir "EnVi.exe"
if (-not (Test-Path $ExePath)) {
    throw "Incomplete archive: missing EnVi.exe inside verified $Archive."
}
if (Test-Path $ExePath) {
    $WshShell = New-Object -ComObject WScript.Shell
    foreach ($lnkPath in @(
        (Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\EnVi.lnk"),
        (Join-Path ([Environment]::GetFolderPath("Desktop")) "EnVi.lnk")
    )) {
        $Shortcut = $WshShell.CreateShortcut($lnkPath)
        $Shortcut.TargetPath = $ExePath
        $Shortcut.WorkingDirectory = $InstallDir
        $Shortcut.IconLocation = "$ExePath,0"
        $Shortcut.Description = "EnVi — Bộ gõ Tiếng Việt (Rust)"
        $Shortcut.Save()
    }
    Write-Host "==> Created Start Menu & Desktop shortcuts with EnVi icon"

    # Register auto-start with Windows: ONLY register RunLevel Highest Scheduled Task when installed
    # under admin-protected Program Files (`$IsAdmin`), preventing local privilege escalation (CWE-426).
    $TaskName = "EnVi-AutoStart"
    $AdminTaskRegistered = $false
    if ($IsAdmin) {
        try {
            $InteractiveUser = (Get-CimInstance Win32_ComputerSystem -ErrorAction SilentlyContinue).UserName
            if (-not $InteractiveUser) { $InteractiveUser = $env:USERNAME }
            $Action = New-ScheduledTaskAction -Execute $ExePath -WorkingDirectory $InstallDir
            $Trigger = New-ScheduledTaskTrigger -AtLogOn -User $InteractiveUser
            $Principal = New-ScheduledTaskPrincipal -UserId $InteractiveUser -LogonType Interactive -RunLevel Highest
            $Settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit (New-TimeSpan -Seconds 0)
            Register-ScheduledTask -TaskName $TaskName -Action $Action -Trigger $Trigger -Principal $Principal -Settings $Settings -Force | Out-Null
            Remove-ItemProperty -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" -Name "EnVi" -ErrorAction SilentlyContinue
            $AdminTaskRegistered = $true
            Write-Host "==> Registered Admin Auto-Start Task ($TaskName, RunLevel Highest) in $InstallDir"
        } catch {
            Write-Warning "Could not register Scheduled Task; falling back to HKCU Run: $_"
        }
    }

    & $ExePath --self-test
    if (-not $AdminTaskRegistered) {
        Set-ItemProperty -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" -Name "EnVi" -Value "`"$ExePath`""
        Write-Host "==> Registered auto-start with Windows (HKCU Run)"
        Start-Process -FilePath $ExePath -WorkingDirectory $InstallDir
    } elseif ($IsAdmin) {
        Start-ScheduledTask -TaskName $TaskName -ErrorAction SilentlyContinue
    }
    Write-Host "==> Started EnVi in Windows System Tray (Ctrl+Shift to toggle V/E)!"
}

Write-Host ""
Write-Host "Installed & Running EnVi -> $InstallDir"
} finally {
    Remove-Item -Recurse -Force $WorkTmp -ErrorAction SilentlyContinue
}
