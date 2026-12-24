# engine.ps1 - El motor de Partidas: prepara la configuración de Ludusavi (tiendas y emuladores de este PC), copia,
# restaura y apunta el resultado en state.json. Lo cargan el vigilante (watch.ps1) y action.ps1.
# Ludusavi (https://github.com/mtkennerly/ludusavi, MIT) sabe dónde guarda cada juego de PC (su lista se actualiza
# sola) y lleva las versiones: copias completas y, entre ellas, solo lo que cambia.

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'common.ps1')
Import-SavesType 'Partidas.Watcher' (Join-Path $PSScriptRoot 'SaveWatcher.cs')
. (Join-Path $PSScriptRoot 'systems.ps1')
. (Join-Path $PSScriptRoot 'timeline.ps1')
Add-Type -AssemblyName System.Web.Extensions

$EngineDir = Join-Path $script:SavesData 'engine'

# Una sola operación a la vez entre el vigilante y lo que se pide desde la app
function Invoke-SavesLocked([string]$Text, [scriptblock]$Block, [int]$WaitSec = 600) {
    $mutex = New-Object Threading.Mutex($false, "$script:SavesScope.Engine")
    try { $got = $mutex.WaitOne($WaitSec * 1000) } catch [Threading.AbandonedMutexException] { $got = $true }
    if (-not $got) { $mutex.Dispose(); throw 'Partidas sigue ocupada con otra tarea. Prueba en un rato.' }
    try {
        Set-SavesBusy $Text
        & $Block
    } finally {
        Remove-Item (Join-Path $script:SavesData 'busy.json') -Force -ErrorAction SilentlyContinue
        $mutex.ReleaseMutex(); $mutex.Dispose()
    }
}
function Set-SavesBusy([string]$Text) { Write-SavesJson 'busy.json' @{ Pid = $PID; Text = $Text } }

function Set-SavesError([string]$Text) {
    $f = Join-Path $script:SavesData 'error.txt'
    if ($Text) { [IO.File]::WriteAllText($f, $Text); Write-SavesLog "ERROR: $Text" } else { Remove-Item $f -Force -ErrorAction SilentlyContinue }
}

# Descarga Ludusavi la primera vez (o al cambiar de versión) y comprueba que es exactamente el esperado
$LudusaviVersion = '0.31.0'
$LudusaviSha256  = 'f47a8ad8c708f01d2eb124704973beffab205e292f5287a10fc4a101f8d68706'
function Install-Ludusavi {
    $mark = Join-Path (Split-Path $script:SavesExe) 'version.txt'
    if ([IO.File]::Exists($script:SavesExe) -and [IO.File]::Exists($mark) -and [IO.File]::ReadAllText($mark).Trim() -eq $LudusaviVersion) { return }
    $doing = (Read-SavesJson 'busy.json').Text
    Set-SavesBusy 'Descargando Ludusavi...'
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    $ProgressPreference = 'SilentlyContinue'
    $tmp = Join-Path $env:TEMP "partidas-ludusavi-$([guid]::NewGuid().ToString('N'))"
    [void][IO.Directory]::CreateDirectory($tmp)
    try {
        $zip = Join-Path $tmp 'ludusavi.zip'
        try { Invoke-WebRequest "https://github.com/mtkennerly/ludusavi/releases/download/v$LudusaviVersion/ludusavi-v$LudusaviVersion-win64.zip" -OutFile $zip -UseBasicParsing }
        catch { throw "No se ha podido descargar Ludusavi, que hace falta para guardar las partidas. ¿Hay internet? ($($_.Exception.Message))" }
        if ((Get-FileHash $zip -Algorithm SHA256).Hash -ne $LudusaviSha256) { throw 'La descarga de Ludusavi no es la esperada. No se ha instalado.' }
        Expand-Archive $zip (Join-Path $tmp 'out')
        [void][IO.Directory]::CreateDirectory((Split-Path $script:SavesExe))
        Copy-Item (Join-Path $tmp 'out\ludusavi.exe') $script:SavesExe -Force
        [IO.File]::WriteAllText($mark, $LudusaviVersion)
    } finally { Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue }
    Set-SavesBusy $doing
}

