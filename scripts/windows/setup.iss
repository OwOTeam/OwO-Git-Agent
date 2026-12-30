; Compiled by build-setup.ps1 from the same package as the ZIP.
[Setup]
AppId=owo-git-agent
SetupMutex=owo-git-agent-setup
AppName=OwO! Git Agent (Community)
AppVersion={#AppVersion}
VersionInfoVersion={#AppVersion}
OutputBaseFilename=owo-git-agent-v{#AppVersion}-windows-setup
DefaultDirName={localappdata}\Programs\OwO! Git Agent
CreateAppDir=no
PrivilegesRequired=lowest
Uninstallable=no
CreateUninstallRegKey=no
UsePreviousAppDir=no
DisableStartupPrompt=yes
ShowLanguageDialog=no
LanguageDetectionMethod=uilanguage
DisableWelcomePage=yes
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
DisableFinishedPage=yes
CloseApplications=no
RestartApplications=no
SetupArchitecture=x64
ArchitecturesAllowed=x64compatible
Compression=lzma2
SolidCompression=yes

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "zh"; MessagesFile: "compiler:Languages\ChineseSimplified.isl"
Name: "de"; MessagesFile: "compiler:Languages\German.isl"

[CustomMessages]
en.ConfirmDowngrade=Install an older version that may not read your data?
zh.ConfirmDowngrade=旧版可能无法读取你的数据，仍要安装吗？
de.ConfirmDowngrade=Eine ältere Version installieren, die deine Daten eventuell nicht lesen kann?
en.InstallingProgram=Installing OwO! Git Agent…
zh.InstallingProgram=正在安装 OwO! Git Agent…
de.InstallingProgram=OwO! Git Agent wird installiert…
en.CouldNotRunInstaller=Download the installer again to retry installation.
zh.CouldNotRunInstaller=无法开始安装，请重新下载安装程序。
de.CouldNotRunInstaller=Lade das Installationsprogramm für einen neuen Versuch erneut herunter.
en.CouldNotOpenProgram=Open OwO! Git Agent from the Start menu.
zh.CouldNotOpenProgram=请从开始菜单打开 OwO! Git Agent。
de.CouldNotOpenProgram=Öffne OwO! Git Agent über das Startmenü.

[Files]
; Inno owns {tmp} and removes it, including subdirectories, on every exit.
Source: "{#PackageDir}\owo-git-agent.exe"; DestDir: "{tmp}\payload"; Flags: ignoreversion
Source: "{#PackageDir}\owo-git-agent-start.exe"; DestDir: "{tmp}\payload"; Flags: ignoreversion
Source: "{#PackageDir}\window\*"; DestDir: "{tmp}\payload\window"; Flags: ignoreversion recursesubdirs createallsubdirs

[Code]
const
  UninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\owo-git-agent';
  InstalledDir = '{localappdata}\Programs\OwO! Git Agent';
  VersionPrefix = 'owo-git-agent ';
  ButtonCommand = $BD11; { CN_COMMAND (CN_BASE + WM_COMMAND) }

var
  InstallExitCode: Integer;

function ReadInstalledVersion(const ProgramFile: String; var Version: Int64): Boolean;
var
  Code: Integer;
  Output: TExecOutput;
  Line: String;
begin
  Result := False;
  { Older installs have no registration. The program itself also knows its
    version after a rollback. Output capture starts it without a console. }
  try
    if ExecAndCaptureOutput(ProgramFile, '--version', ExpandConstant('{sys}'),
        SW_SHOWNORMAL, ewWaitUntilTerminated, Code, Output) and
        (Code = 0) and not Output.Error then
    begin
      if GetArrayLength(Output.StdOut) > 0 then
      begin
        Line := Trim(Output.StdOut[0]);
        if Pos(VersionPrefix, Line) = 1 then
        begin
          Delete(Line, 1, Length(VersionPrefix));
          Result := StrToVersion(Copy(Line, 1, Pos(' ', Line + ' ') - 1), Version);
        end;
      end;
    end;
  except
    Log(GetExceptionMessage);
  end;
  if not Result then
    if RegQueryStringValue(HKCU, UninstallKey, 'DisplayVersion', Line) then
      Result := StrToVersion(Line, Version);
end;

function InitializeSetup: Boolean;
var
  ProgramFile: String;
  InstalledVersion, SetupVersion: Int64;
begin
  Result := True;
  ProgramFile := ExpandConstant(InstalledDir + '\owo-git-agent.exe');
  if not FileExists(ProgramFile) then
    Exit;
  if not ReadInstalledVersion(ProgramFile, InstalledVersion) then
    Exit;
  if StrToVersion('{#AppVersion}', SetupVersion) and
      (ComparePackedVersion(InstalledVersion, SetupVersion) > 0) then
    Result := SuppressibleMsgBox(CustomMessage('ConfirmDowngrade'),
      mbConfirmation, MB_YESNO or MB_DEFBUTTON2, IDNO) = IDYES;
end;

procedure CurPageChanged(PageID: Integer);
begin
  { Inno keeps the first Ready page on interactive runs. Present the progress
    controls there too and advance after the wizard finishes initializing. }
  if (PageID = wpReady) and not WizardSilent then
  begin
    WizardForm.InnerNotebook.ActivePage := WizardForm.InstallingPage;
    WizardForm.PageNameLabel.Caption := CustomMessage('InstallingProgram');
    WizardForm.PageDescriptionLabel.Caption := '';
    WizardForm.NextButton.Height := 0;
    PostMessage(WizardForm.NextButton.Handle, ButtonCommand, 0, 0);
  end;
end;

procedure InstallProgram;
var
  Code: Integer;
  Payload: String;
begin
  Payload := ExpandConstant('{tmp}\payload');
  WizardForm.StatusLabel.Caption := CustomMessage('InstallingProgram');
  WizardForm.FilenameLabel.Caption := '';
  WizardForm.CancelButton.Enabled := False;
  if not Exec(Payload + '\owo-git-agent-start.exe',
      'install --shell "' + Payload + '\window"', ExpandConstant('{sys}'),
      SW_HIDE, ewWaitUntilTerminated, Code) then
  begin
    InstallExitCode := 1;
    Log('Could not start the launcher: ' + SysErrorMessage(Code));
    SuppressibleMsgBox(CustomMessage('CouldNotRunInstaller'), mbError, MB_OK, IDOK);
  end;
  if InstallExitCode = 0 then
  begin
    { The launcher already explained any failure. }
    InstallExitCode := Code;
    if Code <> 0 then
      Log('The launcher exited with code ' + IntToStr(Code));
  end;
end;

function GetCustomSetupExitCode: Integer;
begin
  Result := InstallExitCode;
end;

procedure CurStepChanged(Step: TSetupStep);
var
  Code: Integer;
begin
  if Step = ssPostInstall then
    InstallProgram
  else if (Step = ssDone) and (InstallExitCode = 0) then
    if not Exec(ExpandConstant(InstalledDir + '\owo-git-agent-start.exe'), 'open',
        ExpandConstant('{sys}'), SW_HIDE, ewNoWait, Code) then
    begin
      Log('Could not open the launcher: ' + SysErrorMessage(Code));
      SuppressibleMsgBox(CustomMessage('CouldNotOpenProgram'), mbError, MB_OK, IDOK);
    end;
end;
