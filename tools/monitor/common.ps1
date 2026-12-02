# common.ps1 - Catálogo de datos, perfiles y configuración del Monitor, y su parte con administrador. Lo cargan
# con "." Monitor.ps1 (la ventana), install.ps1, uninstall.ps1, hotkey.ps1 y, dentro del gestor, settings.ps1 y
# home.ps1. Funciones "script:" para que sigan vivas en los botones del gestor.
#
# Cómo funciona:
#   - Monitor.ps1 (la tarea PcToolkitMonitor, al iniciar sesión) es la ventana: lee lo que no necesita permisos
#     (Monitor.cs) y lo pinta encima de todo. Lee data\monitor\config.json cada poco: el gestor y el atajo solo
#     cambian ese archivo.
#   - Lo que necesita administrador (temperatura, consumo y relojes de la CPU, ventiladores, temperatura de los
#     discos y FPS) lo lee SensorHost.ps1 con LibreHardwareMonitor (driver PawnIO) y PresentMon, en la tarea
#     elevada PcToolkitMonitorSensors. La ventana la lanza (sin UAC) cuando el perfil pide alguno de esos datos;
#     le dice qué quiere en request.txt y la tarea responde en sensors.txt. Se cierra sola si la ventana se cierra.
#   - Setup.ps1 (con UAC, una vez) instala PawnIO con winget, copia LibreHardwareMonitor, PresentMon y
#     SensorHost.ps1 a %ProgramFiles%\PC Toolkit\Monitor (solo los administradores pueden cambiarlos) y registra
#     la tarea elevada.

if (-not ('PcToolkit.Monitor.Sensors' -as [type])) {
    Add-Type -AssemblyName PresentationCore, WindowsBase
    $refs = [Windows.Interop.HwndSource].Assembly.Location, [Windows.Threading.Dispatcher].Assembly.Location
    Import-ToolkitType 'PcToolkit.Monitor.Sensors' -Path (Join-Path $PSScriptRoot 'Monitor.cs') -ReferencedAssemblies $refs
}
$script:MonitorDir  = $PSScriptRoot
$script:MonitorData = Join-Path $env:LOCALAPPDATA 'PcToolkit\data\monitor'
$script:MonitorConfigFile  = Join-Path $script:MonitorData 'config.json'
# Datos que este PC ha dado alguna vez (uno por línea): los que nunca ha dado no salen en la ventana (un
# sobremesa sin batería, una gráfica que no dice cómo va su ventilador...). Lo apunta la ventana al leerlos.
$script:MonitorSeenFile    = Join-Path $script:MonitorData 'seen.txt'
$script:MonitorSensorsTask = 'PcToolkitMonitorSensors'
$script:MonitorProgramDir  = Join-Path $env:ProgramFiles 'PC Toolkit\Monitor'
# Versión de lo que instala Setup.ps1: si la instalada es anterior, install.ps1 lo repite (con UAC).
# Súbela al cambiar SensorHost.ps1, FrameStats.cs o las versiones de LibreHardwareMonitor / PresentMon.
$script:MonitorSetupVersion = 2

# Grupos (en este orden en la ventana) y su color
$script:MonitorGroups = [ordered]@{
    game = @{ Name = 'Juego';   Label = 'FPS';  Color = '#FF7A7A'; Help = 'Del programa que está en primer plano. Si no pinta nada (una ventana quieta), no hay FPS y sale «–».' }
    cpu  = @{ Name = 'CPU';     Label = 'CPU';  Color = '#5AC8FA'; Help = 'El procesador.' }
    gpu  = @{ Name = 'GPU';     Label = 'GPU';  Color = '#7BD88F'; Help = 'La tarjeta gráfica.' }
    ram  = @{ Name = 'Memoria'; Label = 'RAM';  Color = '#F7B955'; Help = 'La memoria RAM.' }
    disk = @{ Name = 'Disco';   Label = 'DISCO'; Color = '#C792EA'; Help = 'Todos los discos juntos.' }
    net  = @{ Name = 'Red';     Label = 'RED';  Color = '#4FD1C5'; Help = 'Todas las conexiones de red juntas.' }
    sys  = @{ Name = 'Sistema'; Label = 'PC';   Color = '#B8B8B8'; Help = 'El resto del PC.' }
}

