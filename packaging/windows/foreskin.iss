; Inno Setup script for the Windows installer. The release workflow passes
; /DAppVersion=<version> and /DSourceDir=<folder made by packaging/bundle.sh>.

[Setup]
; Identifies the app to Windows across versions: never change it.
AppId={{6F1C2B9E-4D3A-4C57-9A0E-2B8D71E5F3A4}
AppName=Foreskin
AppVersion={#AppVersion}
DefaultDirName={autopf}\Foreskin
DefaultGroupName=Foreskin
DisableProgramGroupPage=yes
; Per user by default, so no administrator prompt.
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
UninstallDisplayIcon={app}\Foreman2.ico
OutputBaseFilename=foreskin-{#AppVersion}-windows-x86_64-setup
Compression=lzma2
SolidCompression=yes

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "{#SourceDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\Foreskin"; Filename: "{app}\foreskin.exe"; IconFilename: "{app}\Foreman2.ico"
Name: "{autodesktop}\Foreskin"; Filename: "{app}\foreskin.exe"; IconFilename: "{app}\Foreman2.ico"; Tasks: desktopicon

[Run]
Filename: "{app}\foreskin.exe"; Description: "{cm:LaunchProgram,Foreskin}"; Flags: nowait postinstall skipifsilent
; The app's "Update now" runs this setup silently: start the new version afterwards.
Filename: "{app}\foreskin.exe"; Flags: nowait; Check: WizardSilent
