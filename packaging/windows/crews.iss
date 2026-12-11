; Inno Setup script for the Windows installer. Built by .github/workflows/build.yml:
;   iscc /DAppVersion=<version> /DSourceDir=<staged files> /DOutputDir=<dir> crews.iss

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef SourceDir
  #define SourceDir "..\..\dist\windows\Crews"
#endif
#ifndef OutputDir
  #define OutputDir "..\..\dist"
#endif

[Setup]
AppId={{6C1E5E0B-4C55-4E8E-9B5B-2E7C1A0C3F21}
AppName=Crews
AppVersion={#AppVersion}
AppPublisher=Crews contributors
AppPublisherURL=https://github.com/jnavb/crews
DefaultDirName={autopf}\Crews
DefaultGroupName=Crews
DisableProgramGroupPage=yes
LicenseFile={#SourceDir}\LICENSE
OutputDir={#OutputDir}
OutputBaseFilename=Crews-{#AppVersion}-windows-x64-setup
Compression=lzma2
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequiredOverridesAllowed=dialog
UninstallDisplayIcon={app}\Crews.exe
WizardStyle=modern

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#SourceDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\Crews"; Filename: "{app}\Crews.exe"; WorkingDir: "{app}"
Name: "{autodesktop}\Crews"; Filename: "{app}\Crews.exe"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\Crews.exe"; Description: "{cm:LaunchProgram,Crews}"; Flags: nowait postinstall skipifsilent
