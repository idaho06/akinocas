; The AkinoCAS installer. Built with Inno Setup 7 by `just package` on Windows, which passes:
;   /DAppVersion=<the workspace version>  /DSrc=<the repository root>
; `just package-signed` also passes /DSign and /Ssign=<the signtool command>, which signs the app
; (in place), Setup and the uninstaller.
; Per-user by default (no admin), with an option for all users; a Start menu entry; the .acas
; association; the licences and the third-party notices in the install folder.

#ifndef Src
  #define Src "..\.."
#endif
#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif

[Setup]
AppId={{6E5B2A1C-9F43-4C0E-8B7A-AC1A5C0D0901}
AppName=AkinoCAS
AppVersion={#AppVersion}
AppPublisher=AkinoCAS
AppComments=A keyboard-first computer algebra system
DefaultDirName={autopf}\AkinoCAS
DefaultGroupName=AkinoCAS
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
ChangesAssociations=yes
LicenseFile={#Src}\LICENSE
OutputDir={#Src}\target\package
OutputBaseFilename=akinocas-{#AppVersion}-setup
SetupIconFile={#Src}\packaging\windows\akinocas.ico
UninstallDisplayIcon={app}\akinocas.ico
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
#ifdef Sign
SignTool=sign
SignedUninstaller=yes
#endif

[Files]
Source: "{#Src}\target\release\acas-app.exe"; DestDir: "{app}"; DestName: "akinocas.exe"; Flags: ignoreversion sign
Source: "{#Src}\packaging\windows\akinocas.ico"; DestDir: "{app}"
Source: "{#Src}\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"
Source: "{#Src}\target\THIRD-PARTY-NOTICES.html"; DestDir: "{app}"
Source: "{#Src}\crates\acas-app\assets\fonts\LICENSES.md"; DestDir: "{app}\licenses\ui-fonts"
Source: "{#Src}\crates\acas-app\assets\fonts\Noto-OFL.txt"; DestDir: "{app}\licenses\ui-fonts"
Source: "{#Src}\crates\acas-render\assets\fonts\*.md"; DestDir: "{app}\licenses\math-fonts"
Source: "{#Src}\crates\acas-render\assets\fonts\*.txt"; DestDir: "{app}\licenses\math-fonts"

[Icons]
Name: "{autoprograms}\AkinoCAS"; Filename: "{app}\akinocas.exe"; IconFilename: "{app}\akinocas.ico"

[Registry]
; The .acas association, per user or per machine as the install is (HKA).
Root: HKA; Subkey: "Software\Classes\.acas\OpenWithProgids"; ValueType: string; ValueName: "AkinoCAS.Session"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\AkinoCAS.Session"; ValueType: string; ValueName: ""; ValueData: "AkinoCAS session"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\AkinoCAS.Session\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\akinocas.ico,0"
Root: HKA; Subkey: "Software\Classes\AkinoCAS.Session\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\akinocas.exe"" ""%1"""

[Run]
Filename: "{app}\akinocas.exe"; Description: "Start AkinoCAS"; Flags: nowait postinstall skipifsilent
