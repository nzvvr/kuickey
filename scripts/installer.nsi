Unicode true
RequestExecutionLevel user
SetCompressor /SOLID lzma
AllowSkipFiles off

!include "MUI2.nsh"
!include "WinVer.nsh"
!include "x64.nsh"
!include "FileFunc.nsh"
!addplugindir /x86-unicode "${OCASO_DIR}"
ReserveFile /plugin ocaso.dll

Var OcasoActive
Var SetupError
Var AutoRestart
Var UpdatePID
Var PreviousVersion
Var PreviousLanguage
Var Deployed
Var LauncherGuard

Name "Shortcnt"
Caption "$(InstallerCaption)"
OutFile "..\dist\shortcnt-windows-x64-setup.exe"
InstallDir "$LOCALAPPDATA\Programs\Shortcnt"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Shortcnt"
!define LEGACY_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Kuickey"
!define LEGACY_DIR "$LOCALAPPDATA\Programs\Kuickey"
!define RUN_KEY "Software\Microsoft\Windows\CurrentVersion\Run"

VIProductVersion "${FILE_VERSION}"
VIAddVersionKey "ProductName" "Shortcnt"
VIAddVersionKey "ProductVersion" "${APP_VERSION}"
VIAddVersionKey "FileDescription" "Shortcnt Setup"
VIAddVersionKey "FileVersion" "${APP_VERSION}"
VIAddVersionKey "LegalCopyright" "Shortcnt contributors"

!define MUI_ICON "..\assets\shortcnt-light.ico"
!define MUI_UNICON "..\assets\shortcnt-light.ico"
!define MUI_WELCOMEFINISHPAGE_BITMAP "..\assets\setup-welcome.bmp"
!define MUI_HEADERIMAGE
!define MUI_HEADERIMAGE_BITMAP "..\assets\setup-header.bmp"
!define MUI_HEADERIMAGE_UNBITMAP "..\assets\setup-header.bmp"
!define MUI_HEADERIMAGE_RIGHT
!define MUI_LANGDLL_WINDOWTITLE "$(InstallerCaption)"
!define MUI_LANGDLL_INFO "Selecciona un idioma / Choose a language"
!define MUI_LANGDLL_REGISTRY_ROOT HKCU
!define MUI_LANGDLL_REGISTRY_KEY "${UNINSTALL_KEY}"
!define MUI_LANGDLL_REGISTRY_VALUENAME "InstallerLanguage"
!define MUI_LANGDLL_ALWAYSSHOW
!insertmacro MUI_RESERVEFILE_LANGDLL
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\shortcnt.exe"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Spanish"

LangString InstallerCaption ${LANG_ENGLISH} "Shortcnt installer"
LangString InstallerCaption ${LANG_SPANISH} "Instalador Shortcnt"
LangString Unsupported ${LANG_ENGLISH} "Shortcnt requires Windows 11 x64."
LangString Unsupported ${LANG_SPANISH} "Shortcnt requiere Windows 11 x64."
LangString CloseApp ${LANG_ENGLISH} "Right-click the Shortcnt icon in the system tray, choose Quit and try again."
LangString CloseApp ${LANG_SPANISH} "Junto al reloj, haz clic derecho en el icono de Shortcnt, elige «Salir» y vuelve a intentarlo."
LangString CloseLegacy ${LANG_ENGLISH} "Quit Kuickey from the system tray before upgrading to Shortcnt."
LangString CloseLegacy ${LANG_SPANISH} "Cierra Kuickey desde la bandeja del sistema antes de actualizar a Shortcnt."
LangString SetupFailed ${LANG_ENGLISH} "Windows could not finish installing Shortcnt."
LangString SetupFailed ${LANG_SPANISH} "Windows no pudo completar la instalación de Shortcnt."
LangString ReplaceFailed ${LANG_ENGLISH} "Installation failed. See %LOCALAPPDATA%\Shortcnt\update.log."
LangString ReplaceFailed ${LANG_SPANISH} "No se pudo instalar. Consulta %LOCALAPPDATA%\Shortcnt\update.log."
LangString FileBusy ${LANG_ENGLISH} "Windows still has a file in use. See update.log and try again."
LangString FileBusy ${LANG_SPANISH} "Windows mantiene un archivo en uso. Consulta update.log y vuelve a intentarlo."
LangString NoAccess ${LANG_ENGLISH} "Windows denied access to the folder or a file. See update.log."
LangString NoAccess ${LANG_SPANISH} "Windows denegó el acceso a la carpeta o a un archivo. Consulta update.log."
LangString InvalidPackage ${LANG_ENGLISH} "Verification failed. Download a new installer from GitHub."
LangString InvalidPackage ${LANG_SPANISH} "El archivo no pasó la verificación. Descarga otro instalador desde GitHub."
LangString RestoreFailed ${LANG_ENGLISH} "Could not restore all files. The backup was kept. See update.log."
LangString RestoreFailed ${LANG_SPANISH} "No se pudo restaurar todo. Se conservó el respaldo. Consulta update.log."
LangString VersionBlocked ${LANG_ENGLISH} "The installed version is newer or could not be verified. Shortcnt was not changed."
LangString VersionBlocked ${LANG_SPANISH} "La versión instalada es más reciente o no se pudo verificar. Shortcnt sigue sin cambios."

