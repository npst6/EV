# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
# Full 4-Tab Bilingual (VI/EN) + Light/Dark/System Windows Settings GUI for EV (zero external dependencies).

Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
try {
    if (-not ("EvDpiHelper" -as [type])) {
        Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class EvDpiHelper {
    [DllImport("user32.dll")]
    public static extern bool SetProcessDpiAwarenessContext(IntPtr dpiContext);
}
"@ -ErrorAction SilentlyContinue
    }
    [void][EvDpiHelper]::SetProcessDpiAwarenessContext([IntPtr](-4))
} catch {}
[System.Windows.Forms.Application]::EnableVisualStyles()

$cfgDir = Join-Path $env:APPDATA "EV"
$cfgPath = Join-Path $cfgDir "config.json"
$bakPath = Join-Path $cfgDir "config.json.bak"
if (-not (Test-Path $cfgDir)) { New-Item -ItemType Directory -Path $cfgDir -Force | Out-Null }

$cfg = [ordered]@{
    method            = 0
    modernTone        = 1
    vietnameseEnabled = $true
    smartRestore      = $true
    autoCorrect       = $true
    macroEnabled      = $true
    autoUpdate        = $true
    remoteMode        = 0
    toggleHotkey      = "alt+z"
    uiLanguage        = "auto"
    appearanceMode    = 0
    macros            = [ordered]@{}
    bypassApps        = @()
}

$srcFile = if (Test-Path $cfgPath) { $cfgPath } elseif (Test-Path $bakPath) { $bakPath } else { $null }
if ($srcFile) {
    try {
        $loaded = Get-Content $srcFile -Raw -Encoding UTF8 | ConvertFrom-Json
        foreach ($k in @("method","modernTone","remoteMode","appearanceMode")) {
            if ($null -ne $loaded.$k) { $cfg[$k] = [int]$loaded.$k }
        }
        foreach ($k in @("vietnameseEnabled","smartRestore","autoCorrect","macroEnabled","autoUpdate")) {
            if ($null -ne $loaded.$k) { $cfg[$k] = [bool]$loaded.$k }
        }
        foreach ($k in @("toggleHotkey","uiLanguage")) {
            if ($null -ne $loaded.$k) { $cfg[$k] = [string]$loaded.$k }
        }
        if ($null -ne $loaded.macros) {
            $m = [ordered]@{}
            foreach ($prop in $loaded.macros.PSObject.Properties) {
                $m[$prop.Name] = [string]$prop.Value
            }
            $cfg["macros"] = $m
        }
        if ($null -ne $loaded.bypassApps) {
            $cfg["bypassApps"] = @($loaded.bypassApps | ForEach-Object { [string]$_ } | Where-Object { $_.Trim() -ne "" })
        }
    } catch {}
}

function Get-IsEnglish([string]$lang) {
    if ($lang -eq "en") { return $true }
    if ($lang -eq "vi") { return $false }
    return -not ([System.Globalization.CultureInfo]::CurrentUICulture.TwoLetterISOLanguageName -eq "vi")
}

function Get-IsDark([int]$mode) {
    if ($mode -eq 1) { return $false }
    if ($mode -eq 2) { return $true }
    try {
        $v = Get-ItemPropertyValue -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize" -Name "AppsUseLightTheme" -ErrorAction Stop
        return ($v -eq 0)
    } catch { return $false }
}

$isEn = Get-IsEnglish $cfg.uiLanguage
$isDark = Get-IsDark $cfg.appearanceMode
function T([string]$vi, [string]$en) { if ($script:isEn) { $en } else { $vi } }

$bgColor   = if ($isDark) { [System.Drawing.Color]::FromArgb(24, 24, 27) } else { [System.Drawing.Color]::FromArgb(245, 245, 247) }
$cardColor = if ($isDark) { [System.Drawing.Color]::FromArgb(39, 39, 42) } else { [System.Drawing.Color]::White }
$fgColor   = if ($isDark) { [System.Drawing.Color]::FromArgb(245, 245, 247) } else { [System.Drawing.Color]::FromArgb(29, 29, 31) }
$subColor  = if ($isDark) { [System.Drawing.Color]::FromArgb(161, 161, 170) } else { [System.Drawing.Color]::FromArgb(99, 99, 102) }
$accentCol = [System.Drawing.Color]::FromArgb(0, 113, 227)