# Ejecuta Ludusavi y devuelve su JSON como diccionarios. Con prioridad baja: puede haber un juego abierto.
# Su entrada va cerrada: si no, espera a que le lleguen nombres de juegos por ella
function Invoke-Ludusavi([string[]]$Arguments, [switch]$NoJson, [int]$TimeoutSec = 900) {
    Install-Ludusavi
    # Leer su lista de juegos (17 MB) le cuesta casi un segundo, y solo hace falta para buscar partidas: con las copias
    # que ya hay se trabaja con una configuración aparte, sin ella
    $all = if ($Arguments[0] -eq 'backup') { @('--config', $EngineDir, '--try-manifest-update') + $Arguments }
           else { @('--config', (Update-LiteConfig), '--no-manifest-update') + $Arguments }
    $psi = New-Object Diagnostics.ProcessStartInfo $script:SavesExe
    $psi.Arguments = ($all | ForEach-Object { '"' + ($_ -replace '(\\*)"', '$1$1\"' -replace '(\\+)$', '$1$1') + '"' }) -join ' '
    $psi.UseShellExecute = $false; $psi.CreateNoWindow = $true
    $psi.RedirectStandardInput = $true; $psi.RedirectStandardOutput = $true; $psi.RedirectStandardError = $true
    $psi.StandardOutputEncoding = $psi.StandardErrorEncoding = New-Object Text.UTF8Encoding $false
    $p = [Diagnostics.Process]::Start($psi)
    try {
        $p.StandardInput.Close()
        try { $p.PriorityClass = 'BelowNormal' } catch {}
        $stdout = $p.StandardOutput.ReadToEndAsync(); $stderr = $p.StandardError.ReadToEndAsync()
        if (-not $p.WaitForExit($TimeoutSec * 1000)) { $p.Kill(); throw 'Ludusavi no ha respondido a tiempo.' }
        $text = $stdout.Result; $err = $stderr.Result.Trim(); $code = $p.ExitCode
    } finally { $p.Dispose() }
    if ($NoJson) { if ($code) { throw "Ludusavi: $err" }; return }
    if (-not $text.Trim()) {
        if ($code) { throw "Ludusavi ha fallado ($code): $err" }
        return @{ games = @{} }
    }
    # No ConvertFrom-Json: admite 2 MB como mucho y no deja repetir nombres que solo cambian en mayúsculas
    $js = New-Object Web.Script.Serialization.JavaScriptSerializer
    $js.MaxJsonLength = [int]::MaxValue
    $js.DeserializeObject($text)
}

function Update-LiteConfig {
    $dir = Join-Path $EngineDir 'lite'
    $folder = (Get-SavesConfig).Folder -replace '\\', '/'
    [void][IO.Directory]::CreateDirectory($dir)
    [IO.File]::WriteAllText((Join-Path $dir 'config.yaml'), (ConvertTo-Json -Depth 4 -InputObject @{
        release = @{ check = $false }; manifest = @{ enable = $false }; backup = @{ path = $folder }; restore = @{ path = $folder }; cloud = @{ synchronize = $false }
    }))
    $dir
}

# Los corchetes de una ruta son comodines para Ludusavi
function ConvertTo-GlobPath([string]$Path) { ($Path -replace '\\', '/') -replace '([\[\]\*\?])', '[$1]' }

