# install.ps1 - Instala la herramienta Filee (lo llaman el instalador global y el gestor).
# Si Filee no está, descarga su última versión estable de GitHub, comprueba su SHA-256 y la instala para el usuario
# actual (sin permisos de administrador). Ya instalado no se toca: se actualiza solo.
# La tarea, al activar la herramienta, deja Filee en la bandeja y enciende su arranque con Windows (es suyo: sale
# en Ajustes › Aplicaciones de arranque como "Filee").

$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot '..\..\core\Toolkit.psm1')
. (Join-Path $PSScriptRoot 'common.ps1')

if (-not (Get-FileeExe)) {
    Set-ToolStatus 'Descargando e instalando Filee...'
    Install-Filee
}

$action   = New-HiddenTaskAction (Join-Path $PSScriptRoot 'Filee.ps1')
$settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit (New-TimeSpan -Minutes 1)
Register-ScheduledTask -TaskName 'PcToolkitFilee' -Action $action -Settings $settings `
    -Description 'PC Toolkit: deja Filee en la bandeja y enciende su arranque con Windows' -Force | Out-Null