# Datos: grupo, nombre en los ajustes, prefijo y unidad en la ventana, ancho del número (en cifras), si lo lee la
# tarea con administrador (Host), umbrales de aviso (amarillo) y peligro (rojo) (con Low, avisa por debajo) y qué es
# (Help: sale en los ajustes y al pasar el ratón por la ventana).
$script:MonitorMetrics = [ordered]@{
    'fps'         = @{ Group = 'game'; Name = 'FPS';                       Unit = 'fps'; Digits = 3; Host = $true; Warn = 50; Crit = 30; Low = $true; Help = 'Fotogramas por segundo del programa en primer plano. Cuantos más, más fluido; por debajo de 30 se nota a saltos.' }
    'frametime'   = @{ Group = 'game'; Name = 'Tiempo por fotograma';      Unit = 'ms';  Digits = 4; Host = $true; Help = 'Lo que tarda en pintarse cada fotograma, en milisegundos: 16,7 ms son 60 FPS. Si da picos, hay tirones.' }
    'fps.low'     = @{ Group = 'game'; Name = '1 % más lentos (FPS)';      Unit = '1% low'; Digits = 3; Host = $true; Warn = 40; Crit = 25; Low = $true; Help = 'Los FPS del 1 % de fotogramas más lentos de los últimos 5 segundos. Si queda muy por debajo de los FPS, hay tirones aunque la media sea buena (en la ventana, «1% low»).' }
    'cpu.load'    = @{ Group = 'cpu';  Name = 'Uso';                       Unit = '%';   Digits = 3; Warn = 85; Crit = 95; Help = 'Cuánto trabaja el procesador, de media entre todos sus núcleos.' }
    'cpu.temp'    = @{ Group = 'cpu';  Name = 'Temperatura';               Unit = '°C';  Digits = 3; Host = $true; Warn = 80; Crit = 90; Help = 'Temperatura del procesador. Con carga, hasta unos 80 °C es normal; por encima de 90 °C baja de velocidad para no calentarse más.' }
    'cpu.clock'   = @{ Group = 'cpu';  Name = 'Frecuencia';                Unit = 'GHz'; Digits = 3; Help = 'Velocidad a la que va ahora el procesador: sube con carga y baja en reposo para ahorrar.' }
    'cpu.power'   = @{ Group = 'cpu';  Name = 'Consumo';                   Unit = 'W';   Digits = 3; Host = $true; Help = 'Lo que consume el procesador en este momento, en vatios.' }
    'gpu.load'    = @{ Group = 'gpu';  Name = 'Uso';                       Unit = '%';   Digits = 3; Warn = 90; Crit = 99; Help = 'Cuánto trabaja la tarjeta gráfica. Si en un juego va al 99 %, es la gráfica la que pone el límite de FPS.' }
    'gpu.temp'    = @{ Group = 'gpu';  Name = 'Temperatura';               Unit = '°C';  Digits = 3; Warn = 80; Crit = 88; Help = 'Temperatura de la tarjeta gráfica. Con carga, hasta unos 80 °C es normal.' }
    'gpu.vram'    = @{ Group = 'gpu';  Name = 'Memoria de vídeo';          Unit = 'GB';  Digits = 4; Help = 'Memoria de la tarjeta gráfica ocupada, y la que tiene en total. Si se llena, los juegos dan tirones.' }
    'gpu.clock'   = @{ Group = 'gpu';  Name = 'Frecuencia';                Unit = 'MHz'; Digits = 4; Help = 'Velocidad del chip de la tarjeta gráfica ahora mismo.' }
    'gpu.power'   = @{ Group = 'gpu';  Name = 'Consumo';                   Unit = 'W';   Digits = 3; Help = 'Lo que consume la tarjeta gráfica en este momento, en vatios.' }
    'gpu.fan'     = @{ Group = 'gpu';  Name = 'Ventilador';                Prefix = 'vent'; Unit = '%'; Digits = 3; Help = 'Velocidad del ventilador de la gráfica, en % de su máximo.' }
    'ram.load'    = @{ Group = 'ram';  Name = 'Uso';                       Unit = '%';   Digits = 3; Warn = 85; Crit = 95; Help = 'Parte de la memoria RAM que está ocupada.' }
    'ram.used'    = @{ Group = 'ram';  Name = 'En uso';                    Unit = 'GB';  Digits = 4; Help = 'Memoria RAM ocupada, y la que tiene el PC en total. Si se llena, todo va más lento.' }
    'disk.active' = @{ Group = 'disk'; Name = 'Actividad';                 Unit = '%';   Digits = 3; Warn = 90; Crit = 99; Help = 'Tiempo que los discos pasan ocupados leyendo o escribiendo. Al 100 %, todo espera al disco.' }
    'disk.read'   = @{ Group = 'disk'; Name = 'Lectura';                   Prefix = 'L'; Unit = 'MB/s'; Digits = 4; Help = 'Lo que se lee de los discos por segundo (L).' }
    'disk.write'  = @{ Group = 'disk'; Name = 'Escritura';                 Prefix = 'E'; Unit = 'MB/s'; Digits = 4; Help = 'Lo que se escribe en los discos por segundo (E).' }
    'disk.temp'   = @{ Group = 'disk'; Name = 'Temperatura';               Unit = '°C';  Digits = 3; Host = $true; Warn = 60; Crit = 70; Help = 'Temperatura del disco más caliente.' }
    'net.down'    = @{ Group = 'net';  Name = 'Bajada';                    Prefix = '↓'; Unit = 'MB/s'; Digits = 4; Help = 'Lo que se descarga por segundo, sumando todas las conexiones (↓).' }
    'net.up'      = @{ Group = 'net';  Name = 'Subida';                    Prefix = '↑'; Unit = 'MB/s'; Digits = 4; Help = 'Lo que se sube por segundo, sumando todas las conexiones (↑).' }
    'fan'         = @{ Group = 'sys';  Name = 'Ventiladores';              Unit = 'rpm'; Digits = 4; Host = $true; Help = 'Velocidad del ventilador más rápido de la placa o la caja, en vueltas por minuto.' }
    'bat.level'   = @{ Group = 'sys';  Name = 'Batería';                   Prefix = 'bat'; Unit = '%'; Digits = 3; Warn = 20; Crit = 10; Low = $true; Help = 'Carga de la batería; con ⚡, está enchufado.' }
    'time'        = @{ Group = 'sys';  Name = 'Hora';                      Unit = '';    Digits = 5; Help = 'La hora.' }
}

