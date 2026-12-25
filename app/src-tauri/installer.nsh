; The app was first called Wholware. Installing Whoomed removes it, and leaves its readings for Whoomed to copy.
!macro NSIS_HOOK_PREINSTALL
  IfFileExists "$LOCALAPPDATA\Wholware\uninstall.exe" 0 no_wholware
    !insertmacro CheckIfAppIsRunning "$LOCALAPPDATA\Wholware\wholware.exe" "Wholware"
    ExecWait '"$LOCALAPPDATA\Wholware\uninstall.exe" /S _?=$LOCALAPPDATA\Wholware'
    Delete "$LOCALAPPDATA\Wholware\uninstall.exe"
    RMDir "$LOCALAPPDATA\Wholware"
  no_wholware:
!macroend
