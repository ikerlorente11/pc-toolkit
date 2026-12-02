# uninstall.ps1 - Al desinstalar el Monitor, quita (con administrador) su tarea elevada y lo de %ProgramFiles%.

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'common.ps1')

if ((Get-MonitorSetupState) -or (Test-Path $script:MonitorProgramDir)) { Invoke-MonitorElevated 'Remove.ps1' }
