# install.ps1 - Instala la herramienta Files (lo llaman el instalador global y el gestor).
# Si Files no está instalado, lo instala con winget para el usuario actual (sin permisos de administrador).
# La tarea no arranca nada al iniciar sesión: al activar la herramienta, hace a Files el explorador predeterminado.

$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot '..\..\core\Toolkit.psm1')
. (Join-Path $PSScriptRoot 'common.ps1')

if (-not (Get-FilesPackage)) {
    Set-ToolStatus 'Descargando e instalando Files...'
    Install-Files
}

$action   = New-HiddenTaskAction (Join-Path $PSScriptRoot 'Files.ps1')
$settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit (New-TimeSpan -Minutes 1)
Register-ScheduledTask -TaskName 'PcToolkitFiles' -Action $action -Settings $settings `
    -Description 'PC Toolkit: hace a Files el explorador de archivos predeterminado (carpetas y Win+E)' -Force | Out-Null