; Ignore stale registrations and portable copies. A missing version on an
; existing installation must not be confused with a first install.
Function ReadInstalled
    StrCpy $3 ""
    ReadRegStr $4 HKCU "${UNINSTALL_KEY}" "InstallLocation"
    ${If} $4 == $INSTDIR
    ${AndIf} ${FileExists} "$INSTDIR\shortcnt.exe"
        ReadRegStr $3 HKCU "${UNINSTALL_KEY}" "DisplayVersion"
        ${If} $3 == ""
            StrCpy $3 "?"
        ${EndIf}
    ${EndIf}
FunctionEnd

!macro Record step
    StrCpy $0 "log"
    StrCpy $1 "${step}"
    StrCpy $2 "-1"
    ocaso::Page /NOUNLOAD
!macroend

Function ReleaseLauncher
    ${If} $LauncherGuard != ""
        StrCpy $0 $LauncherGuard
        System::Call 'kernel32::CloseHandle(p r0)'
        StrCpy $LauncherGuard ""
    ${EndIf}
FunctionEnd

Function .onInit
    ${IfNot} ${AtLeastWin11}
    ${OrIfNot} ${IsNativeAMD64}
        MessageBox MB_ICONSTOP|MB_OK "$(Unsupported)" /SD IDOK
        Abort
    ${EndIf}
    SetRegView 64
    StrCpy $SetupError "$(SetupFailed)"
    ${If} ${Silent}
        ${GetParameters} $R0
        ${GetOptions} $R0 "/SHORTCNT-PID=" $UpdatePID
        ${If} $UpdatePID != ""
            StrCpy $0 "wait"
            StrCpy $1 "$UpdatePID"
            ocaso::Page /NOUNLOAD
            ${If} $0 != "1"
                SetErrorLevel 2
                Quit
            ${EndIf}
            ${GetOptions} $R0 "/SHORTCNT-RESTART=" $AutoRestart
        ${EndIf}
    ${EndIf}
    ${Unless} ${Silent}
        Call ReadInstalled
        ReadRegStr $2 HKCU "${UNINSTALL_KEY}" "InstallerLanguage"
        ${If} $2 != ${LANG_SPANISH}
        ${AndIf} $2 != ${LANG_ENGLISH}
            StrCpy $2 $LANGUAGE
        ${EndIf}
        StrCpy $0 "start"
        StrCpy $1 "${APP_VERSION}"
        ocaso::Page /NOUNLOAD
        ; Release the plug-in once its message loop has stopped, including on cancel.
        ${If} $0 == "0"
        ${OrIf} $0 == "-1"
            ocaso::Page
        ${EndIf}
        ${If} $0 == "0"
            SetErrorLevel 1
            Quit
        ${ElseIf} $0 == ${LANG_SPANISH}
        ${OrIf} $0 == ${LANG_ENGLISH}
            StrCpy $LANGUAGE $0
            StrCpy $OcasoActive "1"
            StrCpy $SetupError "$(SetupFailed)"
            ; Ocaso owns the visible window while NSIS runs its normal section.
            SetSilent silent
        ${Else}
            ; Retain the standard wizard if the custom window cannot start.
            !insertmacro MUI_LANGDLL_DISPLAY
        ${EndIf}
    ${EndUnless}
FunctionEnd

!macro Progress percent
    ${If} $OcasoActive == "1"
        StrCpy $0 "step"
        StrCpy $1 "${percent}"
        ocaso::Page /NOUNLOAD
    ${EndIf}
!macroend

Function Rollback
    ${If} $Deployed == "1"
        StrCpy $0 "rollback"
        StrCpy $1 "$INSTDIR"
        ocaso::Page /NOUNLOAD
        ${If} $0 == "5"
            StrCpy $SetupError "$(RestoreFailed)"
            StrCpy $AutoRestart ""
        ${EndIf}
        ${If} $PreviousVersion != ""
            WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "$PreviousVersion"
            ${If} $PreviousLanguage != ""
                WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallerLanguage" "$PreviousLanguage"
            ${EndIf}
        ${Else}
            Delete "$SMPROGRAMS\Shortcnt.lnk"
            DeleteRegKey HKCU "${UNINSTALL_KEY}"
        ${EndIf}
    ${EndIf}
FunctionEnd

