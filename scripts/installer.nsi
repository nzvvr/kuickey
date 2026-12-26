Unicode true
RequestExecutionLevel user
SetCompressor /SOLID lzma
AllowSkipFiles off

!include "MUI2.nsh"
!include "WinVer.nsh"
!include "x64.nsh"

Name "Kuickey"
OutFile "..\dist\kuickey-windows-x64-setup.exe"
InstallDir "$LOCALAPPDATA\Programs\Kuickey"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Kuickey"
!define RUN_KEY "Software\Microsoft\Windows\CurrentVersion\Run"

VIProductVersion "${FILE_VERSION}"
VIAddVersionKey "ProductName" "Kuickey"
VIAddVersionKey "ProductVersion" "${APP_VERSION}"
VIAddVersionKey "FileDescription" "Kuickey Setup"
VIAddVersionKey "FileVersion" "${APP_VERSION}"
VIAddVersionKey "LegalCopyright" "Kuickey contributors"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\kuickey.exe"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Spanish"

LangString Unsupported ${LANG_ENGLISH} "Kuickey requires Windows 11 x64."
LangString Unsupported ${LANG_SPANISH} "Kuickey requiere Windows 11 x64."
LangString CloseApp ${LANG_ENGLISH} "Quit Kuickey from the system tray and try again."
LangString CloseApp ${LANG_SPANISH} "Cierra Kuickey desde la bandeja del sistema y vuelve a intentarlo."
LangString SetupFailed ${LANG_ENGLISH} "Windows could not finish installing Kuickey."
LangString SetupFailed ${LANG_SPANISH} "Windows no pudo completar la instalación de Kuickey."

Function .onInit
    ${IfNot} ${AtLeastWin11}
    ${OrIfNot} ${IsNativeAMD64}
        MessageBox MB_ICONSTOP|MB_OK "$(Unsupported)" /SD IDOK
        Abort
    ${EndIf}
FunctionEnd

; Match the per-session mutex held by src/windows/native.rs.
!macro CheckClosed
    System::Call 'kernel32::OpenMutexW(i 0x100000, i 0, w "Local\Kuickey.Launcher") p.r0'
    ${If} $0 != 0
        System::Call 'kernel32::CloseHandle(p r0)'
        MessageBox MB_ICONSTOP|MB_OK "$(CloseApp)" /SD IDOK
        Abort
    ${EndIf}
!macroend

Section "Kuickey"
    !insertmacro CheckClosed
    SetRegView 64
    SetOutPath "$INSTDIR"
    File "/oname=kuickey.exe" "${APP_BINARY}"
    File "..\LICENSE"
    ClearErrors
    WriteUninstaller "$INSTDIR\Uninstall.exe"
    CreateShortcut "$SMPROGRAMS\Kuickey.lnk" "$INSTDIR\kuickey.exe"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "Kuickey"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${APP_VERSION}"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\kuickey.exe"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
    WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
    WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
    ${If} ${Errors}
        MessageBox MB_ICONSTOP|MB_OK "$(SetupFailed)" /SD IDOK
        Abort
    ${EndIf}
SectionEnd

Section "Uninstall"
    !insertmacro CheckClosed
    SetRegView 64
    ClearErrors
    Delete "$INSTDIR\kuickey.exe"
    ${If} ${Errors}
        MessageBox MB_ICONSTOP|MB_OK "$(CloseApp)" /SD IDOK
        Abort
    ${EndIf}
    ; A portable copy may own the login entry. Leave it and user settings alone.
    ReadRegStr $0 HKCU "${RUN_KEY}" "Kuickey"
    ${If} $0 == '"$INSTDIR\kuickey.exe" --background'
        DeleteRegValue HKCU "${RUN_KEY}" "Kuickey"
    ${EndIf}
    Delete "$SMPROGRAMS\Kuickey.lnk"
    DeleteRegKey HKCU "${UNINSTALL_KEY}"
    Delete "$INSTDIR\LICENSE"
    Delete "$INSTDIR\Uninstall.exe"
    RMDir "$INSTDIR"
SectionEnd
