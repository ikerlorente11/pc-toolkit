# systems.ps1 - Qué hay en este PC: tiendas de juegos (con sus carpetas, para Ludusavi, que ya sabe dónde guarda
# cada juego de PC) y emuladores (de los que Ludusavi no sabe nada: aquí se saca cada partida como un juego aparte).
# Lo carga engine.ps1.

function Get-RegValue([string]$Key, [string]$Name) { (Get-ItemProperty $Key -Name $Name -ErrorAction SilentlyContinue).$Name }
function Get-SubDirs([string]$Path) { if ($Path -and [IO.Directory]::Exists($Path)) { try { [IO.Directory]::GetDirectories($Path) } catch {} } }
function Get-DirFiles([string]$Path, [string]$Filter = '*') { if ($Path -and [IO.Directory]::Exists($Path)) { try { [IO.Directory]::GetFiles($Path, $Filter) } catch {} } }
function Test-HasFiles([string]$Path) {
    try { foreach ($f in [IO.Directory]::EnumerateFiles($Path, '*', 'AllDirectories')) { return $true } } catch {}
    $false
}
function Get-FixedDrives { [IO.DriveInfo]::GetDrives() | Where-Object { $_.DriveType -eq 'Fixed' -and $_.IsReady } | ForEach-Object { $_.RootDirectory.FullName } }
function Get-NormalTitle([string]$Text) { ($Text.Normalize('FormD') -replace '[^\p{L}\p{Nd}]', '').ToLowerInvariant() }

# --- Tiendas: @{ Id; Name; Detail; Roots = @(@{ store; path }); Titles = juegos instalados }

