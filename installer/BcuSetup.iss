; Inno Setup 6 Installer Script for Bulk Crap Uninstaller (Rust + WinUI 3 Fork)

#ifndef InputDir
  #define InputDir "..\dist\BulkCrapUninstaller-win-x64"
#endif

#ifndef OutputDir
  #define OutputDir "..\dist\installer"
#endif

#ifndef MyAppVersion
  #define MyAppVersion "0.1.0"
#endif

#define MyAppName      "Bulk Crap Uninstaller"
#define MyAppShortName "BulkCrapUninstaller"
#define MyAppPublisher "Bulk Crap Uninstaller (Rust + WinUI 3 Fork)"
#define MyAppURL       "https://github.com/henrylokcw/Bulk-Crap-Uninstaller"
#define MyAppExeName   "BulkCrapUninstaller.exe"

[Setup]
AppId={{D3F9E4A2-8C12-4F55-9A3B-7F2E1A0C6B44}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}
AppUpdatesURL={#MyAppURL}

DefaultDirName={autopf}\{#MyAppName}
DefaultGroupName={#MyAppName}
UninstallDisplayName={#MyAppName}
UninstallDisplayIcon={app}\{#MyAppExeName}

WizardStyle=modern
WizardImageFile=assets\bigImage.bmp
WizardSmallImageFile=assets\smallImage.bmp
SetupIconFile=assets\logo.ico

LicenseFile=..\Licence.txt
OutputDir={#OutputDir}
OutputBaseFilename={#MyAppShortName}-v{#MyAppVersion}-Setup-x64

Compression=lzma2/max
SolidCompression=yes

ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763

PrivilegesRequired=admin
PrivilegesRequiredOverridesAllowed=dialog
AllowNoIcons=yes
DisableDirPage=no
DisableProgramGroupPage=auto

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#InputDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{group}\{cm:UninstallProgram,{#MyAppName}}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[UninstallDelete]
Type: files; Name: "{app}\*.log"
Type: files; Name: "{app}\bcu-settings.json"

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent shellexec