Function .onInstSuccess
    ${If} $AutoRestart == "1"
        Call ReleaseLauncher
        ClearErrors
        Exec '"$INSTDIR\shortcnt.exe"'
        ${If} ${Errors}
            !insertmacro Record "relaunch-failed"
            Call Rollback
            ${If} $AutoRestart == "1"
                Exec '"$INSTDIR\shortcnt.exe" --update-failed'
            ${EndIf}
            SetErrorLevel 2
            Return
        ${EndIf}
    ${EndIf}
    StrCpy $0 "commit"
    StrCpy $1 "$INSTDIR"
    ocaso::Page /NOUNLOAD
    Call ReleaseLauncher
    ${If} $OcasoActive == "1"
        StrCpy $0 "finish"
        StrCpy $1 ""
        StrCpy $2 $LANGUAGE
        ocaso::Page
        ${If} $2 != $LANGUAGE
            WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallerLanguage" "$2"
        ${EndIf}
        ${If} $0 == "1"
            Exec '"$INSTDIR\shortcnt.exe"'
        ${EndIf}
    ${EndIf}
FunctionEnd

Function .onInstFailed
    ${If} $Deployed == "1"
        !insertmacro Record "registration-failed"
        Call Rollback
    ${EndIf}
    Call ReleaseLauncher
    ${If} $AutoRestart == "1"
    ${AndIf} ${FileExists} "$INSTDIR\shortcnt.exe"
        Exec '"$INSTDIR\shortcnt.exe" --update-failed'
    ${EndIf}
    ${If} $OcasoActive == "1"
        StrCpy $0 "finish"
        StrCpy $1 $SetupError
        ocaso::Page
    ${EndIf}
FunctionEnd

Function un.onInit
    SetRegView 64
    !insertmacro MUI_UNGETLANGUAGE
FunctionEnd

; Match the per-session mutex held by src/windows/native.rs.
!macro CheckClosed app warning
    System::Call 'kernel32::OpenMutexW(i 0x100000, i 0, w "Local\${app}.Launcher") p.r0'
    ${If} $0 != 0
        System::Call 'kernel32::CloseHandle(p r0)'
        StrCpy $SetupError "$(${warning})"
        MessageBox MB_ICONSTOP|MB_OK "$(${warning})" /SD IDOK
        Abort
    ${EndIf}
!macroend