# Busca tiendas y emuladores y escribe la configuración de Ludusavi. Devuelve lo encontrado
# -Skip: juegos que esta vez no se copian
function Update-SavesEngine([string[]]$Skip) {
    $c = Get-SavesConfig
    $launchers = @(Get-Launchers)
    $emulators = @(Get-Emulators $c.EmuFolders)
    $off = $c.Off
    $custom = @(foreach ($e in $emulators) {
        if ($off -contains $e.Id) { continue }
        foreach ($g in $e.Games) { @{ name = $g.Key; files = @($g.Files | ForEach-Object { ConvertTo-GlobPath $_ }) } }
    }) + @($c.Custom | Where-Object { $off -notcontains 'custom' } | ForEach-Object { @{ name = $_.Name; files = @(ConvertTo-GlobPath $_.Path) } })
    # Lo que el mismo juego guarda en otro equipo y Ludusavi no conoce en este (lo apunta follow.rs)
    # y los datos de los mods de Hollow Knight, que no están en su lista
    $extra = @{}
    $more = Read-SavesJson 'extra.json'
    if ($more) { foreach ($p in $more.PSObject.Properties) { $extra[$p.Name] = @($p.Value) } }
    $hk = (ConvertTo-GlobPath $env:USERPROFILE) + '/AppData/LocalLow/Team Cherry/Hollow Knight/*.json'
    $extra['Hollow Knight'] = @(@($extra['Hollow Knight']) + $hk + "$hk.bak" | Where-Object { $_ } | Select-Object -Unique)
    foreach ($name in $extra.Keys) {
        $g = $custom | Where-Object { $_.name -eq $name } | Select-Object -First 1
        if ($g) { $g.files = @($g.files) + $extra[$name] } else { $custom += @{ name = $name; integration = 'extend'; files = $extra[$name] } }
    }
    $roots = @($launchers | Where-Object { $off -notcontains $_.Id } | ForEach-Object { $_.Roots } | ForEach-Object { @{ store = $_.store; path = $_.path -replace '\\', '/' } })
    # Los juegos de las tiendas desactivadas también se encuentran por sus partidas en Documentos o AppData
    $ignore = @($c.Ignored) + @($Skip) + @((Get-SavesState).Games | Where-Object { $off -contains $_.System } | ForEach-Object { $_.Key }) | Where-Object { $_ } | Select-Object -Unique
    # Cada copia completa lleva detrás hasta 9 con solo lo que cambia, y al borrarse se van con ella: con una de más
    # siempre quedan, como poco, las versiones elegidas
    $folder = $c.Folder -replace '\\', '/'
    $cfg = @{
        release     = @{ check = $false }
        roots       = $roots
        customGames = $custom
        backup      = @{
            path = $folder; ignoredGames = @($ignore)
            filter = @{ excludeStoreScreenshots = $true; ignoredPaths = @('**/*.log') }
            format = @{ chosen = 'zip'; zip = @{ compression = 'deflate' } }
            retention = @{ full = [Math]::Min(255, [int][Math]::Ceiling($c.Versions / 10) + 1); differential = 9 }
        }
        restore     = @{ path = $folder }
        cloud       = @{ synchronize = $false }
    }
    [void][IO.Directory]::CreateDirectory($EngineDir)
    [IO.File]::WriteAllText((Join-Path $EngineDir 'config.yaml'), (ConvertTo-Json -InputObject $cfg -Depth 8))   # JSON también es YAML
    @{ Config = $c; Launchers = $launchers; Emulators = $emulators }
}

# Apunta en history\ las versiones que hay de esos juegos (o de todos) y devuelve clave -> resumen
function Update-SavesHistory([string[]]$Keys) {
    $sum = @{}
    if (-not (Test-Path -LiteralPath (Get-SavesConfig).Folder)) { return $sum }
    $r = Invoke-Ludusavi (@('backups', '--api') + @($Keys | Where-Object { $_ }))
    foreach ($key in $r.games.Keys) {
        $g = $r.games[$key]
        $total = 0
        $list = @(foreach ($b in $g.backups) {
            $file = Join-Path $g.backupPath $b.name
            $size = if ([IO.File]::Exists($file)) { (New-Object IO.FileInfo $file).Length } else { 0 }
            $total += $size
            [ordered]@{ Id = $b.name; When = $b.when; Bytes = $size; Locked = [bool]$b.locked; Comment = [string]$b.comment }
        })
        $list = @($list | Sort-Object { ConvertTo-SavesDate $_.When } -Descending)
        if (-not $list) { continue }
        $sum[$key] = Write-SavesHistory $key $list $g.backupPath
    }
    $sum
}

