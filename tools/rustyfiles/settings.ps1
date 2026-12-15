# settings.ps1 - Página de ajustes de rustyfiles dentro del gestor (la construye core\FileManagers.ps1).

. (Join-Path $PSScriptRoot 'common.ps1')

$notes = @(
    'Se actualiza solo (desde GitHub, sin pasar por PC Toolkit). Sus ajustes están en rustyfiles › Ajustes.',
    'Sus diálogos Abrir y Guardar para los demás programas, el modo que sustituye al escritorio de Windows (Inicio, dock) y su arranque con Windows están apagados: son experimentales. Se encienden, si quieres, en rustyfiles › Ajustes.'
)
if (Test-RustyDialogs) { $notes += 'Ahora mismo los diálogos Abrir y Guardar de los demás programas son los de rustyfiles (lo has encendido en sus Ajustes).' }
New-FileManagerSettings @{ Id = 'rustyfiles'; Name = 'rustyfiles'; Version = Get-RustyVersion; Open = { Start-RustyFiles }; Notes = $notes }