function Get-Launchers {
    $out = @()
    $wow = 'HKLM:\SOFTWARE\WOW6432Node'

    $steam = Get-RegValue 'HKCU:\Software\Valve\Steam' 'SteamPath'
    if (-not $steam) { $steam = Get-RegValue "$wow\Valve\Steam" 'InstallPath' }
    if ($steam -and (Test-Path -LiteralPath $steam)) {
        $steam = [IO.Path]::GetFullPath($steam)
        $libs = @($steam)
        $vdf = Join-Path $steam 'steamapps\libraryfolders.vdf'
        if (Test-Path -LiteralPath $vdf) {
            foreach ($m in [regex]::Matches([IO.File]::ReadAllText($vdf), '"path"\s+"([^"]+)"')) {
                $p = $m.Groups[1].Value -replace '\\\\', '\'
                if ((Test-Path -LiteralPath $p) -and $libs -notcontains $p) { $libs += $p }
            }
        }
        $titles = foreach ($l in $libs) {
            foreach ($f in (Get-DirFiles (Join-Path $l 'steamapps') 'appmanifest_*.acf')) {
                $t = [IO.File]::ReadAllText($f)
                if ($t -match '"name"\s+"([^"]+)"') { @{ Title = $Matches[1]; AppId = [IO.Path]::GetFileNameWithoutExtension($f) -replace '\D' } }
            }
        }
        $out += @{ Id = 'steam'; Name = 'Steam'; Detail = $libs -join '  ·  '; Roots = @($libs | ForEach-Object { @{ store = 'steam'; path = $_ } }); Titles = @($titles) }
    }

    $epic = foreach ($f in (Get-DirFiles "$env:ProgramData\Epic\EpicGamesLauncher\Data\Manifests" '*.item')) {
        try { $j = [IO.File]::ReadAllText($f) | ConvertFrom-Json; if ($j.InstallLocation) { @{ Title = $j.DisplayName; Parent = Split-Path $j.InstallLocation } } } catch {}
    }
    if ($epic) { $out += New-Launcher 'epic' 'Epic Games' 'epic' ($epic | ForEach-Object { $_.Parent }) $epic }

    $ubi = Get-RegValue "$wow\Ubisoft\Launcher" 'InstallDir'
    if ($ubi) { $out += New-Launcher 'uplay' 'Ubisoft Connect' 'uplay' @($ubi) @() }

    $gog = foreach ($k in (Get-ChildItem "$wow\GOG.com\Games" -ErrorAction SilentlyContinue)) {
        $p = $k.GetValue('path'); if ($p) { @{ Title = $k.GetValue('gameName'); Parent = Split-Path $p } }
    }
    if ($gog) { $out += New-Launcher 'gog' 'GOG' 'gog' ($gog | ForEach-Object { $_.Parent }) $gog }

    $ea = @(foreach ($k in (Get-ChildItem "$wow\EA Games", 'HKLM:\SOFTWARE\EA Games' -ErrorAction SilentlyContinue)) {
        $p = $k.GetValue('Install Dir'); if ($p) { @{ Title = $k.PSChildName; Parent = Split-Path $p.TrimEnd('\') } }
    })
    if ($ea -or (Test-Path -LiteralPath "$wow\Electronic Arts\EA Desktop")) {
        $out += New-Launcher 'ea' 'EA app' 'ea' (@($ea | ForEach-Object { $_.Parent }) + "$env:ProgramFiles\EA Games") $ea
    }

    $xbox = @(Get-FixedDrives | ForEach-Object { Join-Path $_ 'XboxGames' } | Where-Object { Test-Path -LiteralPath $_ })
    if ($xbox) {
        $out += New-Launcher 'xbox' 'Xbox' 'microsoft' $xbox @($xbox | ForEach-Object { Get-SubDirs $_ } | ForEach-Object { @{ Title = Split-Path $_ -Leaf } })
    }
    foreach ($h in @{ Id = 'heroic'; Name = 'Heroic'; Path = "$env:APPDATA\heroic" }, @{ Id = 'legendary'; Name = 'Legendary'; Path = "$env:USERPROFILE\.config\legendary" }) {
        if (Test-Path -LiteralPath $h.Path) { $out += New-Launcher $h.Id $h.Name $h.Id @($h.Path) @() }
    }
    $out
}

function New-Launcher([string]$Id, [string]$Name, [string]$Store, $Paths, $Titles) {
    $dirs = @($Paths | Where-Object { $_ -and (Test-Path -LiteralPath $_) } | ForEach-Object { [IO.Path]::GetFullPath($_).TrimEnd('\') } | Sort-Object -Unique)
    @{ Id = $Id; Name = $Name; Detail = $dirs -join '  ·  '; Roots = @($dirs | ForEach-Object { @{ store = $Store; path = $_ } }); Titles = @($Titles) }
}

# De qué tienda es un juego de PC, por la ruta de sus partidas o porque esté instalado. 'pc' si no se sabe
function Get-GameLauncher([string]$Title, [string[]]$Files, $Launchers) {
    $path = ($Files -join '|') -replace '\\', '/'
    if ($path -match '/steamapps/|/Steam/userdata/|7656119\d{10}') { return 'steam' }
    if ($path -match '/Ubisoft Game Launcher/') { return 'uplay' }
    $n = Get-NormalTitle $Title
    foreach ($l in $Launchers) { foreach ($t in $l.Titles) { if ($t.Title -and (Get-NormalTitle $t.Title) -eq $n) { return $l.Id } } }
    'pc'
}

# --- Emuladores ---
# Exe: su ejecutable. Appdata: su carpeta de datos cuando no es portable. Portable: si existe junto al .exe, los
# datos están ahí. Games: con su carpeta de datos ($d) y la del .exe ($x), devuelve sus partidas con New-Save;
# Watch: dónde aparecen las de juegos nuevos.

function New-Save([string]$Id, [string]$Name, [string[]]$Files) { @{ Id = $Id; Name = $Name; Files = @($Files) } }

# Carpetas de partidas de PlayStation, juntas por juego (los 9 primeros caracteres son su código)
function Get-SfoSaves([string]$Dir) {
    Get-SubDirs $Dir | Where-Object { Test-HasFiles $_ } | Group-Object { $n = Split-Path $_ -Leaf; $n.Substring(0, [Math]::Min(9, $n.Length)) } | ForEach-Object {
        $name = $null
        foreach ($g in $_.Group) {
            $sfo = Get-ChildItem $g -Recurse -Filter 'param.sfo' -ErrorAction SilentlyContinue | Select-Object -First 1
            if ($sfo) { $name = [PcToolkit.Saves.Sfo]::Read($sfo.FullName, [string[]]('MAINTITLE', 'TITLE')) }
            if ($name) { break }
        }
        New-Save $_.Name $name $_.Group
    }
}

# Emuladores de Switch de la familia de yuzu
function Get-YuzuNand([string]$d) {
    $ini = Join-Path $d 'config\qt-config.ini'
    if ((Test-Path -LiteralPath $ini) -and [IO.File]::ReadAllText($ini) -match '(?m)^nand_directory=(.+?)\r?$' -and (Test-Path -LiteralPath $Matches[1])) { return [IO.Path]::GetFullPath($Matches[1]) }
    Join-Path $d 'nand'
}
$YuzuGames = {
    param($d, $x)
    $nand = Get-YuzuNand $d
    # user\save\0000000000000000\<perfil>\<id del juego>
    $dirs = Get-SubDirs (Join-Path $nand 'user\save\0000000000000000') | ForEach-Object { Get-SubDirs $_ } | Where-Object { Test-HasFiles $_ }
    # El nombre sale de sus registros ("Booting game: <id> | <nombre>")
    $names = @{}
    foreach ($log in (Get-DirFiles (Join-Path $d 'log') '*.txt')) {
        try {
            $r = New-Object IO.StreamReader (New-Object IO.FileStream $log, 'Open', 'Read', 'ReadWrite, Delete')
            for ($i = 0; $i -lt 3000 -and $null -ne ($line = $r.ReadLine()); $i++) {
                if ($line -match 'Booting game: ([0-9A-F]{16}) \| (.+?)(?: \((?:64|32)-bit\))? \|') { $names[$Matches[1]] = $Matches[2].Trim(); break }
            }
        } catch {} finally { if ($r) { $r.Dispose(); $r = $null } }
    }
    # Y si no se ha abierto desde que se borraron, del archivo del juego: "Nombre [<id>].nsp"
    if ((Test-Path -LiteralPath "$d\config\qt-config.ini")) {
        foreach ($m in [regex]::Matches([IO.File]::ReadAllText("$d\config\qt-config.ini"), '(?m)^Paths\\gamedirs\\\d+\\path=([A-Za-z]:.+?)\r?$')) {
            foreach ($rom in (@(Get-DirFiles $m.Groups[1].Value) + @(Get-SubDirs $m.Groups[1].Value))) {
                if ($rom -and [IO.Path]::GetFileName($rom) -match '^(.+?)\s*\[([0-9A-Fa-f]{16})\]' -and -not $names[$Matches[2]]) { $names[$Matches[2]] = $Matches[1] }
            }
        }
    }
    foreach ($g in ($dirs | Group-Object { (Split-Path $_ -Leaf).ToUpper() })) { New-Save $g.Name $names[$g.Name] $g.Group }
    # Los perfiles: sin ellos, el emulador no sabe de quién es cada partida
    $profiles = Join-Path $nand 'system\save\8000000000000010'
    if (Test-Path -LiteralPath $profiles) { New-Save 'perfiles' 'Perfiles de usuario' @($profiles) }
}
$YuzuWatch = { param($d, $x) Join-Path (Get-YuzuNand $d) 'user\save' }

function New-YuzuLike([string]$Name, [string]$Console, [string]$Exe) {
    @{ Name = $Name; Console = $Console; Exe = $Exe; Portable = 'user'; Appdata = "$env:APPDATA\$($Name.ToLower())"; Games = $YuzuGames; Watch = $YuzuWatch }
}

# Tarjetas de memoria de PS1/PS2: cada una es un archivo (o carpeta) con las partidas de varios juegos
function Get-MemoryCards([string]$Dir, [string[]]$Extensions) {
    foreach ($f in (@(Get-DirFiles $Dir) + @(Get-SubDirs $Dir))) {
        if ($f -and $Extensions -contains [IO.Path]::GetExtension($f)) {
            $n = [IO.Path]::GetFileNameWithoutExtension($f)
            New-Save $n "Tarjeta de memoria $n" @($f)
        }
    }
}
function Get-IniFolder([string]$Ini, [string]$Name, [string]$Base, [string]$Default) {
    $v = $Default
    if ((Test-Path -LiteralPath $Ini) -and [IO.File]::ReadAllText($Ini) -match "(?m)^$Name\s*=\s*`"?(.+?)`"?\r?$") { $v = $Matches[1] }
    if ([IO.Path]::IsPathRooted($v)) { $v } else { Join-Path $Base $v }
}

$Documents = [Environment]::GetFolderPath('MyDocuments')
$EmulatorTypes = @(
    @{ Name = 'PCSX2'; Console = 'PS2'; Exe = '^pcsx2.*\.exe$'; Portable = 'portable.ini', 'portable.txt'; PortableIsRoot = $true; Appdata = "$Documents\PCSX2"
       Games = { param($d, $x) Get-MemoryCards (Get-IniFolder "$d\inis\PCSX2.ini" 'MemoryCards' $d 'memcards') '.ps2' }
       Watch = { param($d, $x) Get-IniFolder "$d\inis\PCSX2.ini" 'MemoryCards' $d 'memcards' } }
    @{ Name = 'DuckStation'; Console = 'PS1'; Exe = '^duckstation.*\.exe$'; Portable = 'portable.txt'; PortableIsRoot = $true; Appdata = "$Documents\DuckStation", "$env:LOCALAPPDATA\DuckStation"
       Games = { param($d, $x) Get-MemoryCards (Get-IniFolder "$d\settings.ini" 'Directory' $d 'memcards') '.mcd' }
       Watch = { param($d, $x) Get-IniFolder "$d\settings.ini" 'Directory' $d 'memcards' } }
    @{ Name = 'RPCS3'; Console = 'PS3'; Exe = '^rpcs3\.exe$'
       Games = { param($d, $x) Get-SubDirs "$d\dev_hdd0\home" | ForEach-Object { Get-SfoSaves "$_\savedata" } }
       Watch = { param($d, $x) Get-SubDirs "$d\dev_hdd0\home" | ForEach-Object { "$_\savedata" } } }
    @{ Name = 'shadPS4'; Console = 'PS4'; Exe = '^shadps4\.exe$'; Portable = 'user'; Appdata = "$env:APPDATA\shadPS4"
       # Antes user\savedata\<usuario>, ahora user\home\<usuario>\savedata
       Games = { param($d, $x)
           # El nombre bueno está en la ficha del juego instalado; el de la partida suele ser «Datos guardados»
           $dirs = if (Test-Path -LiteralPath "$d\config.json") { [regex]::Matches([IO.File]::ReadAllText("$d\config.json"), '"([A-Za-z]:[^"]+)"') | ForEach-Object { $_.Groups[1].Value -replace '\\\\', '\' } }
           $titles = @{}
           foreach ($sfo in ($dirs | ForEach-Object { Get-SubDirs $_ } | ForEach-Object { "$_\sce_sys\param.sfo" })) {
               $id = [PcToolkit.Saves.Sfo]::Read($sfo, [string[]]@('TITLE_ID'))
               if ($id) { $titles[$id] = [PcToolkit.Saves.Sfo]::Read($sfo, [string[]]@('TITLE')) }
           }
           foreach ($g in (@(Get-SubDirs "$d\home" | ForEach-Object { "$_\savedata" }) + @(Get-SubDirs "$d\savedata") | ForEach-Object { Get-SfoSaves $_ })) {
               if ($titles[$g.Id]) { $g.Name = $titles[$g.Id] }
               $g
           } }
       Watch = { param($d, $x) @(Get-SubDirs "$d\home" | ForEach-Object { "$_\savedata" }) + "$d\savedata" } }
    @{ Name = 'Kyty'; Console = 'PS5'; Exe = '^kyty_emulator\.exe$'; UseFolderName = $true
       Games = { param($d, $x) Get-SfoSaves "$d\_SaveData" }; Watch = { param($d, $x) "$d\_SaveData" } }
    @{ Name = 'SharpEmu'; Console = 'PS5'; Exe = '^sharpemu\.exe$'
       Games = { param($d, $x) Get-SfoSaves "$d\user\savedata" }; Watch = { param($d, $x) "$d\user\savedata" } }
    (New-YuzuLike 'Eglantine' 'Switch 2' '^eglantine\.exe$')
    (New-YuzuLike 'Eden' 'Switch' '^eden\.exe$')
    (New-YuzuLike 'Citron' 'Switch' '^citron\.exe$')
    (New-YuzuLike 'Sudachi' 'Switch' '^sudachi\.exe$')
    (New-YuzuLike 'Suyu' 'Switch' '^suyu\.exe$')
    (New-YuzuLike 'Yuzu' 'Switch' '^yuzu\.exe$')
    @{ Name = 'Ryujinx'; Console = 'Switch'; Exe = '^ryujinx.*\.exe$'; Portable = 'portable'; Appdata = "$env:APPDATA\Ryujinx"
       # Las carpetas van numeradas y el índice está en system\save: se guardan juntas
       Games = { param($d, $x) if (Test-HasFiles "$d\bis\user\save") { New-Save 'todas' 'Todas las partidas' @("$d\bis\user\save", "$d\bis\user\saveMeta", "$d\bis\system\save") } }
       Watch = { param($d, $x) "$d\bis\user\save" } }
    @{ Name = 'Dolphin'; Console = 'GameCube y Wii'; Exe = '^dolphin\.exe$'; Portable = 'portable.txt'; PortableDir = 'User'; Appdata = "$env:APPDATA\Dolphin Emulator", "$Documents\Dolphin Emulator"
       Games = { param($d, $x)
           if (Test-HasFiles "$d\GC") { New-Save 'GC' 'Tarjetas de GameCube' @("$d\GC") }
           foreach ($g in (Get-SubDirs "$d\Wii\title\00010000")) {
               if (Test-HasFiles "$g\data") {
                   $hex = Split-Path $g -Leaf
                   $code = if ($hex -match '^[0-9a-f]{8}$') { -join (0, 2, 4, 6 | ForEach-Object { [char][Convert]::ToInt32($hex.Substring($_, 2), 16) }) } else { $hex }
                   New-Save $hex "Wii $code" @("$g\data")
               }
           } }
       Watch = { param($d, $x) "$d\GC", "$d\Wii\title\00010000" } }
    @{ Name = 'Cemu'; Console = 'Wii U'; Exe = '^cemu\.exe$'; Portable = 'portable'; Appdata = "$env:APPDATA\Cemu"
       Games = { param($d, $x)
           $mlc = @("$d\mlc01", "$x\mlc01") | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
           foreach ($g in (Get-SubDirs "$mlc\usr\save\00050000")) {
               if (-not (Test-HasFiles "$g\user")) { continue }
               $name = try { ([xml][IO.File]::ReadAllText("$g\meta\meta.xml")).SelectSingleNode("/menu/longname_en").InnerText -replace '\s+', ' ' } catch {}
               New-Save (Split-Path $g -Leaf) $name @($g)
           } }
       Watch = { param($d, $x) "$d\mlc01\usr\save\00050000", "$x\mlc01\usr\save\00050000" } }
    foreach ($n in 'Azahar', 'Citra', 'Lime3DS') {
        @{ Name = $n; Console = '3DS'; Exe = "^$n(-qt)?\.exe$"; Portable = 'user'; Appdata = "$env:APPDATA\$n"
           Games = { param($d, $x)
               Get-SubDirs "$d\sdmc\Nintendo 3DS" | ForEach-Object { Get-SubDirs $_ } | ForEach-Object { Get-SubDirs "$_\title\00040000" } |
                   Where-Object { Test-HasFiles "$_\data" } | ForEach-Object { New-Save (Split-Path $_ -Leaf) $null @("$_\data") } }
           Watch = { param($d, $x) "$d\sdmc\Nintendo 3DS" } }
    }
    @{ Name = 'PPSSPP'; Console = 'PSP'; Exe = '^ppssppwindows(64)?\.exe$'; Portable = 'memstick'; Appdata = "$Documents\PPSSPP"
       Games = { param($d, $x) Get-SfoSaves "$d\PSP\SAVEDATA" }; Watch = { param($d, $x) "$d\PSP\SAVEDATA" } }
    @{ Name = 'Vita3K'; Console = 'PS Vita'; Exe = '^vita3k\.exe$'; Portable = 'portable'; Appdata = "$env:APPDATA\Vita3K\Vita3K"
       Games = { param($d, $x) Get-SubDirs "$d\ux0\user" | ForEach-Object { Get-SfoSaves "$_\savedata" } }
       Watch = { param($d, $x) Get-SubDirs "$d\ux0\user" | ForEach-Object { "$_\savedata" } } }
    @{ Name = 'Xenia'; Console = 'Xbox 360'; Exe = '^xenia(_canary)?\.exe$'; Portable = 'portable.txt'; PortableIsRoot = $true; Appdata = "$Documents\Xenia"
       Games = { param($d, $x) if (Test-HasFiles "$d\content") { New-Save 'todas' 'Todas las partidas' @("$d\content") } }
       Watch = { param($d, $x) "$d\content" } }
    @{ Name = 'RetroArch'; Console = 'Varias consolas'; Exe = '^retroarch\.exe$'; Appdata = "$env:APPDATA\RetroArch"
       Games = { param($d, $x)
           $dir = Get-RetroArchSaves $d
           if (Test-Path -LiteralPath $dir) {
               Get-ChildItem $dir -Recurse -File -ErrorAction SilentlyContinue | Group-Object BaseName | ForEach-Object { New-Save $_.Name $_.Name @($_.Group.FullName) }
           } }
       Watch = { param($d, $x) Get-RetroArchSaves $d } }
)
function Get-RetroArchSaves([string]$d) {
    (Get-IniFolder "$d\retroarch.cfg" 'savefile_directory' $d 'saves') -replace '^.*[\\/]?:[\\/](?=saves)', "$d\" -replace '^(.*\\)?default$', "$d\saves"
}

# Ejecutables de emuladores: en las carpetas que haya puesto el usuario, en las habituales de cada disco y en
# Programas, hasta 4 niveles. Las carpetas que empiezan por "_" o son copias de seguridad no se miran
function Find-EmulatorExes([string[]]$Extra) {
    $roots = @($Extra) + @(Get-FixedDrives | ForEach-Object { $d = $_; 'Emuladores', 'Emulators', 'Emulation', 'Emulador', 'Juegos\Emuladores', 'Games\Emulators' | ForEach-Object { Join-Path $d $_ } })
    $names = ($EmulatorTypes | ForEach-Object { $_.Exe }) -join '|'
    $queue = New-Object Collections.Queue
    foreach ($r in $roots) { if ($r -and (Test-Path -LiteralPath $r)) { $queue.Enqueue(@($r, 4)) } }
    # En Programas y en la carpeta del usuario solo el primer nivel, que tienen de todo
    foreach ($r in $env:ProgramFiles, "$env:LOCALAPPDATA\Programs", "$env:USERPROFILE\Emulators", "$env:USERPROFILE\Emuladores") { if ($r -and (Test-Path -LiteralPath $r)) { $queue.Enqueue(@($r, 1)) } }
    $seen = @{}
    while ($queue.Count) {
        $dir, $depth = $queue.Dequeue()
        if ($seen[$dir]) { continue }
        $seen[$dir] = $true
        $found = @(Get-DirFiles $dir '*.exe' | Where-Object { [IO.Path]::GetFileName($_) -match $names })
        if ($found) { $found; continue }
        if ($depth -gt 0) {
            foreach ($s in (Get-SubDirs $dir)) { if ((Split-Path $s -Leaf) -notmatch '^_|backup|^\$') { $queue.Enqueue(@($s, ($depth - 1))) } }
        }
    }
}

# Destino real de una carpeta que puede ser un enlace (varias versiones de un emulador con las mismas partidas)
function Resolve-LinkedDir([string]$Path) {
    try { $i = Get-Item -LiteralPath $Path -Force; if ($i.LinkType -and $i.Target) { return [IO.Path]::GetFullPath(@($i.Target)[0]) } } catch {}
    [IO.Path]::GetFullPath($Path)
}

# @{ Id; Name; Console; Detail; Exes; Watch; Games = @(@{ Key; Name; Files }) }, uno por carpeta de datos
function Get-Emulators([string[]]$Extra) {
    $names = @{}   # clave -> nombre: los que ya se supieron (el registro que lo decía puede haberse borrado)
    $saved = Read-SavesJson 'names.json'
    if ($saved) { $saved.PSObject.Properties | ForEach-Object { $names[$_.Name] = $_.Value } }
    $exes = @(Find-EmulatorExes $Extra)
    $out = [ordered]@{}
    foreach ($type in $EmulatorTypes) {
        $places = @(foreach ($exe in $exes) {
            if ([IO.Path]::GetFileName($exe) -notmatch $type.Exe) { continue }
            $x = Split-Path $exe
            $mark = @($type.Portable) | Where-Object { $_ -and (Test-Path -LiteralPath (Join-Path $x $_)) } | Select-Object -First 1
            $data = if ($mark) { if ($type.PortableIsRoot) { $x } elseif ($type.PortableDir) { Join-Path $x $type.PortableDir } else { Join-Path $x $mark } }
                    else { @($type.Appdata) | Where-Object { $_ -and (Test-Path -LiteralPath $_) } | Select-Object -First 1 }
            if (-not $data) { $data = $x }
            @{ Data = $data; Exe = $exe }
        })
        # Sin su .exe a la vista, pero con datos en la carpeta del usuario
        foreach ($a in $type.Appdata) { if ($a -and (Test-Path -LiteralPath $a)) { $places += @{ Data = $a; Exe = $null } } }
        foreach ($p in $places) {
            $data = Resolve-LinkedDir $p.Data
            $id = "$($type.Name)|$data".ToLower()
            if (-not $out.Contains($id)) {
                $x = if ($p.Exe) { Split-Path $p.Exe } else { $data }
                $name = if ($type.UseFolderName -and $p.Exe) { Split-Path $x -Leaf } else { $type.Name }
                $games = try { @(& $type.Games $data $x | Where-Object { $_ }) } catch { Write-SavesLog "ERROR al leer las partidas de $name en ${data}: $($_.Exception.Message)"; @() }
                if (-not $games -and -not $p.Exe) { continue }
                $out[$id] = @{
                    Id = $id; Name = $name; Console = $type.Console; Detail = $data; Exes = @()
                    Watch = @(& $type.Watch $data $x | Where-Object { $_ -and (Test-Path -LiteralPath $_) })
                    Games = @($games)
                }
            }
            if ($p.Exe) { $out[$id].Exes = @($out[$id].Exes) + [IO.Path]::GetFileNameWithoutExtension($p.Exe) | Select-Object -Unique }
        }
    }
    # Nombre de cada instalación: el que ya tenía (va en la clave de sus juegos: si cambiara, se perdería el
    # historial) y, si hay otra con ese nombre, con su carpeta detrás
    $ids = @{}
    $savedIds = Read-SavesJson 'emulators.json'
    if ($savedIds) { $savedIds.PSObject.Properties | ForEach-Object { $ids[$_.Name] = $_.Value } }
    $newIds = $false
    foreach ($e in $out.Values) {
        if (-not $ids[$e.Id]) {
            $base = $e.Name
            $folder = @($e.Detail -split '\\' | Where-Object { $_ -and $_ -ne 'user' })[-1]
            $try = $base
            for ($i = 1; $ids.Values -contains $try; $i++) { $try = if ($i -eq 1) { "$base ($folder)" } else { "$base ($folder $i)" } }
            $ids[$e.Id] = $try; $newIds = $true
        }
        $e.Name = $ids[$e.Id]
    }
    if ($newIds) { Write-SavesJson 'emulators.json' $ids }
    $new = $false
    foreach ($e in $out.Values) {
        foreach ($g in $e.Games) {
            $g.Key = "$($e.Name) - $($g.Id)"
            if (-not $g.Name) { $g.Name = $names[$g.Key] } elseif ($names[$g.Key] -ne $g.Name) { $names[$g.Key] = $g.Name; $new = $true }
            if (-not $g.Name) { $g.Name = $g.Id }
        }
    }
    if ($new) { Write-SavesJson 'names.json' $names }
    @($out.Values)
}
