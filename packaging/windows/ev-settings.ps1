# SPDX-License-Identifier: MIT OR Apache-2.0
# Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
# Native Windows Settings GUI for EV (zero external dependencies; reads/writes %APPDATA%\EV\config.json)

Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing

$cfgDir = Join-Path $env:APPDATA "EV"
$cfgPath = Join-Path $cfgDir "config.json"
if (-not (Test-Path $cfgDir)) { New-Item -ItemType Directory -Path $cfgDir -Force | Out-Null }

$cfg = [ordered]@{
    method            = 0
    modernTone        = 1
    vietnameseEnabled = $true
    smartRestore      = $true
    remoteMode        = 0
    toggleHotkey      = "ctrl+shift"
}
if (Test-Path $cfgPath) {
    try {
        $loaded = Get-Content $cfgPath -Raw | ConvertFrom-Json
        if ($null -ne $loaded.method) { $cfg.method = [int]$loaded.method }
        if ($null -ne $loaded.modernTone) { $cfg.modernTone = [int]$loaded.modernTone }
        if ($null -ne $loaded.vietnameseEnabled) { $cfg.vietnameseEnabled = [bool]$loaded.vietnameseEnabled }
        if ($null -ne $loaded.smartRestore) { $cfg.smartRestore = [bool]$loaded.smartRestore }
        if ($null -ne $loaded.remoteMode) { $cfg.remoteMode = [int]$loaded.remoteMode }
    } catch {}
}

$form = New-Object System.Windows.Forms.Form
$form.Text = "EV — Cài đặt bộ gõ tiếng Việt"
$form.Size = New-Object System.Drawing.Size(440, 395)
$form.FormBorderStyle = "FixedDialog"
$form.MaximizeBox = $false
$form.StartPosition = "CenterScreen"
$form.Font = New-Object System.Drawing.Font("Segoe UI", 9.5)

$chkEnabled = New-Object System.Windows.Forms.CheckBox
$chkEnabled.Text = "Bật gõ tiếng Việt"
$chkEnabled.Checked = $cfg.vietnameseEnabled
$chkEnabled.Location = New-Object System.Drawing.Point(20, 18)
$chkEnabled.AutoSize = $true

$lblMethod = New-Object System.Windows.Forms.Label
$lblMethod.Text = "Kiểu gõ:"
$lblMethod.Location = New-Object System.Drawing.Point(20, 56)
$lblMethod.AutoSize = $true

$cbMethod = New-Object System.Windows.Forms.ComboBox
$cbMethod.DropDownStyle = "DropDownList"
[void]$cbMethod.Items.AddRange(@("Telex (mở rộng)", "VNI", "VIQR"))
$cbMethod.SelectedIndex = [Math]::Min([Math]::Max($cfg.method, 0), 2)
$cbMethod.Location = New-Object System.Drawing.Point(190, 52)
$cbMethod.Width = 210

$chkModern = New-Object System.Windows.Forms.CheckBox
$chkModern.Text = "Đặt dấu kiểu mới (hoà, khoẻ, thuý)"
$chkModern.Checked = ($cfg.modernTone -ne 0)
$chkModern.Location = New-Object System.Drawing.Point(20, 94)
$chkModern.AutoSize = $true

$chkSmart = New-Object System.Windows.Forms.CheckBox
$chkSmart.Text = "Smart Restore (tự giữ tiếng Anh, code, URL)"
$chkSmart.Checked = $cfg.smartRestore
$chkSmart.Location = New-Object System.Drawing.Point(20, 126)
$chkSmart.AutoSize = $true

$lblRemote = New-Object System.Windows.Forms.Label
$lblRemote.Text = "Điều khiển từ xa (Remote/VM):"
$lblRemote.Location = New-Object System.Drawing.Point(20, 166)
$lblRemote.AutoSize = $true

$cbRemote = New-Object System.Windows.Forms.ComboBox
$cbRemote.DropDownStyle = "DropDownList"
[void]$cbRemote.Items.AddRange(@("Tự nhường máy kia (PassThrough)", "Gõ tại máy này (SafeCommit)"))
$cbRemote.SelectedIndex = [Math]::Min([Math]::Max($cfg.remoteMode, 0), 1)
$cbRemote.Location = New-Object System.Drawing.Point(190, 162)
$cbRemote.Width = 210