Section "Shortcnt"
    ; Repeat the check immediately before writing, including /S and the
    ; standard wizard. Another setup may have finished while the UI was open.
    !insertmacro CheckClosed Kuickey CloseLegacy
    ; Prevent launches throughout the swap, including with alpha.4.
    System::Call 'kernel32::CreateMutexW(p 0, i 0, w "Local\Shortcnt.Launcher") p.r0 ?e'
    Pop $1
    ${If} $0 == 0
    ${OrIf} $1 == 183
        StrCpy $SetupError "$(CloseApp)"
        !insertmacro Record "launcher-busy"
        MessageBox MB_ICONSTOP|MB_OK "$SetupError" /SD IDOK
        Abort
    ${EndIf}
    StrCpy $LauncherGuard $0
    Call ReadInstalled
    ${If} $3 != ""
        StrCpy $0 "check"
        StrCpy $1 "${APP_VERSION}"
        ${If} $OcasoActive == "1"
            ocaso::Page /NOUNLOAD
        ${Else}
            ocaso::Page
        ${EndIf}
        ${If} $0 != "1"
            StrCpy $SetupError "$(VersionBlocked)"
            MessageBox MB_ICONSTOP|MB_OK "$(VersionBlocked)" /SD IDOK
            Abort
        ${EndIf}
    ${EndIf}
    Call ReadInstalled
    StrCpy $PreviousVersion "$3"
    ReadRegStr $PreviousLanguage HKCU "${UNINSTALL_KEY}" "InstallerLanguage"
    !insertmacro Progress 10
    ; Extract independently of the live directory and of DOS short names.
    !insertmacro Record "extract-${APP_VERSION}"
    ClearErrors
    InitPluginsDir
    SetOutPath "$PLUGINSDIR\bundle"
    File "/oname=shortcnt.exe" "${APP_BINARY}"
    File "..\LICENSE"
    File "..\assets\fonts\Geist-OFL.txt"
    SetOutPath "$PLUGINSDIR\bundle\papirus"
    File "..\assets\papirus\*"
    SetOutPath "$PLUGINSDIR\bundle"
    WriteUninstaller "$PLUGINSDIR\bundle\Uninstall.exe"
    ${If} ${Errors}
        !insertmacro Record "extraction-failed"
        StrCpy $SetupError "$(ReplaceFailed)"
        Abort
    ${EndIf}
    !insertmacro Progress 65
    StrCpy $0 "install"
    StrCpy $1 "$PLUGINSDIR\bundle"
    StrCpy $2 "$INSTDIR"
    StrCpy $3 "${APP_SHA256}"
    ocaso::Page /NOUNLOAD
    ${If} $0 != "1"
        StrCpy $SetupError "$(ReplaceFailed)"
        ${If} $0 == "2"
            StrCpy $SetupError "$(FileBusy)"
        ${ElseIf} $0 == "3"
            StrCpy $SetupError "$(NoAccess)"
        ${ElseIf} $0 == "4"
            StrCpy $SetupError "$(InvalidPackage)"
        ${ElseIf} $0 == "5"
            StrCpy $SetupError "$(RestoreFailed)"
            StrCpy $AutoRestart ""
        ${EndIf}
        MessageBox MB_ICONSTOP|MB_OK "$SetupError" /SD IDOK
        Abort
    ${EndIf}
    StrCpy $Deployed "1"
    !insertmacro Progress 80
    ClearErrors
    SetOutPath "$INSTDIR"
    CreateShortcut "$SMPROGRAMS\Shortcnt.lnk" "$INSTDIR\shortcnt.exe"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "Shortcnt"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${APP_VERSION}"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\shortcnt.exe"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
    ${If} $OcasoActive == "1"
        WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallerLanguage" "$LANGUAGE"
    ${EndIf}
    WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
    WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
    ${If} ${Errors}
        MessageBox MB_ICONSTOP|MB_OK "$(SetupFailed)" /SD IDOK
        Abort
    ${EndIf}
    ; Read back the same location and version the next update will see.
    Call ReadInstalled
    ${If} $3 != "${APP_VERSION}"
        MessageBox MB_ICONSTOP|MB_OK "$(SetupFailed)" /SD IDOK
        Abort
    ${EndIf}

    !insertmacro Progress 95
    ; Only replace a registered, default installation. Keep portable copies and user data.
    ReadRegStr $0 HKCU "${LEGACY_KEY}" "InstallLocation"
    ReadRegStr $1 HKCU "${LEGACY_KEY}" "UninstallString"
    ${If} $0 == "${LEGACY_DIR}"
    ${AndIf} $1 == '"${LEGACY_DIR}\Uninstall.exe"'
    ${AndIf} $INSTDIR != "${LEGACY_DIR}"
        ReadRegStr $0 HKCU "${RUN_KEY}" "Kuickey"
        ${If} $0 == '"${LEGACY_DIR}\kuickey.exe" --background'
            ReadRegStr $1 HKCU "${RUN_KEY}" "Shortcnt"
            ${If} $1 == ""
                ClearErrors
                WriteRegStr HKCU "${RUN_KEY}" "Shortcnt" '"$INSTDIR\shortcnt.exe" --background'
                ${If} ${Errors}
                    MessageBox MB_ICONSTOP|MB_OK "$(SetupFailed)" /SD IDOK
                    Abort
                ${EndIf}
            ${EndIf}
            DeleteRegValue HKCU "${RUN_KEY}" "Kuickey"
        ${EndIf}
        ClearErrors
        Delete "${LEGACY_DIR}\kuickey.exe"
        ${If} ${Errors}
            StrCpy $SetupError "$(CloseLegacy)"
            MessageBox MB_ICONSTOP|MB_OK "$(CloseLegacy)" /SD IDOK
            Abort
        ${EndIf}
        Delete "$SMPROGRAMS\Kuickey.lnk"
        Delete "${LEGACY_DIR}\LICENSE"
        Delete "${LEGACY_DIR}\Uninstall.exe"
        RMDir "${LEGACY_DIR}"
        DeleteRegKey HKCU "${LEGACY_KEY}"
    ${EndIf}
SectionEnd

Section "Uninstall"
    !insertmacro CheckClosed Shortcnt CloseApp
    ClearErrors
    Delete "$INSTDIR\shortcnt.exe"
    ${If} ${Errors}
        MessageBox MB_ICONSTOP|MB_OK "$(CloseApp)" /SD IDOK
        Abort
    ${EndIf}
    ; A portable copy may own the login entry. Leave it and user settings alone.
    ReadRegStr $0 HKCU "${RUN_KEY}" "Shortcnt"
    ${If} $0 == '"$INSTDIR\shortcnt.exe" --background'
        DeleteRegValue HKCU "${RUN_KEY}" "Shortcnt"
    ${EndIf}
    Delete "$SMPROGRAMS\Shortcnt.lnk"
    DeleteRegKey HKCU "${UNINSTALL_KEY}"
    !include "${PAPIRUS_UNINSTALL}"
    RMDir "$INSTDIR\papirus"
    Delete "$INSTDIR\LICENSE"
    Delete "$INSTDIR\Geist-OFL.txt"
    Delete "$INSTDIR\Uninstall.exe"
    RMDir "$INSTDIR"
SectionEnd
