# home.ps1 - Bloque de Files en la portada del gestor: si abre las carpetas y Win+E, y botón Abrir.

. (Join-Path $PSScriptRoot 'common.ps1')
New-FileManagerHomeRow @{ Id = 'files'; Name = 'Files'; Version = Get-FilesVersion; Open = { Start-Files } }