# Pone al día la línea de tiempo de un juego y escribe su historial para la app. Devuelve su resumen
function Write-SavesHistory([string]$Key, $List, [string]$Path, $Timeline) {
    $List = @($List)
    $t = if ($Timeline) { $Timeline } else { Get-Timeline $Key }
    Sync-Timeline $t $List
    $keep = Get-TimelineLocks $t $List
    foreach ($v in $List) {
        $want = [bool]$keep[$v.Id]
        if ([bool]$v.Locked -ne $want) { Set-SavesLock $Key $v.Id $want; $v.Locked = $want }
    }
    Save-Timeline $t
    $total = 0
    $versions = @(foreach ($v in $List) {
        $total += $v.Bytes
        $m = $t.Versions[$v.Id]
        [ordered]@{ Id = $v.Id; When = $v.When; Bytes = $v.Bytes; Locked = $v.Locked; Parent = $m.Parent; Branch = $m.Branch
                    Name = $m.Name; Tags = @($m.Tags); Note = $m.Note; Protected = $m.Protected }
    })
    Write-SavesJson (Get-SavesHistoryName $Key) @{ Key = $Key; Path = $Path; At = $t.At; Active = $t.Active; Branches = @($t.Branches); Versions = $versions }
    @{ Count = $List.Count; Last = $List[0].When; Bytes = $total; Path = $Path; Branches = @($t.Branches).Count
       Moved = ($t.At -ne $List[0].Id); Tags = @($versions | ForEach-Object { $_.Tags } | Where-Object { $_ } | Select-Object -Unique) }
}

# Cambia algo de la línea de tiempo de un juego (nombres, etiquetas...) sin volver a mirar sus partidas
function Edit-SavesTimeline([string]$Key, [scriptblock]$Change) {
    Invoke-SavesLocked 'Guardando el cambio...' {
        $h = Read-SavesJson (Get-SavesHistoryName $Key)
        if (-not $h.Versions) { throw 'Ese juego no tiene versiones todavía.' }
        $t = Get-Timeline $Key
        & $Change $t
        Update-SavesSummary $Key (Write-SavesHistory $Key $h.Versions $h.Path $t)
    }
}
function Update-SavesSummary([string]$Key, $Sum) {
    $s = Read-SavesJson 'state.json'
    foreach ($g in $s.Games) {
        if ($g.Key -eq $Key) { foreach ($n in 'Count', 'Last', 'Bytes', 'Path', 'Branches', 'Moved', 'Tags') { $g | Add-Member -Force -NotePropertyName $n -NotePropertyValue $Sum[$n] } }
    }
    Write-SavesJson 'state.json' $s
}
function Set-VersionInfo($T, [string]$Version, $Info) {
    $v = $T.Versions[$Version]
    if (-not $v) { throw 'Esa versión ya no existe.' }
    if ($null -ne $Info.Name) { $v.Name = ([string]$Info.Name).Trim() }
    if ($null -ne $Info.Note) { $v.Note = ([string]$Info.Note).Trim() }
    if ($null -ne $Info.Tags) { $v.Tags = @($Info.Tags | ForEach-Object { ([string]$_).Trim() } | Where-Object { $_ } | Select-Object -Unique) }
    if ($null -ne $Info.Protected) { $v.Protected = [bool]$Info.Protected }
}

