; NSIS Modern UI 2 Installer & Uninstaller for gtasa (Windows x64 / ARM64)
; Built directly via makensis (Unicode) on Linux or Windows.

Unicode true

!include "MUI2.nsh"
!include "x64.nsh"
!include "LogicLib.nsh"

!ifndef TARGET_ARCH
  !define TARGET_ARCH "x64"
!endif
!ifndef APP_VERSION
  !define APP_VERSION "0.1.0"
!endif
!ifndef PRODUCT_NUMERIC_VERSION
  !define PRODUCT_NUMERIC_VERSION "${APP_VERSION}.0"
!endif
!ifndef DIST_BIN_DIR
  !define DIST_BIN_DIR "../../../dist/windows-${TARGET_ARCH}"
!endif
!ifndef OUT_FILE
  !define OUT_FILE "../../../dist/gtasa-setup-windows-${TARGET_ARCH}.exe"
!endif
!ifndef LICENSE_FILE
  !define LICENSE_FILE "../../../LICENSE.txt"
!endif

!define APP_NAME "gtasa"
!define APP_DISPLAY_NAME "GTA San Andreas Subtitle Editor (gtasa)"
!define APP_PUBLISHER "akuanonymtau"
!define APP_URL "https://github.com/akuanonymtau/gtasa"
!define UNINST_REG_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_NAME}"
!define GXT_PROGID "gtasa.gxt"

Name "${APP_DISPLAY_NAME}"
OutFile "${OUT_FILE}"
InstallDir "$LOCALAPPDATA\Programs\${APP_NAME}"
InstallDirRegKey HKCU "${UNINST_REG_KEY}" "InstallLocation"
RequestExecutionLevel user
ShowInstDetails show
ShowUninstDetails show
SetCompressor zlib

VIProductVersion "${PRODUCT_NUMERIC_VERSION}"
VIAddVersionKey "ProductName" "${APP_NAME}"
VIAddVersionKey "CompanyName" "${APP_PUBLISHER}"
VIAddVersionKey "FileDescription" "${APP_DISPLAY_NAME} Setup (${TARGET_ARCH})"
VIAddVersionKey "FileVersion" "${PRODUCT_NUMERIC_VERSION}"
VIAddVersionKey "ProductVersion" "${APP_VERSION}"
VIAddVersionKey "LegalCopyright" "MIT License - ${APP_PUBLISHER}"

!define MUI_ICON "gtasa.ico"
!define MUI_UNICON "gtasa.ico"
!define MUI_HEADERIMAGE
!define MUI_HEADERIMAGE_BITMAP "header.bmp"
!define MUI_HEADERIMAGE_UNBITMAP "header.bmp"
!define MUI_HEADERIMAGE_RIGHT
!define MUI_WELCOMEFINISHPAGE_BITMAP "wizard.bmp"
!define MUI_UNWELCOMEFINISHPAGE_BITMAP "wizard.bmp"
!define MUI_ABORTWARNING

!define MUI_FINISHPAGE_RUN "$INSTDIR\gtasa-editor.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Launch ${APP_DISPLAY_NAME}"
!define MUI_FINISHPAGE_SHOWREADME "$INSTDIR\README-WINDOWS.txt"
!define MUI_FINISHPAGE_SHOWREADME_TEXT "View README"

; Installer Pages
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "${LICENSE_FILE}"
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

; Uninstaller Pages
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_UNPAGE_FINISH

!insertmacro MUI_LANGUAGE "English"

Function .onInit
  !if "${TARGET_ARCH}" == "arm64"
    ${IfNot} ${IsNativeARM64}
      MessageBox MB_OK|MB_ICONSTOP "This installer is built for 64-bit ARM64 Windows."
      Abort
    ${EndIf}
  !else
    ${IfNot} ${IsNativeAMD64}
      MessageBox MB_OK|MB_ICONSTOP "This installer is built for 64-bit (x64) Windows."
      Abort
    ${EndIf}
  !endif
FunctionEnd

Section "GTA SA Subtitle Editor (Required)" SecEditor
  SectionIn RO
  SetOutPath "$INSTDIR"

  File "${DIST_BIN_DIR}\gtasa-editor.exe"
  File "${DIST_BIN_DIR}\README-WINDOWS.txt"
  File "${LICENSE_FILE}"

  WriteUninstaller "$INSTDIR\uninstall.exe"

  ; Start Menu Shortcuts
  CreateDirectory "$SMPROGRAMS\${APP_NAME}"
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\GTA SA Subtitle Editor.lnk" "$INSTDIR\gtasa-editor.exe" "" "$INSTDIR\gtasa-editor.exe" 0
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\Uninstall ${APP_NAME}.lnk" "$INSTDIR\uninstall.exe" "" "$INSTDIR\uninstall.exe" 0

  ; Add/Remove Programs Registration (Per-User HKCU)
  WriteRegStr HKCU "${UNINST_REG_KEY}" "DisplayName" "${APP_DISPLAY_NAME}"
  WriteRegStr HKCU "${UNINST_REG_KEY}" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKCU "${UNINST_REG_KEY}" "Publisher" "${APP_PUBLISHER}"
  WriteRegStr HKCU "${UNINST_REG_KEY}" "URLInfoAbout" "${APP_URL}"
  WriteRegStr HKCU "${UNINST_REG_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINST_REG_KEY}" "DisplayIcon" "$INSTDIR\gtasa-editor.exe,0"
  WriteRegStr HKCU "${UNINST_REG_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINST_REG_KEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINST_REG_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINST_REG_KEY}" "NoRepair" 1
  WriteRegDWORD HKCU "${UNINST_REG_KEY}" "EstimatedSize" 28500
