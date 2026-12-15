# Archivador.ps1 - Acción de la tarea "PcToolkitArchivador" (al iniciar sesión y al activar la herramienta):
# arranca El Archivador oculto en la bandeja, si no lo está ya.

. (Join-Path $PSScriptRoot 'common.ps1')

if (-not (Get-ArchivadorExe)) { Write-ArchivadorLog 'El Archivador no está instalado'; return }
Remove-ArchivadorAutostart
if (Test-ArchivadorRunning) { return }
try {
    Start-Archivador -Hidden
    Write-ArchivadorLog 'El Archivador arrancado en la bandeja'
} catch { Write-ArchivadorLog "ERROR al arrancar El Archivador: $($_.Exception.Message)" }
