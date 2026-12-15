# disable.ps1 - Al desactivar o desinstalar: Filee se cierra y deja de arrancar con Windows. Sigue instalado, y su
# menú contextual (clic derecho › Convertir con Filee) sigue funcionando: se quita en Filee › Ajustes › General.
# Sin su arranque encendido (la herramienta ya estaba desactivada, p. ej. al reinstalarla al actualizar PC Toolkit)
# no se cierra: puede ser un Filee abierto a mano.

. (Join-Path $PSScriptRoot 'common.ps1')
if (-not (Test-FileeStartup)) { return }
try {
    Stop-Filee
    Write-FileeLog 'Filee cerrado y sin arranque con Windows'
} catch { Write-FileeLog "ERROR al cerrar Filee: $($_.Exception.Message)" }