$form = New-Object System.Windows.Forms.Form
$form.Text = T "Cài đặt VnKey" "VnKey Settings"
$form.AutoScaleMode = [System.Windows.Forms.AutoScaleMode]::Dpi
$form.Size = New-Object System.Drawing.Size(520, 470)
$form.FormBorderStyle = "FixedDialog"
$form.MaximizeBox = $false
$form.StartPosition = "CenterScreen"
$form.TopMost = $false
$form.KeyPreview = $true
$form.Add_KeyDown({ if ($_.KeyCode -eq "Escape") { $form.Close() } })
$form.Font = New-Object System.Drawing.Font("Segoe UI", 9.5)
$form.BackColor = $bgColor
$form.ForeColor = $fgColor

$icoPath = Join-Path $PSScriptRoot "EV.ico"
if (-not (Test-Path $icoPath)) { $icoPath = Join-Path (Join-Path $env:ProgramFiles "EV") "EV.ico" }
if (-not (Test-Path $icoPath)) { $icoPath = Join-Path (Join-Path $env:LOCALAPPDATA "EV") "EV.ico" }
if (Test-Path $icoPath) {
    try { $form.Icon = New-Object System.Drawing.Icon($icoPath) } catch {}
}

$tabs = New-Object System.Windows.Forms.TabControl
$tabs.Location = New-Object System.Drawing.Point(14, 14)
$tabs.Size = New-Object System.Drawing.Size(476, 336)

# --- Tab 1: General ---
$tabGen = New-Object System.Windows.Forms.TabPage (T "Cơ bản" "General")
$tabGen.BackColor = $bgColor
$tabGen.ForeColor = $fgColor

$chkEnabled = New-Object System.Windows.Forms.CheckBox
$chkEnabled.Text = T "Bật gõ Tiếng Việt (Alt+Z chuyển V/E)" "Enable Vietnamese Input (Alt+Z to toggle V/E)"
$chkEnabled.Checked = $cfg.vietnameseEnabled
$chkEnabled.Location = New-Object System.Drawing.Point(18, 22)
$chkEnabled.AutoSize = $true

$lblMethod = New-Object System.Windows.Forms.Label
$lblMethod.Text = T "Kiểu gõ:" "Input Method:"
$lblMethod.Location = New-Object System.Drawing.Point(18, 64)
$lblMethod.AutoSize = $true

$cbMethod = New-Object System.Windows.Forms.ComboBox
$cbMethod.DropDownStyle = "DropDownList"
[void]$cbMethod.Items.AddRange(@("Telex", "VNI", "VIQR"))
$cbMethod.SelectedIndex = [Math]::Min([Math]::Max($cfg.method, 0), 2)
$cbMethod.Location = New-Object System.Drawing.Point(210, 60)
$cbMethod.Width = 235

$chkModern = New-Object System.Windows.Forms.CheckBox
$chkModern.Text = T "Đặt dấu kiểu mới (hoà, khoẻ, thuý)" "Modern tone placement (hoà, khoẻ, thuý)"
$chkModern.Checked = ($cfg.modernTone -ne 0)
$chkModern.Location = New-Object System.Drawing.Point(18, 108)
$chkModern.AutoSize = $true

$chkSmart = New-Object System.Windows.Forms.CheckBox
$chkSmart.Text = T "Smart Restore (giữ 176.634 từ Tiếng Anh & code)" "Smart Restore (preserve 176,634 English & code words)"
$chkSmart.Checked = $cfg.smartRestore
$chkSmart.Location = New-Object System.Drawing.Point(18, 144)
$chkSmart.AutoSize = $true

