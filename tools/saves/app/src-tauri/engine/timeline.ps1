# timeline.ps1 - La línea de tiempo de cada juego: de qué versión viene cada una, en qué rama está y su nombre,
# etiquetas y nota. Ludusavi solo lleva una lista; esto va aparte, junto a las copias (<carpeta>\.partidas\), para que
# viaje con ellas. Lo carga engine.ps1.
#
#   At        la versión de la que sale lo que hay ahora en el juego: la próxima copia cuelga de ella
#   Active    la rama en la que se está jugando
#   Branches  Id, Name, From (la versión de la que sale; $null en la principal)
#   Versions  id -> Parent, Branch, Name, Tags, Note, Protected
#
# Ludusavi borra las más antiguas sin saber de ramas: las que hacen falta se le marcan como protegidas (ver
# Get-TimelineLocks).

function Get-TimelinePath([string]$Key) { Join-Path (Get-SavesConfig).Folder (Join-Path '.partidas' (Split-Path (Get-SavesHistoryName $Key) -Leaf)) }

function Get-Timeline([string]$Key) {
    $t = @{ Key = $Key; At = $null; Active = 'main'; Branches = @(@{ Id = 'main'; Name = 'Principal'; From = $null }); Versions = @{}; New = $true }
    $path = Get-TimelinePath $Key
    if (-not [IO.File]::Exists($path)) { return $t }
    $j = [IO.File]::ReadAllText($path) | ConvertFrom-Json   # si está dañado, mejor parar que perder nombres y ramas
    $t.New = $false; $t.At = $j.At; $t.Active = $j.Active
    $t.Branches = @($j.Branches | ForEach-Object { @{ Id = $_.Id; Name = $_.Name; From = $_.From } })
    foreach ($p in $j.Versions.PSObject.Properties) {
        $v = $p.Value
        $t.Versions[$p.Name] = @{ Parent = $v.Parent; Branch = $v.Branch; Name = [string]$v.Name; Tags = @($v.Tags | Where-Object { $_ }); Note = [string]$v.Note; Protected = [bool]$v.Protected }
    }
    $t
}

function Save-Timeline($T) {
    $path = Get-TimelinePath $T.Key
    [void][IO.Directory]::CreateDirectory((Split-Path $path))
    $json = ConvertTo-Json -InputObject @{ Key = $T.Key; At = $T.At; Active = $T.Active; Branches = @($T.Branches); Versions = $T.Versions } -Depth 6 -Compress
    [IO.File]::WriteAllText("$path.tmp", $json)
    if ([IO.File]::Exists($path)) { [IO.File]::Replace("$path.tmp", $path, [NullString]::Value) } else { [IO.File]::Move("$path.tmp", $path) }
}

# La última versión de una rama. $List: las que hay, de la más nueva a la más antigua
function Get-BranchHead($T, $List, [string]$Branch) {
    foreach ($v in $List) { if ($T.Versions[$v.Id].Branch -eq $Branch) { return $v.Id } }
}

# Pone al día la línea de tiempo con las versiones que hay: las nuevas cuelgan de At, en la rama activa; las que
# Ludusavi ha borrado se quitan y sus hijas pasan a su madre
function Sync-Timeline($T, $List) {
    $ids = @{}
    for ($i = $List.Count - 1; $i -ge 0; $i--) {
        $id = $List[$i].Id
        $ids[$id] = $true
        if ($T.Versions.ContainsKey($id)) { continue }
        $T.Versions[$id] = @{ Parent = $T.At; Branch = $T.Active; Name = ''; Tags = @(); Note = ''; Protected = ($T.New -and $List[$i].Locked) }
        $T.At = $id
    }
    foreach ($id in @($T.Versions.Keys)) {
        if ($ids[$id]) { continue }
        $parent = $T.Versions[$id].Parent
        foreach ($v in $T.Versions.Values) { if ($v.Parent -eq $id) { $v.Parent = $parent } }
        foreach ($b in $T.Branches) { if ($b.From -eq $id) { $b.From = $parent } }
        if ($T.At -eq $id) { $T.At = $parent }
        $T.Versions.Remove($id)
    }
    if (-not $T.At -and $List.Count) { $T.At = $List[0].Id; $T.Active = $T.Versions[$T.At].Branch }
}

# Las versiones que no se pueden borrar: las protegidas, con nombre, etiquetas o nota, el final de cada rama, los
# puntos de los que salen y aquella en la que se está
function Get-TimelineLocks($T, $List) {
    $keep = @{}
    foreach ($id in $T.Versions.Keys) { $v = $T.Versions[$id]; if ($v.Protected -or $v.Name -or $v.Note -or $v.Tags.Count) { $keep[$id] = $true } }
    if ($T.Branches.Count -gt 1) { foreach ($b in $T.Branches) { $h = Get-BranchHead $T $List $b.Id; if ($h) { $keep[$h] = $true }; if ($b.From) { $keep[$b.From] = $true } } }
    if ($T.At -and $List.Count -and $T.At -ne $List[0].Id) { $keep[$T.At] = $true }
    if ($script:TimelineHold) { $keep[$script:TimelineHold] = $true }   # la que se está restaurando
    $keep
}

# Mueve el juego a una versión ya restaurada. Si no es el final de su rama (o se pide una nueva), lo que se juegue
# desde ahí va a otra rama: así no se pierde lo que venía después
function Move-Timeline($T, $List, [string]$Version, [string]$BranchName, [bool]$Fork) {
    $from = $T.Versions[$Version].Branch
    # La rama activa sin nada guardado sobra al irse de ella
    if (-not (Get-BranchHead $T $List $T.Active)) { $T.Branches = @($T.Branches | Where-Object { $_.Id -ne $T.Active -or $_.Id -eq 'main' }) }
    if ($Fork -or (Get-BranchHead $T $List $from) -ne $Version) {
        $n = 1
        while ($T.Branches | Where-Object { $_.Id -eq "b$n" }) { $n++ }
        if (-not $BranchName) { $BranchName = "Rama $($n + 1)" }
        $T.Branches = @($T.Branches) + @{ Id = "b$n"; Name = $BranchName; From = $Version }
        $T.Active = "b$n"
    } else { $T.Active = $from }
    $T.At = $Version
}
