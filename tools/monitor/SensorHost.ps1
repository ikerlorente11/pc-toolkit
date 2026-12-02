# SensorHost.ps1 - Parte con administrador del Monitor: la tarea "PcToolkitMonitorSensors" (privilegios máximos,
# la lanza la ventana sin aviso de UAC). Setup.ps1 la copia a %ProgramFiles%\PC Toolkit\Monitor con
# LibreHardwareMonitor (lhm\) y PresentMon, y se ejecuta desde allí.
#
# Cada segundo lee lo que la ventana pide en request.txt (pid=<ventana>, wants=cpu.temp,fps...) y deja las
# lecturas en sensors.txt (clave=valor). Solo abre lo que hace falta: LibreHardwareMonitor para las
# temperaturas, consumos, relojes y ventiladores, y PresentMon solo mientras se piden FPS. Se cierra sola cuando
# la ventana se cierra o deja de pedir cosas.

$ErrorActionPreference = 'Stop'
# Mismo usuario que la ventana (con permisos elevados): su %LOCALAPPDATA% es el mismo
$DataDir = Join-Path $env:LOCALAPPDATA 'PcToolkit\data\monitor'
$Request = Join-Path $DataDir 'request.txt'
$Output  = Join-Path $DataDir 'sensors.txt'
$Log     = Join-Path $DataDir 'SensorHost.log'
function Write-HostLog([string]$Text) { Add-Content $Log "$(Get-Date -Format 'yyyy-MM-dd HH:mm:ss') $Text" -Encoding UTF8 }

$mutex = New-Object Threading.Mutex($false, 'Global\PcToolkit.Monitor.Sensors')
try { if (-not $mutex.WaitOne(0)) { exit } } catch [Threading.AbandonedMutexException] {}

$Inv = [Globalization.CultureInfo]::InvariantCulture
$pc = $null; $opened = $false; $flags = $null; $frames = $null; $pmStartAt = [DateTime]::MinValue

function Read-Request {
    if (-not [IO.File]::Exists($Request)) { return $null }
    if (([DateTime]::UtcNow - [IO.File]::GetLastWriteTimeUtc($Request)).TotalSeconds -gt 10) { return $null }
    $r = @{}
    foreach ($line in [IO.File]::ReadAllLines($Request)) {
        $i = $line.IndexOf('=')
        if ($i -gt 0) { $r[$line.Substring(0, $i)] = $line.Substring($i + 1) }
    }
    $pidValue = 0
    if (-not [int]::TryParse([string]$r.pid, [ref]$pidValue)) { return $null }
    try { [void][Diagnostics.Process]::GetProcessById($pidValue) } catch { return $null }   # la ventana ya no está
    $r.wants = @(([string]$r.wants -split ',') | Where-Object { $_ })
    $r
}

function Update-Hardware($Hardware) {
    $Hardware.Update()
    foreach ($sub in $Hardware.SubHardware) { Update-Hardware $sub }
}

function Get-Sensors($Hardware) {
    foreach ($s in $Hardware.Sensors) { $s }
    foreach ($sub in $Hardware.SubHardware) { Get-Sensors $sub }
}

function Format-Number($Value, [string]$Format = '0.0') { ([double]$Value).ToString($Format, $Inv) }

# Ventilador de los ThinkPad: no lo publica Windows ni lo ve LibreHardwareMonitor; lo lleva el controlador
# interno (EC) de Lenovo, que da las rpm en sus registros 0x84 (bajo) y 0x85 (alto). Solo se LEE, con la clase de
# LibreHardwareMonitor que habla con el EC por el protocolo de ACPI y su candado (como TPFanControl).
$script:thinkPad = $false
try { $script:thinkPad = [string](Get-CimInstance Win32_ComputerSystemProduct).Version -match 'ThinkPad' } catch {}
$script:ecFailed = $false
function Read-ThinkPadFan {
    if (-not $script:thinkPad -or $script:ecFailed) { return $null }
    try {
        $ec = New-Object LibreHardwareMonitor.Hardware.Motherboard.Lpc.EC.WindowsEmbeddedControllerIO
        try {
            $data = New-Object byte[] 2
            $ec.Read([uint16[]]@(0x84, 0x85), $data)
            $rpm = [int]$data[0] + 256 * [int]$data[1]
            if ($rpm -lt 12000) { return $rpm }   # 0xFFFF y valores raros: lectura mala
        } finally { $ec.Dispose() }
    } catch {
        $script:ecFailed = $true
        Write-HostLog "No se puede leer el ventilador del ThinkPad: $($_.Exception.Message)"
    }
    $null
}