# Mezcla en state.json el resultado de una copia ($Result) y sus versiones
function Update-SavesGames($State, $Found, $Result, $Summary) {
    $games = [ordered]@{}
    foreach ($g in $State.Games) { $games[$g.Key] = $g }
    $emu = @{}
    foreach ($e in $Found.Emulators) { foreach ($g in $e.Games) { $emu[$g.Key] = @{ Name = $g.Name; System = $e.Id; Label = "$($e.Console)  ·  $($e.Name)"; Platform = $e.Console; Kind = $(if ($g.Id -eq 'perfiles') { 'system' } else { 'game' }) } } }
    $labels = @{ pc = 'PC' }; foreach ($l in $Found.Launchers) { $labels[$l.Id] = $l.Name }
    $custom = @($Found.Config.Custom | ForEach-Object { $_.Name })
    foreach ($key in @(@($Result.games.Keys) + @($Summary.Keys) | Select-Object -Unique)) {
        $r = $Result.games[$key]; $s = $Summary[$key]; $old = $games[$key]
        $files = @(if ($r) { $r.files.Keys })
        if (-not $s -and -not $files) { continue }
        $info = if ($emu[$key]) { $emu[$key] }
                elseif ($custom -contains $key) { @{ Name = $key; System = 'custom'; Label = 'Carpeta tuya' } }
                elseif ($files) { $id = Get-GameLauncher $key $files $Found.Launchers; @{ Name = $key; System = $id; Label = $(if ($labels[$id]) { $labels[$id] } else { 'PC' }) } }
                elseif ($old) { @{ Name = $old.Name; System = $old.System; Label = $old.Label } }
                else { @{ Name = $key; System = 'pc'; Label = 'PC' } }
        $mine = $Found.Config.Names.$key
        $platform = if ($info.Platform) { $info.Platform } elseif ($old -and $old.Platform -and -not $files) { $old.Platform } else { $info.Label }
        $games[$key] = [ordered]@{
            Key = $key; Name = $(if ($mine) { $mine } else { $info.Name }); System = $info.System; Label = $info.Label
            Platform = $platform; Kind = $(if ($info.Kind) { $info.Kind } else { 'game' }); History = Split-Path (Get-SavesHistoryName $key) -Leaf
            Dirs  = @(if ($files) { $files | ForEach-Object { [IO.Path]::GetDirectoryName($_) } | Sort-Object -Unique } elseif ($old) { $old.Dirs })
            Count = $(if ($s) { $s.Count } else { 0 }); Last = $(if ($s) { $s.Last }); Bytes = $(if ($s) { $s.Bytes } else { 0 }); Path = $(if ($s) { $s.Path })
            Branches = $(if ($s) { $s.Branches } else { 1 }); Moved = [bool]$s.Moved; Tags = @($s.Tags | Where-Object { $_ })
        }
    }
    @($games.Values)
}

# Archivos que Ludusavi no ha podido copiar o restaurar
function Get-FailedFiles($Result) {
    foreach ($k in $Result.games.Keys) { foreach ($f in $Result.games[$k].files.Keys) { if ($Result.games[$k].files[$f].failed) { "${k}: $f" } } }
}

function Write-SavesResult($Result, [hashtable]$Names) {
    foreach ($k in $Result.games.Keys) {
        $change = $Result.games[$k].change
        if ($change -in 'New', 'Different' -and $Result.games[$k].decision -eq 'Processed') {
            $n = if ($Names[$k]) { $Names[$k] } else { $k }
            Write-SavesLog "${n}: $(if ($change -eq 'New') { 'primera copia' } else { 'versión nueva' })"
        }
    }
    foreach ($f in (Get-FailedFiles $Result)) { Write-SavesLog "No se ha podido copiar: $f" }
}

