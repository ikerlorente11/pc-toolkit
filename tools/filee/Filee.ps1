# Filee.ps1 - Acción de la tarea "PcToolkitFilee" (al activar la herramienta): Filee en la bandeja (para el círculo
# de formatos al arrastrar con Ctrl y las carpetas vigiladas) y su arranque con Windows encendido.

. (Join-Path $PSScriptRoot 'common.ps1')

if (-not (Get-FileeExe)) { Write-FileeLog 'Filee no está instalado'; return }
try {
    Start-Filee -Background -StartWithWindows
    Write-FileeLog 'Filee en la bandeja y con arranque al iniciar sesión'
} catch { Write-FileeLog "ERROR al iniciar Filee: $($_.Exception.Message)" }