try {
    Add-Type -Path (Join-Path $PSScriptRoot 'FrameStats.cs')
    [void][Reflection.Assembly]::LoadFrom((Join-Path $PSScriptRoot 'lhm\LibreHardwareMonitorLib.dll'))
    $frames = New-Object PcToolkit.Monitor.FrameStats
    $presentMon = Join-Path $PSScriptRoot 'PresentMon.exe'
    Write-HostLog "Sensores en marcha$(if ($script:thinkPad) { ' (ThinkPad: ventilador por el EC)' })"

    while ($true) {
        $req = Read-Request
        if (-not $req) { break }
        $w = $req.wants
        $needCpu  = [bool]($w | Where-Object { $_ -in 'cpu.temp', 'cpu.power', 'cpu.clock' })
        $needFan  = $w -contains 'fan'
        $needDisk = $w -contains 'disk.temp'
        $needGpu  = $w -contains 'gpu.temp'
        $f = "$needCpu$needFan$needDisk$needGpu"
        if ($f -ne $flags) {
            $flags = $f
            if ($opened) { $pc.Close(); $opened = $false }
            if ($needCpu -or $needFan -or $needDisk -or $needGpu) {
                $pc = New-Object LibreHardwareMonitor.Hardware.Computer
                $pc.IsCpuEnabled = $needCpu
                $pc.IsMotherboardEnabled = $needFan
                $pc.IsControllerEnabled = $needFan
                $pc.IsStorageEnabled = $needDisk
                $pc.IsGpuEnabled = $needGpu
                $pc.Open()
                $opened = $true
            }
        }

        $o = New-Object Collections.Generic.List[string]
        $o.Add("at=$([DateTime]::UtcNow.ToString('o'))")
        if ($opened) {
            foreach ($hw in $pc.Hardware) { Update-Hardware $hw }
            foreach ($hw in $pc.Hardware) {
                $type = [string]$hw.HardwareType
                $list = @(Get-Sensors $hw | Where-Object { $null -ne $_.Value })
                if ($type -eq 'Cpu') {
                    $temps = @($list | Where-Object { [string]$_.SensorType -eq 'Temperature' -and $_.Name -notlike '*Distance*' })
                    $t = $null
                    foreach ($name in 'CPU Package', 'Core (Tctl/Tdie)', 'Core (Tctl)', 'Tdie', 'Core Max') {
                        $t = $temps | Where-Object Name -eq $name | Select-Object -First 1
                        if ($t) { break }
                    }
                    if (-not $t) { $t = $temps | Sort-Object Value -Descending | Select-Object -First 1 }
                    if ($t -and $t.Value -gt 0) { $o.Add("cpu.temp=$(Format-Number $t.Value)") }
                    $pw = $list | Where-Object { [string]$_.SensorType -eq 'Power' -and $_.Name -in 'CPU Package', 'Package' } | Select-Object -First 1
                    if ($pw -and $pw.Value -gt 0) { $o.Add("cpu.power=$(Format-Number $pw.Value)") }
                    $clocks = @($list | Where-Object { [string]$_.SensorType -eq 'Clock' -and $_.Name -match 'Core #\d' -and $_.Value -gt 0 })
                    if ($clocks) { $o.Add("cpu.clock=$(Format-Number (($clocks | Measure-Object Value -Average).Average) '0')") }
                } elseif ($type -eq 'Storage' -and $needDisk) {
                    $t = $list | Where-Object { [string]$_.SensorType -eq 'Temperature' } | Select-Object -First 1
                    if ($t) { $script:diskTemp = [Math]::Max([double]$script:diskTemp, [double]$t.Value) }
                } elseif ($type -like 'Gpu*' -and $needGpu) {
                    $t = $list | Where-Object { [string]$_.SensorType -eq 'Temperature' -and $_.Name -eq 'GPU Core' } | Select-Object -First 1
                    if ($t) { $o.Add("gpu.temp=$(Format-Number $t.Value)") }
                }
                if ($needFan) {
                    $fan = $list | Where-Object { [string]$_.SensorType -eq 'Fan' -and $_.Value -gt 0 } | Sort-Object Value -Descending | Select-Object -First 1
                    if ($fan) { $script:fanMax = [Math]::Max([double]$script:fanMax, [double]$fan.Value) }
                }
            }
            if ($script:diskTemp) { $o.Add("disk.temp=$(Format-Number $script:diskTemp)") }
            if ($script:fanMax) { $o.Add("fan=$(Format-Number $script:fanMax '0')") }
            elseif ($needFan) { $rpm = Read-ThinkPadFan; if ($null -ne $rpm) { $o.Add("fan=$rpm") } }   # 0 rpm: parado
            $script:diskTemp = 0; $script:fanMax = 0
        }

        if ($w | Where-Object { $_ -in 'fps', 'frametime', 'fps.low' }) {
            # Si PresentMon se cierra solo (sin permisos, otro error), se apunta por qué y no se insiste hasta dentro de 30 s
            if (-not $frames.Running -and ([DateTime]::UtcNow - $pmStartAt).TotalSeconds -ge 30) {
                if ($pmStartAt -ne [DateTime]::MinValue -and $frames.LastError) { Write-HostLog "PresentMon se cerró: $($frames.LastError)" }
                $pmStartAt = [DateTime]::UtcNow
                $frames.Start($presentMon)
                Write-HostLog 'PresentMon en marcha'
            }
            $fps = 0.0; $ft = 0.0; $low = 0.0; $app = $null
            if ($frames.Read([ref]$fps, [ref]$ft, [ref]$low, [ref]$app)) {
                $o.Add("fps=$(Format-Number $fps '0')"); $o.Add("frametime=$(Format-Number $ft '0.00')"); $o.Add("fps.low=$(Format-Number $low '0')")
                if ($app) { $o.Add("fps.app=$app") }
            }
        } elseif ($frames.Running) { $frames.Stop() }

        $tmp = "$Output.tmp"
        [IO.File]::WriteAllLines($tmp, $o)
        if ([IO.File]::Exists($Output)) { [IO.File]::Replace($tmp, $Output, [NullString]::Value) } else { [IO.File]::Move($tmp, $Output) }
        Start-Sleep -Milliseconds 1000
    }
} catch {
    Write-HostLog "ERROR: $($_.Exception.Message)"
} finally {
    if ($frames) { if ($frames.LastError) { Write-HostLog "PresentMon: $($frames.LastError)" }; $frames.Dispose() }
    if ($opened) { try { $pc.Close() } catch {} }
    Remove-Item $Output -ErrorAction SilentlyContinue
    Write-HostLog 'Sensores parados'
    try { $mutex.ReleaseMutex() } catch {}
}
