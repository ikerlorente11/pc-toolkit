# Partidas.ps1 - Acción de la tarea "PcToolkitSaves" (al iniciar sesión y al activar la herramienta):
# arranca Partidas oculta en la bandeja, si no lo está ya.

. (Join-Path $PSScriptRoot 'common.ps1')

if (-not (Get-PartidasExe)) { Write-PartidasLog 'Partidas no está instalada'; return }
Remove-PartidasAutostart
if (Test-PartidasRunning) { return }
try {
    Start-Partidas -Hidden
    Write-PartidasLog 'Partidas arrancada en la bandeja'
} catch { Write-PartidasLog "ERROR al arrancar Partidas: $($_.Exception.Message)" }
