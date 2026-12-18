#ifndef MyAppVersion
  #define MyAppVersion "0.2.3"
#endif

#ifndef BinaryPath
  #define BinaryPath "..\target\release\notecraft-desktop.exe"
#endif

#ifndef OutputDir
  #define OutputDir "..\dist-release"
#endif

[Setup]
AppId={{8D6B4A32-3F2B-4E19-9A2D-1E7C8F5149B1}
AppName=NoteCraft Desktop
AppVersion={#MyAppVersion}
AppPublisher=NoteCraft
AppPublisherURL=https://github.com/sahuishan01/notecraft
DefaultDirName={localappdata}\Programs\NoteCraft
DefaultGroupName=NoteCraft
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
AppMutex=NoteCraftDesktopSingleton
CloseApplications=force
RestartApplications=yes
OutputDir={#OutputDir}
OutputBaseFilename=notecraft-desktop-setup-{#MyAppVersion}
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "autostart"; Description: "Start NoteCraft automatically on Windows boot"; GroupDescription: "Startup options:"
Name: "desktopicon"; Description: "Create a Desktop shortcut"; GroupDescription: "Shortcuts:"; Flags: unchecked

[Files]
Source: "{#BinaryPath}"; DestDir: "{app}"; DestName: "notecraft-desktop.exe"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\NoteCraft Desktop"; Filename: "{app}\notecraft-desktop.exe"
Name: "{autodesktop}\NoteCraft Desktop"; Filename: "{app}\notecraft-desktop.exe"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "NoteCraftDesktop"; ValueData: """{app}\notecraft-desktop.exe"" --tray"; Tasks: autostart; Flags: uninsdeletevalue

[Run]
Filename: "{app}\notecraft-desktop.exe"; Parameters: "--tray"; Description: "Launch NoteCraft Desktop tray companion"; Flags: nowait postinstall
