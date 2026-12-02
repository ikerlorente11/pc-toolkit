# Setup.ps1 - Parte con administrador del Monitor (la lanza install.ps1 con UAC, solo si falta o es antigua):
#   1. Instala el driver PawnIO con winget (lo necesita LibreHardwareMonitor para leer la CPU). Si no se puede,
#      se sigue: solo faltarán la temperatura, el consumo y los relojes de la CPU y los ventiladores.
#   2. Descarga LibreHardwareMonitor (MPL 2.0) y PresentMon (MIT) de sus releases oficiales, en versiones fijas
#      y comprobando su SHA-256, a %ProgramFiles%\PC Toolkit\Monitor, con SensorHost.ps1 y FrameStats.cs: ahí
#      solo pueden escribir los administradores, así que nadie puede cambiar lo que ejecuta la tarea elevada.
#   3. Registra la tarea PcToolkitMonitorSensors (privilegios máximos, para el usuario actual), que la ventana
#      lanza después sin aviso de UAC.
param([Parameter(Mandatory)][string]$DataDir)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'   # Invoke-WebRequest va mucho más rápido sin barra
New-Item -ItemType Directory -Force -Path $DataDir | Out-Null
$errFile = Join-Path $DataDir 'elevated-error.txt'
Remove-Item $errFile -ErrorAction SilentlyContinue

$SetupVersion = 1   # = $script:MonitorSetupVersion de common.ps1
$Downloads = @{
    Lhm        = @{ Url = 'https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/releases/download/v0.9.6/LibreHardwareMonitor.zip'
                    Sha = '086d9f1b5a99e643edc2cfaaac16051685b551e4c5ac0b32a57c58c0e529c001' }
    PresentMon = @{ Url = 'https://github.com/GameTechDev/PresentMon/releases/download/v2.6.0/PresentMon-2.6.0-x64.exe'
                    Sha = 'b2a706bc6ad475749e3b7e3409263aa1e6906d45bdcf993f6dbc0f660188f1af' }
}

function Get-Verified([hashtable]$Item, [string]$Path) {
    Invoke-WebRequest $Item.Url -OutFile $Path -UseBasicParsing
    $sha = (Get-FileHash $Path -Algorithm SHA256).Hash.ToLower()
    if ($sha -ne $Item.Sha) { Remove-Item $Path -Force; throw "La descarga de $($Item.Url) no es la esperada (SHA-256 $sha)." }
}

function Test-PawnIO {
    if (Get-Service -Name 'PawnIO' -ErrorAction SilentlyContinue) { return $true }
    foreach ($k in 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*', 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*') {
        if (Get-ItemProperty $k -ErrorAction SilentlyContinue | Where-Object { $_.DisplayName -like 'PawnIO*' }) { return $true }
    }
    $false
}

try {
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    $dir = Join-Path $env:ProgramFiles 'PC Toolkit\Monitor'
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
    $tmp = Join-Path $env:TEMP "pctoolkit-monitor-$PID"
    New-Item -ItemType Directory -Force -Path $tmp | Out-Null

    # 1. PawnIO
    $pawnNote = $null
    if (-not (Test-PawnIO)) {
        $winget = Get-Command winget.exe -ErrorAction SilentlyContinue
        if ($winget) {
            $p = Start-Process $winget.Source -Wait -PassThru -WindowStyle Hidden -ArgumentList @('install', '--id', 'namazso.PawnIO', '--exact',
                '--source', 'winget', '--silent', '--disable-interactivity', '--accept-package-agreements', '--accept-source-agreements')
            if ($p.ExitCode -notin 0, -1978335135, 3010) { $pawnNote = ('winget no pudo instalar PawnIO (código 0x{0:X8})' -f $p.ExitCode) }
        } else { $pawnNote = 'falta winget para instalar PawnIO' }
    }

    # 2. LibreHardwareMonitor y PresentMon
    $zip = Join-Path $tmp 'lhm.zip'
    Get-Verified $Downloads.Lhm $zip
    $lhm = Join-Path $dir 'lhm'
    if (Test-Path $lhm) { Remove-Item $lhm -Recurse -Force }
    Expand-Archive $zip -DestinationPath $lhm -Force
    Get-Verified $Downloads.PresentMon (Join-Path $dir 'PresentMon.exe')
    foreach ($f in 'SensorHost.ps1', 'FrameStats.cs') { Copy-Item (Join-Path $PSScriptRoot $f) $dir -Force }
    Copy-Item (Join-Path $PSScriptRoot '..\..\core\run-hidden.vbs') $dir -Force
    Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue

    # 3. Tarea elevada
    $user = [Security.Principal.WindowsIdentity]::GetCurrent().Name
    Register-ScheduledTask -TaskName 'PcToolkitMonitorSensors' -Force `
        -Action (New-ScheduledTaskAction -Execute 'wscript.exe' -Argument "`"$(Join-Path $dir 'run-hidden.vbs')`" `"$(Join-Path $dir 'SensorHost.ps1')`"") `
        -Principal (New-ScheduledTaskPrincipal -UserId $user -LogonType Interactive -RunLevel Highest) `
        -Settings (New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit ([TimeSpan]::Zero) -MultipleInstances IgnoreNew) `
        -Description 'PC Toolkit: temperaturas de la CPU, ventiladores y FPS para el Monitor (la lanza su ventana)' | Out-Null

    @{ SetupVersion = $SetupVersion; Dir = $dir; PawnIO = (Test-PawnIO); PawnIONote = $pawnNote; At = (Get-Date).ToString('o') } |
        ConvertTo-Json | Set-Content (Join-Path $DataDir 'state.json') -Encoding UTF8
    exit 0
} catch {
    $_.Exception.Message | Set-Content $errFile -Encoding UTF8
    exit 1
}
