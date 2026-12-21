; Calepin — the Windows installer (Inno Setup 6), compiled by
; paquets/empaqueter-windows.sh with ISCC.exe under wine:
;   ISCC /DVersion=0.1.0 /DArbre=<archive folder> /DSortie=<folder> calepin.iss
;
; Installs into the user's account, without administrator rights
; (%LOCALAPPDATA%\Programs\Calepin). The data (%APPDATA%\calepin) stays on uninstall.

#ifndef Version
  #define Version "0.0.0"
#endif

[Setup]
AppId={{B3F0BCF8-C79B-474D-9309-ECB89CA907D7}
AppName=Calepin
AppVersion={#Version}
AppVerName=Calepin {#Version}
VersionInfoVersion={#Version}
AppPublisher=Jonathan Guernon
AppPublisherURL=https://github.com/jguernon/calepin
AppSupportURL=https://github.com/jguernon/calepin
AppCopyright=Jonathan Guernon — AGPL-3.0-or-later
DefaultDirName={localappdata}\Programs\Calepin
DisableDirPage=auto
DefaultGroupName=Calepin
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
OutputDir={#Sortie}
OutputBaseFilename=calepin-{#Version}-windows-x86_64-setup
SetupIconFile=..\..\assets\windows\calepin.ico
UninstallDisplayIcon={app}\calepin.exe
UninstallDisplayName=Calepin
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
; Calepin may be running (or serving Claude through « calepin mcp »).
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "fr"; MessagesFile: "compiler:Languages\French.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "bureau"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#Arbre}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\Calepin"; Filename: "{app}\calepin.exe"
Name: "{autodesktop}\Calepin"; Filename: "{app}\calepin.exe"; Tasks: bureau

[Run]
Filename: "{app}\calepin.exe"; Description: "{cm:LaunchProgram,Calepin}"; Flags: nowait postinstall skipifsilent

[Registry]
Root: HKCU; Subkey: "Software\Classes\calepin"; ValueType: string; ValueData: "URL:Calepin"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\calepin"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\calepin\shell\open\command"; ValueType: string; ValueData: """{app}\calepin.exe"" ""%1"""
