# Rust Dev-C++ —— NSIS 安装器
# 所有版本号都来自外部 -DAPPVER / -DBUILD_NO（CI 从 tools/ver.txt 读），本文件不写死版本。

!ifndef APPVER
  !define APPVER "0.1.0-beta.9"
!endif
!ifndef BUILD_NO
  !define BUILD_NO "9"
!endif

!define VER_TITLE "Rust Dev-C++ ${APPVER} build ${BUILD_NO}"

Unicode true

!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "WinMessages.nsh"
!include "WordFunc.nsh"

Name "${VER_TITLE}"
OutFile "../dist/orwell-setup-${APPVER}.exe"
InstallDir "$PROGRAMFILES64\Rust Dev-C++"
InstallDirRegKey HKLM "Software\OrwellDevCppRust" "InstallDir"
RequestExecutionLevel admin
SetCompressor /SOLID lzma
SetCompressorDictSize 64
BrandingText "${VER_TITLE}"
ShowInstDetails show

!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\orwell.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Launch Rust Dev-C++"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "SimpChinese"

VIProductVersion "0.1.0.${BUILD_NO}"
VIAddVersionKey /LANG=${LANG_SIMPCHINESE} "ProductName" "Rust Dev-C++"
VIAddVersionKey /LANG=${LANG_SIMPCHINESE} "ProductVersion" "${APPVER}"
VIAddVersionKey /LANG=${LANG_SIMPCHINESE} "FileDescription" "${VER_TITLE} Installer"
VIAddVersionKey /LANG=${LANG_SIMPCHINESE} "FileVersion" "0.1.0.${BUILD_NO}"
VIAddVersionKey /LANG=${LANG_SIMPCHINESE} "LegalCopyright" "GPL-2.0"

Section "MainProgram" SEC_APP
  SectionIn RO
  SetOutPath "$INSTDIR"
  File "../dist/orwell.exe"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  WriteRegStr HKLM "Software\OrwellDevCppRust" "InstallDir" "$INSTDIR"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\OrwellDevCppRust" "DisplayName" "${VER_TITLE}"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\OrwellDevCppRust" "DisplayVersion" "${APPVER}"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\OrwellDevCppRust" "Publisher" "xiaowu152"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\OrwellDevCppRust" "DisplayIcon" "$INSTDIR\orwell.exe"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\OrwellDevCppRust" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegDWORD HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\OrwellDevCppRust" "NoModify" 1
  WriteRegDWORD HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\OrwellDevCppRust" "NoRepair" 1

  CreateDirectory "$SMPROGRAMS\Rust Dev-C++"
  CreateShortCut "$SMPROGRAMS\Rust Dev-C++\Rust Dev-C++.lnk" "$INSTDIR\orwell.exe"
  CreateShortCut "$DESKTOP\Rust Dev-C++.lnk" "$INSTDIR\orwell.exe"
SectionEnd

Section "MinGWw64" SEC_MINGW
  SectionIn RO
  SetOutPath "$INSTDIR\toolchain"
  File /r "../payload/toolchain/*.*"

  IfFileExists "$INSTDIR\toolchain\bin\gcc.exe" toolchainOK toolchainBad
  toolchainBad:
    MessageBox MB_ICONEXCLAMATION|MB_OK "Warning: toolchain missing, orwell.exe will not find gcc."
  toolchainOK:

  # 把工具链目录挂到系统 PATH 前面，装完任意位置都能调 gcc / g++ / make
  ReadRegStr $0 HKLM "SYSTEM\CurrentControlSet\Control\Session Manager\Environment" "Path"
  ${WordReplace} "$0" "$INSTDIR\toolchain\bin" "" "" $1
  ${If} $1 == $0
    WriteRegStr HKLM "SYSTEM\CurrentControlSet\Control\Session Manager\Environment" "Path" "$INSTDIR\toolchain\bin;$0"
    WriteRegStr HKLM "Software\OrwellDevCppRust" "PathAdded" "$INSTDIR\toolchain\bin"
    SendMessage ${HWND_BROADCAST} ${WM_WININICHANGE} 0 "STR:Environment" /TIMEOUT=3000
  ${EndIf}
SectionEnd

Section "Uninstall"
  Delete "$DESKTOP\Rust Dev-C++.lnk"
  Delete "$SMPROGRAMS\Rust Dev-C++\Rust Dev-C++.lnk"
  RMDir "$SMPROGRAMS\Rust Dev-C++"

  # 卸掉安装时加进 PATH 的那一段，别把系统 PATH 留下垃圾
  ReadRegStr $2 HKLM "Software\OrwellDevCppRust" "PathAdded"
  ${If} $2 != ""
    ReadRegStr $0 HKLM "SYSTEM\CurrentControlSet\Control\Session Manager\Environment" "Path"
    ${WordReplace} "$0" "$2;" "" "+" $1
    ${If} $1 == $0
      ${WordReplace} "$0" ";$2" "" "+" $1
    ${EndIf}
    WriteRegStr HKLM "SYSTEM\CurrentControlSet\Control\Session Manager\Environment" "Path" "$1"
    SendMessage ${HWND_BROADCAST} ${WM_WININICHANGE} 0 "STR:Environment" /TIMEOUT=3000
  ${EndIf}

  Delete "$INSTDIR\orwell.exe"
  Delete "$INSTDIR\uninstall.exe"
  RMDir /r "$INSTDIR\toolchain"
  RMDir "$INSTDIR"
  DeleteRegKey HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\OrwellDevCppRust"
  DeleteRegKey HKLM "Software\OrwellDevCppRust"
SectionEnd
