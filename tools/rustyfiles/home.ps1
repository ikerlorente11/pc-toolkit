# home.ps1 - Bloque de rustyfiles en la portada del gestor: si abre las carpetas y Win+E, y botón Abrir.

. (Join-Path $PSScriptRoot 'common.ps1')
New-FileManagerHomeRow @{ Id = 'rustyfiles'; Name = 'rustyfiles'; Version = Get-RustyVersion; Open = { Start-RustyFiles } }
