# disable.ps1 - Al desactivar o desinstalar: Arke devuelve las carpetas y Win+E a lo que hubiera antes (el
# Explorador de Windows) con su "--restore-explorer" y se cierra (si siguiera abierto, al guardar sus ajustes
# volvería a quedarse con ellas). Arke sigue instalado y se puede abrir a mano.

. (Join-Path $PSScriptRoot 'common.ps1')
try {
    Disable-ArkeDefault
    Write-ArkeLog 'Las carpetas y Win+E vuelven al Explorador de Windows'
} catch { Write-ArkeLog "ERROR al devolver las carpetas al Explorador: $($_.Exception.Message)" }