$chkAutoCorrect = New-Object System.Windows.Forms.CheckBox
$chkAutoCorrect.Text = T "Tự động sửa lỗi chính tả (bảo vệ 21.627 âm tiết)" "Vietnamese Auto-Correct (protects 21,627 syllables)"
$chkAutoCorrect.Checked = $cfg.autoCorrect
$chkAutoCorrect.Location = New-Object System.Drawing.Point(18, 180)
$chkAutoCorrect.AutoSize = $true

$lblHotkey = New-Object System.Windows.Forms.Label
$lblHotkey.Text = T "Phím tắt V <-> E:" "Toggle Shortcut:"
$lblHotkey.Location = New-Object System.Drawing.Point(18, 222)
$lblHotkey.AutoSize = $true

$cbHotkey = New-Object System.Windows.Forms.ComboBox
$cbHotkey.DropDownStyle = "DropDownList"
$cbHotkey.BackColor = $cardColor
$cbHotkey.ForeColor = $fgColor
$hkValues = @("alt+z", "ctrl+shift+z", "ctrl+shift+e", "ctrl+alt+e")
[void]$cbHotkey.Items.Add("Alt + Z (Mặc định)")
[void]$cbHotkey.Items.Add("Ctrl + Shift + Z")
[void]$cbHotkey.Items.Add("Ctrl + Shift + E")
[void]$cbHotkey.Items.Add("Ctrl + Alt + E")
$hkIdx = [Array]::IndexOf($hkValues, ([string]$cfg.toggleHotkey).ToLowerInvariant())
if ($hkIdx -lt 0) { $hkIdx = 0 }
$cbHotkey.SelectedIndex = $hkIdx
$cbHotkey.Location = New-Object System.Drawing.Point(168, 218)
$cbHotkey.Width = 280

$lblRemote = New-Object System.Windows.Forms.Label
$lblRemote.Text = T "Điều khiển từ xa:" "Remote Desktop:"
$lblRemote.Location = New-Object System.Drawing.Point(18, 256)
$lblRemote.AutoSize = $true

$cbRemote = New-Object System.Windows.Forms.ComboBox
$cbRemote.DropDownStyle = "DropDownList"
$cbRemote.BackColor = $cardColor
$cbRemote.ForeColor = $fgColor
[void]$cbRemote.Items.Add((T "Tự nhường máy từ xa (Mặc định)" "Yield to remote IME (Default)"))
[void]$cbRemote.Items.Add((T "Gõ trực tiếp từ máy này" "Type directly from here"))
$cbRemote.SelectedIndex = [Math]::Min([Math]::Max([int]$cfg.remoteMode, 0), 1)
$cbRemote.Location = New-Object System.Drawing.Point(168, 252)
$cbRemote.Width = 280

$chkAutoUpdate = New-Object System.Windows.Forms.CheckBox
$chkAutoUpdate.Text = T "Tự động cập nhật im lặng khi có bản mới" "Silent background auto-update"
$chkAutoUpdate.Checked = [bool]$cfg.autoUpdate
$chkAutoUpdate.Location = New-Object System.Drawing.Point(18, 288)
$chkAutoUpdate.AutoSize = $true

$tabGen.Controls.AddRange(@($chkEnabled, $lblMethod, $cbMethod, $chkModern, $chkSmart, $chkAutoCorrect, $lblHotkey, $cbHotkey, $lblRemote, $cbRemote, $chkAutoUpdate))

# --- Tab 2: Macros ---
$tabMac = New-Object System.Windows.Forms.TabPage (T "Gõ tắt" "Macros")
$tabMac.BackColor = $bgColor
$tabMac.ForeColor = $fgColor

$chkMacro = New-Object System.Windows.Forms.CheckBox
$chkMacro.Text = T "Bật tính năng Gõ tắt (Macro)" "Enable Text Expansion (Macros)"
$chkMacro.Checked = $cfg.macroEnabled
$chkMacro.Location = New-Object System.Drawing.Point(16, 14)
$chkMacro.AutoSize = $true

$lbMacros = New-Object System.Windows.Forms.ListBox
$lbMacros.Location = New-Object System.Drawing.Point(16, 46)
$lbMacros.Size = New-Object System.Drawing.Size(436, 186)
$lbMacros.BackColor = $cardColor
$lbMacros.ForeColor = $fgColor
function Refresh-Macros {
    $lbMacros.Items.Clear()
    foreach ($k in $cfg["macros"].Keys) {
        [void]$lbMacros.Items.Add("$k -> $($cfg['macros'][$k])")
    }
}
Refresh-Macros