SectionEnd

Section "CLI & AI MCP Server (gtasa-cli, gtasa-mcp)" SecCliMcp
  SetOutPath "$INSTDIR"
  File "${DIST_BIN_DIR}\gtasa-cli.exe"
  File "${DIST_BIN_DIR}\gtasa-mcp.exe"
SectionEnd

Section "Add install folder to User PATH" SecPath
  ; Safely append $INSTDIR via PowerShell so PATH >1024 chars is never truncated.
  nsExec::ExecToLog 'powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command "$$d = \"$INSTDIR\".TrimEnd(\"\\\"); $$cur = [Environment]::GetEnvironmentVariable(\"Path\", \"User\"); $$parts = @(); if ($$cur) { $$parts = $$cur -split \";\" | Where-Object { $$_ -and ($$_.TrimEnd(\"\\\") -ine $$d) } }; $$parts += $$d; [Environment]::SetEnvironmentVariable(\"Path\", ($$parts -join \";\"), \"User\")"'
SectionEnd

Section "Associate .gxt files with gtasa-editor" SecAssoc
  WriteRegStr HKCU "Software\Classes\.gxt" "" "${GXT_PROGID}"
  WriteRegStr HKCU "Software\Classes\${GXT_PROGID}" "" "GTA San Andreas GXT Subtitle File"
  WriteRegStr HKCU "Software\Classes\${GXT_PROGID}\DefaultIcon" "" "$INSTDIR\gtasa-editor.exe,0"
  WriteRegStr HKCU "Software\Classes\${GXT_PROGID}\shell\open\command" "" '"$INSTDIR\gtasa-editor.exe" "%1"'
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd

Section "Desktop Shortcut" SecDesktop
  CreateShortCut "$DESKTOP\GTA SA Subtitle Editor.lnk" "$INSTDIR\gtasa-editor.exe" "" "$INSTDIR\gtasa-editor.exe" 0
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecEditor} "Installs the native gtasa-editor.exe desktop application and uninstaller."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecCliMcp} "Installs gtasa-cli.exe (headless CLI / JSON-RPC bridge) and gtasa-mcp.exe (MCP server for AI agents)."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecPath} "Adds the install directory to your User PATH so gtasa-cli and gtasa-mcp can run from any terminal."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecAssoc} "Opens .gxt files directly in gtasa-editor.exe when double-clicked in Windows Explorer."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecDesktop} "Creates a Desktop shortcut for GTA SA Subtitle Editor."
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Section "Uninstall"
  ; Remove $INSTDIR safely from User PATH without 1024-char truncation.
  nsExec::ExecToLog 'powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command "$$d = \"$INSTDIR\".TrimEnd(\"\\\"); $$cur = [Environment]::GetEnvironmentVariable(\"Path\", \"User\"); if ($$cur) { $$parts = $$cur -split \";\" | Where-Object { $$_ -and ($$_.TrimEnd(\"\\\") -ine $$d) }; [Environment]::SetEnvironmentVariable(\"Path\", ($$parts -join \";\"), \"User\") }"'

  ; Remove .gxt file association only if owned by gtasa
  ReadRegStr $0 HKCU "Software\Classes\.gxt" ""
  ${If} $0 == "${GXT_PROGID}"
    DeleteRegKey HKCU "Software\Classes\.gxt"
  ${EndIf}
  DeleteRegKey HKCU "Software\Classes\${GXT_PROGID}"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'

  ; Remove Shortcuts
  Delete "$DESKTOP\GTA SA Subtitle Editor.lnk"
  Delete "$SMPROGRAMS\${APP_NAME}\GTA SA Subtitle Editor.lnk"
  Delete "$SMPROGRAMS\${APP_NAME}\Uninstall ${APP_NAME}.lnk"
  RMDir "$SMPROGRAMS\${APP_NAME}"

  ; Remove Installed Files
  Delete "$INSTDIR\gtasa-editor.exe"
  Delete "$INSTDIR\gtasa-cli.exe"
  Delete "$INSTDIR\gtasa-mcp.exe"
  Delete "$INSTDIR\README-WINDOWS.txt"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"

  ; Remove Add/Remove Programs Entry
  DeleteRegKey HKCU "${UNINST_REG_KEY}"
SectionEnd
