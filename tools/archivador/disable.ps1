# disable.ps1 - Al desactivar o desinstalar la herramienta: El Archivador se cierra (las carpetas dejan de
# sincronizarse en este PC hasta que se vuelva a abrir) y deja de arrancar solo. La app, sus carpetas y lo que hay
# en ellas se quedan; la app se quita desde Configuración › Aplicaciones.

. (Join-Path $PSScriptRoot 'common.ps1')
Remove-ArchivadorAutostart
Stop-Archivador
