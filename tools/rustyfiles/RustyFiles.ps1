# RustyFiles.ps1 - Acción de la tarea "PcToolkitRustyFiles" (al activar la herramienta): rustyfiles pasa a abrir las
# carpetas, Win+E, la Papelera y Este equipo. Si otro explorador de PC Toolkit estaba activo, el gestor ya lo ha
# desactivado antes (y ha devuelto sus claves).

. (Join-Path $PSScriptRoot 'common.ps1')

if (-not (Get-RustyExe)) { Write-RustyLog 'rustyfiles no está instalado'; return }
try {
    Enable-RustyDefault
    Write-RustyLog 'rustyfiles es el explorador predeterminado (carpetas y Win+E)'
} catch { Write-RustyLog "ERROR al hacerlo predeterminado: $($_.Exception.Message)" }
