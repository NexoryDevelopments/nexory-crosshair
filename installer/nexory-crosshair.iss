; SPDX-License-Identifier: GPL-3.0-or-later
; Inno Setup 6 installer script for Nexory Crosshair.
;
; Local build (after `cargo build --release`):
;   iscc installer\nexory-crosshair.iss
;
; CI build:
;   iscc /DAppVersion=0.3.0 "/DBinaryPath=dist\Nexory Crosshair.exe" /DOutputDir=dist installer\nexory-crosshair.iss

#ifndef AppVersion
  #define AppVersion "0.3.0"
#endif

#ifndef BinaryPath
  #define BinaryPath "..\target\release\nexory-crosshair.exe"
#endif

#ifndef OutputDir
  #define OutputDir "output"
#endif

#define AppName "Nexory Crosshair"
#define AppExeName "Nexory Crosshair.exe"
#define AppPublisher "Nexory Developments"
#define AppURL "https://github.com/NexoryDevelopments/nexory-crosshair"

[Setup]
; Stable GUID for upgrade detection. Never change after the first public release.
AppId={{8E9D5C4A-4B61-4E29-9A3B-2D1F7E5C8B94}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher={#AppPublisher}
AppPublisherURL={#AppURL}
AppSupportURL={#AppURL}/issues
AppUpdatesURL={#AppURL}/releases
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
LicenseFile=..\LICENSE
; Per-user install by default (no UAC prompt); users can still choose an all-users install.
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir={#OutputDir}
OutputBaseFilename=NexoryCrosshairSetup
SetupIconFile=..\assets\icon.ico
UninstallDisplayIcon={app}\{#AppExeName}
UninstallDisplayName={#AppName}
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
; Matches OVERLAY_MUTEX and SETTINGS_MUTEX so upgrades/uninstalls detect running instances.
AppMutex=Local\NexoryCrosshair.Overlay,Local\NexoryCrosshair.Settings
CloseApplications=yes
RestartApplications=yes
VersionInfoVersion={#AppVersion}.0
VersionInfoCompany={#AppPublisher}
VersionInfoDescription={#AppName} Installer
VersionInfoProductName={#AppName}
VersionInfoProductVersion={#AppVersion}.0

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "startup"; Description: "Start {#AppName} when Windows starts"; GroupDescription: "Startup:"; Flags: unchecked

[Files]
Source: "{#BinaryPath}"; DestDir: "{app}"; DestName: "{#AppExeName}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExeName}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExeName}"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "NexoryCrosshair"; ValueData: """{app}\{#AppExeName}"""; Tasks: startup; Flags: uninsdeletevalue

[Run]
Filename: "{app}\{#AppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(AppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent

[Code]
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  ConfigDir: String;
begin
  if (CurUninstallStep = usPostUninstall) and (not UninstallSilent) then
  begin
    ConfigDir := ExpandConstant('{userappdata}\NexoryCrosshair');
    if DirExists(ConfigDir) then
    begin
      if MsgBox(
        'Do you also want to delete your saved crosshairs and settings in:' + #13#10 +
        ConfigDir + '?',
        mbConfirmation,
        MB_YESNO or MB_DEFBUTTON2
      ) = IDYES then
      begin
        DelTree(ConfigDir, True, True, True);
      end;
    end;
  end;
end;
