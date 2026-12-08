; Spike S9 (P9.3a): an Inno Setup 7 script for acas-app. Throwaway; P9.3b moves the kept parts
; to packaging/windows/. Build on Windows with:
;   ISCC.exe /DSrc=<repo root> /DExe=<path to acas-app.exe> akinocas.iss

#ifndef Src
  #define Src "..\.."
#endif
#ifndef Exe
  #define Exe Src + "\target\release\acas-app.exe"
#endif
#define AppVersion "0.1.0-spike"

[Setup]
AppId={{6E5B2A1C-9F43-4C0E-8B7A-AC1A5C0D0901}
AppName=AkinoCAS
AppVersion={#AppVersion}
AppPublisher=AkinoCAS
DefaultDirName={autopf}\AkinoCAS
DefaultGroupName=AkinoCAS
DisableProgramGroupPage=yes
; Per-user by default (no admin); the user may choose all users in a dialog.
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
ChangesAssociations=yes
LicenseFile={#Src}\LICENSE
OutputDir=Output
OutputBaseFilename=akinocas-{#AppVersion}-setup
UninstallDisplayIcon={app}\akinocas.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Files]
Source: "{#Exe}"; DestDir: "{app}"; DestName: "akinocas.exe"; Flags: ignoreversion
Source: "{#Src}\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"
Source: "{#Src}\crates\acas-app\assets\fonts\LICENSES.md"; DestDir: "{app}\licenses\ui-fonts"
Source: "{#Src}\crates\acas-app\assets\fonts\Noto-OFL.txt"; DestDir: "{app}\licenses\ui-fonts"
Source: "{#Src}\crates\acas-render\assets\fonts\*.md"; DestDir: "{app}\licenses\math-fonts"; Flags: skipifsourcedoesntexist
Source: "{#Src}\crates\acas-render\assets\fonts\*.txt"; DestDir: "{app}\licenses\math-fonts"; Flags: skipifsourcedoesntexist

[Icons]
Name: "{autoprograms}\AkinoCAS"; Filename: "{app}\akinocas.exe"

[Registry]
; The .acas association, per user or per machine as the install is (HKA).
Root: HKA; Subkey: "Software\Classes\.acas\OpenWithProgids"; ValueType: string; ValueName: "AkinoCAS.Session"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\AkinoCAS.Session"; ValueType: string; ValueName: ""; ValueData: "AkinoCAS session"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\AkinoCAS.Session\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\akinocas.exe,0"
Root: HKA; Subkey: "Software\Classes\AkinoCAS.Session\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\akinocas.exe"" ""%1"""

[Run]
Filename: "{app}\akinocas.exe"; Description: "Start AkinoCAS"; Flags: nowait postinstall skipifsilent
