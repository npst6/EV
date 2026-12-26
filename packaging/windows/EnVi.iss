; SPDX-License-Identifier: MIT OR Apache-2.0
; Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
; True 1-Click Universal Windows Installer (64-bit + 32-bit, Admin + Auto-Start, 0 Next clicks) for EnVi

#ifndef ENVI_VERSION
  #define ENVI_VERSION "1.0.50"
#endif

[Setup]
AppId={{8E9F4A12-6C3D-4F2B-9A71-4E56010914EV}
AppName=EnVi — Bộ gõ Tiếng Việt
AppVersion={#ENVI_VERSION}
AppPublisher=Nguyen Phuc Son Tung
AppPublisherURL=https://npst6.github.io/EnVi/
AppSupportURL=https://github.com/npst6/EnVi/issues
DefaultDirName={autopf}\EnVi
DefaultGroupName=EnVi
DirExistsWarning=no
UsePreviousAppDir=no
AppendDefaultDirName=no
PrivilegesRequired=admin
DisableWelcomePage=yes
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
DisableFinishedPage=yes
OutputDir=..\..\dist
OutputBaseFilename=EnVi-Setup
SetupIconFile=EnVi.ico
UninstallDisplayIcon={app}\EnVi.exe
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
WizardResizable=no
ShowLanguageDialog=no
DisableStartupPrompt=yes
ArchitecturesInstallIn64BitMode=x64compatible
CloseApplications=no
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Files]
Source: "..\..\dist\EnVi-windows-x64\EnVi.exe"; DestDir: "{app}"; Check: Is64BitInstallMode; Flags: ignoreversion
Source: "..\..\dist\EnVi-windows-x86\EnVi.exe"; DestDir: "{app}"; Check: not Is64BitInstallMode; Flags: ignoreversion
Source: "..\..\dist\EnVi-windows-x64\LICENSE-MIT"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\dist\EnVi-windows-x64\LICENSE-APACHE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\dist\EnVi-windows-x64\NOTICE"; DestDir: "{app}"; Flags: ignoreversion

[InstallDelete]
Type: files; Name: "{app}\ev-settings.ps1"
Type: files; Name: "{app}\adapter_win.dll"
Type: files; Name: "{app}\EnVi.ico"

[Icons]
Name: "{autoprograms}\EnVi"; Filename: "{app}\EnVi.exe"; IconFilename: "{app}\EnVi.exe"; Comment: "EnVi — Bộ gõ Tiếng Việt (Rust)"
Name: "{autodesktop}\EnVi"; Filename: "{app}\EnVi.exe"; IconFilename: "{app}\EnVi.exe"; Comment: "EnVi — Bộ gõ Tiếng Việt (Rust)"

[InstallDelete]
Type: files; Name: "{app}\VnKey.exe"
Type: files; Name: "{autoprograms}\VnKey.lnk"
Type: files; Name: "{autodesktop}\VnKey.lnk"
Type: files; Name: "{app}\EV.exe"
Type: files; Name: "{app}\EV.ico"
Type: files; Name: "{autoprograms}\EV.lnk"
Type: files; Name: "{autodesktop}\EV.lnk"

[Run]
; Cleanly stop any legacy EV.exe instance & remove legacy startup entries
Filename: "taskkill.exe"; Parameters: "/IM EV.exe /F"; Flags: runhidden
; Tên cũ VnKey (đổi 24/12): gỡ khởi động cũ để không chạy hai bản.
Filename: "schtasks.exe"; Parameters: "/delete /tn ""VnKey-AutoStart"" /f"; Flags: runhidden
Filename: "reg.exe"; Parameters: "delete ""HKCU\Software\Microsoft\Windows\CurrentVersion\Run"" /v VnKey /f"; Flags: runhidden
Filename: "schtasks.exe"; Parameters: "/delete /tn ""EV-AutoStart"" /f"; Flags: runhidden
Filename: "reg.exe"; Parameters: "delete ""HKCU\Software\Microsoft\Windows\CurrentVersion\Run"" /v EV /f"; Flags: runhidden
Filename: "reg.exe"; Parameters: "delete ""HKCU\Software\Microsoft\Windows\CurrentVersion\Run"" /v EnVi /f"; Flags: runhidden
; Always register Admin Auto-Start on Windows logon (RunLevel Highest = full Admin, zero UAC prompt at boot)
; Không dùng schtasks: lệnh /tr với đường dẫn có dấu cách từng hỏng mà không báo, máy không tự mở EnVi (25/12).
; Bỏ luôn giới hạn mặc định: không chạy khi dùng pin, tự dừng sau 72 giờ.
; Luôn đăng ký tự chạy cho ĐÚNG tài khoản đang ngồi máy (kể cả khi user chuẩn nâng quyền UAC bằng tài khoản Admin khác).
; Lưu ý cú pháp Inno Setup: `{{` sinh một dấu `{`, còn `}` là ký tự thường nên KHÔNG gõ `}}`.
Filename: "powershell.exe"; Parameters: "-NoProfile -ExecutionPolicy Bypass -Command ""$u = (Get-CimInstance Win32_ComputerSystem).UserName; if (-not $u) {{ $u = [Security.Principal.WindowsIdentity]::GetCurrent().Name }; Register-ScheduledTask -TaskName 'EnVi-AutoStart' -Force -Action (New-ScheduledTaskAction -Execute '{app}\EnVi.exe') -Trigger (New-ScheduledTaskTrigger -AtLogOn -User $u) -Principal (New-ScheduledTaskPrincipal -UserId $u -LogonType Interactive -RunLevel Highest) -Settings (New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit (New-TimeSpan -Seconds 0))"""; Flags: runhidden
; Launch EnVi immediately with Admin privileges (zero extra clicks)
Filename: "{app}\EnVi.exe"; Flags: nowait

[UninstallRun]
Filename: "taskkill.exe"; Parameters: "/IM EnVi.exe /F"; Flags: runhidden; RunOnceId: "KillEnVi"
Filename: "schtasks.exe"; Parameters: "/delete /tn ""EnVi-AutoStart"" /f"; Flags: runhidden; RunOnceId: "DelEnViTask"

[Code]
function InitializeSetup: Boolean;
var
  ResultCode: Integer;
begin
  // Tắt ngay bản EnVi cũ trước khi Wizard/RestartManager khởi động để cài đè 1-click không bao giờ bị kẹt.
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/IM EnVi.exe /F', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/IM VnKey.exe /F', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/IM EV.exe /F', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Sleep(250);
  Result := True;
end;

procedure InitializeWizard;
begin
  // Compact, sleek progress card (380x188) leaving a dedicated bottom bar so Next/Install is NEVER occluded.
  WizardForm.ClientWidth := ScaleX(380);
  WizardForm.ClientHeight := ScaleY(188);
  WizardForm.Position := poScreenCenter;
  WizardForm.OuterNotebook.SetBounds(0, 0, WizardForm.ClientWidth, ScaleY(140));
  WizardForm.InnerPage.SetBounds(0, 0, WizardForm.ClientWidth, ScaleY(140));
  WizardForm.MainPanel.SetBounds(0, 0, WizardForm.ClientWidth, ScaleY(54));
  WizardForm.WizardSmallBitmapImage.Visible := False;
  WizardForm.Bevel1.Visible := False;
  WizardForm.Bevel.SetBounds(0, ScaleY(142), WizardForm.ClientWidth, ScaleY(2));
  WizardForm.Bevel.Visible := True;
  WizardForm.BackButton.Visible := False;
  WizardForm.CancelButton.SetBounds(ScaleX(192), ScaleY(152), ScaleX(80), ScaleY(26));
  WizardForm.CancelButton.Visible := True;
  WizardForm.CancelButton.BringToFront;
  WizardForm.NextButton.SetBounds(ScaleX(280), ScaleY(152), ScaleX(84), ScaleY(26));
  WizardForm.NextButton.Visible := True;
  WizardForm.NextButton.BringToFront;
  WizardForm.PageNameLabel.SetBounds(ScaleX(20), ScaleY(12), ScaleX(340), ScaleY(20));
  WizardForm.PageDescriptionLabel.SetBounds(ScaleX(20), ScaleY(31), ScaleX(340), ScaleY(16));
  WizardForm.InnerNotebook.SetBounds(ScaleX(20), ScaleY(60), ScaleX(340), ScaleY(76));
  WizardForm.StatusLabel.SetBounds(0, ScaleY(4), ScaleX(340), ScaleY(16));
  WizardForm.FilenameLabel.SetBounds(0, ScaleY(22), ScaleX(340), ScaleY(16));
  WizardForm.ProgressGauge.SetBounds(0, ScaleY(44), ScaleX(340), ScaleY(18));
end;

procedure CurPageChanged(CurPageID: Integer);
begin
  // Trải nghiệm 0-click sau UAC khi người dùng mở tay: tự qua mọi trang trước khi cài (bỏ qua khi /VERYSILENT).
  if (not WizardSilent) and (CurPageID < wpInstalling) then
    PostMessage(WizardForm.NextButton.Handle, $00F5, 0, 0);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  ResultCode: Integer;
begin
  // Stop any running hidden tray instance BEFORE [Files] overwrites EnVi.exe so silent
  // auto-updates never fail with a locked binary or prompt for a Windows reboot.
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/IM EnVi.exe /F', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/IM VnKey.exe /F', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/IM EV.exe /F', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Sleep(200);
  Result := '';
end;