# Repaso completo: busca sistemas y juegos y copia lo que haya cambiado
function Invoke-SavesScan {
    Invoke-SavesLocked 'Buscando partidas...' {
        $found = Update-SavesEngine
        $still = @((Get-SavesState).Games | Where-Object { $_.Moved -and $found.Config.Ignored -notcontains $_.Key -and (Get-UnplayedFiles $_.Key) } | ForEach-Object { $_.Key })
        if ($still) { $found = Update-SavesEngine $still }
        [void][IO.Directory]::CreateDirectory($found.Config.Folder)
        $r = Invoke-Ludusavi @('backup', '--force', '--no-cloud-sync', '--api')
        $sum = Update-SavesHistory
        $state = Get-SavesState
        # Lo que ya no tiene ni partidas ni copias (p. ej., al cambiar la carpeta de las copias) se olvida
        $state.Games = @($state.Games | Where-Object { $sum[$_.Key] -or $r.games.ContainsKey($_.Key) -or $found.Config.Ignored -contains $_.Key -or $found.Config.Off -contains $_.System })
        foreach ($g in $state.Games) { if (-not $sum[$g.Key]) { $g.Count = 0; $g.Last = $null; $g.Bytes = 0; $g.Path = $null } }
        $games = Update-SavesGames $state $found $r $sum
        $systems = @($found.Launchers | ForEach-Object { @{ Id = $_.Id; Name = $_.Name; Kind = 'store'; Detail = $_.Detail; Watch = @() } }) +
                   @($found.Emulators | ForEach-Object { @{ Id = $_.Id; Name = $_.Name; Kind = 'emulator'; Console = $_.Console; Detail = $_.Detail; Exes = @($_.Exes); Watch = @($_.Watch) } })
        Write-SavesJson 'state.json' @{ LastScan = [datetime]::UtcNow.ToString('o'); Systems = $systems; Games = $games }
        $names = @{}; foreach ($g in $games) { $names[$g.Key] = $g.Name }
        Write-SavesResult $r $names
    }
}

# Tras volver a una versión, Ludusavi vería «cambios» respecto a la última copia aunque no se haya jugado, y la
# guardaría otra vez. Si lo que hay es justo la versión en la que se está, devuelve sus archivos; si no, nada
function Get-UnplayedFiles([string]$Key) {
    $t = Get-Timeline $Key
    if (-not $t.At) { return }
    $plan = Invoke-Ludusavi @('restore', '--preview', '--force', '--no-cloud-sync', '--api', '--backup', $t.At, $Key)
    if (-not $plan.games.ContainsKey($Key)) { return }
    $p = $plan.games[$Key]
    if ($p.change -ne 'Same') { return }
    $live = Get-LiveFiles $Key
    foreach ($f in $live) { if (-not $p.files.ContainsKey($f)) { return } }
    , @($p.files.Keys)
}
# Los archivos de partida que tiene ahora el juego
function Get-LiveFiles([string]$Key) {
    $r = Invoke-Ludusavi @('backup', '--preview', '--force', '--no-cloud-sync', '--api', $Key)
    if ($r.games.ContainsKey($Key)) { $r.games[$Key].files.Keys | Where-Object { $r.games[$Key].files[$_].change -ne 'Removed' } }
}

# Para seguir con lo jugado en otro equipo (src/engine/follow.rs): copia lo que tiene ahora el juego y deja en
# ready.json sus archivos o, si está abierto, su nombre (y entonces no copia nada)
function Write-SavesReady([string]$Key) {
    Invoke-SavesLocked 'Poniéndose al día con el otro equipo...' {
        $game = (Get-SavesState).Games | Where-Object { $_.Key -eq $Key } | Select-Object -First 1
        $open = if ($game) { Get-OpenGame $game }
        $files = @()
        if (-not $open) {
            $failed = @(Get-FailedFiles (Backup-SavesGames @($Key)))
            if ($failed) { throw "No se han podido copiar las partidas de ahora ($($failed[0]))." }
            $files = @(Get-LiveFiles $Key)
        }
        Write-SavesJson 'ready.json' @{ Key = $Key; Open = $(if ($open) { [string]$open }); Files = $files }
    }
}

