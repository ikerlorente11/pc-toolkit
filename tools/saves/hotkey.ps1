# hotkey.ps1 - Atajo de Partidas (Ctrl+Alt+G): la abre (o trae al frente su ventana si ya está en la bandeja).

. (Join-Path $PSScriptRoot 'common.ps1')
if (Get-PartidasExe) { Start-Partidas } else { 'Partidas no está instalada' }