$script:MonitorSizes = [ordered]@{ small = 'Pequeño'; medium = 'Mediano'; large = 'Grande' }
$script:MonitorFontSizes = @{ small = 11.5; medium = 13.5; large = 16.5 }

function script:New-MonitorProfile([string]$Id, [string]$Name, [string]$Hotkey, [string[]]$Metrics, [string]$Layout = 'vertical') {
    [ordered]@{ Id = $Id; Name = $Name; Hotkey = $Hotkey; Metrics = $Metrics; Layout = $Layout; Size = 'medium'; Opacity = 80; Position = $null }
}

function script:Get-MonitorDefaultProfiles {
    @(
        (New-MonitorProfile 'juegos' 'Juegos' 'Ctrl+Shift+Alt+1' @('fps', 'frametime', 'fps.low', 'cpu.load', 'cpu.temp', 'gpu.load', 'gpu.temp', 'gpu.vram', 'ram.used'))
        (New-MonitorProfile 'trabajo' 'Trabajo' 'Ctrl+Shift+Alt+2' @('cpu.load', 'ram.load', 'disk.active', 'net.down', 'net.up') 'horizontal')
        (New-MonitorProfile 'completo' 'Completo' 'Ctrl+Shift+Alt+3' @($script:MonitorMetrics.Keys))
    )
}

