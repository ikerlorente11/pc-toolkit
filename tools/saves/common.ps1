# common.ps1 - Configuración, estado y registro de Partidas. Lo cargan con "." todos sus scripts y, dentro del
# gestor, settings.ps1 y home.ps1 (funciones "script:" para que sigan vivas en los botones).
#
# En data\saves: config.json (lo elegido), state.json (sistemas y juegos encontrados), history\ (versiones de cada
# juego), names.json (nombres de juegos de emulador), busy.json (lo que se está haciendo), error.txt (el último
# error), engine\ (la configuración de Ludusavi) y bin\ (ludusavi.exe). Las copias van aparte, en config.Folder.

$script:SavesDir  = $PSScriptRoot
$script:SavesData = if ($env:PCTOOLKIT_SAVES_DATA) { $env:PCTOOLKIT_SAVES_DATA } else { Join-Path $env:LOCALAPPDATA 'PcToolkit\data\saves' }
$script:SavesExe  = Join-Path $script:SavesData 'bin\ludusavi.exe'

function script:Read-SavesJson([string]$Name) {
    $path = Join-Path $script:SavesData $Name
    # Otro proceso puede estar cambiándolo justo ahora: se reintenta
    for ($i = 0; $i -lt 3 -and [IO.File]::Exists($path); $i++) {
        try { return ([IO.File]::ReadAllText($path) | ConvertFrom-Json) } catch { Start-Sleep -Milliseconds 40 }
    }
}

function script:Write-SavesJson([string]$Name, $Value) {
    $path = Join-Path $script:SavesData $Name
    [void][IO.Directory]::CreateDirectory((Split-Path $path))
    $tmp = "$path.$PID.tmp"
    [IO.File]::WriteAllText($tmp, (ConvertTo-Json -InputObject $Value -Depth 8 -Compress))
    for ($i = 0; ; $i++) {
        try {
            if ([IO.File]::Exists($path)) { [IO.File]::Replace($tmp, $path, [NullString]::Value) } else { [IO.File]::Move($tmp, $path) }
            return
        } catch { if ($i -ge 20) { throw }; Start-Sleep -Milliseconds 50 }
    }
}

function script:Write-SavesLog([string]$Text) {
    try {
        [void][IO.Directory]::CreateDirectory($script:SavesData)
        $log = Join-Path $script:SavesData 'Saves.log'
        if ((Test-Path $log) -and (Get-Item $log).Length -gt 200KB) { Clear-Content $log }
        Add-Content $log ('{0}  {1}' -f (Get-Date -Format 'yyyy-MM-dd HH:mm:ss'), $Text) -Encoding UTF8
    } catch {}
}

function script:Get-SavesConfig {
    $c = Read-SavesJson 'config.json'
    @{
        Folder     = if ($c.Folder) { [string]$c.Folder } else { Join-Path $env:USERPROFILE 'Partidas guardadas' }
        Versions   = if ($c.Versions) { [int]$c.Versions } else { 50 }    # versiones por juego
        Interval   = if ($c.Interval) { [int]$c.Interval } else { 30 }    # minutos entre versiones de un mismo juego
        Off        = @($c.Off | Where-Object { $_ })                       # sistemas desactivados (id)
        Ignored    = @($c.Ignored | Where-Object { $_ })                   # juegos que no se copian (clave)
        EmuFolders = @($c.EmuFolders | Where-Object { $_ })                # más carpetas donde buscar emuladores
        Names      = $c.Names                                              # nombres puestos a mano: clave -> nombre
        Custom     = @($c.Custom | Where-Object { $_.Name -and $_.Path })  # carpetas de partidas puestas a mano
    }
}

function script:Set-SavesSetting([string]$Name, $Value) {
    $c = Get-SavesConfig
    $c[$Name] = $Value
    Write-SavesJson 'config.json' $c
}

# Añade o quita un valor de una lista de la configuración (Off, Ignored, EmuFolders)
function script:Set-SavesListItem([string]$List, [string]$Value, [bool]$In) {
    $items = @((Get-SavesConfig)[$List] | Where-Object { $_ -ne $Value })
    if ($In) { $items += $Value }
    Set-SavesSetting $List $items
}