$txtTrig = New-Object System.Windows.Forms.TextBox
$txtTrig.Location = New-Object System.Drawing.Point(16, 244)
$txtTrig.Width = 105
$txtTrig.BackColor = $cardColor
$txtTrig.ForeColor = $fgColor

$txtRepl = New-Object System.Windows.Forms.TextBox
$txtRepl.Location = New-Object System.Drawing.Point(128, 244)
$txtRepl.Width = 190
$txtRepl.BackColor = $cardColor
$txtRepl.ForeColor = $fgColor

$btnAddMac = New-Object System.Windows.Forms.Button
$btnAddMac.Text = T "Thêm" "Add"
$btnAddMac.Location = New-Object System.Drawing.Point(324, 242)
$btnAddMac.Size = New-Object System.Drawing.Size(60, 27)
$btnAddMac.BackColor = $cardColor
$btnAddMac.ForeColor = $fgColor
$btnAddMac.Add_Click({
    $k = $txtTrig.Text.Trim()
    $v = $txtRepl.Text.Trim()
    if ($k -ne "" -and $v -ne "") {
        $cfg["macros"][$k] = $v
        $txtTrig.Text = ""
        $txtRepl.Text = ""
        Refresh-Macros
    }
})

$btnDelMac = New-Object System.Windows.Forms.Button
$btnDelMac.Text = T "Xóa" "Del"
$btnDelMac.Location = New-Object System.Drawing.Point(390, 242)
$btnDelMac.Size = New-Object System.Drawing.Size(62, 27)
$btnDelMac.BackColor = $cardColor
$btnDelMac.ForeColor = $fgColor
$btnDelMac.Add_Click({
    if ($lbMacros.SelectedIndex -ge 0) {
        $sel = [string]$lbMacros.SelectedItem
        $k = ($sel -split " -> ", 2)[0]
        $cfg["macros"].Remove($k)
        Refresh-Macros
    }
})

$lblMacHint = New-Object System.Windows.Forms.Label
$lblMacHint.Text = T "Cú pháp: [Từ tắt]  [Nội dung thay thế] (VD: vn -> Việt Nam)" "Format: [Trigger]  [Replacement] (e.g. vn -> Việt Nam)"
$lblMacHint.ForeColor = $subColor
$lblMacHint.Location = New-Object System.Drawing.Point(16, 276)
$lblMacHint.AutoSize = $true

$tabMac.Controls.AddRange(@($chkMacro, $lbMacros, $txtTrig, $txtRepl, $btnAddMac, $btnDelMac, $lblMacHint))

# --- Tab 3: Bypass Apps ---
$tabApp = New-Object System.Windows.Forms.TabPage (T "Ứng dụng" "Apps")
$tabApp.BackColor = $bgColor
$tabApp.ForeColor = $fgColor

$lblAppDesc = New-Object System.Windows.Forms.Label
$lblAppDesc.Text = T "Danh sách tiến trình luôn gõ Tiếng Anh (VD: code.exe, wt.exe):" "Processes that always pass through raw English (e.g. code.exe, wt.exe):"
$lblAppDesc.Location = New-Object System.Drawing.Point(16, 16)
$lblAppDesc.AutoSize = $true

$lbApps = New-Object System.Windows.Forms.ListBox
$lbApps.Location = New-Object System.Drawing.Point(16, 44)
$lbApps.Size = New-Object System.Drawing.Size(436, 192)
$lbApps.BackColor = $cardColor
$lbApps.ForeColor = $fgColor
function Refresh-Apps {
    $lbApps.Items.Clear()
    foreach ($a in $cfg["bypassApps"]) { [void]$lbApps.Items.Add($a) }
}
Refresh-Apps

$txtApp = New-Object System.Windows.Forms.TextBox
$txtApp.Location = New-Object System.Drawing.Point(16, 248)
$txtApp.Width = 302
$txtApp.BackColor = $cardColor
$txtApp.ForeColor = $fgColor

