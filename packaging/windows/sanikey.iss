#ifndef AppVersion
  #error AppVersion must be supplied by the release workflow
#endif
#ifndef OutputName
  #error OutputName must be supplied by the release workflow
#endif

[Setup]
AppId=SaniKeyNG
AppName=SaniKey NG
AppVersion={#AppVersion}
AppPublisher=SaniKey NG
DefaultDirName={autopf}\SaniKey NG
DefaultGroupName=SaniKey NG
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\..\dist
OutputBaseFilename={#OutputName}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
UninstallDisplayIcon={app}\sanikey-desktop.exe

[Languages]
Name: "italian"; MessagesFile: "compiler:Languages\Italian.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "..\..\target\release\sanikey.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\target\release\sanikey-desktop.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\SaniKey NG"; Filename: "{app}\sanikey-desktop.exe"; WorkingDir: "{app}"
Name: "{autodesktop}\SaniKey NG"; Filename: "{app}\sanikey-desktop.exe"; WorkingDir: "{app}"; Tasks: desktopicon
