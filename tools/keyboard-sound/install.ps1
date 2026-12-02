# install.ps1 - Instala Keyboard Sound (lo llaman el instalador global y el gestor)
# Si arranca al iniciar sesión se elige en Ajustes › Aplicaciones de arranque (Install-Tool lo aplica después).

$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot '..\..\core\Toolkit.psm1')
. (Join-Path $PSScriptRoot 'common.ps1')

# Hasta la 1.31 se elegía en sus ajustes (StartWithWindows de su config.json): se pasa a data\startup.json
$cfg = Get-KeyboardSoundConfig
if (-not $cfg.StartWithWindows -and -not (Get-StartupPrefs).ContainsKey('keyboard-sound')) { Save-StartupPref 'keyboard-sound' $false }

Register-KeyboardSoundTask $true
