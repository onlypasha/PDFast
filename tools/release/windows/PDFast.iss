#ifndef Version
#error Build via Build-Setup.ps1 to pass the verified workspace version
#endif
[Setup]
AppId=PDFast
AppName=PDFast
AppVersion={#Version}
AppPublisher=PDFast contributors
AppPublisherURL=https://github.com/onlypasha/PDFast
VersionInfoVersion={#Version}.0
VersionInfoDescription=PDFast Setup
DefaultDirName={localappdata}\Programs\PDFast
UsePreviousAppDir=no
PrivilegesRequired=lowest
SetupArchitecture=x64
ArchitecturesAllowed=x64os
ArchitecturesInstallIn64BitMode=x64os
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableWelcomePage=no
DisableReadyPage=yes
WizardStyle=modern dynamic windows11
SetupIconFile=..\..\..\crates\pdf-app\PDFast.ico
WizardImageFile={#Art}\welcome.png
WizardSmallImageFile={#Art}\mark.png
UninstallDisplayName=PDFast
UninstallDisplayIcon={app}\pdfast.exe,0
OutputBaseFilename=PDFast-{#Version}-Windows-x64-Setup
Compression=lzma2
SolidCompression=yes
RestartApplications=no

[Messages]
WelcomeLabel1=Install PDFast
WelcomeLabel2=Read PDFs offline in up to eight tabs.%n%nSetup will install PDFast {#Version} for your Windows account and add it to the Start Menu. Your default PDF reader will stay the same.%n%nClose PDFast before continuing.
FinishedHeadingLabel=PDFast is ready
FinishedLabel=Open PDFast from the Start Menu or launch it now.

[Files]
Source: "{#Payload}"; DestDir: "{app}"; DestName: "pdfast.exe"; Flags: replacesameversion

[Icons]
Name: "{userprograms}\PDFast"; Filename: "{app}\pdfast.exe"; WorkingDir: "{app}"; IconFilename: "{app}\pdfast.exe"; IconIndex: 0

[Run]
Filename: "{app}\pdfast.exe"; Description: "Open PDFast"; Flags: postinstall unchecked nowait skipifsilent runasoriginaluser

[UninstallDelete]
; Inno does not own a directory created by the previous NSIS installer.
Type: dirifempty; Name: "{app}"

[Code]
// DisplayVersion can lag after an in-place self-update. Check the actual image
// before setup changes files or registration, including in /VERYSILENT mode.
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Image: String;
  Installed, Target: Int64;
begin
  Result := '';
  Image := ExpandConstant('{app}\pdfast.exe');
  if not FileExists(Image) then Exit;
  if not StrToVersion('{#Version}.0', Target) then
    Result := 'Could not determine the setup version.'
  else if GetPackedVersion(Image, Installed) then
  begin
    if ComparePackedVersion(Installed, Target) > 0 then
      Result := 'A newer PDFast executable is already installed. Use a matching or newer installer.';
  end
  else if CompareText(GetSHA256OfFile(Image),
    'e156a2abd8214f1c3a6378fbbd133a5dc421eec2e8cb990b565b802923614445') <> 0 then
    // This exact signed v0.3.1 portable/NSIS payload predates PE version resources.
    Result := 'The installed executable has an unknown version. Back it up and verify it before continuing.';
  if Result <> '' then Log(Result);
end;

// Retire only the per-user registration and uninstaller of our 0.3.1 NSIS setup.
// Never run a command read from the registry or remove the profile directory.
procedure CurStepChanged(CurStep: TSetupStep);
var
  Key, Dir, Cmd, VersionText, OldUninstaller: String;
begin
  if CurStep <> ssPostInstall then Exit;
  Key := 'Software\Microsoft\Windows\CurrentVersion\Uninstall\PDFast';
  OldUninstaller := ExpandConstant('{app}\Uninstall.exe');
  if RegQueryStringValue(HKCU64, Key, 'DisplayVersion', VersionText) and
     (VersionText = '0.3.1') and
     RegQueryStringValue(HKCU64, Key, 'InstallLocation', Dir) and
     (CompareText(Dir, ExpandConstant('{app}')) = 0) and
     RegQueryStringValue(HKCU64, Key, 'UninstallString', Cmd) and
     (CompareText(Cmd, '"' + OldUninstaller + '"') = 0) then
  begin
    if FileExists(OldUninstaller) and not DeleteFile(OldUninstaller) then
      Log('Could not remove the old NSIS uninstaller');
    if not RegDeleteKeyIncludingSubkeys(HKCU64, Key) then
      Log('Could not remove the old NSIS registration');
  end;
end;
