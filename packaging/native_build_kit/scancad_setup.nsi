; scanCAD by Nexvora — Windows x64 NSIS Installer Template
; Build locally or via CI after MSVC release build:
;   makensis /DVERSION=0.1.0-alpha.0 /DOUT_DIR=..\..\dist packaging\windows\scancad_setup.nsi.template
; Preserves user project folders and settings on uninstall.
; Legal copyright holder remains <LEGAL_COPYRIGHT_HOLDER_PENDING_CONFIRMATION> until confirmed.

!ifndef VERSION
  !define VERSION "0.1.0-alpha.0"
!endif
!ifndef OUT_DIR
  !define OUT_DIR "..\..\dist"
!endif
!ifndef TARGET_DIR
  !define TARGET_DIR "..\..\target\release"
!endif

!define APP_NAME "scanCAD"
!define PUBLISHER "Nexvora"
!define DISPLAY_LOCKUP "scanCAD by Nexvora"
!define UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Nexvora.scanCAD"

Name "${DISPLAY_LOCKUP} ${VERSION}"
OutFile "${OUT_DIR}\scanCAD-${VERSION}-x64-setup.exe"
InstallDir "$PROGRAMFILES64\Nexvora\scanCAD"
InstallDirRegKey HKLM "${UNINST_KEY}" "InstallLocation"
RequestExecutionLevel admin
Unicode True

Page directory
Page instfiles
UninstPage uninstConfirm
UninstPage instfiles

Section "scanCAD Desktop & CLI"
  SetOutPath "$INSTDIR"
  File "${TARGET_DIR}\scancad-desktop.exe"
  File "${TARGET_DIR}\scancad.exe"
  File "..\..\LICENSE"
  File "..\..\NOTICE"
  File "..\..\AUTHORS"
  File "..\..\TRADEMARKS.md"
  File "..\..\THIRD_PARTY_NOTICES.md"
  File "..\..\INSTALL.md"
  File "..\..\README.md"
  File "..\..\BRANDING.md"
  SetOutPath "$INSTDIR\qa"
  File "..\..\qa\manual\OPTITEX_PDS25_WORKSHEET.md"
  SetOutPath "$INSTDIR"
  CreateDirectory "$SMPROGRAMS\Nexvora"
  CreateShortcut "$SMPROGRAMS\Nexvora\scanCAD.lnk" "$INSTDIR\scancad-desktop.exe"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  ; Standard Add/Remove Programs registration
  WriteRegStr HKLM "${UNINST_KEY}" "DisplayName" "${DISPLAY_LOCKUP}"
  WriteRegStr HKLM "${UNINST_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKLM "${UNINST_KEY}" "Publisher" "${PUBLISHER}"
  WriteRegStr HKLM "${UNINST_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKLM "${UNINST_KEY}" "UninstallString" "$\"$INSTDIR\uninstall.exe$\""
  WriteRegDWORD HKLM "${UNINST_KEY}" "NoModify" 1
  WriteRegDWORD HKLM "${UNINST_KEY}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  ; Never delete user project directories, backups, or %APPDATA% settings!
  Delete "$SMPROGRAMS\Nexvora\scanCAD.lnk"
  RMDir "$SMPROGRAMS\Nexvora"
  Delete "$INSTDIR\scancad-desktop.exe"
  Delete "$INSTDIR\scancad.exe"
  Delete "$INSTDIR\qa\OPTITEX_PDS25_WORKSHEET.md"
  RMDir "$INSTDIR\qa"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\NOTICE"
  Delete "$INSTDIR\AUTHORS"
  Delete "$INSTDIR\TRADEMARKS.md"
  Delete "$INSTDIR\THIRD_PARTY_NOTICES.md"
  Delete "$INSTDIR\INSTALL.md"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\BRANDING.md"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKLM "${UNINST_KEY}"
SectionEnd
