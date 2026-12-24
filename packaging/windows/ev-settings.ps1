# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
# Modern Bilingual (VI/EN) + Light/Dark/System Windows Settings GUI for EV (zero external dependencies).

Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
[System.Windows.Forms.Application]::EnableVisualStyles()

$cfgDir = Join-Path $env:APPDATA "EV"
$cfgPath = Join-Path $cfgDir "config.json"
if (-not (Test-Path $cfgDir)) { New-Item -ItemType Directory -Path $cfgDir -Force | Out-Null }

$cfg = [ordered]@{
    method            = 0
    modernTone        = 1
    vietnameseEnabled = $true
    smartRestore      = $true
    autoCorrect       = $true
    autoUpdate        = $true
    remoteMode        = 0
    toggleHotkey      = "alt+z"
    uiLanguage        = "auto"
    appearanceMode    = 0
}
if (Test-Path $cfgPath) {
    try {
        $loaded = Get-Content $cfgPath -Raw | ConvertFrom-Json
        foreach ($k in @("method","modernTone","remoteMode","appearanceMode")) {
            if ($null -ne $loaded.$k) { $cfg[$k] = [int]$loaded.$k }
        }
        foreach ($k in @("vietnameseEnabled","smartRestore","autoCorrect","autoUpdate")) {
            if ($null -ne $loaded.$k) { $cfg[$k] = [bool]$loaded.$k }
        }
        foreach ($k in @("toggleHotkey","uiLanguage")) {
            if ($null -ne $loaded.$k) { $cfg[$k] = [string]$loaded.$k }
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

$bgColor   = if ($isDark) { [System.Drawing.Color]::FromArgb(28, 28, 30) } else { [System.Drawing.Color]::FromArgb(245, 245, 247) }
$cardColor = if ($isDark) { [System.Drawing.Color]::FromArgb(44, 44, 46) } else { [System.Drawing.Color]::White }
$fgColor   = if ($isDark) { [System.Drawing.Color]::FromArgb(245, 245, 247) } else { [System.Drawing.Color]::FromArgb(29, 29, 31) }
$subColor  = if ($isDark) { [System.Drawing.Color]::FromArgb(165, 165, 172) } else { [System.Drawing.Color]::FromArgb(99, 99, 102) }

$form = New-Object System.Windows.Forms.Form
$form.Text = T "Cài đặt EV" "EV Settings"
$form.Size = New-Object System.Drawing.Size(470, 505)
$form.FormBorderStyle = "FixedDialog"
$form.MaximizeBox = $false
$form.StartPosition = "CenterScreen"
$form.KeyPreview = $true
$form.Add_KeyDown({ if ($_.KeyCode -eq "Escape") { $form.Close() } })
$form.Font = New-Object System.Drawing.Font("Segoe UI", 9.5)
$form.BackColor = $bgColor
$form.ForeColor = $fgColor

$icoPath = Join-Path (Join-Path $env:LOCALAPPDATA "EV") "EV.ico"
if (Test-Path $icoPath) {
    try { $form.Icon = New-Object System.Drawing.Icon($icoPath) } catch {}
}

$lblTitle = New-Object System.Windows.Forms.Label
$lblTitle.Text = T "EV — Bộ gõ Tiếng Việt (197.394 từ offline)" "EV — Vietnamese Input (197,394 offline words)"
$lblTitle.Font = New-Object System.Drawing.Font("Segoe UI", 11.5, [System.Drawing.FontStyle]::Bold)
$lblTitle.Location = New-Object System.Drawing.Point(20, 14)
$lblTitle.AutoSize = $true

$chkEnabled = New-Object System.Windows.Forms.CheckBox
$chkEnabled.Text = T "Bật gõ Tiếng Việt (Alt+Z chuyển V/E)" "Enable Vietnamese Input (Alt+Z to toggle V/E)"
$chkEnabled.Checked = $cfg.vietnameseEnabled
$chkEnabled.Location = New-Object System.Drawing.Point(20, 50)
$chkEnabled.AutoSize = $true

$lblMethod = New-Object System.Windows.Forms.Label
$lblMethod.Text = T "Kiểu gõ:" "Input Method:"
$lblMethod.Location = New-Object System.Drawing.Point(20, 86)
$lblMethod.AutoSize = $true

$cbMethod = New-Object System.Windows.Forms.ComboBox
$cbMethod.DropDownStyle = "DropDownList"
[void]$cbMethod.Items.AddRange(@("Telex", "VNI", "VIQR"))
$cbMethod.SelectedIndex = [Math]::Min([Math]::Max($cfg.method, 0), 2)
$cbMethod.Location = New-Object System.Drawing.Point(215, 82)
$cbMethod.Width = 220

$chkModern = New-Object System.Windows.Forms.CheckBox
$chkModern.Text = T "Đặt dấu kiểu mới (hoà, khoẻ, thuý)" "Modern tone placement (hoà, khoẻ, thuý)"
$chkModern.Checked = ($cfg.modernTone -ne 0)
$chkModern.Location = New-Object System.Drawing.Point(20, 120)
$chkModern.AutoSize = $true

$chkSmart = New-Object System.Windows.Forms.CheckBox
$chkSmart.Text = T "Smart Restore (giữ 176.634 từ Tiếng Anh & code)" "Smart Restore (preserve 176,634 English & code words)"
$chkSmart.Checked = $cfg.smartRestore
$chkSmart.Location = New-Object System.Drawing.Point(20, 150)
$chkSmart.AutoSize = $true

$chkAutoCorrect = New-Object System.Windows.Forms.CheckBox
$chkAutoCorrect.Text = T "Tự động sửa lỗi chính tả (bảo vệ 20.760 âm tiết)" "Vietnamese Auto-Correct (protects 20,760 syllables)"
$chkAutoCorrect.Checked = $cfg.autoCorrect
$chkAutoCorrect.Location = New-Object System.Drawing.Point(20, 180)
$chkAutoCorrect.AutoSize = $true

$lblRemote = New-Object System.Windows.Forms.Label
$lblRemote.Text = T "Điều khiển từ xa (Remote/VM):" "Remote Desktop / VM:"
$lblRemote.Location = New-Object System.Drawing.Point(20, 218)
$lblRemote.AutoSize = $true

$cbRemote = New-Object System.Windows.Forms.ComboBox
$cbRemote.DropDownStyle = "DropDownList"
[void]$cbRemote.Items.AddRange(@(
    (T "Tự nhường máy kia (PassThrough)" "Yield to Remote (PassThrough)"),
    (T "Gõ tại máy này (SafeCommit)" "Type Locally (SafeCommit)")
))
$cbRemote.SelectedIndex = [Math]::Min([Math]::Max($cfg.remoteMode, 0), 1)
$cbRemote.Location = New-Object System.Drawing.Point(215, 214)
$cbRemote.Width = 220

$lblTheme = New-Object System.Windows.Forms.Label
$lblTheme.Text = T "Giao diện (Sáng / Tối):" "Appearance (Light / Dark):"
$lblTheme.Location = New-Object System.Drawing.Point(20, 254)
$lblTheme.AutoSize = $true

$cbTheme = New-Object System.Windows.Forms.ComboBox
$cbTheme.DropDownStyle = "DropDownList"
[void]$cbTheme.Items.AddRange(@(
    (T "Theo hệ điều hành" "Follow System"),
    (T "Sáng" "Light"),
    (T "Tối" "Dark")
))
$cbTheme.SelectedIndex = [Math]::Min([Math]::Max($cfg.appearanceMode, 0), 2)
$cbTheme.Location = New-Object System.Drawing.Point(215, 250)
$cbTheme.Width = 220

$lblLang = New-Object System.Windows.Forms.Label
$lblLang.Text = T "Ngôn ngữ ứng dụng:" "App Language:"
$lblLang.Location = New-Object System.Drawing.Point(20, 290)
$lblLang.AutoSize = $true

$cbLang = New-Object System.Windows.Forms.ComboBox
$cbLang.DropDownStyle = "DropDownList"
[void]$cbLang.Items.AddRange(@((T "Theo hệ điều hành" "Follow System"), "Tiếng Việt", "English"))
$cbLang.SelectedIndex = if ($cfg.uiLanguage -eq "vi") { 1 } elseif ($cfg.uiLanguage -eq "en") { 2 } else { 0 }
$cbLang.Location = New-Object System.Drawing.Point(215, 286)
$cbLang.Width = 220

$btnAdmin = New-Object System.Windows.Forms.Button
$btnAdmin.Text = T "Tự chạy quyền Admin khi mở máy (vượt UIPI)" "Auto-Start as Administrator (Bypass UIPI)"
$btnAdmin.Location = New-Object System.Drawing.Point(20, 330)
$btnAdmin.Size = New-Object System.Drawing.Size(415, 32)
$btnAdmin.BackColor = $cardColor
$btnAdmin.ForeColor = $fgColor
$btnAdmin.Add_Click({
    $exe = Join-Path (Join-Path $env:LOCALAPPDATA "EV") "EV.exe"
    $dir = Split-Path $exe
    if (Test-Path $exe) {
        $cmd = "`$a=New-ScheduledTaskAction -Execute '$exe' -WorkingDirectory '$dir'; `$t=New-ScheduledTaskTrigger -AtLogOn -User '$($env:USERNAME)'; `$p=New-ScheduledTaskPrincipal -UserId '$($env:USERNAME)' -LogonType Interactive -RunLevel Highest; `$s=New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit (New-TimeSpan -Seconds 0); Register-ScheduledTask -TaskName 'EV-AutoStart-Admin' -Action `$a -Trigger `$t -Principal `$p -Settings `$s -Force | Out-Null"
        Start-Process powershell -Verb RunAs -ArgumentList "-NoProfile -ExecutionPolicy Bypass -Command `"$cmd`"" -Wait
        [System.Windows.Forms.MessageBox]::Show((T "Đã đăng ký EV tự động khởi chạy quyền Admin sau mỗi lần mở máy." "Registered EV to auto-start with Administrator privileges."), "EV") | Out-Null
    }
})

$btnUpdate = New-Object System.Windows.Forms.Button
$btnUpdate.Text = T "Kiểm tra cập nhật (SHA-256)…" "Check for Updates (SHA-256)…"
$btnUpdate.Location = New-Object System.Drawing.Point(20, 372)
$btnUpdate.Size = New-Object System.Drawing.Size(210, 34)
$btnUpdate.BackColor = $cardColor
$btnUpdate.ForeColor = $fgColor
$btnUpdate.Add_Click({
    try {
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        $rel = Invoke-RestMethod -Uri "https://api.github.com/repos/npst6/EV/releases/latest" -Headers @{ "User-Agent" = "EV-AutoUpdater" } -TimeoutSec 8
        $ans = [System.Windows.Forms.MessageBox]::Show((T "Phiên bản mới nhất trên GitHub: $($rel.tag_name). Tải, xác thực SHA-256 và cập nhật ngay?" "Latest release on GitHub: $($rel.tag_name). Download, verify SHA-256, and update now?"), "EV Auto-Update", "YesNo")
        if ($ans -eq "Yes") {
            Start-Process powershell -ArgumentList "-NoProfile -ExecutionPolicy Bypass -Command `"irm https://raw.githubusercontent.com/npst6/EV/main/scripts/install-windows.ps1 | iex`""
        }
    } catch {
        Start-Process "https://github.com/npst6/EV/releases/latest"
    }
})

$lblStatus = New-Object System.Windows.Forms.Label
$lblStatus.Text = ""
$lblStatus.ForeColor = [System.Drawing.Color]::FromArgb(40, 167, 69)
$lblStatus.Location = New-Object System.Drawing.Point(20, 414)
$lblStatus.AutoSize = $true

$btnSave = New-Object System.Windows.Forms.Button
$btnSave.Text = T "Lưu cài đặt" "Save Settings"
$btnSave.Location = New-Object System.Drawing.Point(305, 372)
$btnSave.Size = New-Object System.Drawing.Size(130, 34)
$btnSave.BackColor = [System.Drawing.Color]::FromArgb(10, 122, 255)
$btnSave.ForeColor = [System.Drawing.Color]::White
$btnSave.FlatStyle = "Flat"
$btnSave.Add_Click({
    $cfg.vietnameseEnabled = $chkEnabled.Checked
    $cfg.method = $cbMethod.SelectedIndex
    $cfg.modernTone = if ($chkModern.Checked) { 1 } else { 0 }
    $cfg.smartRestore = $chkSmart.Checked
    $cfg.autoCorrect = $chkAutoCorrect.Checked
    $cfg.remoteMode = $cbRemote.SelectedIndex
    $cfg.appearanceMode = $cbTheme.SelectedIndex
    $cfg.uiLanguage = if ($cbLang.SelectedIndex -eq 1) { "vi" } elseif ($cbLang.SelectedIndex -eq 2) { "en" } else { "auto" }
    # Atomic config write (prevents 0-byte corruption on sudden power loss)
    $tmp = "$cfgPath.tmp"
    $cfg | ConvertTo-Json | Set-Content -Path $tmp -Encoding UTF8
    Move-Item -Path $tmp -Destination $cfgPath -Force
    $lblStatus.Text = T "✓ Đã lưu cấu hình EV (tự áp dụng khi đóng cửa sổ)." "✓ EV settings saved (auto-applied on close)."
})

$lblFoot = New-Object System.Windows.Forms.Label
$lblFoot.Text = "EV · 100% Offline · Copyright © 2026 Nguyen Phuc Son Tung"
$lblFoot.ForeColor = $subColor
$lblFoot.Location = New-Object System.Drawing.Point(20, 438)
$lblFoot.AutoSize = $true

$form.AcceptButton = $btnSave
$form.Controls.AddRange(@($lblTitle, $chkEnabled, $lblMethod, $cbMethod, $chkModern, $chkSmart, $chkAutoCorrect, $lblRemote, $cbRemote, $lblTheme, $cbTheme, $lblLang, $cbLang, $btnAdmin, $btnUpdate, $btnSave, $lblStatus, $lblFoot))
[void]$form.ShowDialog()
