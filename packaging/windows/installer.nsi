Unicode True
!include "MUI2.nsh"

!ifndef VERSION
  !define VERSION "0.1.2"
!endif

Name "FitBox"
Icon "..\..\assets\icons\fitbox.ico"
UninstallIcon "..\..\assets\icons\fitbox.ico"
OutFile "..\..\dist\FitBox-${VERSION}-windows-x86_64-setup.exe"
InstallDir "$LOCALAPPDATA\Programs\FitBox"
InstallDirRegKey HKCU "Software\FitBox" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma

!define MUI_ABORTWARNING
!define MUI_ICON "..\..\assets\icons\fitbox.ico"
!define MUI_UNICON "..\..\assets\icons\fitbox.ico"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Section "FitBox" SecMain
  SetOutPath "$INSTDIR"
  File "fitbox.exe"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  WriteRegStr HKCU "Software\FitBox" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\FitBox" "DisplayName" "FitBox"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\FitBox" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\FitBox" "Publisher" "FitBox Contributors"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\FitBox" "UninstallString" '"$INSTDIR\uninstall.exe"'
  CreateDirectory "$SMPROGRAMS\FitBox"
  CreateShortcut "$SMPROGRAMS\FitBox\FitBox.lnk" "$INSTDIR\fitbox.exe"
  CreateShortcut "$DESKTOP\FitBox.lnk" "$INSTDIR\fitbox.exe"
SectionEnd

Section "Uninstall"
  Delete "$DESKTOP\FitBox.lnk"
  Delete "$SMPROGRAMS\FitBox\FitBox.lnk"
  RMDir "$SMPROGRAMS\FitBox"
  Delete "$INSTDIR\fitbox.exe"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\FitBox"
  DeleteRegKey HKCU "Software\FitBox"
SectionEnd