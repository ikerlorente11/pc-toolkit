# install.ps1 - Instala la herramienta Arke (lo llaman el instalador global y el gestor).
# Si Arke no está, descarga su última versión estable de GitHub, comprueba su SHA-256 y la instala para el usuario
# actual (sin permisos de administrador). Ya instalado no se toca: se actualiza solo.
# La tarea, al iniciar sesión y al activar la herramienta, hace a Arke el explorador predeterminado y lo deja en
# segundo plano.

$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot '..\..\core\Toolkit.psm1')
. (Join-Path $PSScriptRoot 'common.ps1')

if (-not (Get-ArkeExe)) {
    Set-ToolStatus 'Descargando e instalando Arke...'
    Install-Arke
}

$user     = Get-CurrentUserId
$action   = New-HiddenTaskAction (Join-Path $PSScriptRoot 'Arke.ps1')
$trigger  = New-ScheduledTaskTrigger -AtLogOn -User $user
$settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit (New-TimeSpan -Minutes 2)
Register-ScheduledTask -TaskName 'PcToolkitArke' -Action $action -Trigger $trigger -Settings $settings `
    -Description 'PC Toolkit: hace a Arke el explorador de archivos predeterminado (carpetas y Win+E) y lo deja en segundo plano' -Force | Out-Null
