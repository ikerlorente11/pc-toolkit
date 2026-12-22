# common.ps1 - Configuración, estado y registro del motor de Partidas. Lo cargan con "." todos sus scripts.
#
# En la carpeta de datos de la app (la dice ella, en PARTIDAS_DATA): config.json (lo elegido), state.json (sistemas y
# juegos encontrados), history\ (versiones de cada juego), names.json (nombres de juegos de emulador), busy.json (lo que
# se está haciendo), error.txt (el último error), engine\ (la configuración de Ludusavi) y bin\ (ludusavi.exe). Las
# copias van aparte, en config.Folder.

$script:SavesData = if ($env:PARTIDAS_DATA) { $env:PARTIDAS_DATA } else { Join-Path $env:LOCALAPPDATA 'com.ikerlorente11.partidas\data' }
$script:SavesExe  = Join-Path $script:SavesData 'bin\ludusavi.exe'
# Los avisos entre procesos llevan la carpeta de datos: con otra (en las pruebas), no se esperan entre sí
$script:SavesScope = 'Partidas.' + ($script:SavesData.ToLower() -replace '[\\/:]', '_')

function Read-SavesJson([string]$Name) {
    $path = Join-Path $script:SavesData $Name
    # Otro proceso puede estar cambiándolo justo ahora: se reintenta
    for ($i = 0; $i -lt 3 -and [IO.File]::Exists($path); $i++) {
        try { return ([IO.File]::ReadAllText($path) | ConvertFrom-Json) } catch { Start-Sleep -Milliseconds 40 }
    }
}

