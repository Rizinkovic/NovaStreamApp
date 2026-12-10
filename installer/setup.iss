#define MyAppName "NovaStream Pro"
#ifndef MyAppVersion
  #define MyAppVersion "2.0.0"
#endif
#define MyAppExe "NovaStreamPro.exe"

[Setup]
AppId={{B6D1A8E4-3C2F-4F7B-9A55-6E1D0C7A2F10}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher=Rizinkovic
AppPublisherURL=https://srichard.site
DefaultDirName={autopf}\{#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
; per-user install => the bundled engine can self-update without admin rights
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
CloseApplications=yes
RestartApplications=yes
OutputDir=..\dist
OutputBaseFilename=novastream-pro_v{#MyAppVersion}
SetupIconFile=..\assets\icon.ico
UninstallDisplayIcon={app}\{#MyAppExe}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; language picker is always shown first
ShowLanguageDialog=yes
UsePreviousLanguage=no

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"; LicenseFile: "TERMS_en.txt"
Name: "fr"; MessagesFile: "French.isl"; LicenseFile: "TERMS_fr.txt"

[CustomMessages]
en.DesktopIcon=Create a desktop shortcut
fr.DesktopIcon=Créer un raccourci sur le Bureau

[Tasks]
Name: "desktopicon"; Description: "{cm:DesktopIcon}"; Flags: unchecked

[Files]
Source: "..\target\release\novastream-pro.exe"; DestDir: "{app}"; DestName: "{#MyAppExe}"; Flags: ignoreversion
Source: "bin\*"; DestDir: "{app}\bin"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "TERMS_en.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "TERMS_fr.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExe}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExe}"; Description: "{cm:LaunchProgram,{#MyAppName}}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
; engine files may have been updated in place, so remove everything we own
Type: filesandordirs; Name: "{app}"

[Code]
procedure CurStepChanged(CurStep: TSetupStep);
var
  Dir, Cfg: String;
begin
  if CurStep = ssPostInstall then
  begin
    { first run opens in the language chosen in the installer }
    Dir := ExpandConstant('{userappdata}\NovaStreamPro');
    Cfg := Dir + '\settings.json';
    if not FileExists(Cfg) then
    begin
      ForceDirectories(Dir);
      if ActiveLanguage = 'fr' then
        SaveStringToFile(Cfg, '{"lang":"Fr"}', False)
      else
        SaveStringToFile(Cfg, '{"lang":"En"}', False);
    end;
  end;
end;