function script:Get-MonitorConfig {
    $c = $null
    if ([IO.File]::Exists($script:MonitorConfigFile)) {
        try { $c = [IO.File]::ReadAllText($script:MonitorConfigFile, [Text.Encoding]::UTF8) | ConvertFrom-Json } catch {}
    }
    $profiles = @()
    foreach ($p in @($c.Profiles)) {
        if (-not $p -or -not $p.Id) { continue }
        $pos = if ($p.Position -and $null -ne $p.Position.X) {
            [ordered]@{ X = [double]$p.Position.X; Y = [double]$p.Position.Y; Right = [bool]$p.Position.Right; Bottom = [bool]$p.Position.Bottom }
        }
        $profiles += [ordered]@{
            Id       = [string]$p.Id
            Name     = if ($p.Name) { [string]$p.Name } else { 'Perfil' }
            Hotkey   = [string]$p.Hotkey
            Metrics  = @($p.Metrics | Where-Object { $script:MonitorMetrics.Contains([string]$_) } | ForEach-Object { [string]$_ })
            Layout   = if ($p.Layout -eq 'horizontal') { 'horizontal' } else { 'vertical' }
            Size     = if ($script:MonitorSizes.Contains([string]$p.Size)) { [string]$p.Size } else { 'medium' }
            Opacity  = if ($null -ne $p.Opacity) { [Math]::Max(0, [Math]::Min(100, [int]$p.Opacity)) } else { 80 }
            Position = $pos
        }
    }
    if (-not $profiles) { $profiles = Get-MonitorDefaultProfiles }
    $active = [string]$c.Active
    if (-not ($profiles | Where-Object { $_.Id -eq $active })) { $active = $profiles[0].Id }
    [ordered]@{
        Visible      = if ($null -ne $c.Visible) { [bool]$c.Visible } else { $true }
        ClickThrough = [bool]$c.ClickThrough
        Interval     = if ([int]$c.Interval -in 500, 1000, 2000) { [int]$c.Interval } else { 1000 }
        NextHotkey   = if ($null -ne $c.NextHotkey) { [string]$c.NextHotkey } else { 'Ctrl+Shift+Alt+O' }
        Active       = $active
        Profiles     = $profiles
    }
}

function script:Save-MonitorConfig($Config) {
    [void][IO.Directory]::CreateDirectory($script:MonitorData)
    $json = $Config | ConvertTo-Json -Depth 5
    # A otro archivo y se cambia por el bueno: la ventana lo lee a menudo y no debe pillarlo a medias
    $tmp = "$script:MonitorConfigFile.$PID.tmp"
    [IO.File]::WriteAllText($tmp, $json, (New-Object Text.UTF8Encoding($false)))
    # [NullString]: con $null, PowerShell pasa "" y Replace falla ("la ruta no tiene un formato válido")
    if ([IO.File]::Exists($script:MonitorConfigFile)) { [IO.File]::Replace($tmp, $script:MonitorConfigFile, [NullString]::Value) }
    else { [IO.File]::Move($tmp, $script:MonitorConfigFile) }
}

# Cambia algo de la configuración y la guarda: & $Change $config
function script:Update-MonitorConfig([scriptblock]$Change) {
    $cfg = Get-MonitorConfig
    & $Change $cfg
    Save-MonitorConfig $cfg
}

function script:Get-MonitorProfile($Config, [string]$Id) {
    if (-not $Id) { $Id = $Config.Active }
    $Config.Profiles | Where-Object { $_.Id -eq $Id } | Select-Object -First 1
}

# --- Parte con administrador ---

function script:Get-MonitorSetupState {
    $path = Join-Path $script:MonitorData 'state.json'
    if (Test-Path $path) { try { Get-Content $path -Raw -Encoding UTF8 | ConvertFrom-Json } catch {} }
}

