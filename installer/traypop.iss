; Instalador de traypop para Windows 11 (Inno Setup 6).
;
; Construir desde la raíz del repositorio tras `cargo build --release`:
;   ISCC.exe /DAppVersion=0.1.0 installer\traypop.iss
; o usar scripts\build-installer.ps1 (lee la versión de Cargo.toml, compila y
; genera el SHA-256 en dist\).

#ifndef AppVersion
  #define AppVersion "0.1.0"
#endif
#define AppName "traypop"
#define AppExe "traypop.exe"
#define AppPublisher "roninwuajkja"
#define AppUrl "https://github.com/roninwuajkja/traypop"

[Setup]
; AppId fijo: permite actualizar o desinstalar la misma instalación entre versiones.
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
; Instalación por usuario (sin UAC): %LOCALAPPDATA%\Programs\traypop, acceso directo
; en el menú Inicio del usuario y entrada en Aplicaciones instaladas.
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

[Languages]
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"

[Tasks]
Name: "startup"; Description: "Iniciar traypop al iniciar sesión"; GroupDescription: "Inicio automático:"; Flags: unchecked
Name: "desktopicon"; Description: "Crear un acceso directo en el escritorio"; GroupDescription: "Accesos directos:"; Flags: unchecked

[Files]
Source: "..\target\release\{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\config.example.toml"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "LEEME.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"; WorkingDir: "{app}"; Comment: "Panel desplegable para los bordes de Windows 11"
Name: "{userstartup}\{#AppName}"; Filename: "{app}\{#AppExe}"; WorkingDir: "{app}"; Tasks: startup
Name: "{userdesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExe}"; Description: "Iniciar {#AppName}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
; La configuración de usuario vive en %APPDATA%\traypop; se borra al desinstalar.
Type: filesandordirs; Name: "{userappdata}\traypop"
