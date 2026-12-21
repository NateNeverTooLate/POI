; POI per-user Windows installer (NSIS 3.x / MUI2)
; Built by scripts\build-release.ps1 with:
;   /DVERSION=x.y.z /DPAYLOAD=<staged-poi-win64-dir> /DICON=<icon.ico> /DOUTFILE=<POI-Setup.exe>
;
; Installs into %LOCALAPPDATA%\POI (no admin / UAC required) so POI's
; built-in self-updater can update poi-launcher.exe and poi.exe in place.

Unicode True

!include "MUI2.nsh"
!include "LogicLib.nsh"

!ifndef VERSION
  !error "VERSION must be defined (/DVERSION=x.y.z)"
!endif
!ifndef PAYLOAD
  !error "PAYLOAD must be defined (/DPAYLOAD=path)"
!endif
!ifndef ICON
  !error "ICON must be defined (/DICON=path)"
!endif
!ifndef OUTFILE
  !error "OUTFILE must be defined (/DOUTFILE=path)"
!endif

!define APP_NAME "POI"
!define PUBLISHER "Nate (NateNeverTooLate)"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_NAME}"
!define APP_KEY "Software\${APP_NAME}"

; Version resource shown in file properties and installer prompts. (Windows only
; shows a verified publisher once the installer is code-signed.)
!searchparse /noerrors "${VERSION}" "" VER_A "." VER_B "." VER_C
!ifdef VER_C
  !searchparse /noerrors "${VER_C}" "" VER_P "-"
  !ifndef VER_P
    !define VER_P "${VER_C}"
  !endif
  VIProductVersion "${VER_A}.${VER_B}.${VER_P}.0"
  VIAddVersionKey "FileVersion" "${VERSION}"
  VIAddVersionKey "ProductVersion" "${VERSION}"
!endif
VIAddVersionKey "ProductName" "${APP_NAME}"
VIAddVersionKey "CompanyName" "${PUBLISHER}"
VIAddVersionKey "FileDescription" "${APP_NAME} (Porting Over Interpreter) Setup"
VIAddVersionKey "LegalCopyright" "GPL-3.0-or-later. Copyright Nate and contributors"

Name "${APP_NAME} ${VERSION}"
OutFile "${OUTFILE}"
InstallDir "$LOCALAPPDATA\${APP_NAME}"
InstallDirRegKey HKCU "${APP_KEY}" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma
ShowInstDetails show
ShowUnInstDetails show

; Modern UI configuration
!define MUI_ABORTWARNING
!define MUI_ICON "${ICON}"
!define MUI_UNICON "${ICON}"
!define MUI_WELCOMEPAGE_TITLE "Install ${APP_NAME} ${VERSION}"
!define MUI_WELCOMEPAGE_TEXT "This wizard installs ${APP_NAME} and its launcher into your user folder (no administrator rights needed).$\r$\n$\r$\nAfter installation, launch ${APP_NAME} from your Desktop or Start Menu shortcut to set up your files and start playing."
!define MUI_FINISHPAGE_RUN "$INSTDIR\poi-launcher.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Launch ${APP_NAME}"
!define MUI_FINISHPAGE_NOAUTOCLOSE

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_UNPAGE_FINISH

!insertmacro MUI_LANGUAGE "English"

; ---- Existing install detection -------------------------------------------------
; When POI is already installed (found through its registry entries, or by its
; program files in the default folder), tell the user, install over the same folder
; and keep their settings, runtimes, mods and saves: setup only replaces program files.
Var ExistingVersion
Var ExistingDir

Function .onInit
  ReadRegStr $ExistingDir HKCU "${UNINSTALL_KEY}" "InstallLocation"
  ${If} $ExistingDir == ""
    ReadRegStr $ExistingDir HKCU "${APP_KEY}" "InstallDir"
  ${EndIf}
  ReadRegStr $ExistingVersion HKCU "${UNINSTALL_KEY}" "DisplayVersion"

  ; Early preview installs may have no registry entries: look for the files.
  ${If} $ExistingDir == ""
    ${If} ${FileExists} "$LOCALAPPDATA\${APP_NAME}\poi-launcher.exe"
    ${OrIf} ${FileExists} "$LOCALAPPDATA\${APP_NAME}\vodka-launcher.exe"
      StrCpy $ExistingDir "$LOCALAPPDATA\${APP_NAME}"
    ${EndIf}
  ${EndIf}

  ${If} $ExistingDir == ""
    Return
  ${EndIf}

  ${If} $ExistingVersion == ""
    StrCpy $ExistingVersion "an earlier version"
  ${Else}
    StrCpy $ExistingVersion "version $ExistingVersion"
  ${EndIf}

  MessageBox MB_OKCANCEL|MB_ICONINFORMATION \
    "${APP_NAME} is already installed ($ExistingVersion) in:$\r$\n$ExistingDir$\r$\n$\r$\nSetup will replace it with ${APP_NAME} ${VERSION}. Your settings, downloaded runtimes, mods and saves are kept.$\r$\n$\r$\nContinue?" \
    /SD IDOK IDOK replace_ok
  Abort
