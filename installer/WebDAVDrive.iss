[Setup]
AppId={{A1009E4B-397B-4AF4-AFFE-0093D199AAA7}
AppName=WebDAV Drive 3
AppVersion={#AppVer}
VersionInfoVersion={#AppVer}.0
DefaultDirName={localappdata}\Programs\WebDAVDrive3
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\release
OutputBaseFilename=WebDAVDrive-{#AppVer}-x64-Setup
SetupIconFile=..\src-tauri\icons\icon.ico
UninstallDisplayIcon={app}\webdav-agent.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
LanguageDetectionMethod=uilanguage
ShowLanguageDialog=no
CloseApplicationsFilter=webdav-agent.exe,webdav-ui.exe
CloseApplications=yes
RestartApplications=no
[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "chinesesimp"; MessagesFile: "ChineseSimplified.isl"
[CustomMessages]
english.OtherInstance=Exit WebDAV Drive 3 running from the other folder using its tray icon, then try again.
chinesesimp.OtherInstance=检测到其他目录正在运行 WebDAV Drive 3（如便携版），请先从系统托盘退出后再重试。
english.CloseDrive=Wait for connection tasks to finish, then exit WebDAV Drive 3 from the system tray and try again.
chinesesimp.CloseDrive=请等待连接操作完成，从系统托盘退出 WebDAV Drive 3 后再重试。
[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked
[Files]
Source: "..\target\release\webdav-agent.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\release\webdav-ui.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
[Icons]
Name: "{autoprograms}\WebDAV Drive 3"; Filename: "{app}\webdav-agent.exe"
Name: "{autodesktop}\WebDAV Drive 3"; Filename: "{app}\webdav-agent.exe"; Tasks: desktopicon
[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "WebDAVDrive3"; Flags: uninsdeletevalue
[Run]
Filename: "{app}\webdav-agent.exe"; Description: "{cm:LaunchProgram,WebDAV Drive}"; Flags: postinstall nowait skipifsilent

[Code]
var
  OtherInstanceRunning: Boolean;

function StopInstalledAgent: Boolean;
var
  Agent: String;
  MS, LS: Cardinal;
  ExitCode: Integer;
begin
  Result := True;
  OtherInstanceRunning := False;
  if not CheckForMutexes('WebDAVDrive3.Tray') then exit;
  Agent := ExpandConstant('{app}\webdav-agent.exe');
  if not FileExists(Agent) then begin
    OtherInstanceRunning := True;
    Result := False;
    exit;
  end;
  if not GetVersionNumbers(Agent, MS, LS) then begin
    Result := False;
    exit;
  end;
  { 3.0.0 does not support the shutdown command. }
  if (MS = 196608) and (LS = 0) then begin
    Result := False;
    exit;
  end;
  if not Exec(Agent, '--shutdown-installed', ExpandConstant('{app}'),
              SW_HIDE, ewWaitUntilTerminated, ExitCode) then begin
    Result := False;
    exit;
  end;
  if ExitCode = 2 then begin
    OtherInstanceRunning := True;
    Result := False;
    exit;
  end;
  if ExitCode <> 0 then begin
    Result := False;
    exit;
  end;
  { 3.0.1 helper returns 0 when another directory's 3.x instance holds the mutex;
    re-verify the mutex is actually gone before allowing overwrite/uninstall. }
  if CheckForMutexes('WebDAVDrive3.Tray') then begin
    OtherInstanceRunning := True;
    Result := False;
    exit;
  end;
  Result := True;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  if not StopInstalledAgent then begin
    if OtherInstanceRunning then
      Result := CustomMessage('OtherInstance')
    else
      Result := CustomMessage('CloseDrive');
  end;
end;

function InitializeUninstall(): Boolean;
begin
  Result := StopInstalledAgent;
  if not Result then begin
    if OtherInstanceRunning then
      SuppressibleMsgBox(CustomMessage('OtherInstance'), mbError, MB_OK, IDOK)
    else
      SuppressibleMsgBox(CustomMessage('CloseDrive'), mbError, MB_OK, IDOK);
  end;
end;
