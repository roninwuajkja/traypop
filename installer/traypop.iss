; traypop installer for Windows 11 (Inno Setup 6).
;
; Build from the repository root after `cargo build --release`:
;   ISCC.exe /DAppVersion=0.3.0 installer\traypop.iss
; or run scripts\build-installer.ps1 (reads the version from Cargo.toml, builds
; the release, creates the installer + portable ZIP and their SHA-256 in dist\).

#ifndef AppVersion
  #define AppVersion "0.3.0"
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
WizardImageFile=wizard-large.bmp
WizardSmallImageFile=wizard-small.bmp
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
english.ZonesPageTitle=Where should traypop appear?
english.ZonesPageSubtitle=Pick the screen edges that open the panel when you hover them, and whether the Windows system tray stays. You can change this later in Settings.
english.ZoneTopLeft=Top edge — left half
english.ZoneTopRight=Top edge — right half
english.ZoneLeftTop=Left edge — upper half
english.ZoneLeftBottom=Left edge — lower half
english.ZoneRightTop=Right edge — upper half
english.ZoneRightBottom=Right edge — lower half
english.ZoneClassic=Use the classic always-visible bar instead (no hot zones)
english.ZoneHint1=traypop starts hidden: move the mouse to a chosen edge to open the panel.
english.ZoneHint2=Change it any time in Settings (sliders button in the panel header).
english.ZoneNeedOne=Check at least one screen edge, or choose the classic bar.
english.TrayOnly=Only traypop: hide the Windows system tray while traypop runs
english.TrayHint=Hides the Windows tray (network, volume, clock/date and tray icons); the rest of the taskbar stays. Restored when traypop exits.
spanish.ShortcutsGroup=Accesos directos:
spanish.DesktopIcon=Crear un acceso directo en el escritorio
spanish.LaunchApp=Iniciar traypop
spanish.ZonesPageTitle=¿Dónde quieres que aparezca traypop?
spanish.ZonesPageSubtitle=Elige los bordes de la pantalla que abren el panel al pasar el ratón y si se mantiene la bandeja de Windows. Podrás cambiarlo en Ajustes.
spanish.ZoneTopLeft=Borde superior — mitad izquierda
spanish.ZoneTopRight=Borde superior — mitad derecha
spanish.ZoneLeftTop=Borde izquierdo — mitad superior
spanish.ZoneLeftBottom=Borde izquierdo — mitad inferior
spanish.ZoneRightTop=Borde derecho — mitad superior
spanish.ZoneRightBottom=Borde derecho — mitad inferior
spanish.ZoneClassic=Usar la barra clásica siempre visible (sin zonas sensibles)
spanish.ZoneHint1=traypop arranca oculto: acerca el ratón a un borde elegido para abrir el panel.
spanish.ZoneHint2=Puedes cambiarlo cuando quieras en Ajustes (botón de sliders del panel).
spanish.ZoneNeedOne=Marca al menos un borde de la pantalla, o elige la barra clásica.
spanish.TrayOnly=Solo traypop: ocultar la bandeja de Windows mientras traypop está abierto
spanish.TrayHint=Oculta la bandeja de Windows (red, volumen, reloj/fecha e iconos); el resto de la barra de tareas se mantiene. Se restaura al salir de traypop.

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

[Code]
var
  ZonesPage: TWizardPage;
  ZoneChecks: array[0..5] of TNewCheckBox;
  ClassicCheck: TNewCheckBox;
  OnlyTraypopCheck: TNewCheckBox;

function ZoneKey(Index: Integer): String;
begin
  case Index of
    0: Result := 'top_left';
    1: Result := 'top_right';
    2: Result := 'left_top';
    3: Result := 'left_bottom';
    4: Result := 'right_top';
  else
    Result := 'right_bottom';
  end;
end;

procedure ZonesPageChanged(Sender: TObject);
var
  I: Integer;
begin
  // Con la barra clásica marcada, las zonas sensibles no aplican.
  for I := 0 to 5 do
    ZoneChecks[I].Enabled := not ClassicCheck.Checked;
end;

function AddZoneCheck(Index, Col, Row: Integer; Caption: String): TNewCheckBox;
begin
  Result := TNewCheckBox.Create(WizardForm);
  Result.Parent := ZonesPage.Surface;
  Result.Left := ScaleX(4 + Col * 205);
  Result.Top := ScaleY(6 + Row * 28);
  Result.Width := ScaleX(198);
  Result.Height := ScaleY(22);
  Result.Caption := Caption;
  Result.Checked := True;
  Result.OnClick := @ZonesPageChanged;
end;

procedure InitializeWizard();
var
  Hint1, Hint2, TrayHint: TNewStaticText;
