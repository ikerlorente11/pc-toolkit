# Arke.ps1 - Acción de la tarea "PcToolkitArke" (al iniciar sesión y al activar la herramienta): Arke pasa a abrir
# las carpetas y Win+E y se queda en segundo plano. Si otro explorador de PC Toolkit estaba activo, el gestor ya lo
# ha desactivado antes (y ha devuelto sus claves).

. (Join-Path $PSScriptRoot 'common.ps1')

if (-not (Get-ArkeExe)) { Write-ArkeLog 'Arke no está instalado'; return }
try {
    $was = Get-FolderHandler
    Enable-ArkeDefault
    if ($was -ne 'arke') { Write-ArkeLog 'Arke es el explorador predeterminado (carpetas y Win+E)' }
} catch { Write-ArkeLog "ERROR al hacerlo predeterminado: $($_.Exception.Message)" }
