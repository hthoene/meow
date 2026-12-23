; Installer for Windows, compiled by `cargo xtask package` with Inno Setup 6. It needs no
; administrator rights and puts Meow where the updater expects it, see crates/updater/src/lib.rs.

#define Launcher "meow.exe"
#define SetupName "meow-" + Version + (Architecture == "arm64" ? "-arm64" : "-x64") + "-setup"

[Setup]
AppId={{7B0E8C1D-5C0B-4C57-9C55-0F6D2B6A3E41}
AppName=Meow
; No version, because updates do not pass through the installer and Windows would show an old one.
AppVerName=Meow
AppPublisher=Meow
AppPublisherURL=https://github.com/hthoene/meow
AppCopyright={#Copyright}
VersionInfoVersion={#Version}
VersionInfoProductName=Meow
VersionInfoDescription=Meow Setup
VersionInfoOriginalFileName={#SetupName}.exe
SetupIconFile=..\icon\meow.ico
OutputBaseFilename={#SetupName}
PrivilegesRequired=lowest
ArchitecturesAllowed={#Architecture}
ArchitecturesInstallIn64BitMode={#Architecture}
MinVersion=10.0.17763
DefaultDirName={autopf}\Meow
DisableProgramGroupPage=yes
DisableReadyPage=yes
UninstallDisplayIcon={app}\{#Launcher}
; The language of Windows, without asking.
ShowLanguageDialog=auto
WizardStyle=modern dynamic
Compression=lzma2/ultra64
SolidCompression=yes
LZMAUseSeparateProcess=yes
LZMANumBlockThreads=2
; The code below asks to close Meow. It also covers versions that were installed by updates.
CloseApplications=no
#ifdef Sign
SignTool=sign
#endif

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "de"; MessagesFile: "compiler:Languages\German.isl"

[CustomMessages]
en.CloseMeow=Please close Meow first.
de.CloseMeow=Bitte zuerst Meow beenden.
en.ActivationFailed=Meow could not be set up. Please run the installer again.
de.ActivationFailed=Meow konnte nicht eingerichtet werden. Bitte das Setup noch einmal starten.

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "{#Source}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs

[Icons]
Name: "{autoprograms}\Meow"; Filename: "{app}\{#Launcher}"; AppUserModelID: "Meow.Meow"
Name: "{autodesktop}\Meow"; Filename: "{app}\{#Launcher}"; AppUserModelID: "Meow.Meow"; Tasks: desktopicon

[Registry]
; Meow registers itself as a browser, see crates/updater/src/registration.rs. This removes it again.
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\Meow"; ValueType: dword; \
  ValueName: "HasUninstaller"; ValueData: 1; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\MeowHTML"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\RegisteredApplications"; ValueType: none; ValueName: "Meow"; \
  Flags: uninsdeletevalue

[Run]
Filename: "{app}\{#Launcher}"; Description: "{cm:LaunchProgram,Meow}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
; Only what Meow itself has created, because users can choose a folder that contains other files.
Type: filesandordirs; Name: "{app}\versions"
Type: filesandordirs; Name: "{app}\downloads"
Type: files; Name: "{app}\{#Launcher}"
Type: files; Name: "{app}\launcher.new"
Type: files; Name: "{app}\state.json"
Type: files; Name: "{app}\state.new"
Type: files; Name: "{app}\*.lock"
Type: dirifempty; Name: "{app}"
; The entries of installed websites, see crates/platform/src/windows/entries.rs.
Type: filesandordirs; Name: "{autoprograms}\Meow Apps"

[Code]
function RunLauncher(const Parameters: String): Boolean;
var
  ExitCode: Integer;
begin
  Result := Exec(ExpandConstant('{app}\{#Launcher}'), Parameters, '', SW_HIDE,
    ewWaitUntilTerminated, ExitCode) and (ExitCode = 0);
end;

function IsClosed: Boolean;
begin
  Result := not FileExists(ExpandConstant('{app}\{#Launcher}'))
    or RunLauncher('--meow-check-closed');
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  if not IsClosed then
    Result := CustomMessage('CloseMeow');
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if (CurStep = ssPostInstall) and not RunLauncher('--meow-activate {#Version}') then
    RaiseException(CustomMessage('ActivationFailed'));
end;

function InitializeUninstall: Boolean;
begin
  Result := IsClosed;
  if not Result then
    SuppressibleMsgBox(CustomMessage('CloseMeow'), mbInformation, MB_OK, IDOK);
end;