# Copia solo esos juegos
function Invoke-SavesBackup([string[]]$Keys) {
    Invoke-SavesLocked 'Guardando partidas...' { [void](Backup-SavesGames $Keys) }
}
function Backup-SavesGames([string[]]$Keys) {
    $found = Update-SavesEngine
    [void][IO.Directory]::CreateDirectory($found.Config.Folder)
    $moved = @((Get-SavesState).Games | Where-Object { $_.Moved } | ForEach-Object { $_.Key })
    $Keys = @($Keys | Where-Object { $moved -notcontains $_ -or -not (Get-UnplayedFiles $_) })
    if (-not $Keys) { return @{ games = @{} } }
    $r = Invoke-Ludusavi (@('backup', '--force', '--no-cloud-sync', '--api') + $Keys)
    Update-SavesStateFor $Keys $found $r
    $names = @{}; foreach ($g in (Get-SavesState).Games) { $names[$g.Key] = $g.Name }
    Write-SavesResult $r $names
    $r
}
function Update-SavesStateFor([string[]]$Keys, $Found, $Result) {
    $s = Read-SavesJson 'state.json'
    $state = Get-SavesState
    $games = Update-SavesGames $state $Found $Result (Update-SavesHistory $Keys)
    Write-SavesJson 'state.json' @{ LastScan = $s.LastScan; Systems = $state.Systems; Games = $games }
}

function Set-SavesLock([string]$Key, [string]$Version, [bool]$Locked) {
    Invoke-Ludusavi @('backups', 'edit', $(if ($Locked) { '--lock' } else { '--unlock' }), '--backup', $Version, $Key) -NoJson
}

# Guarda ahora y, si se pide, le pone nombre y etiquetas al punto en el que queda (aunque no hubiera cambios)
function Invoke-SavesPoint([string]$Key, $Info) {
    Invoke-SavesBackup @($Key)
    if ($Info.Name -or $Info.Tags) { Edit-SavesTimeline $Key { param($t) Set-VersionInfo $t $t.At @{ Name = $Info.Name; Tags = $Info.Tags } } }
}

# Si el juego está abierto, su nombre: restaurar con él abierto no sirve (lo volvería a guardar encima)
function Get-OpenGame($Game) {
    $sys = (Get-SavesState).Systems | Where-Object { $_.Id -eq $Game.System } | Select-Object -First 1
    foreach ($exe in $sys.Exes) { if (Get-Process $exe -ErrorAction SilentlyContinue) { return $sys.Name } }
    $app = Get-RegValue 'HKCU:\Software\Valve\Steam' 'RunningAppID'
    if ($app) {
        $t = (Get-Launchers | Where-Object { $_.Id -eq 'steam' }).Titles | Where-Object { $_.AppId -eq "$app" } | Select-Object -First 1
        if ($t -and (Get-NormalTitle $t.Title) -eq (Get-NormalTitle $Game.Key)) { return $t.Title }
    }
}

