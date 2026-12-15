# disable.ps1 - Al desactivar o desinstalar: las carpetas y Win+E vuelven al Explorador de Windows y se borra el
# lanzador copiado. Files sigue instalado y se puede abrir a mano; si está abierto, no se cierra.

. (Join-Path $PSScriptRoot 'common.ps1')
try {
    Disable-FilesDefault
    Write-FilesLog 'Las carpetas y Win+E vuelven al Explorador de Windows'
} catch { Write-FilesLog "ERROR al devolver las carpetas al Explorador: $($_.Exception.Message)" }
