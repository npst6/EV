# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
# Chụp cửa sổ Cài đặt thật: 5 trang × Việt / Anh × Sáng / Tối, để người xem lại bằng mắt.
#   pwsh scripts/dev/capture-windows-settings.ps1 -Exe target\release\EnVi.exe -Out dist\cai-dat-windows
# Cấu hình nằm ở thư mục tạm với dữ liệu bịa, không đụng cấu hình của người dùng.
param([Parameter(Mandatory)][string]$Exe, [string]$Out = "dist\cai-dat-windows")
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class Shot {
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int left, top, right, bottom; }
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindow(string cls, string title);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr h, IntPtr dc, uint flags);
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
    public static IntPtr Tray() { return FindWindow("EVTrayWindowClass", null); }
    public static IntPtr Settings() { return FindWindow("EnViSettingsWindowClass", null); }
    // Không khai thì Windows báo cỡ đã thu nhỏ khi màn hình đặt trên 100%.
    public static RECT Client(IntPtr h) { SetThreadDpiAwarenessContext(new IntPtr(-4)); RECT r; GetClientRect(h, out r); return r; }
    public static bool Print(IntPtr h, IntPtr dc) { SetThreadDpiAwarenessContext(new IntPtr(-4)); return PrintWindow(h, dc, 3); }
}
'@

$Exe = (Resolve-Path $Exe).Path
New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path
$AppData = Join-Path ([IO.Path]::GetTempPath()) "envi-chup-cai-dat"
$script:Failed = 0
function Fail([string]$Text) { $script:Failed++; Write-Host "HONG  $Text" }
function Wait-Until([scriptblock]$Condition, [int]$Seconds = 15) {
    $end = (Get-Date).AddSeconds($Seconds)
    while ((Get-Date) -lt $end) { if (& $Condition) { return $true }; Start-Sleep -Milliseconds 100 }
    return $false
}
function Send([IntPtr]$Window, [uint32]$Message, [long]$Value) {
    [void][Shot]::PostMessage($Window, $Message, [IntPtr]$Value, [IntPtr]::Zero)
}

# Ảnh hỏng thường là một màu; ảnh đúng có nền đúng Sáng / Tối và nhiều màu.
function Test-Picture($Picture, [string]$Name, [bool]$Dark, [double]$Scale) {
    $colors = @{}
    for ($y = 4; $y -lt $Picture.Height; $y += 9) {
        for ($x = 4; $x -lt $Picture.Width; $x += 9) { $colors[$Picture.GetPixel($x, $y).ToArgb()] = $true }
    }
    if ($colors.Count -lt 12) { Fail "$Name chỉ có $($colors.Count) màu, có vẻ trắng hoặc đen toàn bộ" }
    # Lề trái vùng nội dung (x=6): chỉ có nền cửa sổ.
    $back = $Picture.GetPixel([int](6 * $Scale), [int]($Picture.Height / 2)).GetBrightness()
    if ($Dark -ne ($back -lt 0.4)) { Fail "$Name sai nền Sáng / Tối (độ sáng $back)" }
}

function Save-Picture([IntPtr]$Window, [string]$Name, [bool]$Dark) {
    $scale = [Shot]::GetDpiForWindow($Window) / 96.0
    $r = [Shot]::Client($Window)
    $want = "$([math]::Round(584 * $scale))x$([math]::Round(468 * $scale))"
    if ("$($r.right)x$($r.bottom)" -ne $want) { Fail "$Name cỡ $($r.right)x$($r.bottom), đúng ra $want" }
    if ($r.right -le 0 -or $r.bottom -le 0) { return $Name }
    $picture = New-Object System.Drawing.Bitmap $r.right, $r.bottom
    $graphics = [System.Drawing.Graphics]::FromImage($picture)
    try {
        $dc = $graphics.GetHdc()
        try { $printed = [Shot]::Print($Window, $dc) } finally { $graphics.ReleaseHdc($dc) }
        if (-not $printed) { Fail "$Name không chụp được" }
        Test-Picture $picture $Name $Dark $scale
        $file = Join-Path $Out "$Name.png"
        $picture.Save($file, [System.Drawing.Imaging.ImageFormat]::Png)
        Write-Host "CHUP  $Name"
        $sha = [System.Security.Cryptography.SHA256]::Create()
        try { return ([BitConverter]::ToString($sha.ComputeHash([IO.File]::ReadAllBytes($file)))).Replace("-", "") } finally { $sha.Dispose() }
    } finally { $graphics.Dispose(); $picture.Dispose() }
}

