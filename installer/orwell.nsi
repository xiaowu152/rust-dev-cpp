# Orwell Dev-C++ (Rust) —— NSIS 安装器
# 打包 orwell.exe + MinGW-w64 GCC 工具链（toolchain\bin\gcc.exe）

!ifndef APPVER
  !define APPVER "0.1.0-beta.1"
!endif
!ifndef BUILD_NO
  !define BUILD_NO "1"
!endif

Unicode true

!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "WinMessages.nsh"

Name "Rust Dev-C++ Beta 0.1 (build ${BUILD_NO})"
OutFile "../dist/orwell-setup-${APPVER}.exe"
InstallDir "$PROGRAMFILES64\Rust Dev-C++ Beta"
InstallDirRegKey HKLM "Software\OrwellDevCppRust" "InstallDir"
RequestExecutionLevel admin
SetCompressor /SOLID lzma
SetCompressorDictSize 32
BrandingText "Rust Dev-C++ Beta 0.1 build ${BUILD_NO}"
ShowInstDetails show

!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\orwell.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Launch Rust Dev-C++ (Beta)"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "SimpChinese"

VIProductVersion "0.1.0.1"
VIAddVersionKey /LANG=${LANG_SIMPCHINESE} "ProductName" "Rust Dev-C++"
VIAddVersionKey /LANG=${LANG_SIMPCHINESE} "ProductVersion" "0.1.0-beta build 1"
VIAddVersionKey /LANG=${LANG_SIMPCHINESE} "FileDescription" "Rust Dev-C++ Beta 0.1 build ${BUILD_NO} Installer"
VIAddVersionKey /LANG=${LANG_SIMPCHINESE} "FileVersion" "0.1.0.1"
VIAddVersionKey /LANG=${LANG_SIMPCHINESE} "LegalCopyright" "GPL-2.0"

Section "MainProgram" SEC_APP
  SectionIn RO
  SetOutPath "$INSTDIR"
  File "../dist/orwell.exe"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  WriteRegStr HKLM "Software\OrwellDevCppRust" "InstallDir" "$INSTDIR"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\OrwellDevCppRust" "DisplayName" "Rust Dev-C++ Beta 0.1 (build ${BUILD_NO})"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\OrwellDevCppRust" "DisplayVersion" "${APPVER}"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\OrwellDevCppRust" "Publisher" "xiaowu152"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\OrwellDevCppRust" "DisplayIcon" "$INSTDIR\orwell.exe"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\OrwellDevCppRust" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegDWORD HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\OrwellDevCppRust" "NoModify" 1
  WriteRegDWORD HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\OrwellDevCppRust" "NoRepair" 1

  CreateDirectory "$SMPROGRAMS\Rust Dev-C++ Beta"
  CreateShortCut "$SMPROGRAMS\Rust Dev-C++ Beta\Rust Dev-C++ Beta.lnk" "$INSTDIR\orwell.exe"
  CreateShortCut "$DESKTOP\Rust Dev-C++ Beta.lnk" "$INSTDIR\orwell.exe"
SectionEnd

Section "MinGWw64" SEC_MINGW
  SectionIn RO
  SetOutPath "$INSTDIR\toolchain"
  File /r "../payload/toolchain/*.*"

  IfFileExists "$INSTDIR\toolchain\bin\gcc.exe" toolchainOK toolchainBad
  toolchainBad:
    MessageBox MB_ICONEXCLAMATION|MB_OK "Warning: toolchain missing, orwell.exe will not find gcc."
  toolchainOK:

  ReadRegStr $0 HKLM "Software\OrwellDevCppRust" "PathAdded"
  ${If} $0 != "$INSTDIR\toolchain\bin"
    ReadRegStr $1 HKLM "SYSTEM\CurrentControlSet\Control\Session Manager\Environment" "Path"
    WriteRegStr HKLM "SYSTEM\CurrentControlSet\Control\Session Manager\Environment" "Path" "$1;$INSTDIR\toolchain\bin"
    WriteRegStr HKLM "Software\OrwellDevCppRust" "PathAdded" "$INSTDIR\toolchain\bin"
    SendMessage ${HWND_BROADCAST} ${WM_WININICHANGE} 0 "STR:Environment" /TIMEOUT=3000
  ${EndIf}
SectionEnd

Section "Uninstall"
  Delete "$DESKTOP\Rust Dev-C++ Beta.lnk"
  Delete "$SMPROGRAMS\Rust Dev-C++ Beta\Rust Dev-C++ Beta.lnk"
  RMDir "$SMPROGRAMS\Rust Dev-C++ Beta"
  Delete "$INSTDIR\orwell.exe"
  Delete "$INSTDIR\uninstall.exe"
  RMDir /r "$INSTDIR\toolchain"
  RMDir "$INSTDIR"
  DeleteRegKey HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\OrwellDevCppRust"
  DeleteRegKey HKLM "Software\OrwellDevCppRust"
SectionEnd