# No hacer más copias de un juego (o volver a hacerlas)
function script:Set-SavesIgnored([string]$Key, [bool]$On) { Set-SavesListItem 'Ignored' $Key $On }

# Nombre puesto a mano: de algunos emuladores solo se sabe el código del juego
function script:Rename-SavesGame([string]$Key, [string]$Name) {
    $Name = $Name.Trim()
    if (-not $Name) { return }
    $names = @{}
    $old = (Get-SavesConfig).Names
    if ($old) { $old.PSObject.Properties | ForEach-Object { $names[$_.Name] = $_.Value } }
    $names[$Key] = $Name
    Set-SavesSetting 'Names' $names
    $s = Read-SavesJson 'state.json'
    foreach ($g in $s.Games) { if ($g.Key -eq $Key) { $g.Name = $Name } }
    Write-SavesJson 'state.json' $s
}

function script:Get-SavesState {
    $s = Read-SavesJson 'state.json'
    @{ LastScan = $s.LastScan; Systems = @($s.Systems | Where-Object { $_ }); Games = @($s.Games | Where-Object { $_ }) }
}

function script:Get-SavesHistoryName([string]$Key) {
    $sha = [Security.Cryptography.SHA1]::Create()
    'history\' + (-join ($sha.ComputeHash([Text.Encoding]::UTF8.GetBytes($Key))[0..9] | ForEach-Object { $_.ToString('x2') })) + '.json'
}

# Versiones de un juego, de la más nueva a la más antigua: Id, When (UTC), Bytes, Locked, Comment
function script:Get-SavesHistory([string]$Key) { @((Read-SavesJson (Get-SavesHistoryName $Key)).Versions | Where-Object { $_ }) }

# Lo que se está haciendo ahora (o $null). Si el proceso que lo apuntó ya no está, no cuenta
function script:Get-SavesBusy {
    $b = Read-SavesJson 'busy.json'
    if (-not $b.Pid) { return }
    try { [Diagnostics.Process]::GetProcessById([int]$b.Pid).Dispose(); $b.Text } catch {}
}

function script:Get-SavesError {
    $f = Join-Path $script:SavesData 'error.txt'
    if ([IO.File]::Exists($f)) { try { [IO.File]::ReadAllText($f).Trim() } catch {} }
}

# Firma barata para que el gestor repinte cuando algo cambia
function script:Get-SavesSignature {
    $files = (@('state.json', 'busy.json', 'error.txt', 'config.json') | ForEach-Object {
        [IO.File]::GetLastWriteTimeUtc((Join-Path $script:SavesData $_)).Ticks
    }) -join '|'
    "$files|$(Get-SavesBusy)"   # si el proceso muere a medias, busy.json no cambia
}

