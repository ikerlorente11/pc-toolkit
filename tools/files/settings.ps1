# settings.ps1 - Página de ajustes de Files dentro del gestor (la construye core\FileManagers.ps1).

. (Join-Path $PSScriptRoot 'common.ps1')

$notes = @(
    'Se actualiza con winget desde PC Toolkit, como las demás apps. Sus ajustes están en Files › Configuración.',
    'Su propio interruptor para hacerse predeterminado (Configuración › Avanzado) pide permisos de administrador; esta herramienta hace lo mismo solo para tu usuario, sin pedirlos. Mejor usar esta.'
)
New-FileManagerSettings @{ Id = 'files'; Name = 'Files'; Version = Get-FilesVersion; Open = { Start-Files }; Notes = $notes }
