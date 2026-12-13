# Orwell Dev-C++ (Rust) —— NSIS 安装器
# 打包 orwell.exe + MinGW-w64 GCC 工具链（toolchain\bin\gcc.exe）
# 程序自己会在同目录找 toolchain\bin\gcc.exe，所以不往系统 PATH 里塞东西（PATH 那条只是顺手，非必需）。

Unicode true

!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "WinMessages.nsh"

Name "Orwell Dev-C++ (Rust) alpha 0.1"
OutFile "../dist/orwell-setup-0.1.0-alpha.1.exe"
InstallDir "$PROGRAMFILES64\Orwell Dev-C++ Rust"
InstallDirRegKey HKLM "Software\OrwellDevCppRust" "InstallDir"
RequestExecutionLevel admin
SetCompressor /SOLID lzma
SetCompressorDictSize 32
BrandingText "Orwell Dev-C++ (Rust) 0.1.0-alpha.1"
ShowInstDetails show

!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\orwell.exe"
!define MUI_FINISHPAGE_RUN_TEXT "立即启动 Orwell Dev-C++ (Rust)"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "SimpChinese"

VIProductVersion "0.1.0.1"
VIAddVersionKey /LANG=${LANG_SIMPCHINESE} "ProductName" "Orwell Dev-C++ (Rust)"
VIAddVersionKey /LANG=${LANG_SIMPCHINESE} "FileDescription" "Orwell Dev-C++ Rust 重写 安装器"
VIAddVersionKey /LANG=${LANG_SIMPCHINESE} "LegalCopyright" "GPL-2.0"

Section "主程序 Orwell Dev-C++ (Rust)" SEC_APP
  SectionIn RO
  SetOutPath "$INSTDIR"
  File "../dist/orwell.exe"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  WriteRegStr HKLM "Software\OrwellDevCppRust" "InstallDir" "$INSTDIR"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\OrwellDevCppRust" "DisplayName" "Orwell Dev-C++ (Rust) alpha 0.1"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\OrwellDevCppRust" "DisplayVersion" "0.1.0-alpha.1"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\OrwellDevCppRust" "Publisher" "xiaowu152"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\OrwellDevCppRust" "DisplayIcon" "$INSTDIR\orwell.exe"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\OrwellDevCppRust" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegDWORD HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\OrwellDevCppRust" "NoModify" 1
  WriteRegDWORD HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\OrwellDevCppRust" "NoRepair" 1

  CreateDirectory "$SMPROGRAMS\Orwell Dev-C++ (Rust)"
  CreateShortCut "$SMPROGRAMS\Orwell Dev-C++ (Rust)\Orwell Dev-C++.lnk" "$INSTDIR\orwell.exe"
  CreateShortCut "$DESKTOP\Orwell Dev-C++.lnk" "$INSTDIR\orwell.exe"
SectionEnd

Section "MinGW-w64 GCC 工具链（必需）" SEC_MINGW
  SectionIn RO
  SetOutPath "$INSTDIR\toolchain"
  File /r "../payload/toolchain/*.*"

  IfFileExists "$INSTDIR\toolchain\bin\gcc.exe" gccOk gccMissing
  gccMissing:
    MessageBox MB_ICONEXCLAMATION|MB_OK "警告：工具链没落到位，orwell.exe 会找不到 gcc。$$
安装目录：$INSTDIR"
  gccOk:

  ; 顺带给系统 PATH 加一条（程序自身不依赖），只加一次，重复安装不叠
  ReadRegStr $0 HKLM "Software\OrwellDevCppRust" "PathAdded"
  ${If} $0 != "$INSTDIR\toolchain\bin"
    ReadRegStr $1 HKLM "SYSTEM\CurrentControlSet\Control\Session Manager\Environment" "Path"
    WriteRegStr HKLM "SYSTEM\CurrentControlSet\Control\Session Manager\Environment" "Path" "$1;$INSTDIR\toolchain\bin"
    WriteRegStr HKLM "Software\OrwellDevCppRust" "PathAdded" "$INSTDIR\toolchain\bin"
    SendMessage ${HWND_BROADCAST} ${WM_WININICHANGE} 0 "STR:Environment" /TIMEOUT=3000
  ${EndIf}
SectionEnd

Section "Uninstall"
  Delete "$DESKTOP\Orwell Dev-C++.lnk"
  Delete "$SMPROGRAMS\Orwell Dev-C++ (Rust)\Orwell Dev-C++.lnk"
  RMDir "$SMPROGRAMS\Orwell Dev-C++ (Rust)"
  Delete "$INSTDIR\orwell.exe"
  Delete "$INSTDIR\uninstall.exe"
  RMDir /r "$INSTDIR\toolchain"
  RMDir "$INSTDIR"
  DeleteRegKey HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\OrwellDevCppRust"
  DeleteRegKey HKLM "Software\OrwellDevCppRust"
SectionEnd