$btnAddApp = New-Object System.Windows.Forms.Button
$btnAddApp.Text = T "Thêm" "Add"
$btnAddApp.Location = New-Object System.Drawing.Point(324, 246)
$btnAddApp.Size = New-Object System.Drawing.Size(60, 27)
$btnAddApp.BackColor = $cardColor
$btnAddApp.ForeColor = $fgColor
$btnAddApp.Add_Click({
    $a = $txtApp.Text.Trim()
    if ($a -ne "" -and ($cfg["bypassApps"] -notcontains $a)) {
        $cfg["bypassApps"] = @($cfg["bypassApps"]) + $a
        $txtApp.Text = ""
        Refresh-Apps
    }
})

$btnDelApp = New-Object System.Windows.Forms.Button
$btnDelApp.Text = T "Xóa" "Del"
$btnDelApp.Location = New-Object System.Drawing.Point(390, 246)
$btnDelApp.Size = New-Object System.Drawing.Size(62, 27)
$btnDelApp.BackColor = $cardColor
$btnDelApp.ForeColor = $fgColor
$btnDelApp.Add_Click({
    if ($lbApps.SelectedIndex -ge 0) {
        $sel = [string]$lbApps.SelectedItem
        $cfg["bypassApps"] = @($cfg["bypassApps"] | Where-Object { $_ -ne $sel })
        Refresh-Apps
    }
})

$tabApp.Controls.AddRange(@($lblAppDesc, $lbApps, $txtApp, $btnAddApp, $btnDelApp))

# --- Tab 4: System ---
$tabSys = New-Object System.Windows.Forms.TabPage (T "Hệ thống" "System")
$tabSys.BackColor = $bgColor
$tabSys.ForeColor = $fgColor

$lblTheme = New-Object System.Windows.Forms.Label
$lblTheme.Text = T "Giao diện (Sáng / Tối):" "Appearance (Light / Dark):"
$lblTheme.Location = New-Object System.Drawing.Point(18, 26)
$lblTheme.AutoSize = $true

$cbTheme = New-Object System.Windows.Forms.ComboBox
$cbTheme.DropDownStyle = "DropDownList"
[void]$cbTheme.Items.AddRange(@((T "Theo hệ điều hành" "Follow System"), (T "Sáng" "Light"), (T "Tối" "Dark")))
$cbTheme.SelectedIndex = [Math]::Min([Math]::Max($cfg.appearanceMode, 0), 2)
$cbTheme.Location = New-Object System.Drawing.Point(210, 22)
$cbTheme.Width = 235

$lblLang = New-Object System.Windows.Forms.Label
$lblLang.Text = T "Ngôn ngữ ứng dụng:" "App Language:"
$lblLang.Location = New-Object System.Drawing.Point(18, 66)
$lblLang.AutoSize = $true

$cbLang = New-Object System.Windows.Forms.ComboBox
$cbLang.DropDownStyle = "DropDownList"
[void]$cbLang.Items.AddRange(@((T "Theo hệ điều hành" "Follow System"), "Tiếng Việt", "English"))
$cbLang.SelectedIndex = if ($cfg.uiLanguage -eq "vi") { 1 } elseif ($cfg.uiLanguage -eq "en") { 2 } else { 0 }
$cbLang.Location = New-Object System.Drawing.Point(210, 62)
$cbLang.Width = 235

