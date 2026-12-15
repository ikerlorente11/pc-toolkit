# disable.ps1 - Al desactivar o desinstalar: las carpetas y Win+E vuelven al Explorador de Windows (o al programa
# que las tuviera antes). rustyfiles sigue instalado y se puede abrir a mano; si está abierto, no se cierra.

. (Join-Path $PSScriptRoot 'common.ps1')
try {
    Disable-RustyDefault
    Write-RustyLog 'Las carpetas y Win+E vuelven al Explorador de Windows'
} catch { Write-RustyLog "ERROR al devolver las carpetas al Explorador: $($_.Exception.Message)" }