begin
  ZonesPage := CreateCustomPage(
    wpSelectTasks,
    CustomMessage('ZonesPageTitle'),
    CustomMessage('ZonesPageSubtitle')
  );

  ZoneChecks[0] := AddZoneCheck(0, 0, 0, CustomMessage('ZoneTopLeft'));
  ZoneChecks[1] := AddZoneCheck(1, 1, 0, CustomMessage('ZoneTopRight'));
  ZoneChecks[2] := AddZoneCheck(2, 0, 1, CustomMessage('ZoneLeftTop'));
  ZoneChecks[3] := AddZoneCheck(3, 1, 1, CustomMessage('ZoneLeftBottom'));
  ZoneChecks[4] := AddZoneCheck(4, 0, 2, CustomMessage('ZoneRightTop'));
  ZoneChecks[5] := AddZoneCheck(5, 1, 2, CustomMessage('ZoneRightBottom'));

  ClassicCheck := TNewCheckBox.Create(WizardForm);
  ClassicCheck.Parent := ZonesPage.Surface;
  ClassicCheck.Left := ScaleX(4);
  ClassicCheck.Top := ScaleY(6 + 3 * 28 + 10);
  ClassicCheck.Width := ScaleX(405);
  ClassicCheck.Height := ScaleY(22);
  ClassicCheck.Caption := CustomMessage('ZoneClassic');
  ClassicCheck.Checked := False;
  ClassicCheck.OnClick := @ZonesPageChanged;

  Hint1 := TNewStaticText.Create(WizardForm);
  Hint1.Parent := ZonesPage.Surface;
  Hint1.Left := ScaleX(4);
  Hint1.Top := ScaleY(6 + 3 * 28 + 10 + 28);
  Hint1.Caption := CustomMessage('ZoneHint1');

  Hint2 := TNewStaticText.Create(WizardForm);
  Hint2.Parent := ZonesPage.Surface;
  Hint2.Left := ScaleX(4);
  Hint2.Top := ScaleY(6 + 3 * 28 + 10 + 48);
  Hint2.Caption := CustomMessage('ZoneHint2');

  // Bandeja del sistema: traypop + Windows (por defecto) o solo traypop.
  OnlyTraypopCheck := TNewCheckBox.Create(WizardForm);
  OnlyTraypopCheck.Parent := ZonesPage.Surface;
  OnlyTraypopCheck.Left := ScaleX(4);
  OnlyTraypopCheck.Top := ScaleY(6 + 3 * 28 + 10 + 76);
  OnlyTraypopCheck.Width := ScaleX(405);
  OnlyTraypopCheck.Height := ScaleY(22);
  OnlyTraypopCheck.Caption := CustomMessage('TrayOnly');
  OnlyTraypopCheck.Checked := False;

  TrayHint := TNewStaticText.Create(WizardForm);
  TrayHint.Parent := ZonesPage.Surface;
  TrayHint.Left := ScaleX(4);
  TrayHint.Top := ScaleY(6 + 3 * 28 + 10 + 102);
  TrayHint.Width := ScaleX(405);
  TrayHint.Height := ScaleY(30);
  TrayHint.AutoSize := False;
  TrayHint.WordWrap := True;
  TrayHint.Caption := CustomMessage('TrayHint');
end;

function ShouldSkipPage(PageID: Integer): Boolean;
begin
  // Si ya hay ajustes de UI (instalación previa o config editada), se respetan.
  Result := (PageID = ZonesPage.ID) and
    FileExists(ExpandConstant('{userappdata}\traypop\config.ui.toml'));
end;

function NextButtonClick(CurPageID: Integer): Boolean;
var
  I: Integer;
  AnyChecked: Boolean;
begin
  Result := True;
  if CurPageID = ZonesPage.ID then
  begin
    if ClassicCheck.Checked then
      Exit;
    AnyChecked := False;
    for I := 0 to 5 do
      if ZoneChecks[I].Checked then
        AnyChecked := True;
    if not AnyChecked then
    begin
      MsgBox(CustomMessage('ZoneNeedOne'), mbError, MB_OK);
      Result := False;
    end;
  end;
end;

procedure WriteZoneChoice();
var
  Path, Content, HotzonesSnippet, TraySnippet, ArraySnippet: String;
  I: Integer;
  AllChecked: Boolean;
begin
  Path := ExpandConstant('{userappdata}\traypop\config.ui.toml');
  // Si ya existe (actualización o ajustes previos), se respeta lo que eligió el usuario.
  if FileExists(Path) then
    Exit;

  HotzonesSnippet := '';
  if ClassicCheck.Checked then
  begin
    HotzonesSnippet := '[hotzones]' + #13#10 + 'enabled = false' + #13#10;
  end
  else
  begin
    // Con las seis zonas marcadas (opción por defecto) no hace falta escribir [hotzones].
    AllChecked := True;
    for I := 0 to 5 do
      if not ZoneChecks[I].Checked then
        AllChecked := False;
    if not AllChecked then
    begin
      ArraySnippet := '';
      for I := 0 to 5 do
        if ZoneChecks[I].Checked then
        begin
          if ArraySnippet <> '' then
            ArraySnippet := ArraySnippet + ', ';
          ArraySnippet := ArraySnippet + '"' + ZoneKey(I) + '"';
        end;
      HotzonesSnippet := '[hotzones]' + #13#10 + 'enabled = true' + #13#10 +
                         'zones = [' + ArraySnippet + ']' + #13#10;
    end;
  end;

  TraySnippet := '';
  if OnlyTraypopCheck.Checked then
    TraySnippet := '[tray]' + #13#10 + 'mode = "traypop_only"' + #13#10;

  // Selección por defecto (todas las zonas + traypop con la bandeja de Windows):
  // no se escribe sidecar (también cubre las instalaciones silenciosas).
  if (HotzonesSnippet = '') and (TraySnippet = '') then
    Exit;

  Content := '# Generated by the traypop installer (edit these options in traypop Settings).' + #13#10 + #13#10;
  if HotzonesSnippet <> '' then
    Content := Content + HotzonesSnippet + #13#10;
  if TraySnippet <> '' then
    Content := Content + TraySnippet;

  ForceDirectories(ExtractFileDir(Path));
  SaveStringToFile(Path, Content, False);
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
    WriteZoneChoice();
end;
