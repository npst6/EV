# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
# Gõ phím thật trên Windows rồi đọc lại chữ hiện ra. Chạy trong CI và trước mỗi bản phát hành.
#   pwsh scripts/dev/test-windows-typing.ps1 -Exe target\release\EnVi.exe
#   pwsh scripts/dev/test-windows-typing.ps1 -Setup dist\EnVi-Setup.exe   (cài thật, cần quyền quản trị)
# Lúc chạy đừng chạm bàn phím. Cấu hình dùng thư mục tạm, không đụng cấu hình của người dùng.
param([string]$Exe, [string]$Setup)
$ErrorActionPreference = "Stop"
$Work = Join-Path ([IO.Path]::GetTempPath()) "envi-thu-go"
New-Item -ItemType Directory -Force -Path $Work | Out-Null

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class Win {
    [StructLayout(LayoutKind.Sequential)] public struct KEY { public ushort vk, scan; public uint flags, time; public IntPtr extra; }
    [StructLayout(LayoutKind.Explicit, Size = 40)] public struct INPUT { [FieldOffset(0)] public uint type; [FieldOffset(8)] public KEY key; }
    public delegate bool EnumProc(IntPtr h, IntPtr l);
    [DllImport("user32.dll")] static extern uint SendInput(uint n, INPUT[] i, int size);
    [DllImport("user32.dll")] static extern uint MapVirtualKey(uint code, uint type);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc p, IntPtr l);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string cls, string title);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
    public static void Key(int vk, bool up) {
        var i = new INPUT[1];
        i[0].type = 1;
        i[0].key.vk = (ushort)vk;
        i[0].key.scan = (ushort)MapVirtualKey((uint)vk, 0);
        i[0].key.flags = up ? 2u : 0u;
        if (SendInput(1, i, 40) != 1) throw new Exception("SendInput bi chan");
    }
    public static string Title(IntPtr h) { var s = new StringBuilder(2048); GetWindowText(h, s, 2048); return s.ToString(); }
    public static IntPtr Tray() { return FindWindow("EVTrayWindowClass", null); }
    public static IntPtr Settings() { return FindWindow("EnViSettingsWindowClass", null); }
    public static IntPtr FindTarget() {
        IntPtr hit = IntPtr.Zero;
        EnumWindows((h, l) => { if (IsWindowVisible(h) && Title(h).Contains("THU[")) { hit = h; return false; } return true; }, IntPtr.Zero);
        return hit;
    }
}
'@

# App đích: một ô chữ, chép nội dung lên tiêu đề cửa sổ để đọc được từ ngoài.
$HostExe = Join-Path $Work "ThuGo.exe"
$HostSrc = Join-Path $Work "ThuGo.cs"
Set-Content -Path $HostSrc -Encoding utf8 -Value @'
using System;
using System.Windows.Forms;
static class ThuGo {
    [STAThread] static void Main(string[] args) {
        var box = new TextBox { Dock = DockStyle.Fill, UseSystemPasswordChar = args.Length > 0 };
        var form = new Form { Width = 700, Height = 90, Text = "THU[]", TopMost = true };
        box.TextChanged += (s, e) => form.Text = "THU[" + box.Text + "]";
        box.KeyDown += (s, e) => { if (e.Control && e.KeyCode == Keys.A) { box.SelectAll(); e.SuppressKeyPress = true; } };
        form.Controls.Add(box);
        Application.Run(form);
    }
}
'@
& "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /target:winexe "/out:$HostExe" $HostSrc
if ($LASTEXITCODE -ne 0) { throw "Không dựng được app thử" }

