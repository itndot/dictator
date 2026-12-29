; Per-user installer (no administrator rights). makensis -DVERSION=0.4.2-beta.7 -DVIVERSION=0.4.2.7 -DSTAGE=<dir with dictator.exe and models\> -DOUT=<setup.exe> dictator.nsi
Unicode true
!include "MUI2.nsh"
Name "Dictator"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\Dictator"
RequestExecutionLevel user
SetCompressor /SOLID lzma
VIProductVersion "${VIVERSION}"
VIAddVersionKey "ProductName" "Dictator"
VIAddVersionKey "FileDescription" "Dictator installer"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "CompanyName" "it&."
!define MUI_ICON "..\..\assets\dictator.ico"
!define MUI_UNICON "..\..\assets\dictator.ico"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\dictator.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Run Dictator"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Russian"

Section "Dictator"
  SetOutPath "$INSTDIR"
  File "${STAGE}\dictator.exe"
  File "${STAGE}\LICENSE"
  File "${STAGE}\NOTICE"
  SetOutPath "$INSTDIR\models"
  File "${STAGE}\models\*.*"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\Dictator.lnk" "$INSTDIR\dictator.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Dictator" "DisplayName" "Dictator"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Dictator" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Dictator" "Publisher" "it&."
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Dictator" "DisplayIcon" "$INSTDIR\dictator.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Dictator" "UninstallString" "$INSTDIR\Uninstall.exe"
SectionEnd

Section "Uninstall"
  Delete "$SMPROGRAMS\Dictator.lnk"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Dictator"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Dictator"
  RMDir /r "$INSTDIR"
SectionEnd
