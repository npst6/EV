; SPDX-License-Identifier: MIT OR Apache-2.0
; Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
; True 1-Click Universal Windows Installer (64-bit + 32-bit, Admin + Auto-Start, 0 Next clicks) for VnKey

#ifndef EV_VERSION
  #define EV_VERSION "1.0.17"
#endif

[Setup]
AppId={{8E9F4A12-6C3D-4F2B-9A71-4E56010914EV}
AppName=VnKey — Bộ gõ Tiếng Việt
AppVersion={#EV_VERSION}
AppPublisher=Nguyen Phuc Son Tung
AppPublisherURL=https://npst6.github.io/VnKey/
AppSupportURL=https://github.com/npst6/VnKey/issues
DefaultDirName={autopf}\VnKey
DefaultGroupName=VnKey
PrivilegesRequired=admin
DisableWelcomePage=yes
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
DisableFinishedPage=yes
OutputDir=..\..\dist
OutputBaseFilename=VnKey-Setup
SetupIconFile=EV.ico
UninstallDisplayIcon={app}\VnKey.exe
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
ArchitecturesInstallIn64BitMode=x64compatible
CloseApplications=force
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Files]
Source: "..\..\dist\VnKey-windows-x64\VnKey.exe"; DestDir: "{app}"; Check: Is64BitInstallMode; Flags: ignoreversion
Source: "..\..\dist\VnKey-windows-x64\adapter_win.dll"; DestDir: "{app}"; Check: Is64BitInstallMode; Flags: ignoreversion
Source: "..\..\dist\VnKey-windows-x86\VnKey.exe"; DestDir: "{app}"; Check: not Is64BitInstallMode; Flags: ignoreversion
Source: "..\..\dist\VnKey-windows-x86\adapter_win.dll"; DestDir: "{app}"; Check: not Is64BitInstallMode; Flags: ignoreversion
Source: "..\..\dist\VnKey-windows-x64\EV.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\dist\VnKey-windows-x64\LICENSE-MIT"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\dist\VnKey-windows-x64\LICENSE-APACHE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\dist\VnKey-windows-x64\NOTICE"; DestDir: "{app}"; Flags: ignoreversion

[InstallDelete]
Type: files; Name: "{app}\ev-settings.ps1"

[Icons]
Name: "{autoprograms}\VnKey"; Filename: "{app}\VnKey.exe"; IconFilename: "{app}\EV.ico"; Comment: "VnKey — Bộ gõ Tiếng Việt (Rust)"
Name: "{autodesktop}\VnKey"; Filename: "{app}\VnKey.exe"; IconFilename: "{app}\EV.ico"; Comment: "VnKey — Bộ gõ Tiếng Việt (Rust)"

[Run]
; Cleanly stop any legacy EV.exe instance & remove legacy startup entries
Filename: "taskkill.exe"; Parameters: "/IM EV.exe /F"; Flags: runhidden
Filename: "schtasks.exe"; Parameters: "/delete /tn ""EV-AutoStart"" /f"; Flags: runhidden
Filename: "reg.exe"; Parameters: "delete ""HKCU\Software\Microsoft\Windows\CurrentVersion\Run"" /v EV /f"; Flags: runhidden
Filename: "reg.exe"; Parameters: "delete ""HKCU\Software\Microsoft\Windows\CurrentVersion\Run"" /v VnKey /f"; Flags: runhidden
; Always register Admin Auto-Start on Windows logon (RunLevel Highest = full Admin, zero UAC prompt at boot)
Filename: "schtasks.exe"; Parameters: "/create /tn ""VnKey-AutoStart"" /tr """"""{app}\VnKey.exe"""""" /sc onlogon /rl highest /f"; Flags: runhidden
; Launch VnKey immediately with Admin privileges (zero extra clicks)
Filename: "{app}\VnKey.exe"; Flags: nowait

[UninstallRun]
Filename: "taskkill.exe"; Parameters: "/IM VnKey.exe /F"; Flags: runhidden; RunOnceId: "KillVnKey"
Filename: "schtasks.exe"; Parameters: "/delete /tn ""VnKey-AutoStart"" /f"; Flags: runhidden; RunOnceId: "DelVnKeyTask"

[Code]
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  ResultCode: Integer;
begin
  // Stop any running hidden tray instance BEFORE [Files] overwrites VnKey.exe so silent
  // auto-updates never fail with a locked binary or prompt for a Windows reboot.
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/IM VnKey.exe /F', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/IM EV.exe /F', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Sleep(200);
  Result := '';
end;
