; Inno Setup 6 Script — Desk Panel MP157 (Rust Background Agent + Native Settings)

#define MyAppName "Desk Panel MP157"
#define MyAppVersion "1.3.1"
#define MyAppPublisher "Giovanni — STM32MP157 Project"
#define MyAppExeName "desk_panel_agent.exe"

[Setup]
AppId={{8D4F61C2-5E1B-4A93-9B72-3C8A19D4E157}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={localappdata}\Programs\DeskPanelMP157
UsePreviousAppDir=no
DefaultGroupName={#MyAppName}
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
OutputDir=.
OutputBaseFilename=DeskPanel_Setup
SetupIconFile=..\pc-agent\assets\desk_panel.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
CloseApplications=force
ShowLanguageDialog=auto

[Languages]
Name: "italian"; MessagesFile: "compiler:Languages\Italian.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
italian.AutostartDesc=Avvia automaticamente {#MyAppName} in background all'accesso di Windows
english.AutostartDesc=Start {#MyAppName} automatically in background at Windows sign-in
italian.AutostartGroup=Avvio automatico:
english.AutostartGroup=Startup:
italian.UninstallApp=Disinstalla {#MyAppName}
english.UninstallApp=Uninstall {#MyAppName}
italian.LaunchAfterInstall=Avvia {#MyAppName} e apri le Impostazioni
english.LaunchAfterInstall=Launch {#MyAppName} and open Settings

[Tasks]
Name: "autostart"; Description: "{cm:AutostartDesc}"; GroupDescription: "{cm:AutostartGroup}"
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\pc-agent\target\release\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\pc-agent\assets\desk_panel.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\firmware\dist\desk_panel"; DestDir: "{app}\firmware"; Flags: ignoreversion
; Licenza SIL OFL 1.1 di Google Sans Flex (font incluso nell'app e nel firmware): va distribuita con il font
Source: "..\assets\fonts\GoogleSansFlex\OFL.txt"; DestDir: "{app}\licenses"; DestName: "GoogleSansFlex-OFL.txt"; Flags: ignoreversion

[InstallDelete]
Type: filesandordirs; Name: "{app}\helper"

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{group}\{cm:UninstallApp}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "DeskPanelMP157"; ValueData: """{app}\{#MyAppExeName}"" --autostart"; Flags: uninsdeletevalue; Tasks: autostart

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchAfterInstall}"; Flags: nowait postinstall skipifsilent
Filename: "{app}\{#MyAppExeName}"; Parameters: "--autostart"; Flags: nowait skipifnotsilent runasoriginaluser

[UninstallRun]
Filename: "taskkill.exe"; Parameters: "/F /IM {#MyAppExeName}"; Flags: runhidden; RunOnceId: "StopDeskPanelAgent"

[Code]
const
  CpuTempTask = 'DeskPanel CPU Temp';

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  ResultCode: Integer;
begin
  Exec('taskkill.exe', '/F /IM {#MyAppExeName}', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  // Se e' presente il vecchio servizio ausiliario CPU (v1.3.0), attende che si chiuda alla terminazione dell'agent
  if DirExists(ExpandConstant('{app}\helper')) then
    Sleep(2500);
  Result := '';
end;

function NeedsLegacyCpuTempCleanup(): Boolean;
begin
  Result :=
    DirExists(ExpandConstant('{commonpf64}\DeskPanelMP157\cpu-temp-helper')) or
    FileExists(ExpandConstant('{userappdata}\DeskPanelMP157\cpu_temp_task.id'));
end;

// Rimuove l'attivita' pianificata elevata delle versioni <= 1.3.0 e la cartella in Program Files.
// Una sola richiesta UAC, e solo se esiste davvero la cartella o il file marcatore.
// Se l'utente rifiuta l'UAC, prosegue senza errori e riprovera' al prossimo aggiornamento/disinstallazione.
procedure CleanupLegacyCpuTempHelper();
var
  ResultCode: Integer;
  HelperRoot: String;
  MarkerFile: String;
begin
  if not NeedsLegacyCpuTempCleanup() then
    Exit;

  HelperRoot := ExpandConstant('{commonpf64}\DeskPanelMP157');
  MarkerFile := ExpandConstant('{userappdata}\DeskPanelMP157\cpu_temp_task.id');
  ShellExec('runas', 'cmd.exe',
    '/s /c "schtasks /end /tn "' + CpuTempTask + '" & schtasks /delete /f /tn "' + CpuTempTask + '" & rmdir /s /q "' + HelperRoot + '""',
    '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  if not DirExists(HelperRoot) and FileExists(MarkerFile) then
    DeleteFile(MarkerFile);
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
    CleanupLegacyCpuTempHelper();
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
    CleanupLegacyCpuTempHelper();
end;