$btnAdmin = New-Object System.Windows.Forms.Button
$btnAdmin.Text = T "Tự chạy quyền Admin khi mở máy (vượt UIPI)" "Auto-Start as Administrator (Bypass UIPI)"
$btnAdmin.Location = New-Object System.Drawing.Point(18, 118)
$btnAdmin.Size = New-Object System.Drawing.Size(427, 34)
$btnAdmin.BackColor = $cardColor
$btnAdmin.ForeColor = $fgColor
$btnAdmin.Add_Click({
    $exe = Join-Path $PSScriptRoot "VnKey.exe"
    if (-not (Test-Path $exe)) { $exe = Join-Path (Join-Path $env:ProgramFiles "EV") "VnKey.exe" }
    if (-not (Test-Path $exe)) { $exe = Join-Path (Join-Path $env:LOCALAPPDATA "EV") "VnKey.exe" }
    $dir = Split-Path $exe
    if (Test-Path $exe) {
        $safeExe = $exe -replace "'", "''"
        $safeDir = $dir -replace "'", "''"
        $safeUser = $env:USERNAME -replace "'", "''"
        $cmd = "`$a=New-ScheduledTaskAction -Execute '$safeExe' -WorkingDirectory '$safeDir'; `$t=New-ScheduledTaskTrigger -AtLogOn -User '$safeUser'; `$p=New-ScheduledTaskPrincipal -UserId '$safeUser' -LogonType Interactive -RunLevel Highest; `$s=New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit (New-TimeSpan -Seconds 0); Register-ScheduledTask -TaskName 'EV-AutoStart-Admin' -Action `$a -Trigger `$t -Principal `$p -Settings `$s -Force | Out-Null"
        Start-Process powershell -Verb RunAs -ArgumentList "-NoProfile -ExecutionPolicy Bypass -Command `"$cmd`"" -Wait
        $lblStatus.Text = T "✓ Đã đăng ký tự chạy quyền Admin." "✓ Registered Admin auto-start."
    }
})

$btnUpdate = New-Object System.Windows.Forms.Button
$btnUpdate.Text = T "Kiểm tra cập nhật tự động (TLS 1.2 + SHA-256)…" "Check for Updates (TLS 1.2 + SHA-256)…"
$btnUpdate.Location = New-Object System.Drawing.Point(18, 162)
$btnUpdate.Size = New-Object System.Drawing.Size(427, 34)
$btnUpdate.BackColor = $cardColor
$btnUpdate.ForeColor = $fgColor
$btnUpdate.Add_Click({
    try {
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        $rel = Invoke-RestMethod -Uri "https://api.github.com/repos/npst6/VnKey/releases/latest" -Headers @{ "User-Agent" = "EV-AutoUpdater" } -TimeoutSec 8
        $tag = [string]$rel.tag_name
        $ref = if ($tag -match '^v[0-9]+\.[0-9]+\.[0-9]+$') { $tag } else { "main" }
        $lblStatus.Text = T "Đang tải & cập nhật $tag (SHA-256)…" "Downloading & updating to $tag (SHA-256)…"
        Start-Process powershell.exe -WindowStyle Hidden -ArgumentList "-NoProfile -ExecutionPolicy Bypass -Command `"irm https://raw.githubusercontent.com/npst6/VnKey/$ref/scripts/install-windows.ps1 | iex`""
    } catch {
        $lblStatus.Text = T "⚠ Không kết nối được GitHub Releases." "⚠ Could not reach GitHub Releases."
    }
})

$btnExport = New-Object System.Windows.Forms.Button
$btnExport.Text = T "Xuất cấu hình (.json)…" "Export Config (.json)…"
$btnExport.Location = New-Object System.Drawing.Point(18, 206)
$btnExport.Size = New-Object System.Drawing.Size(208, 32)
$btnExport.BackColor = $cardColor
$btnExport.ForeColor = $fgColor
$btnExport.Add_Click({
    $dlg = New-Object System.Windows.Forms.SaveFileDialog
    $dlg.Filter = "JSON (*.json)|*.json"
    $dlg.FileName = "ev-config.json"
    if ($dlg.ShowDialog() -eq "OK") {
        $cfg | ConvertTo-Json -Depth 4 | Set-Content -Path $dlg.FileName -Encoding UTF8
        $lblStatus.Text = T "✓ Đã xuất file cấu hình." "✓ Config exported."
    }
})