replace_ok:
  StrCpy $INSTDIR $ExistingDir

  ; A running copy locks its program files. Ask the user to close it, then retry.
check_running:
  ClearErrors
  ${If} ${FileExists} "$INSTDIR\poi.exe"
    FileOpen $0 "$INSTDIR\poi.exe" a
    ${IfNot} ${Errors}
      FileClose $0
    ${EndIf}
  ${EndIf}
  ${IfNot} ${Errors}
  ${AndIf} ${FileExists} "$INSTDIR\poi-launcher.exe"
    ClearErrors
    FileOpen $0 "$INSTDIR\poi-launcher.exe" a
    ${IfNot} ${Errors}
      FileClose $0
    ${EndIf}
  ${EndIf}
  ${If} ${Errors}
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION \
      "${APP_NAME} (or the game) is still running.$\r$\nClose it, then choose Retry to continue the update." \
      /SD IDCANCEL IDRETRY check_running
    Abort
  ${EndIf}
FunctionEnd

Section "Install" SecInstall
  SetOutPath "$INSTDIR"
  ; Remove program files from earlier preview installs that used the old names.
  Delete "$INSTDIR\vodka.exe"
  Delete "$INSTDIR\vodka-launcher.exe"

  ; Copy only the release payload; never delete user-downloaded runtimes
  ; (dlss, fsr, streamline, D3D12, xess, mfg, mods, bindings.ini) on upgrade.
  File /r "${PAYLOAD}\*.*"

  ; Save install dir for future upgrades
  WriteRegStr HKCU "${APP_KEY}" "InstallDir" "$INSTDIR"

  ; Write uninstaller and HKCU Add/Remove Programs metadata
  WriteUninstaller "$INSTDIR\Uninstall.exe"

  ; Size of the files this installer ships, in KB. Measuring $INSTDIR instead
  ; would walk every runtime, mod and cache the user keeps there, which takes
  ; minutes on an upgrade and delays the shortcuts and registry entries below.
  SectionGetSize ${SecInstall} $0

  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${APP_NAME}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "${PUBLISHER}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\poi-launcher.exe,0"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${UNINSTALL_KEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "EstimatedSize" $0

  ; Start Menu and Desktop shortcuts (WorkingDirectory = $INSTDIR)
  CreateDirectory "$SMPROGRAMS\${APP_NAME}"
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk" "$INSTDIR\poi-launcher.exe" "" "$INSTDIR\poi-launcher.exe" 0
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\Uninstall ${APP_NAME}.lnk" "$INSTDIR\Uninstall.exe"
  CreateShortCut "$DESKTOP\${APP_NAME}.lnk" "$INSTDIR\poi-launcher.exe" "" "$INSTDIR\poi-launcher.exe" 0
SectionEnd

Section "Uninstall"
  ; Remove shortcuts
  Delete "$DESKTOP\${APP_NAME}.lnk"
  Delete "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk"
  Delete "$SMPROGRAMS\${APP_NAME}\Uninstall ${APP_NAME}.lnk"
  RMDir "$SMPROGRAMS\${APP_NAME}"

  ; Remove only files/folders installed by POI (preserve user files if any)
  !include "${UNINSTALL_FILES}"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR\shader-replace"
  RMDir "$INSTDIR\scripts"
  RMDir "$INSTDIR\linux"
  RMDir "$INSTDIR\licenses"
  RMDir "$INSTDIR"

  ; Clean registry entries
  DeleteRegKey HKCU "${UNINSTALL_KEY}"
  DeleteRegKey HKCU "${APP_KEY}"
SectionEnd
