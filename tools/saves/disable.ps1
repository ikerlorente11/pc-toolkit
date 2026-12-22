# disable.ps1 - Al desactivar o desinstalar la herramienta: Partidas se cierra (deja de guardar en este PC hasta que se
# vuelva a abrir) y deja de arrancar sola. La app y las copias se quedan; la app se quita desde Configuración ›
# Aplicaciones.

. (Join-Path $PSScriptRoot 'common.ps1')
Remove-PartidasAutostart
Stop-Partidas
