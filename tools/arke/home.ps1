# home.ps1 - Bloque de Arke en la portada del gestor: si abre las carpetas y Win+E, y botón Abrir.

. (Join-Path $PSScriptRoot 'common.ps1')
New-FileManagerHomeRow @{ Id = 'arke'; Name = 'Arke'; Version = Get-ArkeVersion; Open = { Start-Arke } }
