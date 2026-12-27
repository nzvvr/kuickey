Unicode true
RequestExecutionLevel user
SetCompressor /SOLID lzma
AllowSkipFiles off

!include "MUI2.nsh"
!include "WinVer.nsh"
!include "x64.nsh"

Name "Shortcnt"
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
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\shortcnt.exe"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Spanish"

LangString Unsupported ${LANG_ENGLISH} "Shortcnt requires Windows 11 x64."
LangString Unsupported ${LANG_SPANISH} "Shortcnt requiere Windows 11 x64."
LangString CloseApp ${LANG_ENGLISH} "Quit Shortcnt from the system tray and try again."
LangString CloseApp ${LANG_SPANISH} "Cierra Shortcnt desde la bandeja del sistema y vuelve a intentarlo."
LangString CloseLegacy ${LANG_ENGLISH} "Quit Kuickey from the system tray before upgrading to Shortcnt."
LangString CloseLegacy ${LANG_SPANISH} "Cierra Kuickey desde la bandeja del sistema antes de actualizar a Shortcnt."
LangString SetupFailed ${LANG_ENGLISH} "Windows could not finish installing Shortcnt."
LangString SetupFailed ${LANG_SPANISH} "Windows no pudo completar la instalación de Shortcnt."

Function .onInit
    ${IfNot} ${AtLeastWin11}
    ${OrIfNot} ${IsNativeAMD64}
        MessageBox MB_ICONSTOP|MB_OK "$(Unsupported)" /SD IDOK
        Abort
    ${EndIf}
FunctionEnd

; Match the per-session mutex held by src/windows/native.rs.
!macro CheckClosed app warning
    System::Call 'kernel32::OpenMutexW(i 0x100000, i 0, w "Local\${app}.Launcher") p.r0'
    ${If} $0 != 0
        System::Call 'kernel32::CloseHandle(p r0)'
        MessageBox MB_ICONSTOP|MB_OK "$(${warning})" /SD IDOK
        Abort
    ${EndIf}
!macroend

Section "Shortcnt"
    !insertmacro CheckClosed Shortcnt CloseApp
    !insertmacro CheckClosed Kuickey CloseLegacy
    SetRegView 64
    SetOutPath "$INSTDIR"
    File "/oname=shortcnt.exe" "${APP_BINARY}"
    File "..\LICENSE"
    SetOutPath "$INSTDIR\papirus"
    File "..\assets\papirus\*"
    SetOutPath "$INSTDIR"
    ClearErrors
    WriteUninstaller "$INSTDIR\Uninstall.exe"
    CreateShortcut "$SMPROGRAMS\Shortcnt.lnk" "$INSTDIR\shortcnt.exe"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "Shortcnt"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${APP_VERSION}"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\shortcnt.exe"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
    WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
    WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
    ${If} ${Errors}
        MessageBox MB_ICONSTOP|MB_OK "$(SetupFailed)" /SD IDOK
        Abort
    ${EndIf}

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
    SetRegView 64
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
    Delete "$INSTDIR\Uninstall.exe"
    RMDir "$INSTDIR"
SectionEnd