$script:Failed = 0
$script:Target = [IntPtr]::Zero
function Check([string]$Name, [bool]$Ok, [string]$Detail = "") {
    if ($Ok) { Write-Host "DAT   $Name"; return }
    $script:Failed++
    Write-Host "HONG  $Name  $Detail"
}
function Wait-Until([scriptblock]$Condition, [int]$Seconds = 15) {
    $end = (Get-Date).AddSeconds($Seconds)
    while ((Get-Date) -lt $end) { if (& $Condition) { return $true }; Start-Sleep -Milliseconds 100 }
    return $false
}
function Tap([int]$Vk) { [Win]::Key($Vk, $false); [Win]::Key($Vk, $true) }
function Chord([int[]]$Mods, [int]$Vk, [int]$Repeat = 1) {
    foreach ($m in $Mods) { [Win]::Key($m, $false); Start-Sleep -Milliseconds 20 }
    if ($Vk) {
        for ($i = 0; $i -lt $Repeat; $i++) { [Win]::Key($Vk, $false); Start-Sleep -Milliseconds 40 }
        [Win]::Key($Vk, $true)
    }
    foreach ($m in $Mods) { [Win]::Key($m, $true); Start-Sleep -Milliseconds 20 }
    Start-Sleep -Milliseconds 150
}
function Focus-Target {
    for ($i = 0; $i -lt 20 -and [Win]::GetForegroundWindow() -ne $script:Target; $i++) {
        # Chạm Alt để Windows cho phép đổi cửa sổ trước mặt.
        [Win]::Key(0x12, $false); [void][Win]::SetForegroundWindow($script:Target); [Win]::Key(0x12, $true)
        Start-Sleep -Milliseconds 200
        # Vẫn bị cửa sổ khác giữ: thu nhỏ rồi mở lại để Windows trả quyền đứng trước.
        if ($i % 5 -eq 4) { [void][Win]::ShowWindow($script:Target, 6); [void][Win]::ShowWindow($script:Target, 9); Start-Sleep -Milliseconds 300 }
    }
    $front = [Win]::GetForegroundWindow()
    if ($front -ne $script:Target) { throw "Không đưa được cửa sổ thử lên trước, đang bị '$([Win]::Title($front))' che" }
    Start-Sleep -Milliseconds 300
}
# '<' là phím xóa lùi.
function Type-Keys([string]$Keys, [int]$Gap = 30) {
    foreach ($c in $Keys.ToCharArray()) {
        if ($c -eq '<') { Tap 0x08 } elseif ($c -eq ' ') { Tap 0x20 } else { Tap ([int][char]::ToUpperInvariant($c)) }
        Start-Sleep -Milliseconds $Gap
    }
    Start-Sleep -Milliseconds 500
}
function Read-Target { [regex]::Match([Win]::Title($script:Target), 'THU\[(.*)\]').Groups[1].Value }
function Typed([string]$Keys, [int]$Gap = 30) {
    Focus-Target
    Chord @(0x11) 0x41
    Tap 0x2E
    Start-Sleep -Milliseconds 200
    Type-Keys $Keys $Gap
    Read-Target
}
function Expect([string]$Name, [string]$Keys, [string]$Want, [int]$Gap = 30) {
    $got = Typed $Keys $Gap
    Check $Name ($got -ceq $Want) "muốn '$Want', ra '$got'"
}
function Open-Target([string]$File, [string[]]$Arguments) {
    if ($Arguments) { Start-Process $File -ArgumentList $Arguments } else { Start-Process $File }
    if (-not (Wait-Until { [Win]::FindTarget() -ne [IntPtr]::Zero } 40)) { throw "Không mở được $File" }
    $script:Target = [Win]::FindTarget()
    Start-Sleep -Milliseconds 800
    Wait-Ready $File
}
# Cửa sổ hiện ra chưa chắc ô chữ đã nhận phím (26/12: Chrome hồ sơ mới ra chuỗi rỗng trên CI).
# Gõ thử một chữ số tới khi thấy chữ; chỉ chờ sẵn sàng, không gõ lại ca kiểm nào.
function Wait-Ready([string]$File) {
    $ready = Wait-Until { Focus-Target; Tap 0x31; Start-Sleep -Milliseconds 300; (Read-Target) -ne "" } 30
    if (-not $ready) { throw "Ô chữ của $File không nhận phím" }
}
function Close-Window([IntPtr]$Window) { [void][Win]::PostMessage($Window, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) }
function Close-Target {
    Close-Window $script:Target
    [void](Wait-Until { [Win]::FindTarget() -eq [IntPtr]::Zero })
}
function Stop-EnVi {
    Get-Process EnVi -ErrorAction SilentlyContinue | Stop-Process -Force
    Start-Sleep -Milliseconds 500
}
$ConfigDir = Join-Path $Work "appdata\EV"
$ConfigFile = Join-Path $ConfigDir "config.json"
function Start-EnVi([hashtable]$Config) {
    Stop-EnVi
    New-Item -ItemType Directory -Force $ConfigDir | Out-Null
    Get-ChildItem $ConfigDir | Remove-Item -Force
    [IO.File]::WriteAllText($ConfigFile, ($Config | ConvertTo-Json))
    $old = $env:APPDATA
    $env:APPDATA = Join-Path $Work "appdata"
    try { Start-Process $Exe } finally { $env:APPDATA = $old }
    if (-not (Wait-Until { [Win]::Tray() -ne [IntPtr]::Zero })) { throw "EnVi không chạy" }
    Start-Sleep -Seconds 1
}
function Send-Command([IntPtr]$Window, [int]$Id) {
    [void][Win]::PostMessage($Window, 0x111, [IntPtr]$Id, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 700
}
function Read-Config { Get-Content $ConfigFile -Raw -Encoding utf8 | ConvertFrom-Json }
# Phần riêng tư mã hóa bằng khóa của tài khoản Windows đang chạy.
function Read-Private {
    try { Add-Type -AssemblyName System.Security -ErrorAction SilentlyContinue } catch {}
    try { Add-Type -AssemblyName System.Security.Cryptography.ProtectedData -ErrorAction SilentlyContinue } catch {}
    $hex = (Read-Config).sealed
    $bytes = New-Object byte[] ($hex.Length / 2)
    for ($i = 0; $i -lt $bytes.Length; $i++) { $bytes[$i] = [Convert]::ToByte($hex.Substring($i * 2, 2), 16) }
    $plain = [Security.Cryptography.ProtectedData]::Unprotect($bytes, $null, "CurrentUser")
    [Text.Encoding]::UTF8.GetString($plain) | ConvertFrom-Json
}

function Test-Typing([string]$Where) {
    Expect "$Where, câu thường" "tieengs vieetj " "tiếng việt "
    Expect "$Where, chữ đ và dấu" "ddax" "đã"
    Expect "$Where, ươ" "nguwowif" "người"
    Expect "$Where, xóa lùi rồi gõ lại" "hoom nayf<<<nay" "hôm nay"
    Expect "$Where, gõ nhanh" "hoom nay trowif ddepj quas " "hôm nay trời đẹp quá " 12
    Expect "$Where, xóa rồi gõ lại phím dấu theo thói quen" "vieetj<tj dduowngf<<ngf " "việt đường "
    # Mạng giật thì phần mềm điều khiển từ xa dồn cả câu tới một lượt.
    Expect "$Where, phím dồn một lượt" ("hoom nay trowif ddepj quas " * 3) ("hôm nay trời đẹp quá " * 3) 0
    # Máy quá tải: mọi nhân đều bận mà không được dính chữ, mất dấu.
    $busy = 1..([Environment]::ProcessorCount * 2) | ForEach-Object {
        Start-Process powershell -ArgumentList '-NoProfile', '-Command', 'while ($true) {}' -WindowStyle Hidden -PassThru
    }
    Start-Sleep -Seconds 2
    try {
        Expect "$Where, máy quá tải" ("hoom nay trowif ddepj quas " * 3) ("hôm nay trời đẹp quá " * 3) 12
    } finally { $busy | Stop-Process -Force -ErrorAction SilentlyContinue }
}

if ($Exe) {
    $Exe = (Resolve-Path $Exe).Path
    Start-EnVi @{ macros = @{ dc = "Số 1`nHà Nội" }; autoUpdate = $false }
    Open-Target $HostExe
    Test-Typing "Ô chữ"

    Chord @(0x11, 0x10) 0
    Expect "Ctrl+Shift sang tiếng Anh" "vieetj" "vieetj"
    Chord @(0x11, 0x10) 0
    Expect "Ctrl+Shift về tiếng Việt" "vieetj" "việt"
    Chord @(0x11, 0x12) 0x42
    Expect "Ctrl+Alt+B không tắt tiếng Việt" "vieetj" "việt"

    Start-Process $Exe
    Check "Mở app lần hai thì hiện Cài đặt" (Wait-Until { [Win]::Settings() -ne [IntPtr]::Zero })
    Check "Vẫn chỉ một EnVi chạy" (Wait-Until { @(Get-Process EnVi).Count -eq 1 })
    Send-Command ([Win]::Settings()) 2001
    Expect "Công tắc trong Cài đặt tắt tiếng Việt" "vieetj" "vieetj"
    Send-Command ([Win]::Settings()) 2001
    Expect "Công tắc trong Cài đặt bật lại" "vieetj" "việt"
    Send-Command ([Win]::Settings()) 2004
    Check "Lưu Cài đặt giữ gõ tắt nhiều dòng" ((Read-Private).macros.dc -match "`n")
    $onDisk = Get-ChildItem $ConfigDir -File | ForEach-Object { Get-Content $_.FullName -Raw -Encoding utf8 }
    Check "Gõ tắt trên đĩa không còn chữ thường" (-not ($onDisk -match "Nội"))
    Send-Command ([Win]::Tray()) 1003
    $before = (Read-Config).method
    Close-Window ([Win]::Settings())
    [void](Wait-Until { [Win]::Settings() -eq [IntPtr]::Zero })
    Start-Sleep -Milliseconds 500
    $after = (Read-Config).method
    Check "Đóng Cài đặt không ghi đè kiểu gõ vừa đổi ở khay" ($before -eq $after) "$before thành $after"
    Close-Target

    Start-EnVi @{ toggleHotkey = "ctrl+shift+e"; autoUpdate = $false }
    Open-Target $HostExe
    Focus-Target
    Chord @(0x11, 0x10) 0x45 6
    Expect "Giữ lì phím tắt chỉ đổi một lần" "vieetj" "vieetj"
    Close-Target
    Start-EnVi @{ autoUpdate = $false }
    Open-Target $HostExe @("matkhau")
    Expect "Ô mật khẩu ra phím thô" "vieetj" "vieetj"
    Close-Target

    $rivalExe = Join-Path $Work "VnKey64.exe"
    Copy-Item $HostExe $rivalExe -Force
    $rival = Start-Process $rivalExe -PassThru
    Check "Tự tắt bộ gõ khác" ($rival.WaitForExit(25000))
    if (-not $rival.HasExited) { $rival.Kill(); $rival.WaitForExit() }
    Start-EnVi @{ quitRivals = $false; autoUpdate = $false }
    $rival = Start-Process $rivalExe -PassThru
    Check "Tắt công tắc thì để yên bộ gõ khác" (-not $rival.WaitForExit(13000))
    if (-not $rival.HasExited) { $rival.Kill(); $rival.WaitForExit() }

    $page = Join-Path $Work "thu.html"
    $browsers = [ordered]@{
        Chrome = "$env:ProgramFiles\Google\Chrome\Application\chrome.exe"
        Edge   = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"
    }
    $server = Start-Process python -ArgumentList "-m", "http.server", "8391", "--bind", "127.0.0.1", "--directory", $Work -PassThru -WindowStyle Hidden
    foreach ($name in $browsers.Keys) {
        if (-not (Test-Path $browsers[$name])) { Write-Host "BO    $name chưa cài"; continue }
        foreach ($type in "text", "suggest", "password", "remote") {
            $kind = if ($type -eq "password") { "password" } else { "text" }
            if ($type -eq "suggest") {
                Set-Content $page -Encoding utf8 -Value @'
<meta charset=utf-8><title>THU[]</title><input id=i type=text autofocus><script>
const el = document.getElementById('i'), sugg = ['dự án', 'nguồn gốc'];
let prev = 0;
el.addEventListener('input', ev => {
  const v = el.value;
  if (ev.inputType && ev.inputType.startsWith('insert') && v.length > prev && el.selectionStart === v.length) {
    const hit = sugg.find(s => s.startsWith(v.toLowerCase()) && s.length > v.length);
    if (hit) { el.value = v + hit.slice(v.length); el.setSelectionRange(v.length, el.value.length); }
  }
  prev = el.selectionStart;
  document.title = 'THU[' + el.value + ']';
});
onfocus = () => el.focus();
</script>
'@
            } else {
                Set-Content $page -Encoding utf8 -Value "<meta charset=utf-8><title>THU[]</title><input type=$kind autofocus oninput=""document.title='THU['+this.value+']'""><script>onfocus=()=>document.querySelector('input').focus()</script>"
            }
            $url = "file:///" + ($page -replace '\\', '/')
            # Tên miền điều khiển từ xa trỏ về máy này; tên tab không có gì gợi ý là phiên từ xa.
            if ($type -eq "remote") { $url = "http://thu.kasmweb.com:8391/thu.html" }
            Open-Target $browsers[$name] @("--host-resolver-rules=""MAP *.kasmweb.com 127.0.0.1""", "--no-first-run", "--no-default-browser-check", "--user-data-dir=$Work\$name-$type", "--app=$url")
            Start-Sleep -Seconds 2
            switch ($type) {
                "text" { Test-Typing $name }
                "suggest" {
                    # Ca đầu `ddax` chỉ có 1 nhịp giữa 2 chữ `d`: dùng nhịp gõ người (60 ms) để kịp
                    # độ trễ đồng bộ cây UIA đa tiến trình của Chrome/Edge trên runner CI 2 vCPU.
                    Expect "$name, ô gợi ý tự điền (đã)" "ddax " "đã " 60
                    Expect "$name, ô gợi ý tự điền (người)" "nguwowif " "người " 30
                }
                "password" { Expect "$name, ô mật khẩu ra phím thô" "vieetj" "vieetj" }
                "remote" {
                    Expect "$name, điều khiển máy khác thì nhường" "vieetj" "vieetj"
                    Chord @(0x11, 0x10) 0
                    Close-Target
                    Open-Target $browsers[$name] @("--no-first-run", "--no-default-browser-check", "--user-data-dir=$Work\$name-sau", "--app=file:///$($page -replace '\\', '/')")
                    Start-Sleep -Seconds 2
                    Expect "$name, phím chuyển trong phiên từ xa không đổi máy này" "vieetj" "việt"
                }
            }
            Close-Target
        }
    }
    $server.Kill()
    $envi = Get-Process EnVi -ErrorAction SilentlyContinue
    Check "EnVi không sập giữa chừng" ($null -ne $envi)
    if (-not $envi) { exit 1 }
    Write-Host ("SO    RAM {0:N1} MB, CPU {1:N2} giây cho cả bài" -f ($envi.PrivateMemorySize64 / 1MB), $envi.CPU)
    Stop-EnVi
}

if ($Setup) {
    $install = Start-Process (Resolve-Path $Setup).Path -ArgumentList "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/SP-" -PassThru
    Check "Cài đặt xong" ($install.WaitForExit(120000) -and $install.ExitCode -eq 0)
    $app = Join-Path $env:ProgramFiles "EnVi\EnVi.exe"
    Check "Cài xong EnVi tự chạy" (Wait-Until { [Win]::Tray() -ne [IntPtr]::Zero })
    $task = Get-ScheduledTask "EnVi-AutoStart" -ErrorAction SilentlyContinue
    Check "Có mục tự khởi động" ($null -ne $task)
    if (-not $task) { exit 1 }
    Check "Tự khởi động đúng app" ($task.Actions[0].Execute.Trim('"') -eq $app) $task.Actions[0].Execute
    Check "Chạy cả khi dùng pin" (-not $task.Settings.DisallowStartIfOnBatteries -and -not $task.Settings.StopIfGoingOnBatteries)
    Check "Không tự dừng sau 72 giờ" ($task.Settings.ExecutionTimeLimit -eq "PT0S") $task.Settings.ExecutionTimeLimit
    Stop-EnVi
    Start-ScheduledTask "EnVi-AutoStart"
    Check "Tác vụ khởi động mở được EnVi" (Wait-Until { [Win]::Tray() -ne [IntPtr]::Zero })
    Start-Sleep -Seconds 1
    Open-Target $HostExe
    Test-Typing "Bản đã cài"
    Close-Target
    Stop-EnVi
}

if ($script:Failed) { Write-Host "HONG $($script:Failed) mục"; exit 1 }
Write-Host "GO_THAT_OK"
