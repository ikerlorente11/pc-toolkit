# Files.ps1 - Acción de la tarea "PcToolkitFiles" (al activar la herramienta y tras actualizar Files): Files pasa a
# abrir las carpetas y Win+E, con su lanzador copiado del paquete instalado. Si otro explorador de PC Toolkit estaba
# activo, el gestor ya lo ha desactivado antes (y ha devuelto sus claves).

. (Join-Path $PSScriptRoot 'common.ps1')

if (-not (Get-FilesPackage)) { Write-FilesLog 'Files no está instalado'; return }
try {
    Enable-FilesDefault
    Write-FilesLog "Files $(Get-FilesVersion) es el explorador predeterminado (carpetas y Win+E)"
} catch { Write-FilesLog "ERROR al hacerlo predeterminado: $($_.Exception.Message)" }
