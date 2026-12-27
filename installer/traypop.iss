; traypop installer for Windows 11 (Inno Setup 6).
;
; Build from the repository root after `cargo build --release`:
;   ISCC.exe /DAppVersion=0.2.0 installer\traypop.iss
; or run scripts\build-installer.ps1 (reads the version from Cargo.toml, builds
; the release, creates the installer + portable ZIP and their SHA-256 in dist\).

#ifndef AppVersion
  #define AppVersion "0.2.0"
#endif
#define AppName "traypop"
#define AppExe "traypop.exe"
#define AppPublisher "roninwuajkja"
#define AppUrl "https://github.com/roninwuajkja/traypop"

[Setup]
; Fixed AppId: lets newer versions upgrade or uninstall the same installation.
AppId={{7B2E4C9A-5D31-4F0E-9A6C-2E8D1F3B6A57}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher={#AppPublisher}
AppPublisherURL={#AppUrl}
AppSupportURL={#AppUrl}/issues
AppUpdatesURL={#AppUrl}/releases
VersionInfoVersion={#AppVersion}.0
VersionInfoProductName={#AppName}
VersionInfoDescription={#AppName} installer
DefaultDirName={autopf}\{#AppName}
DisableProgramGroupPage=yes
; Per-user install (no UAC): %LOCALAPPDATA%\Programs\traypop, Start Menu shortcut
; for the current user and an entry in Apps & Features.
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.22000
OutputDir=..\dist
OutputBaseFilename=traypop-{#AppVersion}-windows-x86_64-setup
SetupIconFile=..\assets\icon.ico
UninstallDisplayIcon={app}\{#AppExe}
UninstallDisplayName={#AppName}
LicenseFile=..\LICENSE
InfoAfterFile=LEEME.txt
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no
SetupLogging=yes
ShowLanguageDialog=auto

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"

[CustomMessages]
english.ShortcutsGroup=Shortcuts:
english.DesktopIcon=Create a desktop shortcut
english.LaunchApp=Launch traypop
spanish.ShortcutsGroup=Accesos directos:
spanish.DesktopIcon=Crear un acceso directo en el escritorio
spanish.LaunchApp=Iniciar traypop

[Tasks]
Name: "desktopicon"; Description: "{cm:DesktopIcon}"; GroupDescription: "{cm:ShortcutsGroup}"; Flags: unchecked

[Files]
Source: "..\target\release\{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\config.example.toml"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "LEEME.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"; WorkingDir: "{app}"; Comment: "Slide-out panel for the edges of Windows 11"
Name: "{userdesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExe}"; Description: "{cm:LaunchApp}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
; Autostart is toggled in the app's Settings (HKCU\...\Run\traypop); remove it on uninstall.
Filename: "{cmd}"; Parameters: "/C reg delete ""HKCU\Software\Microsoft\Windows\CurrentVersion\Run"" /v traypop /f >nul 2>&1"; Flags: runhidden; RunOnceId: "RemoveTraypopAutostart"

[UninstallDelete]
; User settings live in %APPDATA%\traypop; removed on uninstall.
Type: filesandordirs; Name: "{userappdata}\traypop"