# La tarea elevada existe y lo instalado es de esta versión
function script:Test-MonitorSetupCurrent {
    $s = Get-MonitorSetupState
    if (-not $s -or [int]$s.SetupVersion -lt $script:MonitorSetupVersion) { return $false }
    try {
        $svc = New-Object -ComObject Schedule.Service
        $svc.Connect()
        [void]$svc.GetFolder('\').GetTask($script:MonitorSensorsTask)
        $true
    } catch { $false }
}

# Lanza Setup.ps1 / Remove.ps1 con permisos de administrador (aviso de UAC) y espera
function script:Invoke-MonitorElevated([string]$Script) {
    [void][IO.Directory]::CreateDirectory($script:MonitorData)
    try {
        $p = Start-Process powershell.exe -Verb RunAs -Wait -PassThru -WindowStyle Hidden -ArgumentList @(
            '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$(Join-Path $script:MonitorDir $Script)`"",
            '-DataDir', "`"$script:MonitorData`"")
    } catch { throw 'No se concedieron permisos de administrador.' }
    if ($p.ExitCode -ne 0) {
        $err = Join-Path $script:MonitorData 'elevated-error.txt'
        $msg = if (Test-Path $err) { (Get-Content $err -Raw -Encoding UTF8).Trim() } else { "código $($p.ExitCode)" }
        throw "No se pudo completar la parte con administrador: $msg"
    }
}

function script:Get-MonitorSeen {
    $set = New-Object 'System.Collections.Generic.HashSet[string]'
    [void]$set.Add('time')
    if (Test-Path $script:MonitorSeenFile) {
        foreach ($l in [IO.File]::ReadAllLines($script:MonitorSeenFile)) { if ($l.Trim()) { [void]$set.Add($l.Trim()) } }
    }
    , $set
}

function script:Write-MonitorLog([string]$Text) {
    [void][IO.Directory]::CreateDirectory($script:MonitorData)
    Add-Content (Join-Path $script:MonitorData 'Monitor.log') "$(Get-Date -Format 'yyyy-MM-dd HH:mm:ss') $Text" -Encoding UTF8
}

# Lecturas de la tarea elevada (sensors.txt: clave=valor), o $null si no hay o son de hace más de 6 s
function script:Read-MonitorHostValues {
    $file = Join-Path $script:MonitorData 'sensors.txt'
    try {
        $info = New-Object IO.FileInfo $file
        if (-not $info.Exists -or ([DateTime]::UtcNow - $info.LastWriteTimeUtc).TotalSeconds -gt 6) { return $null }
        $h = @{}
        foreach ($line in [IO.File]::ReadAllLines($file)) {
            $i = $line.IndexOf('=')
            if ($i -gt 0) { $h[$line.Substring(0, $i)] = $line.Substring($i + 1) }
        }
        $h
    } catch { $null }
}

# "Ctrl+Shift+Alt+1" -> @(modificadores, tecla virtual) para RegisterHotKey (como el gestor)
function script:ConvertFrom-MonitorHotkey([string]$Text) {
    $mods = 0; $vk = 0
    foreach ($part in $Text -split '\+') {
        $p = $part.Trim().ToUpper()
        if ($p -in 'CTRL', 'CONTROL') { $mods = $mods -bor 2 }
        elseif ($p -eq 'ALT')   { $mods = $mods -bor 1 }
        elseif ($p -eq 'SHIFT') { $mods = $mods -bor 4 }
        elseif ($p -eq 'WIN')   { $mods = $mods -bor 8 }
        elseif ($p -match '^F(\d{1,2})$') { $vk = 0x6F + [int]$Matches[1] }
        elseif ($p -match '^[A-Z0-9]$')   { $vk = [int][char]$p }
    }
    @($mods, $vk)
}

function script:Format-MonitorHotkey([string]$Keys) {
    if (-not $Keys) { return 'Sin atajo' }
    (($Keys -split '\+') | ForEach-Object { $_.Trim() }) -join ' + '
}
