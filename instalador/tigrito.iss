; Instalador de Tigrito para Windows (Inno Setup 6).
; Se compila en GitHub Actions al publicar una versión:
;   iscc /DVersion=1.2.3 /DExe=ruta\tigrito.exe /DSalida=dist instalador\tigrito.iss

#ifndef Version
  #define Version "0.0.0"
#endif
#ifndef Exe
  #define Exe "..\target\release\tigrito.exe"
#endif
#ifndef Salida
  #define Salida "..\dist"
#endif

[Setup]
AppId={{7D3E3C9A-5B1F-4E2A-9C6B-2F1A8E4D7B10}
AppName=Tigrito
AppVersion={#Version}
AppVerName=Tigrito {#Version}
AppPublisher=Nicolas Matias Fuentes Hernandez
AppPublisherURL=https://oberonrey.github.io/Tigrito/
AppSupportURL=https://github.com/OberonRey/Tigrito/issues
AppUpdatesURL=https://github.com/OberonRey/Tigrito/releases/latest
VersionInfoVersion={#Version}
VersionInfoDescription=Instalador de Tigrito
; Se instala solo para el usuario actual, sin pedir permisos de administrador
; (se puede elegir instalar para todos).
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
DefaultDirName={autopf}\Tigrito
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir={#Salida}
OutputBaseFilename=tigrito-windows-setup
SetupIconFile=..\assets\icono.ico
UninstallDisplayIcon={app}\tigrito.exe
UninstallDisplayName=Tigrito
LicenseFile=..\LICENSE
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
ShowLanguageDialog=auto
CloseApplications=yes

[Languages]
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
es.MenuContextual=Agregar «Limpiar con Tigrito» al clic derecho de fotos y carpetas
en.MenuContextual=Add “Clean with Tigrito” to the right-click menu of photos and folders
es.LimpiarCon=Limpiar con Tigrito
en.LimpiarCon=Clean with Tigrito
es.Lightroom=Instalar el plugin para Lightroom Classic (limpia las fotos al exportar)
en.Lightroom=Install the Lightroom Classic plug-in (cleans photos on export)
es.Integraciones=Integraciones:
en.Integraciones=Integrations:

[Tasks]
Name: "escritorio"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "contextual"; Description: "{cm:MenuContextual}"
; Se marca sola si Lightroom Classic está instalado (ver [Code]).
Name: "lightroom"; Description: "{cm:Lightroom}"; GroupDescription: "{cm:Integraciones}"; Flags: unchecked

[Files]
Source: "{#Exe}"; DestDir: "{app}"; DestName: "tigrito.exe"; Flags: ignoreversion
; Lightroom Classic carga solo los plugins de esta carpeta.
Source: "..\lightroom\Tigrito.lrplugin\*"; DestDir: "{userappdata}\Adobe\Lightroom\Modules\Tigrito.lrplugin"; Flags: ignoreversion recursesubdirs; Tasks: lightroom

[UninstallDelete]
Type: filesandordirs; Name: "{userappdata}\Adobe\Lightroom\Modules\Tigrito.lrplugin"

[Icons]
Name: "{autoprograms}\Tigrito"; Filename: "{app}\tigrito.exe"
Name: "{autodesktop}\Tigrito"; Filename: "{app}\tigrito.exe"; Tasks: escritorio

[Registry]
; «Limpiar con Tigrito» en el clic derecho (se borra al desinstalar).
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.jpg\shell\Tigrito"; ValueType: string; ValueName: ""; ValueData: "{cm:LimpiarCon}"; Flags: uninsdeletekey; Tasks: contextual
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.jpg\shell\Tigrito"; ValueType: string; ValueName: "Icon"; ValueData: "{app}\tigrito.exe"; Tasks: contextual
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.jpg\shell\Tigrito\command"; ValueType: string; ValueName: ""; ValueData: """{app}\tigrito.exe"" ""%1"""; Tasks: contextual
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.jpeg\shell\Tigrito"; ValueType: string; ValueName: ""; ValueData: "{cm:LimpiarCon}"; Flags: uninsdeletekey; Tasks: contextual
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.jpeg\shell\Tigrito"; ValueType: string; ValueName: "Icon"; ValueData: "{app}\tigrito.exe"; Tasks: contextual
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.jpeg\shell\Tigrito\command"; ValueType: string; ValueName: ""; ValueData: """{app}\tigrito.exe"" ""%1"""; Tasks: contextual
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.png\shell\Tigrito"; ValueType: string; ValueName: ""; ValueData: "{cm:LimpiarCon}"; Flags: uninsdeletekey; Tasks: contextual
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.png\shell\Tigrito"; ValueType: string; ValueName: "Icon"; ValueData: "{app}\tigrito.exe"; Tasks: contextual
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.png\shell\Tigrito\command"; ValueType: string; ValueName: ""; ValueData: """{app}\tigrito.exe"" ""%1"""; Tasks: contextual
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.webp\shell\Tigrito"; ValueType: string; ValueName: ""; ValueData: "{cm:LimpiarCon}"; Flags: uninsdeletekey; Tasks: contextual
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.webp\shell\Tigrito"; ValueType: string; ValueName: "Icon"; ValueData: "{app}\tigrito.exe"; Tasks: contextual
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.webp\shell\Tigrito\command"; ValueType: string; ValueName: ""; ValueData: """{app}\tigrito.exe"" ""%1"""; Tasks: contextual
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.heic\shell\Tigrito"; ValueType: string; ValueName: ""; ValueData: "{cm:LimpiarCon}"; Flags: uninsdeletekey; Tasks: contextual
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.heic\shell\Tigrito"; ValueType: string; ValueName: "Icon"; ValueData: "{app}\tigrito.exe"; Tasks: contextual
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.heic\shell\Tigrito\command"; ValueType: string; ValueName: ""; ValueData: """{app}\tigrito.exe"" ""%1"""; Tasks: contextual
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.heif\shell\Tigrito"; ValueType: string; ValueName: ""; ValueData: "{cm:LimpiarCon}"; Flags: uninsdeletekey; Tasks: contextual
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.heif\shell\Tigrito"; ValueType: string; ValueName: "Icon"; ValueData: "{app}\tigrito.exe"; Tasks: contextual
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.heif\shell\Tigrito\command"; ValueType: string; ValueName: ""; ValueData: """{app}\tigrito.exe"" ""%1"""; Tasks: contextual
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.avif\shell\Tigrito"; ValueType: string; ValueName: ""; ValueData: "{cm:LimpiarCon}"; Flags: uninsdeletekey; Tasks: contextual
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.avif\shell\Tigrito"; ValueType: string; ValueName: "Icon"; ValueData: "{app}\tigrito.exe"; Tasks: contextual
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.avif\shell\Tigrito\command"; ValueType: string; ValueName: ""; ValueData: """{app}\tigrito.exe"" ""%1"""; Tasks: contextual
Root: HKA; Subkey: "Software\Classes\Directory\shell\Tigrito"; ValueType: string; ValueName: ""; ValueData: "{cm:LimpiarCon}"; Flags: uninsdeletekey; Tasks: contextual
Root: HKA; Subkey: "Software\Classes\Directory\shell\Tigrito"; ValueType: string; ValueName: "Icon"; ValueData: "{app}\tigrito.exe"; Tasks: contextual
Root: HKA; Subkey: "Software\Classes\Directory\shell\Tigrito\command"; ValueType: string; ValueName: ""; ValueData: """{app}\tigrito.exe"" ""%1"""; Tasks: contextual

[Run]
Filename: "{app}\tigrito.exe"; Description: "{cm:LaunchProgram,Tigrito}"; Flags: nowait postinstall skipifsilent

[Code]
var
  LightroomRevisado: Boolean;

function LightroomInstalado: Boolean;
begin
  Result := DirExists(ExpandConstant('{userappdata}\Adobe\Lightroom'));
end;

procedure CurPageChanged(CurPageID: Integer);
begin
  // La primera vez que se ve la página de tareas, el plugin queda marcado
  // si hay Lightroom Classic en el equipo.
  if (CurPageID = wpSelectTasks) and not LightroomRevisado then
  begin
    LightroomRevisado := True;
    if LightroomInstalado then
      WizardSelectTasks('lightroom');
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  Ruta: TArrayOfString;
begin
  // El plugin lee aquí dónde quedó tigrito.exe.
  if (CurStep = ssPostInstall) and WizardIsTaskSelected('lightroom') then
  begin
    SetArrayLength(Ruta, 1);
    Ruta[0] := ExpandConstant('{app}\tigrito.exe');
    SaveStringsToUTF8File(ExpandConstant('{userappdata}\Adobe\Lightroom\Modules\Tigrito.lrplugin\ruta.txt'), Ruta, False);
  end;
end;
