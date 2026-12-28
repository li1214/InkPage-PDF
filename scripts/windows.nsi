Unicode true
RequestExecutionLevel user
ManifestDPIAware true
SetCompressor /SOLID lzma
Name "InkPage PDF"
OutFile "InkPage-PDF-${VERSION}-win-x64-setup.exe"
Icon "icon.ico"
UninstallIcon "icon.ico"
!include "LogicLib.nsh"
!include "x64.nsh"
; Keep the per-user product identity of the original editor.
!define GUID "42bcac92-8f26-5ad0-bbe0-18c68280f7d9"
!define PRODUCT "Software\${GUID}"
!define REMOVE "Software\Microsoft\Windows\CurrentVersion\Uninstall\${GUID}"
!define CLASSES "Software\Classes"
; Retain the original file class, including existing Windows user choices.
!define PROGID "InkPage Project"
InstallDir "$LOCALAPPDATA\Programs\inkpage-desktop"
InstallDirRegKey HKCU "${PRODUCT}" "InstallLocation"
VIProductVersion "${VERSION}.0"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductName" "InkPage PDF"
VIAddVersionKey "FileDescription" "InkPage PDF Installer"
VIAddVersionKey "LegalCopyright" "Copyright © 2026 li1214"
Page instfiles
UninstPage uninstConfirm
UninstPage instfiles
ShowInstDetails nevershow
AutoCloseWindow true

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_OK|MB_ICONSTOP "InkPage PDF 需要 64 位 Windows。" /SD IDOK
    Abort
  ${EndIf}
  SetRegView 64
  SetShellVarContext current
FunctionEnd

Section "InkPage PDF"
  SetOutPath "$INSTDIR"
  ReadRegStr $1 HKCU "${PRODUCT}" "InstallLocation"
  ReadRegStr $2 HKCU "${REMOVE}" "DisplayVersion"
  ; Check a locked exe before updating any libraries.
  IfFileExists "$INSTDIR\InkPage PDF.exe" 0 copyfiles
  ClearErrors
  FileOpen $0 "$INSTDIR\InkPage PDF.exe" a
  IfErrors inuse
  FileClose $0
  Goto copyfiles
  inuse:
  MessageBox MB_OK|MB_ICONSTOP "请先退出 InkPage PDF，再运行安装程序。" /SD IDOK
  SetErrorLevel 2
  Abort
  copyfiles:
  SetOverwrite on
  File /r "payload\*"
  WriteUninstaller "$INSTDIR\Uninstall InkPage PDF.exe"
  ; Only remove identified 0.1.x components from the registered app directory.
  StrCpy $3 $2 4
  ${If} $1 == "$INSTDIR"
  ${AndIf} $3 == "0.1."
  ${AndIf} ${FileExists} "$INSTDIR\resources\app.asar"
  ${AndIf} ${FileExists} "$INSTDIR\LICENSE.electron.txt"
    !include "legacy.nsh"
  ${EndIf}
  CreateShortcut "$DESKTOP\InkPage PDF.lnk" "$INSTDIR\InkPage PDF.exe"
  CreateShortcut "$SMPROGRAMS\InkPage PDF.lnk" "$INSTDIR\InkPage PDF.exe"
  WriteRegStr HKCU "${PRODUCT}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${REMOVE}" "DisplayName" "InkPage PDF"
  WriteRegStr HKCU "${REMOVE}" "DisplayIcon" "$INSTDIR\InkPage PDF.exe,0"
  WriteRegStr HKCU "${REMOVE}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${REMOVE}" "Publisher" "li1214"
  WriteRegStr HKCU "${REMOVE}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${REMOVE}" "UninstallString" '"$INSTDIR\Uninstall InkPage PDF.exe"'
  WriteRegStr HKCU "${REMOVE}" "QuietUninstallString" '"$INSTDIR\Uninstall InkPage PDF.exe" /S'
  WriteRegDWORD HKCU "${REMOVE}" "EstimatedSize" ${INSTALLED_KIB}
  WriteRegDWORD HKCU "${REMOVE}" "NoModify" 1
  WriteRegDWORD HKCU "${REMOVE}" "NoRepair" 1
  ; Deliberately leave .pdf and its default reader unchanged.
  WriteRegStr HKCU "${CLASSES}\.inkpage" "" "${PROGID}"
  WriteRegNone HKCU "${CLASSES}\.inkpage\OpenWithProgids" "${PROGID}"
  WriteRegStr HKCU "${CLASSES}\${PROGID}" "" "InkPage PDF 可编辑工程"
  WriteRegStr HKCU "${CLASSES}\${PROGID}\DefaultIcon" "" '"$INSTDIR\InkPage PDF.exe",0'
  WriteRegStr HKCU "${CLASSES}\${PROGID}\shell\open\command" "" '"$INSTDIR\InkPage PDF.exe" "%1"'
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd

Section "Uninstall"
  SetRegView 64
  SetShellVarContext current
  ClearErrors
  Delete "$INSTDIR\InkPage PDF.exe"
  IfErrors 0 ready
  MessageBox MB_OK|MB_ICONSTOP "请先退出 InkPage PDF，再卸载。" /SD IDOK
  SetErrorLevel 2
  Abort
  ready:
  !include "remove.nsh"
  ReadRegStr $0 HKCU "${PRODUCT}" "InstallLocation"
  ${If} $0 == "$INSTDIR"
    Delete "$DESKTOP\InkPage PDF.lnk"
    Delete "$SMPROGRAMS\InkPage PDF.lnk"
    DeleteRegValue HKCU "${CLASSES}\.inkpage\OpenWithProgids" "${PROGID}"
    DeleteRegKey /ifempty HKCU "${CLASSES}\.inkpage\OpenWithProgids"
    ReadRegStr $1 HKCU "${CLASSES}\.inkpage" ""
    ${If} $1 == "${PROGID}"
      DeleteRegValue HKCU "${CLASSES}\.inkpage" ""
      DeleteRegKey /ifempty HKCU "${CLASSES}\.inkpage"
    ${EndIf}
    DeleteRegKey HKCU "${CLASSES}\${PROGID}"
    DeleteRegKey HKCU "${REMOVE}"
    DeleteRegKey HKCU "${PRODUCT}"
    System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
  ${EndIf}
  Delete "$INSTDIR\Uninstall InkPage PDF.exe"
  RMDir "$INSTDIR"
SectionEnd
