; Inno Setup script for the KRdp Audio Relay Receiver (Windows).
; Built in CI with: ISCC.exe /DAppVersion=<version> contrib\windows\installer.iss
; Produces: dist\krdp-audio-relay_<version>_windows-x64_setup.exe

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif

[Setup]
AppId={{8C6F6B0E-6E5B-4E61-9D4B-1B7C5A9E0A10}
AppName=KRdp Audio Relay Receiver
AppVersion={#AppVersion}
AppVerName=KRdp Audio Relay Receiver {#AppVersion}
AppPublisher=Aeroscis
AppPublisherURL=https://github.com/Aeroscis/krdp-audio-relay
AppSupportURL=https://github.com/Aeroscis/krdp-audio-relay
AppUpdatesURL=https://github.com/Aeroscis/krdp-audio-relay/releases
DefaultDirName={autopf}\KRdp Audio Relay
DefaultGroupName=KRdp Audio Relay
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\..\dist
OutputBaseFilename=krdp-audio-relay_{#AppVersion}_windows-x64_setup
SetupIconFile=..\..\ui-recv\assets\icon.ico
UninstallDisplayIcon={app}\krdp-audio-relay-recv-gui.exe
UninstallDisplayName=KRdp Audio Relay Receiver
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Additional icons:"; Flags: unchecked

[Files]
Source: "..\..\ui-recv\target\release\krdp-audio-relay-recv-gui.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\target\release\krdp-audio-relay-recv.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE-MIT"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE-APACHE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\KRdp Audio Relay Receiver"; Filename: "{app}\krdp-audio-relay-recv-gui.exe"
Name: "{autodesktop}\KRdp Audio Relay Receiver"; Filename: "{app}\krdp-audio-relay-recv-gui.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\krdp-audio-relay-recv-gui.exe"; Description: "Launch KRdp Audio Relay Receiver"; Flags: nowait postinstall skipifsilent
