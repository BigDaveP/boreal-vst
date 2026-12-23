; Boréal: Windows installer (Inno Setup 6). Build: iscc /DAppVersion=0.1.0 installer\boreal.iss
; This file is UTF-8 with a byte order mark: Inno Setup reads it as Unicode (the name has an accent).

#ifndef AppVersion
  #error "Pass the version: iscc /DAppVersion=x.y.z installer\boreal.iss"
#endif

[Setup]
; Fixed once, for ever: an update with the same AppId replaces the old version in place.
AppId={{886F3237-99C9-40D1-8214-408703C07555}
AppName=Boréal
UninstallDisplayName=Boréal
AppVersion={#AppVersion}
AppPublisher=BigDaveP
AppPublisherURL=https://github.com/BigDaveP/boreal-vst
AppSupportURL=https://github.com/BigDaveP/boreal-vst/issues
AppCopyright=Copyright (C) 2026 BigDaveP
DefaultDirName={autopf}\Boreal
; The plugins go to the shared plugin folders; {app} holds the application and the uninstaller.
DisableDirPage=yes
DisableProgramGroupPage=yes
PrivilegesRequired=admin
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
; A host that is running holds the plugins open. Setup finds it, by files of these types, and offers to
; close it, instead of failing on "access denied" halfway. It does not start it again: the host would
; come back without the project that was open.
CloseApplicationsFilter=*.exe,*.dll,*.vst3,*.clap
RestartApplications=no
ShowLanguageDialog=yes
UsePreviousLanguage=no
WizardStyle=modern
; Wizard images for 100, 125, 150, 175 and 200 % scaling: Inno Setup picks the one that fits.
WizardImageFile=assets\wizard-large-164x314.bmp,assets\wizard-large-192x386.bmp,assets\wizard-large-246x459.bmp,assets\wizard-large-273x556.bmp,assets\wizard-large-328x604.bmp
WizardSmallImageFile=assets\wizard-small-55x55.bmp,assets\wizard-small-64x68.bmp,assets\wizard-small-83x80.bmp,assets\wizard-small-92x97.bmp,assets\wizard-small-110x106.bmp
SetupIconFile=assets\boreal.ico
UninstallDisplayIcon={uninstallexe}
LicenseFile=..\LICENSE
OutputDir=..\target\installer
OutputBaseFilename=Boreal-Setup-{#AppVersion}
Compression=lzma2
SolidCompression=yes
SetupLogging=yes
; Version information of the .exe (SignPath requires the product fields).
VersionInfoVersion={#AppVersion}
VersionInfoCompany=BigDaveP
VersionInfoDescription=Boréal installer
VersionInfoProductName=Boréal
VersionInfoProductVersion={#AppVersion}
VersionInfoCopyright=Copyright (C) 2026 BigDaveP

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "french"; MessagesFile: "compiler:Languages\French.isl"

[CustomMessages]
english.App=Boréal on its own, without a music program
english.TypeFull=Full installation
english.TypeCustom=Custom installation
english.RescanHint=To finish, rescan your plugins in Ableton Live (VST3) and in SoundCraft (CLAP).
french.App=Boréal seul, sans logiciel de musique
french.TypeFull=Installation complète
french.TypeCustom=Installation personnalisée
french.RescanHint=Pour terminer, relancez la recherche de plugiciels dans Ableton Live (VST3) et dans SoundCraft (CLAP).

[Types]
Name: "full"; Description: "{cm:TypeFull}"
Name: "custom"; Description: "{cm:TypeCustom}"; Flags: iscustom

[Components]
Name: "app"; Description: "{cm:App}"; Types: full custom
Name: "vst3"; Description: "VST3 (Ableton Live)"; Types: full custom
Name: "clap"; Description: "CLAP (SoundCraft)"; Types: full custom

[Files]
; Boreal.vst3 is a bundle folder; Boreal.clap is a single file.
Source: "..\target\bundled\Boreal.vst3\*"; DestDir: "{commoncf64}\VST3\Boreal.vst3"; Components: vst3; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "..\target\bundled\Boreal.clap"; DestDir: "{commoncf64}\CLAP"; Components: clap; Flags: ignoreversion
Source: "..\target\bundled\Boreal.exe"; DestDir: "{app}"; Components: app; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Boréal"; Filename: "{app}\Boreal.exe"; Components: app

[UninstallDelete]
; Written by [Code], so the uninstaller does not know it. %APPDATA%\Boreal\settings.toml (the
; user's calibration) and the files beside it (their pedals, the last session) are deliberately not listed anywhere: an uninstall never touches it.
Type: files; Name: "{commonappdata}\Boreal\install.toml"
Type: dirifempty; Name: "{commonappdata}\Boreal"

[Code]
// The language the plugin starts in (read by boreal-gui: language = "fr" or "en").
procedure CurStepChanged(CurStep: TSetupStep);
var
  Dir, Code: String;
begin
  if CurStep = ssPostInstall then
  begin
    Dir := ExpandConstant('{commonappdata}\Boreal');
    if ActiveLanguage = 'french' then
      Code := 'fr'
    else
      Code := 'en';
    if not ForceDirectories(Dir) or
       not SaveStringToFile(Dir + '\install.toml', 'language = "' + Code + '"' + #13#10, False) then
      Log('Could not write ' + Dir + '\install.toml');
  end;
end;

procedure CurPageChanged(CurPageID: Integer);
begin
  if CurPageID = wpFinished then
    WizardForm.FinishedLabel.Caption :=
      WizardForm.FinishedLabel.Caption + #13#10#13#10 + CustomMessage('RescanHint');
end;
