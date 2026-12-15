# install.ps1 - Instala la herramienta rustyfiles (lo llaman el instalador global y el gestor).
# Si rustyfiles no está, descarga su última versión estable de GitHub, comprueba su SHA-256 y la instala para el
# usuario actual (sin permisos de administrador). Ya instalado no se toca: se actualiza solo.
# La tarea no arranca nada al iniciar sesión: al activar la herramienta, hace a rustyfiles el explorador predeterminado.

$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot '..\..\core\Toolkit.psm1')
. (Join-Path $PSScriptRoot 'common.ps1')

if (-not (Get-RustyExe)) {
    Set-ToolStatus 'Descargando e instalando rustyfiles...'
    Install-RustyFiles
}

$action   = New-HiddenTaskAction (Join-Path $PSScriptRoot 'RustyFiles.ps1')
$settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit (New-TimeSpan -Minutes 1)
Register-ScheduledTask -TaskName 'PcToolkitRustyFiles' -Action $action -Settings $settings `
    -Description 'PC Toolkit: hace a rustyfiles el explorador de archivos predeterminado (carpetas y Win+E)' -Force | Out-Null
