Unicode true
RequestExecutionLevel user
!include "LogicLib.nsh"
!include "x64.nsh"

!define ARP "Software\Microsoft\Windows\CurrentVersion\Uninstall\PDFast"
!define HOME "$LOCALAPPDATA\Programs\PDFast"
Name "PDFast 0.3.1"
OutFile "${OUTPUT}"
InstallDir "${HOME}"
SetCompressor /SOLID lzma
SetDateSave off
ShowInstDetails show
VIProductVersion "0.3.1.0"
VIAddVersionKey "ProductName" "PDFast"
VIAddVersionKey "FileDescription" "PDFast per-user installer for Windows x64"
VIAddVersionKey "FileVersion" "0.3.1"
VIAddVersionKey "LegalCopyright" "PDFast contributors"

Page instfiles
UninstPage uninstConfirm
UninstPage instfiles

Function .onInit
  ${IfNot} ${IsNativeAMD64}
    MessageBox MB_ICONSTOP "PDFast requires Windows x64." /SD IDOK
    Abort
  ${EndIf}
  SetShellVarContext current
  SetRegView 64
  StrCpy $INSTDIR "${HOME}"
  MessageBox MB_OKCANCEL "Install PDFast in $INSTDIR for your account? Close PDFast first." /SD IDOK IDOK ready
  Abort
  ready:
FunctionEnd

Section "PDFast"
  SetOutPath "$INSTDIR"
  SetOverwrite on
  File /oname=pdfast.exe "${PAYLOAD}"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortCut "$SMPROGRAMS\PDFast.lnk" "$INSTDIR\pdfast.exe"
  WriteRegStr HKCU "${ARP}" "DisplayName" "PDFast"
  WriteRegStr HKCU "${ARP}" "DisplayVersion" "0.3.1"
  WriteRegStr HKCU "${ARP}" "Publisher" "PDFast contributors"
  WriteRegStr HKCU "${ARP}" "DisplayIcon" "$INSTDIR\pdfast.exe"
  WriteRegStr HKCU "${ARP}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${ARP}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${ARP}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${ARP}" "NoModify" 1
  WriteRegDWORD HKCU "${ARP}" "NoRepair" 1
  IfErrors 0 done
  SetErrorLevel 1
  Abort "Could not complete PDFast setup."
  done:
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  SetRegView 64
  StrCpy $INSTDIR "${HOME}"
  SetOutPath "$TEMP"
  ClearErrors
  Delete "$INSTDIR\pdfast.exe"
  IfErrors 0 remove
  MessageBox MB_ICONSTOP "Close PDFast and retry uninstall." /SD IDOK
  SetErrorLevel 1
  Abort
  remove:
  Delete "$SMPROGRAMS\PDFast.lnk"
  DeleteRegKey HKCU "${ARP}"
  Delete "$INSTDIR\Uninstall.exe"
  ; Leave user files, updater backups and the separate profile untouched.
  RMDir "$INSTDIR"
SectionEnd
