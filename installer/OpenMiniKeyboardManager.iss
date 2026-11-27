; Copyright (C) 2026 otoneko.
; SPDX-License-Identifier: MIT
;
; The installer of OpenMiniKeyboardManager. Build the executables with "cargo build --release" first, then from the repository root:
;
;   bash scripts/build-installer.sh 1.2.3
;
; which runs ISCC with /DAppVersion=1.2.3 and writes dist/OpenMiniKeyboardManager-Setup-1.2.3.exe.

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif

[Setup]
; AppId names the installed app to Inno Setup, which updates an installation of the same AppId in place, and the uninstall entry (OpenMiniKeyboardManager_is1). Never change it after a release.
AppId=OpenMiniKeyboardManager
AppName=OpenMiniKeyboardManager
AppVersion={#AppVersion}
AppVerName=OpenMiniKeyboardManager {#AppVersion}
AppPublisher=otoneko.
AppPublisherURL=https://github.com/otnc/OpenMiniKeyboardManager
AppSupportURL=https://github.com/otnc/OpenMiniKeyboardManager/issues
AppUpdatesURL=https://github.com/otnc/OpenMiniKeyboardManager/releases
AppCopyright=Copyright (C) 2026 otoneko.
VersionInfoVersion={#AppVersion}
DefaultDirName={localappdata}\Programs\OpenMiniKeyboardManager
DefaultGroupName=OpenMiniKeyboardManager
DisableProgramGroupPage=yes
DisableDirPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
LicenseFile=..\LICENSE
SetupIconFile=..\assets\icon.ico
UninstallDisplayIcon={app}\OpenMiniKeyboardManager.exe
UninstallDisplayName=OpenMiniKeyboardManager
OutputDir=..\dist
OutputBaseFilename=OpenMiniKeyboardManager-Setup-{#AppVersion}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
; The window holds the keyboard open only while it runs; close it before replacing the files.
CloseApplications=yes
RestartApplications=no
ShowLanguageDialog=auto

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "japanese"; MessagesFile: "compiler:Languages\Japanese.isl"

[CustomMessages]
english.DesktopIcon=Create a desktop shortcut
english.OtherTasks=Other tasks:
english.LaunchApp=Start OpenMiniKeyboardManager
english.DeleteSettings=Also delete the settings (%1)?%nChoose No to keep them for the next installation.
japanese.DesktopIcon=デスクトップにショートカットを作る
japanese.OtherTasks=そのほかの設定:
japanese.LaunchApp=OpenMiniKeyboardManager を起動する
japanese.DeleteSettings=設定 (%1) も削除しますか？%n「いいえ」を選ぶと、次にインストールしたときに今の設定がそのまま使われます。

[Tasks]
Name: "desktopicon"; Description: "{cm:DesktopIcon}"; GroupDescription: "{cm:OtherTasks}"; Flags: unchecked

[Files]
Source: "..\target\release\OpenMiniKeyboardManager.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\release\minikeyboard.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "..\THIRD_PARTY_NOTICES.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.ja.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\OpenMiniKeyboardManager"; Filename: "{app}\OpenMiniKeyboardManager.exe"
Name: "{autodesktop}\OpenMiniKeyboardManager"; Filename: "{app}\OpenMiniKeyboardManager.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\OpenMiniKeyboardManager.exe"; Description: "{cm:LaunchApp}"; Flags: postinstall nowait skipifsilent

[UninstallDelete]
Type: filesandordirs; Name: "{app}"

[Code]
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  DataDir: String;
begin
  if CurUninstallStep <> usPostUninstall then
    Exit;
  DataDir := ExpandConstant('{userappdata}\OpenMiniKeyboardManager');
  if not DirExists(DataDir) then
    Exit;
  if UninstallSilent() then
    Exit;
  if MsgBox(FmtMessage(CustomMessage('DeleteSettings'), [DataDir]), mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
    DelTree(DataDir, True, True, True);
end;
