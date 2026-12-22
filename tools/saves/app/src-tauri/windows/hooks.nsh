; Sin acceso directo en el escritorio (en silencio, la plantilla de Tauri lo crea siempre). El del menú Inicio se queda.
!macro NSIS_HOOK_POSTINSTALL
  Delete "$DESKTOP\${PRODUCTNAME}.lnk"
!macroend

; Al desinstalar, fuera también el arranque con Windows
!macro NSIS_HOOK_POSTUNINSTALL
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Partidas"
!macroend