$btnAdmin = New-Object System.Windows.Forms.Button
$btnAdmin.Text = "Tự chạy quyền Admin khi mở máy"
$btnAdmin.Location = New-Object System.Drawing.Point(20, 200)
$btnAdmin.Size = New-Object System.Drawing.Size(380, 30)
$btnAdmin.Add_Click({
    $exe = Join-Path (Join-Path $env:LOCALAPPDATA "EV") "EV.exe"
    $dir = Split-Path $exe
    if (Test-Path $exe) {
        $cmd = "`$a=New-ScheduledTaskAction -Execute '$exe' -WorkingDirectory '$dir'; `$t=New-ScheduledTaskTrigger -AtLogOn -User '$($env:USERNAME)'; `$p=New-ScheduledTaskPrincipal -UserId '$($env:USERNAME)' -LogonType Interactive -RunLevel Highest; `$s=New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit (New-TimeSpan -Seconds 0); Register-ScheduledTask -TaskName 'EV-AutoStart-Admin' -Action `$a -Trigger `$t -Principal `$p -Settings `$s -Force | Out-Null"
        Start-Process powershell -Verb RunAs -ArgumentList "-NoProfile -ExecutionPolicy Bypass -Command `"$cmd`"" -Wait
        [System.Windows.Forms.MessageBox]::Show("Đã đăng ký EV tự động khởi chạy quyền Admin sau mỗi lần mở máy.", "EV") | Out-Null
    }
})

$btnUpdate = New-Object System.Windows.Forms.Button
$btnUpdate.Text = "Cập nhật tự động…"
$btnUpdate.Location = New-Object System.Drawing.Point(20, 244)
$btnUpdate.Size = New-Object System.Drawing.Size(160, 32)
$btnUpdate.Add_Click({
    try {
        $rel = Invoke-RestMethod -Uri "https://api.github.com/repos/npst6/EV/releases/latest" -Headers @{ "User-Agent" = "EV-AutoUpdater" } -TimeoutSec 8
        $ans = [System.Windows.Forms.MessageBox]::Show("Phiên bản mới nhất trên GitHub: $($rel.tag_name). Bạn có muốn tự động tải và cập nhật ngay không?", "EV Auto-Update", "YesNo")
        if ($ans -eq "Yes") {
            Start-Process powershell -ArgumentList "-NoProfile -ExecutionPolicy Bypass -Command `"irm https://raw.githubusercontent.com/npst6/EV/main/scripts/install-windows.ps1 | iex`""
        }
    } catch {
        Start-Process "https://github.com/npst6/EV/releases/latest"
    }
})

$btnSave = New-Object System.Windows.Forms.Button
$btnSave.Text = "Lưu cài đặt"
$btnSave.Location = New-Object System.Drawing.Point(280, 244)
$btnSave.Size = New-Object System.Drawing.Size(120, 32)
$btnSave.Add_Click({
    $cfg.vietnameseEnabled = $chkEnabled.Checked
    $cfg.method = $cbMethod.SelectedIndex
    $cfg.modernTone = if ($chkModern.Checked) { 1 } else { 0 }
    $cfg.smartRestore = $chkSmart.Checked
    $cfg.remoteMode = $cbRemote.SelectedIndex
    $cfg | ConvertTo-Json | Set-Content -Path $cfgPath -Encoding UTF8
    [System.Windows.Forms.MessageBox]::Show("Đã lưu cấu hình EV.", "EV") | Out-Null
})

$lblFoot = New-Object System.Windows.Forms.Label
$lblFoot.Text = "EV · 100% Offline · Copyright © 2026 Nguyen Phuc Son Tung"
$lblFoot.ForeColor = [System.Drawing.Color]::Gray
$lblFoot.Location = New-Object System.Drawing.Point(20, 298)
$lblFoot.AutoSize = $true

$form.Controls.AddRange(@($chkEnabled, $lblMethod, $cbMethod, $chkModern, $chkSmart, $lblRemote, $cbRemote, $btnAdmin, $btnUpdate, $btnSave, $lblFoot))
[void]$form.ShowDialog()
