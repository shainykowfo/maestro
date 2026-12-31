; Before the files are removed, Maestro takes its own hooks out of the Claude Code settings.
; An update keeps the connection, so nothing is called there.
!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
  ${AndIf} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
    ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --cleanup'
  ${EndIf}
!macroend
