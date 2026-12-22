; Sin acceso directo en el escritorio (en silencio, la plantilla de Tauri lo crea siempre). El del menú Inicio se queda.
!macro NSIS_HOOK_POSTINSTALL
  Delete "$DESKTOP\${PRODUCTNAME}.lnk"
!macroend