if ([Shot]::Tray() -ne [IntPtr]::Zero) { throw "EnVi đang chạy: thoát EnVi ở khay rồi chạy lại" }
$pages = "go-phim", "go-tat", "ung-dung", "he-thong", "thong-tin"
foreach ($language in "vi", "en") {
    foreach ($mode in 1, 2) {
        $look = if ($mode -eq 2) { "toi" } else { "sang" }
        $folder = Join-Path $AppData "$language-$look\EV"
        New-Item -ItemType Directory -Force $folder | Out-Null
        $config = @{
            uiLanguage = $language; appearanceMode = $mode; autoUpdate = $false
            macros = @{ dc = "12 Phố Thử, Hà Nội"; kg = "Kính gửi Anh Bình"; hn = "Hà Nội" }
            bypassApps = @("notepad.exe", "powershell.exe"); remoteHosts = @("MAY-THU")
        }
        [IO.File]::WriteAllText((Join-Path $folder "config.json"), ($config | ConvertTo-Json))
        $old = $env:APPDATA
        $env:APPDATA = Split-Path $folder
        try { $app = Start-Process $Exe -PassThru } finally { $env:APPDATA = $old }
        try {
            if (-not (Wait-Until { [Shot]::Tray() -ne [IntPtr]::Zero })) { throw "EnVi không chạy" }
            Start-Sleep -Seconds 1
            Send ([Shot]::Tray()) 0x111 1005
            if (-not (Wait-Until { [Shot]::IsWindowVisible([Shot]::Settings()) })) { throw "Không mở được Cài đặt" }
            $window = [Shot]::Settings()
            Start-Sleep -Seconds 2
            $seen = @{}
            for ($i = 0; $i -lt $pages.Count; $i++) {
                Send $window 0x111 (1901 + $i)
                Start-Sleep -Milliseconds 900
                $name = "$language-$look-$($i + 1)-$($pages[$i])"
                $hash = Save-Picture $window $name ($mode -eq 2)
                if ($seen[$hash]) { Fail "$name giống hệt $($seen[$hash]): không chuyển trang" }
                $seen[$hash] = $name
                if ($i -eq 0) {
                    # Trang Gõ phím dài hơn cửa sổ: lăn chuột xuống cuối rồi chụp nốt.
                    Send $window 0x20A 0xF0000000L
                    Start-Sleep -Milliseconds 900
                    $hash = Save-Picture $window "$name-cuoi" ($mode -eq 2)
                    if ($seen[$hash]) { Fail "$name không cuộn được" }
                    $seen[$hash] = "$name-cuoi"
                }
            }
            if ($app.HasExited) { Fail "EnVi thoát giữa chừng ($language, $look)" }
        } finally {
            # Gửi WM_CLOSE trước để tiến trình thoát sạch (flush profile llvm-cov nếu đang đo phủ).
            $tray = [Shot]::Tray()
            if ($tray -ne [IntPtr]::Zero) { Send $tray 0x10 0 }
            if (-not $app.HasExited) { [void]$app.WaitForExit(2000) }
            if (-not $app.HasExited) { $app | Stop-Process -Force; [void]$app.WaitForExit(5000) }
        }
        [void](Wait-Until { [Shot]::Tray() -eq [IntPtr]::Zero })
    }
}
if ($script:Failed) { throw "$($script:Failed) lỗi khi chụp Cài đặt" }
Write-Host "CAI_DAT_OK"
