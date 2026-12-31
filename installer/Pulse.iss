#define Version "0.7.4"
[Setup]
SetupIconFile=..\assets\Pulse.ico
AppId={{891E3B76-2A7E-4EA3-B4E4-1CE52541CEEF}
AppName=Pulse Task Manager
AppVersion={#Version}
AppVerName=Pulse Task Manager {#Version}
VersionInfoVersion={#Version}.0
VersionInfoDescription=Pulse Task Manager Setup
DefaultDirName={localappdata}\Programs\Pulse Task Manager
DefaultGroupName=Pulse Task Manager
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
WizardStyle=modern
DisableProgramGroupPage=yes
DisableDirPage=no
UninstallDisplayIcon={app}\Pulse.exe
CreateUninstallRegKey=not PortableTest
CloseApplications=no
RestartApplications=no
OutputDir=..\release
OutputBaseFilename=Pulse-Task-Manager-{#Version}-Setup
Compression=lzma2
SolidCompression=yes
SetupLogging=no

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked

[Files]
Source: "..\assets\Pulse.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "Pulse-LICENSE.txt"; Flags: ignoreversion
Source: "..\release\pulse_meter.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\release\Pulse.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\PulseNative\README.md"; DestDir: "{app}"; DestName: "Pulse-Guide.md"; Flags: ignoreversion
Source: "..\PulseNative\roxmltree-LICENSE-MIT.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\Pulse Task Manager"; Filename: "{app}\Pulse.exe"; IconFilename: "{app}\Pulse.ico"; Check: not PortableTest
Name: "{userdesktop}\Pulse Task Manager"; Filename: "{app}\Pulse.exe"; IconFilename: "{app}\Pulse.ico"; Tasks: desktopicon; Check: not PortableTest

Name: "{app}\Start test"; Filename: "{app}\Pulse.exe"; IconFilename: "{app}\Pulse.ico"; Check: PortableTest
Name: "{app}\Desktop test"; Filename: "{app}\Pulse.exe"; IconFilename: "{app}\Pulse.ico"; Tasks: desktopicon; Check: PortableTest

[Run]
Filename: "{app}\Pulse.exe"; Parameters: "--pulse-shortcut"; Flags: nowait; Check: RestartShortcut
Filename: "{app}\Pulse.exe"; Parameters: "--after-update"; Flags: nowait; Check: IsUpdate
Filename: "{app}\Pulse.exe"; Description: "Launch Pulse Task Manager"; Flags: nowait postinstall skipifsilent

[Code]
function IsUpdate: Boolean;
begin
  Result := WizardSilent and (ExpandConstant('{param:PULSEUPDATE|0}') = '1');
end;

function InitializeSetup: Boolean;
begin
  Result := True;
  if IsUpdate then Sleep(2200);
end;

function PortableTest: Boolean;
begin
  Result := WizardSilent and (ExpandConstant('{param:PULSETEST|0}') = '1');
end;

const
  DesktopVerb = 'Software\Classes\DesktopBackground\shell\Pulse Task Manager';
  ShortcutKey = 'Software\Microsoft\Windows\CurrentVersion\Run';
  ShortcutName = 'Pulse Task Manager Shortcut';

function OwnShortcut: Boolean;
var
  Cmd: String;
begin
  Result := RegQueryStringValue(HKCU, ShortcutKey, ShortcutName, Cmd) and
    (Cmd = ExpandConstant('"{app}\Pulse.exe" --pulse-shortcut'));
end;

function RestartShortcut: Boolean;
begin
  Result := not PortableTest and OwnShortcut;
end;

function StopShortcut: Boolean;
var
  H: HWND;
  I: Integer;
begin
  H := FindWindowByClassName('PulseShortcutWindow.v1');
  Result := H = 0;
  if Result then Exit;
  PostMessage(H, $0010, 0, 0);
  for I := 1 to 50 do begin
    Sleep(50);
    Result := FindWindowByClassName('PulseShortcutWindow.v1') = 0;
    if Result then begin
      Sleep(150);
      Exit;
    end;
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  if RestartShortcut and not StopShortcut then
    Result := 'Close the Pulse shortcut helper and retry.';
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
var
  Cmd: String;
begin
  if (Step = usUninstall) and RegQueryStringValue(HKCU, DesktopVerb + '\command', '', Cmd) and
      (Cmd = ExpandConstant('"{app}\Pulse.exe" --pulse-desktop')) then begin
    RegDeleteValue(HKCU, DesktopVerb + '\command', '');
    RegDeleteKeyIfEmpty(HKCU, DesktopVerb + '\command');
    RegDeleteKeyIfEmpty(HKCU, DesktopVerb);
  end;
  if (Step = usUninstall) and OwnShortcut then begin
    StopShortcut;
    RegDeleteValue(HKCU, ShortcutKey, ShortcutName);
  end;
end;
