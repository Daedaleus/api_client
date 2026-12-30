; Setup program: `clidog` lies next to the app; its folder joins the user's
; PATH and leaves it when uninstalling. By a script, because NSIS cuts long
; values off and a cut PATH would break other programs.

!define CDOG_PATH_SCRIPT "${__FILEDIR__}\path.ps1"

!macro CDOG_PATH ACTION
  InitPluginsDir
  File "/oname=$PLUGINSDIR\path.ps1" "${CDOG_PATH_SCRIPT}"
  nsExec::ExecToLog 'powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$PLUGINSDIR\path.ps1" -Action ${ACTION} -Folder "$INSTDIR"'
  Pop $0
  ${If} $0 != 0
    DetailPrint "PATH not changed ($0)"
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  !insertmacro CDOG_PATH add
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro CDOG_PATH remove
!macroend