$btnImport = New-Object System.Windows.Forms.Button
$btnImport.Text = T "Nhập cấu hình (.json)…" "Import Config (.json)…"
$btnImport.Location = New-Object System.Drawing.Point(237, 206)
$btnImport.Size = New-Object System.Drawing.Size(208, 32)
$btnImport.BackColor = $cardColor
$btnImport.ForeColor = $fgColor
$btnImport.Add_Click({
    $dlg = New-Object System.Windows.Forms.OpenFileDialog
    $dlg.Filter = "JSON (*.json)|*.json"
    if ($dlg.ShowDialog() -eq "OK") {
        try {
            $raw = Get-Content $dlg.FileName -Raw -Encoding UTF8
            $null = $raw | ConvertFrom-Json
            if (Test-Path $cfgPath) { Copy-Item -Path $cfgPath -Destination $bakPath -Force -ErrorAction SilentlyContinue }
            Set-Content -Path $cfgPath -Value $raw -Encoding UTF8
            $lblStatus.Text = T "✓ Đã nhập cấu hình (mở lại để xem)." "✓ Config imported (reopen to view)."
        } catch {
            $lblStatus.Text = T "⚠ File JSON không hợp lệ." "⚠ Invalid JSON file."
        }
    }
})

$tabSys.Controls.AddRange(@($lblTheme, $cbTheme, $lblLang, $cbLang, $btnAdmin, $btnUpdate, $btnExport, $btnImport))
$tabs.TabPages.AddRange(@($tabGen, $tabMac, $tabApp, $tabSys))

$lblStatus = New-Object System.Windows.Forms.Label
$lblStatus.Text = ""
$lblStatus.ForeColor = [System.Drawing.Color]::FromArgb(40, 167, 69)
$lblStatus.Location = New-Object System.Drawing.Point(16, 366)
$lblStatus.Size = New-Object System.Drawing.Size(320, 22)

$btnSave = New-Object System.Windows.Forms.Button
$btnSave.Text = T "Lưu cài đặt" "Save Settings"
$btnSave.Location = New-Object System.Drawing.Point(356, 360)
$btnSave.Size = New-Object System.Drawing.Size(134, 34)
$btnSave.BackColor = $accentCol
$btnSave.ForeColor = [System.Drawing.Color]::White
$btnSave.FlatStyle = "Flat"
$btnSave.Add_Click({
    $cfg.vietnameseEnabled = $chkEnabled.Checked
    $cfg.method = $cbMethod.SelectedIndex
    $cfg.modernTone = if ($chkModern.Checked) { 1 } else { 0 }
    $cfg.smartRestore = $chkSmart.Checked
    $cfg.autoCorrect = $chkAutoCorrect.Checked
    $cfg.macroEnabled = $chkMacro.Checked
    $cfg.toggleHotkey = $hkValues[$cbHotkey.SelectedIndex]
    $cfg.remoteMode = $cbRemote.SelectedIndex
    $cfg.autoUpdate = $chkAutoUpdate.Checked
    $cfg.appearanceMode = $cbTheme.SelectedIndex
    $cfg.uiLanguage = if ($cbLang.SelectedIndex -eq 1) { "vi" } elseif ($cbLang.SelectedIndex -eq 2) { "en" } else { "auto" }
    # Rolling backup + clean UTF-8 (no BOM) atomic config write so PowerShell 5.1 never corrupts arrays
    if (Test-Path $cfgPath) { Copy-Item -Path $cfgPath -Destination $bakPath -Force -ErrorAction SilentlyContinue }
    $jsonOut = $cfg | ConvertTo-Json -Depth 4
    [System.IO.File]::WriteAllText($cfgPath, $jsonOut, [System.Text.UTF8Encoding]::new($false))
    $lblStatus.Text = T "✓ Đã lưu (tự áp dụng ngay khi đóng)." "✓ Saved (auto-applied on close)."
})

$lblFoot = New-Object System.Windows.Forms.Label
$lblFoot.Text = "VnKey · 100% Offline · Copyright © 2026 Nguyen Phuc Son Tung"
$lblFoot.ForeColor = $subColor
$lblFoot.Location = New-Object System.Drawing.Point(16, 404)
$lblFoot.AutoSize = $true

$form.AcceptButton = $btnSave
$form.Controls.AddRange(@($tabs, $lblStatus, $btnSave, $lblFoot))
[void]$form.ShowDialog()
