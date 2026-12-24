; SPDX-License-Identifier: MIT OR Apache-2.0
; Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
; 1-Click Windows Installer for EV (Vietnamese Input Method Engine in Rust)

#ifndef EV_VERSION
  #define EV_VERSION "0.9.14"
#endif

[Setup]
AppId={{8E9F4A12-6C3D-4F2B-9A71-4E56010914EV}
AppName=EV — Bộ gõ Tiếng Việt
AppVersion={#EV_VERSION}
AppPublisher=Nguyen Phuc Son Tung
AppPublisherURL=https://npst6.github.io/EV/
AppSupportURL=https://github.com/npst6/EV/issues
DefaultDirName={localappdata}\EV
DefaultGroupName=EV
PrivilegesRequired=lowest
DisableProgramGroupPage=yes
OutputDir=..\..\dist
OutputBaseFilename=EV-Setup-x64
SetupIconFile=EV.ico
UninstallDisplayIcon={app}\EV.exe
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
CloseApplications=force
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Create a Desktop shortcut (EV)"; GroupDescription: "Shortcuts:"
Name: "autostart"; Description: "Start EV automatically with Windows"; GroupDescription: "Startup:"; Flags: checkedonce

[Files]
Source: "..\..\dist\EV-windows\EV.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\dist\EV-windows\adapter_win.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\dist\EV-windows\ev-settings.ps1"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\dist\EV-windows\EV.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\dist\EV-windows\LICENSE-MIT"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\dist\EV-windows\LICENSE-APACHE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\dist\EV-windows\NOTICE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\EV"; Filename: "{app}\EV.exe"; IconFilename: "{app}\EV.ico"; Comment: "EV — Bộ gõ Tiếng Việt (Rust)"
Name: "{autodesktop}\EV"; Filename: "{app}\EV.exe"; IconFilename: "{app}\EV.ico"; Comment: "EV — Bộ gõ Tiếng Việt (Rust)"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "EV"; ValueData: """{app}\EV.exe"""; Flags: uninsdeletevalue; Tasks: autostart

[Run]
Filename: "{app}\EV.exe"; Description: "Launch EV now (Alt+Z to toggle V/E)"; Flags: nowait postinstall skipifsilent