function Write-SavesJson([string]$Name, $Value) {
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

function Write-SavesLog([string]$Text) {
    try {
        [void][IO.Directory]::CreateDirectory($script:SavesData)
        $log = Join-Path $script:SavesData 'Saves.log'
        if ((Test-Path $log) -and (Get-Item $log).Length -gt 200KB) { Clear-Content $log }
        Add-Content $log ('{0}  {1}' -f (Get-Date -Format 'yyyy-MM-dd HH:mm:ss'), $Text) -Encoding UTF8
    } catch {}
}

function Get-SavesConfig {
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

function Set-SavesSetting([string]$Name, $Value) {
    $c = Get-SavesConfig
    $c[$Name] = $Value
    Write-SavesJson 'config.json' $c
}

# Añade o quita un valor de una lista de la configuración (Off, Ignored, EmuFolders)
function Set-SavesListItem([string]$List, [string]$Value, [bool]$In) {
    $items = @((Get-SavesConfig)[$List] | Where-Object { $_ -ne $Value })
    if ($In) { $items += $Value }
    Set-SavesSetting $List $items
}

# No hacer más copias de un juego (o volver a hacerlas)
function Set-SavesIgnored([string]$Key, [bool]$On) { Set-SavesListItem 'Ignored' $Key $On }

# Un juego que no se encuentra solo: la carpeta de sus partidas
function Add-SavesFolder([string]$Path) {
    if ($Path -match '^[A-Za-z]:\\?$') { throw 'Elige la carpeta de las partidas, no un disco entero.' }
    if (-not [IO.Directory]::Exists($Path)) { throw 'Esa carpeta no existe.' }
    $custom = @((Get-SavesConfig).Custom)
    if ($custom | Where-Object { $_.Path -eq $Path }) { throw 'Esa carpeta ya está añadida.' }
    $taken = @((Get-SavesState).Games | ForEach-Object { $_.Key }) + @($custom | ForEach-Object { $_.Name })
    $base = Split-Path $Path -Leaf; $name = $base
    for ($i = 2; $taken -contains $name; $i++) { $name = "$base ($i)" }
    Set-SavesSetting 'Custom' ($custom + @{ Name = $name; Path = $Path })
}

# Nombre puesto a mano: de algunos emuladores solo se sabe el código del juego
function Rename-SavesGame([string]$Key, [string]$Name) {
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

function Get-SavesState {
    $s = Read-SavesJson 'state.json'
    @{ LastScan = $s.LastScan; Systems = @($s.Systems | Where-Object { $_ }); Games = @($s.Games | Where-Object { $_ }) }
}

function Get-SavesHistoryName([string]$Key) {
    $sha = [Security.Cryptography.SHA1]::Create()
    'history\' + (-join ($sha.ComputeHash([Text.Encoding]::UTF8.GetBytes($Key))[0..9] | ForEach-Object { $_.ToString('x2') })) + '.json'
}

# Versiones de un juego, de la más nueva a la más antigua: Id, When (UTC), Bytes, Locked, Comment
function Get-SavesHistory([string]$Key) { @((Read-SavesJson (Get-SavesHistoryName $Key)).Versions | Where-Object { $_ }) }

# Lo que se está haciendo ahora (o $null). Si el proceso que lo apuntó ya no está, no cuenta
function Get-SavesBusy {
    $b = Read-SavesJson 'busy.json'
    if (-not $b.Pid) { return }
    try { [Diagnostics.Process]::GetProcessById([int]$b.Pid).Dispose(); $b.Text } catch {}
}

function Format-SavesSize([double]$Bytes) {
    if ($Bytes -ge 1GB) { '{0:N1} GB' -f ($Bytes / 1GB) } elseif ($Bytes -ge 1MB) { '{0:N1} MB' -f ($Bytes / 1MB) } else { '{0:N0} KB' -f [Math]::Ceiling($Bytes / 1KB) }
}

function ConvertTo-SavesDate($When) {
    if ($When -is [datetime]) { $When.ToLocalTime() }
    else { [datetime]::Parse([string]$When, [Globalization.CultureInfo]::InvariantCulture, 'RoundtripKind').ToLocalTime() }
}

# "Hoy, 17:32", "Ayer, 9:05" o "3 dic 2026, 21:40"
function Format-SavesDate($When) {
    $d = ConvertTo-SavesDate $When
    $days = ([datetime]::Today - $d.Date).Days
    if ($days -eq 0) { "Hoy, $($d.ToString('H:mm'))" } elseif ($days -eq 1) { "Ayer, $($d.ToString('H:mm'))" }
    else { $d.ToString('d MMM yyyy, H:mm', [Globalization.CultureInfo]'es-ES') }
}

# Carga un .cs. Compilarlo cuesta casi un segundo: la DLL se guarda, con la huella de su código en el nombre
function Import-SavesType([string]$TypeName, [string]$Path) {
    if ($TypeName -as [type]) { return }
    $source = [IO.File]::ReadAllText($Path)
    try {
        $sha = [Security.Cryptography.SHA256]::Create()
        $hash = -join ($sha.ComputeHash([Text.Encoding]::UTF8.GetBytes($source))[0..7] | ForEach-Object { $_.ToString('x2') })
        $dir = Join-Path $script:SavesData 'cache'
        $dll = Join-Path $dir "$TypeName-$hash.dll"
        if (-not [IO.File]::Exists($dll)) {
            [void][IO.Directory]::CreateDirectory($dir)
            foreach ($old in [IO.Directory]::GetFiles($dir, "$TypeName-*.dll")) { try { [IO.File]::Delete($old) } catch {} }
            # Con otro nombre y se renombra: otro proceso puede estar compilando el mismo a la vez
            $tmp = Join-Path $dir "$TypeName-$PID.tmp.dll"
            Add-Type -TypeDefinition $source -OutputAssembly $tmp -OutputType Library
            try { [IO.File]::Move($tmp, $dll) } catch { try { [IO.File]::Delete($tmp) } catch {} }
        }
        [void][Reflection.Assembly]::Load([IO.File]::ReadAllBytes($dll))
    } catch {}
    if (-not ($TypeName -as [type])) { Add-Type -TypeDefinition $source }
}
