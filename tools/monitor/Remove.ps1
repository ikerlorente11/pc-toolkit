# Remove.ps1 - Parte con administrador al desinstalar el Monitor: para la tarea elevada, la borra y quita
# %ProgramFiles%\PC Toolkit\Monitor. El driver PawnIO se queda (lo usan otros programas, como FanControl);
# se quita desde Configuración › Aplicaciones si ya no hace falta.
param([Parameter(Mandatory)][string]$DataDir)

$ErrorActionPreference = 'Stop'
$errFile = Join-Path $DataDir 'elevated-error.txt'
Remove-Item $errFile -ErrorAction SilentlyContinue
try {
    if (Get-ScheduledTask -TaskName 'PcToolkitMonitorSensors' -ErrorAction SilentlyContinue) {
        Stop-ScheduledTask -TaskName 'PcToolkitMonitorSensors' -ErrorAction SilentlyContinue
        Unregister-ScheduledTask -TaskName 'PcToolkitMonitorSensors' -Confirm:$false
    }
    Get-CimInstance Win32_Process -Filter "Name = 'powershell.exe' OR Name = 'PresentMon.exe'" |
        Where-Object { $_.CommandLine -match 'PC Toolkit\\Monitor\\' -or $_.ExecutablePath -match 'PC Toolkit\\Monitor\\' } |
        ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
    $dir = Join-Path $env:ProgramFiles 'PC Toolkit\Monitor'
    if (Test-Path $dir) { Start-Sleep -Milliseconds 500; Remove-Item $dir -Recurse -Force }
    $parent = Join-Path $env:ProgramFiles 'PC Toolkit'
    if ((Test-Path $parent) -and -not (Get-ChildItem $parent -Force)) { Remove-Item $parent -Force }
    Remove-Item (Join-Path $DataDir 'state.json') -ErrorAction SilentlyContinue
    exit 0
} catch {
    $_.Exception.Message | Set-Content $errFile -Encoding UTF8
    exit 1
}
