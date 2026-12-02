# install.ps1 - Instala el Monitor (lo llaman el instalador global y el gestor).
# La ventana es para el usuario, sin permisos. Las temperaturas de la CPU, los ventiladores y los FPS necesitan
# una parte con administrador (Setup.ps1): se pide UAC solo si falta o es antigua, y si se rechaza el Monitor se
# instala igual, sin esos datos (se puede repetir desde sus ajustes).

$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot '..\..\core\Toolkit.psm1')
. (Join-Path $PSScriptRoot 'common.ps1')

New-Item -ItemType Directory -Force -Path $script:MonitorData | Out-Null
if (-not (Test-MonitorSetupCurrent)) {
    Set-ToolStatus 'Temperaturas y FPS: acepta el aviso de permisos de Windows...'
    try { Invoke-MonitorElevated 'Setup.ps1'; Write-MonitorLog 'Parte con administrador instalada' }
    catch { Write-MonitorLog "Sin la parte con administrador: $($_.Exception.Message)" }
}

Register-ScheduledTask -TaskName 'PcToolkitMonitor' -Force `
    -Action (New-HiddenTaskAction (Join-Path $PSScriptRoot 'Monitor.ps1')) `
    -Trigger (New-ScheduledTaskTrigger -AtLogOn -User (Get-CurrentUserId)) `
    -Settings (New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit ([TimeSpan]::Zero)) `
    -Description 'PC Toolkit: ventana del Monitor (CPU, GPU, memoria, FPS, temperaturas...) siempre encima' | Out-Null
