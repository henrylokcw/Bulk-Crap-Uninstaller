; Inno Setup 6 Installer Script for EasyUninstaller

#ifndef InputDir
  #define InputDir "..\dist\EasyUninstaller-win-x64"
#endif

#ifndef OutputDir
  #define OutputDir "..\dist\installer"
#endif

#ifndef MyAppVersion
  #define MyAppVersion "0.5.0"
#endif

#define MyAppName      "EasyUninstaller"
#define MyAppShortName "EasyUninstaller"
#define MyAppPublisher "EasyUninstaller"
#define MyAppURL       "https://github.com/henrylokcw/EasyUninstaller"
#define MyAppExeName   "EasyUninstaller.exe"

[Setup]
AppId={{A7E4B219-6D31-4C8A-9E15-2B8F4C9D1A63}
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
CloseApplications=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "nouac"; Description: "Grant administrator access during setup to skip UAC prompts on launch (recommended)"; GroupDescription: "Permissions:"
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#InputDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "register-task.ps1"; DestDir: "{tmp}"; Flags: deleteafterinstall; Tasks: nouac

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{group}\{cm:UninstallProgram,{#MyAppName}}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[UninstallDelete]
Type: files; Name: "{app}\*.log"
Type: files; Name: "{app}\settings.json"

[Run]
Filename: "powershell.exe"; Parameters: "-NoProfile -NonInteractive -ExecutionPolicy Bypass -WindowStyle Hidden -File ""{tmp}\register-task.ps1"" -ExePath ""{app}\{#MyAppExeName}"" -WorkDir ""{app}"""; StatusMsg: "Configuring administrator launch permissions..."; Flags: runhidden waituntilterminated; Tasks: nouac
Filename: "{app}\{#MyAppExeName}"; Parameters: "--no-elevate"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent shellexec

[UninstallRun]
Filename: "schtasks.exe"; Parameters: "/Delete /TN ""\EasyUninstaller\LaunchElevated"" /F"; Flags: runhidden waituntilterminated; RunOnceId: "DeleteEasyUninstallerTask"
Filename: "powershell.exe"; Parameters: "-NoProfile -NonInteractive -WindowStyle Hidden -Command ""try {{ $s = New-Object -ComObject Schedule.Service; $s.Connect(); $s.GetFolder('\').DeleteFolder('EasyUninstaller', 0) } catch {{}"""; Flags: runhidden waituntilterminated; RunOnceId: "DeleteEasyUninstallerTaskFolder"

[Code]
function FindLegacyUninstallString(var UninstallExe: string): Boolean;
var
  KeyPath: string;
  RawCmd: string;
begin
  Result := False;
  KeyPath := 'SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\{D3F9E4A2-8C12-4F55-9A3B-7F2E1A0C6B44}_is1';

  if RegQueryStringValue(HKLM64, KeyPath, 'UninstallString', RawCmd) or
     RegQueryStringValue(HKCU, KeyPath, 'UninstallString', RawCmd) or
     RegQueryStringValue(HKLM32, KeyPath, 'UninstallString', RawCmd) then
  begin
    UninstallExe := RemoveQuotes(Trim(RawCmd));
    if (UninstallExe <> '') and FileExists(UninstallExe) then
      Result := True;
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  LegacyUninstaller: string;
  ResultCode: Integer;
begin
  if CurStep = ssInstall then
  begin
    // Seamlessly remove legacy Bulk Crap Uninstaller (v0.1.0 - v0.3.0) when upgrading to EasyUninstaller
    if FindLegacyUninstallString(LegacyUninstaller) then
    begin
      Exec(LegacyUninstaller, '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
    end;
  end;
end;
