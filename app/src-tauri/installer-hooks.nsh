; Register the SteamVR driver after install and remove it on uninstall. Neither may fail the
; installer: SteamVR may not be installed yet (the app does the step again on first start).
!macro NSIS_HOOK_POSTINSTALL
  nsExec::Exec '"$INSTDIR\${MAINBINARYNAME}.exe" --register-driver'
  Pop $0
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  nsExec::Exec '"$INSTDIR\${MAINBINARYNAME}.exe" --unregister-driver'
  Pop $0
!macroend
