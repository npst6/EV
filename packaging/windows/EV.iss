; SPDX-License-Identifier: MIT OR Apache-2.0
; Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
; True 1-Click Universal Windows Installer (64-bit + 32-bit, Admin + Auto-Start, 0 Next clicks)

#ifndef EV_VERSION
  #define EV_VERSION "0.9.24"
#endif

[Setup]
AppId={{8E9F4A12-6C3D-4F2B-9A71-4E56010914EV}
AppName=EV — Bộ gõ Tiếng Việt
AppVersion={#EV_VERSION}
AppPublisher=Nguyen Phuc Son Tung
AppPublisherURL=https://npst6.github.io/EV/
AppSupportURL=https://github.com/npst6/EV/issues
DefaultDirName={autopf}\EV
DefaultGroupName=EV
PrivilegesRequired=admin
DisableWelcomePage=yes
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
DisableFinishedPage=yes
OutputDir=..\..\dist
OutputBaseFilename=EV-Setup
SetupIconFile=EV.ico
UninstallDisplayIcon={app}\EV.exe
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
ArchitecturesInstallIn64BitMode=x64compatible
CloseApplications=force
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Files]
Source: "..\..\dist\EV-windows-x64\EV.exe"; DestDir: "{app}"; Check: Is64BitInstallMode; Flags: ignoreversion
Source: "..\..\dist\EV-windows-x64\adapter_win.dll"; DestDir: "{app}"; Check: Is64BitInstallMode; Flags: ignoreversion
Source: "..\..\dist\EV-windows-x86\EV.exe"; DestDir: "{app}"; Check: not Is64BitInstallMode; Flags: ignoreversion
Source: "..\..\dist\EV-windows-x86\adapter_win.dll"; DestDir: "{app}"; Check: not Is64BitInstallMode; Flags: ignoreversion
Source: "..\..\dist\EV-windows-x64\ev-settings.ps1"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\dist\EV-windows-x64\EV.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\dist\EV-windows-x64\LICENSE-MIT"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\dist\EV-windows-x64\LICENSE-APACHE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\dist\EV-windows-x64\NOTICE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\EV"; Filename: "{app}\EV.exe"; IconFilename: "{app}\EV.ico"; Comment: "EV — Bộ gõ Tiếng Việt (Rust)"
Name: "{autodesktop}\EV"; Filename: "{app}\EV.exe"; IconFilename: "{app}\EV.ico"; Comment: "EV — Bộ gõ Tiếng Việt (Rust)"

[Run]
; Remove legacy non-admin HKCU Run entry so Windows never spawns a duplicate non-elevated instance
Filename: "reg.exe"; Parameters: "delete ""HKCU\Software\Microsoft\Windows\CurrentVersion\Run"" /v EV /f"; Flags: runhidden
; Always register Admin Auto-Start on Windows logon (RunLevel Highest = full Admin, zero UAC prompt at boot)
Filename: "schtasks.exe"; Parameters: "/create /tn ""EV-AutoStart"" /tr """"""{app}\EV.exe"""""" /sc onlogon /rl highest /f"; Flags: runhidden
; Launch EV immediately with Admin privileges (zero extra clicks)
Filename: "{app}\EV.exe"; Flags: nowait

[UninstallRun]
Filename: "taskkill.exe"; Parameters: "/IM EV.exe /F"; Flags: runhidden; RunOnceId: "KillEV"
Filename: "schtasks.exe"; Parameters: "/delete /tn ""EV-AutoStart"" /f"; Flags: runhidden; RunOnceId: "DelEVTask"