# Pide una tarea a Action.ps1 en otro proceso, para no congelar el gestor
function script:Start-SavesAction([hashtable]$Request) {
    $name = "request-$([guid]::NewGuid().ToString('N')).json"
    Write-SavesJson $name $Request
    $psi = New-Object Diagnostics.ProcessStartInfo 'powershell.exe'
    $psi.Arguments = "-NoProfile -ExecutionPolicy Bypass -File `"$(Join-Path $script:SavesDir 'Action.ps1')`" -Request $name"
    $psi.UseShellExecute = $false
    $psi.CreateNoWindow = $true
    $p = [Diagnostics.Process]::Start($psi)
    Write-SavesJson 'busy.json' @{ Pid = $p.Id; Text = 'Empezando...' }
    $p.Dispose()
}

function script:Format-SavesSize([double]$Bytes) {
    if ($Bytes -ge 1GB) { '{0:N1} GB' -f ($Bytes / 1GB) } elseif ($Bytes -ge 1MB) { '{0:N1} MB' -f ($Bytes / 1MB) } else { '{0:N0} KB' -f [Math]::Ceiling($Bytes / 1KB) }
}

function script:ConvertTo-SavesDate($When) {
    if ($When -is [datetime]) { $When.ToLocalTime() }
    else { [datetime]::Parse([string]$When, [Globalization.CultureInfo]::InvariantCulture, 'RoundtripKind').ToLocalTime() }
}

# "Hoy, 17:32", "Ayer, 9:05" o "3 dic 2026, 21:40"
function script:Format-SavesDate($When) {
    $d = ConvertTo-SavesDate $When
    $days = ([datetime]::Today - $d.Date).Days
    if ($days -eq 0) { "Hoy, $($d.ToString('H:mm'))" } elseif ($days -eq 1) { "Ayer, $($d.ToString('H:mm'))" }
    else { $d.ToString('d MMM yyyy, H:mm', [Globalization.CultureInfo]'es-ES') }
}

# --- La app Partidas (app\, Tauri) ---
# El CI de PC Toolkit publica su instalador en las releases con etiqueta "partidas-v<versión>". Se instala para el
# usuario actual, en %LOCALAPPDATA%\Partidas.

function script:Get-PartidasExe {
    $e = Get-ItemProperty 'HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Partidas' -ErrorAction SilentlyContinue
    foreach ($dir in @($(if ($e.InstallLocation) { $e.InstallLocation.Trim('"') }), (Join-Path $env:LOCALAPPDATA 'Partidas'))) {
        if ($dir -and [IO.File]::Exists((Join-Path $dir 'partidas.exe'))) { return (Join-Path $dir 'partidas.exe') }
    }
}
function script:Get-PartidasVersion {
    $exe = Get-PartidasExe
    if ($exe) { ((Get-Item $exe).VersionInfo.ProductVersion -split '\.')[0..2] -join '.' }
}
function script:Test-PartidasRunning { [bool](Get-Process partidas -ErrorAction SilentlyContinue) }
function script:Start-Partidas {
    $exe = Get-PartidasExe
    if (-not $exe) { throw 'La app Partidas no está instalada. Reinstala la herramienta.' }
    Start-Process $exe
}

# La última release de la app. Las de todas las apps del repo van mezcladas: se recorren por páginas
function script:Get-PartidasLatest {
    $release = $null
    for ($page = 1; -not $release -and $page -le 10; $page++) {
        $releases = @((Invoke-RestMethod "https://api.github.com/repos/ikerlorente11/pc-toolkit/releases?per_page=100&page=$page" -UseBasicParsing) | ForEach-Object { $_ })
        $release = $releases | Where-Object { $_.tag_name -like 'partidas-v*' -and -not $_.draft } | Select-Object -First 1
        if ($releases.Count -lt 100) { break }
    }
    if (-not $release) { throw 'No hay ninguna release de la app Partidas todavía.' }
    $asset = $release.assets | Where-Object { $_.name -like '*setup.exe' } | Select-Object -First 1
    if (-not $asset) { throw "La release $($release.tag_name) no trae instalador." }
    [pscustomobject]@{ Version = $release.tag_name -replace '^partidas-v', ''; Url = $asset.browser_download_url; Name = $asset.name }
}

# Descarga e instala (o actualiza) la app en silencio. Solo hacia arriba
function script:Install-Partidas {
    $latest = Get-PartidasLatest
    $current = Get-PartidasVersion
    if ($current -and [version]$current -ge [version]$latest.Version) { return }
    [void][IO.Directory]::CreateDirectory($script:SavesData)
    $setup = Join-Path $script:SavesData $latest.Name
    Invoke-WebRequest $latest.Url -OutFile $setup -UseBasicParsing
    $wasRunning = Test-PartidasRunning
    Get-Process partidas -ErrorAction SilentlyContinue | Stop-Process -Force
    $p = Start-Process $setup -ArgumentList '/S', '/currentuser' -PassThru -Wait
    Remove-Item $setup -ErrorAction SilentlyContinue
    if ($p.ExitCode -ne 0) { throw "El instalador de Partidas terminó con el código $($p.ExitCode)." }
    if (-not (Get-PartidasExe)) { throw 'No se encuentra Partidas después de instalarla.' }
    Write-SavesLog "App Partidas $($latest.Version) instalada"
    if ($wasRunning) { Start-Partidas }
}
