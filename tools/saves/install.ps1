# install.ps1 - Instala la herramienta Partidas (lo llaman el instalador global y el gestor).
# Descarga la última release de la app y la instala para el usuario actual (sin permisos de administrador).
# La tarea la arranca oculta en la bandeja al iniciar sesión (y al activar la herramienta).

$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot '..\..\core\Toolkit.psm1')
. (Join-Path $PSScriptRoot 'common.ps1')

Set-ToolStatus 'Descargando e instalando Partidas...'
try {
    if (-not (Install-Partidas)) { Write-PartidasLog "Partidas $(Get-PartidasVersion) ya estaba al día" }
} catch {
    # Ya instalada por su cuenta: sin internet (o sin releases) vale la que hay
    if (-not (Get-PartidasExe)) { throw }
    Write-PartidasLog "No se ha podido buscar una versión nueva: $($_.Exception.Message)"
}

$user     = Get-CurrentUserId
$action   = New-HiddenTaskAction (Join-Path $PSScriptRoot 'Partidas.ps1')
$trigger  = New-ScheduledTaskTrigger -AtLogOn -User $user
$settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit (New-TimeSpan -Minutes 1)
Register-ScheduledTask -TaskName 'PcToolkitSaves' -Action $action -Trigger $trigger -Settings $settings `
    -Description 'PC Toolkit: arranca Partidas oculto en la bandeja para que siga guardando tus partidas' -Force | Out-Null