# Deja las partidas de un juego justo como estaban en esa versión. Antes guarda las de ahora, para poder deshacerlo
# -Fork: seguir desde ahí en una rama nueva aunque sea el final de la suya
function Invoke-SavesRestore([string]$Key, [string]$Version, [string]$Branch, [bool]$Fork) {
    Invoke-SavesLocked 'Volviendo a la versión elegida...' {
        $game = (Get-SavesState).Games | Where-Object { $_.Key -eq $Key } | Select-Object -First 1
        $target = Get-SavesHistory $Key | Where-Object { $_.Id -eq $Version } | Select-Object -First 1
        if (-not $game -or -not $target) { throw 'Esa versión ya no existe.' }
        $open = Get-OpenGame $game
        if ($open) { throw "$open está abierto. Ciérralo y vuelve a intentarlo." }

        # Protegida mientras tanto: la copia de lo de ahora podría hacer que se borrara por ser la más antigua
        $script:TimelineHold = $Version
        Set-SavesLock $Key $Version $true
        try {
            $now = Backup-SavesGames @($Key)
            $failed = @(Get-FailedFiles $now)
            if ($failed) { throw "No se ha cambiado nada: no se han podido copiar antes las partidas de ahora ($($failed[0]))." }
            $live = @(Get-LiveFiles $Key)
            $when = Format-SavesDate $target.When

            $plan = Invoke-Ludusavi @('restore', '--preview', '--force', '--no-cloud-sync', '--api', '--backup', $Version, $Key)
            if (-not $plan.games.ContainsKey($Key) -or -not $plan.games[$Key].files.Count -and -not $plan.games[$Key].registry.Count) { throw 'Esa versión no se puede leer. No se ha cambiado nada.' }
            $r = Invoke-Ludusavi @('restore', '--force', '--no-cloud-sync', '--api', '--backup', $Version, $Key)
            $failed = @(Get-FailedFiles $r)
            if ($failed) { throw "No se han podido restaurar todos los archivos ($($failed[0])). La versión de antes está en el historial." }

            # Ludusavi no quita lo creado después de esa versión (y el juego cargaría, p. ej., el autoguardado más
            # nuevo). Va a la papelera, y además está en la copia recién hecha
            $keep = New-Object 'Collections.Generic.HashSet[string]' ([StringComparer]::OrdinalIgnoreCase)
            foreach ($f in $plan.games[$Key].files.Keys) { [void]$keep.Add($f) }
            $extra = 0
            Add-Type -AssemblyName Microsoft.VisualBasic
            foreach ($f in $live) {
                if ($keep.Contains($f) -or -not [IO.File]::Exists($f)) { continue }
                [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteFile(($f -replace '/', '\'), 'OnlyErrorDialogs', 'SendToRecycleBin')
                $extra++
            }
            $list = @((Read-SavesJson (Get-SavesHistoryName $Key)).Versions)
            $t = Get-Timeline $Key
            Move-Timeline $t $list $Version $Branch.Trim() $Fork
            Save-Timeline $t
            Write-SavesLog "$($game.Name): partidas devueltas a la versión de $when$(if ($extra) { " ($extra archivos posteriores a la papelera)" })"
        } finally {
            $script:TimelineHold = $null
            Update-SavesStateFor @($Key) (Update-SavesEngine) @{ games = @{} }
        }
    }
}

# Cambia la carpeta de las copias. Las que ya hay se copian a la nueva; las de la antigua no se borran
function Move-SavesFolder([string]$Folder) {
    Invoke-SavesLocked 'Copiando el historial a la carpeta nueva...' {
        $old = [IO.Path]::GetFullPath((Get-SavesConfig).Folder).TrimEnd('\')
        $new = [IO.Path]::GetFullPath($Folder)
        if ($new.TrimEnd('\') -eq $old) { return }
        if ("$new\".StartsWith("$old\", [StringComparison]::OrdinalIgnoreCase) -or "$old\".StartsWith($new.TrimEnd('\') + '\', [StringComparison]::OrdinalIgnoreCase)) {
            throw 'La carpeta nueva no puede estar dentro de la actual, ni al revés.'
        }
        # Una carpeta con otras cosas: dentro, una propia
        $own = -not (Test-Path -LiteralPath $new) -or -not (Get-ChildItem $new -Force | Select-Object -First 1) -or (Get-ChildItem $new -Directory | Where-Object { Test-Path -LiteralPath (Join-Path $_.FullName 'mapping.yaml') } | Select-Object -First 1)
        if (-not $own) { $new = Join-Path $new 'Partidas guardadas' }
        $has = (Test-Path -LiteralPath $new) -and (Get-ChildItem $new -Directory | Where-Object { Test-Path -LiteralPath (Join-Path $_.FullName 'mapping.yaml') } | Select-Object -First 1)
        [void][IO.Directory]::CreateDirectory($new)
        if (-not $has -and (Test-Path -LiteralPath $old)) {
            & robocopy.exe $old $new.TrimEnd('\') /E /R:2 /W:1 /NFL /NDL /NJH /NJS /NP | Out-Null
            if ($LASTEXITCODE -ge 8) { throw "No se ha podido copiar el historial a $new. Se sigue usando $old." }
        }
        Set-SavesSetting 'Folder' $new
        Write-SavesLog "Las copias van ahora a $new"
    }
    Invoke-SavesScan
}
