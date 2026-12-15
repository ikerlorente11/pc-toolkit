# install.ps1 - Instala la herramienta El Archivador (lo llaman el instalador global y el gestor).
# Descarga la última release de la app y la instala para el usuario actual (sin permisos de administrador).
# La tarea la arranca oculta en la bandeja al iniciar sesión (y al activar la herramienta).

$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot '..\..\core\Toolkit.psm1')
. (Join-Path $PSScriptRoot 'common.ps1')

Set-ToolStatus 'Descargando e instalando El Archivador...'
if (-not (Install-Archivador)) { Write-ArchivadorLog "El Archivador $(Get-ArchivadorVersion) ya estaba al día" }

$user     = Get-CurrentUserId
$action   = New-HiddenTaskAction (Join-Path $PSScriptRoot 'Archivador.ps1')
$trigger  = New-ScheduledTaskTrigger -AtLogOn -User $user
$settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit (New-TimeSpan -Minutes 1)
Register-ScheduledTask -TaskName 'PcToolkitArchivador' -Action $action -Trigger $trigger -Settings $settings `
    -Description 'PC Toolkit: arranca El Archivador oculto en la bandeja para que las carpetas sigan sincronizadas' -Force | Out-Null
