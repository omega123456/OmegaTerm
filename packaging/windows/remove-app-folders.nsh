Function un.onUninstSuccess
  RMDir /r "$INSTDIR\agents"
  RMDir /r "$INSTDIR\assets"
  RMDir /r "$INSTDIR\licences"
  RMDir /r "$INSTDIR\runtime"
  RMDir /r "$INSTDIR\shell"
  RMDir "$INSTDIR"
FunctionEnd
