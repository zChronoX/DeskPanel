; Inno Setup 6 Script — Desk Panel MP157 (Rust Background Agent + Native Settings)

#define MyAppName "Desk Panel MP157"
#define MyAppVersion "1.3.0"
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
Source: "..\pc-agent\pawnio-helper\bin\Release\net8.0-windows\*"; DestDir: "{app}\helper"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "..\firmware\dist\desk_panel"; DestDir: "{app}\firmware"; Flags: ignoreversion
; Licenza SIL OFL 1.1 di Google Sans Flex (font incluso nell'app e nel firmware): va distribuita con il font
Source: "..\assets\fonts\GoogleSansFlex\OFL.txt"; DestDir: "{app}\licenses"; DestName: "GoogleSansFlex-OFL.txt"; Flags: ignoreversion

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
  // L'helper della temperatura CPU si chiude da solo entro 2 s quando l'agent termina:
  // va aspettato, altrimenti i suoi file nella cartella helper restano bloccati
  Sleep(2500);
  Result := '';
end;

// Rimuove l'attivita' pianificata creata dall'agent per la temperatura CPU e la copia protetta
// dell'helper in Program Files (serve l'amministratore: la richiesta UAC compare solo se
// l'attivita' esiste davvero)
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  ResultCode: Integer;
  HelperDir: String;
begin
  if CurUninstallStep = usUninstall then
  begin
    HelperDir := ExpandConstant('{commonpf64}\DeskPanelMP157');
    if Exec('schtasks.exe', '/query /tn "' + CpuTempTask + '"', '', SW_HIDE, ewWaitUntilTerminated, ResultCode) and (ResultCode = 0) then
      ShellExec('runas', 'cmd.exe',
        '/s /c "schtasks /delete /f /tn "' + CpuTempTask + '" & rmdir /s /q "' + HelperDir + '""',
        '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  end;
end;
