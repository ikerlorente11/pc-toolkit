; Sin acceso directo en el escritorio. La plantilla NSIS de Tauri lo crea siempre que se instala en
; silencio (/S), que es como instalan PC Toolkit y la actualización automática de la app; con /NS se
; quitaría también el del menú Inicio, así que se borra aquí, al terminar. El del menú Inicio se queda.
; Instalando a mano, la casilla «Crear acceso directo en el escritorio» del final sigue funcionando.
!macro NSIS_HOOK_POSTINSTALL
  Delete "$DESKTOP\${PRODUCTNAME}.lnk"
!macroend

; Al desinstalar, fuera también «Enviar a › El Archivador» (lo crea la app; si es una actualización, la app lo
; vuelve a crear al arrancar si sigue activado en Ajustes).
!macro NSIS_HOOK_POSTUNINSTALL
  Delete "$SENDTO\${PRODUCTNAME}.lnk"
!macroend
