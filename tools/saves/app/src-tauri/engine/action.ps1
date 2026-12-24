# action.ps1 - Lo que pide la ventana de Partidas (src/lib.rs, request), en un proceso aparte.
# El encargo va en un .json de la carpeta de datos: evita líos de comillas con los nombres de los juegos.
param([Parameter(Mandatory)][string]$Request)

. (Join-Path $PSScriptRoot 'engine.ps1')
try {
    $r = Read-SavesJson $Request
    Remove-Item (Join-Path $script:SavesData $Request) -Force -ErrorAction SilentlyContinue
    Set-SavesError ''
    switch ($r.Action) {
        'scan'    { Invoke-SavesScan }
        'backup'  { Invoke-SavesPoint $r.Key $r }
        'restore' { Invoke-SavesRestore $r.Key $r.Version ([string]$r.Branch) ([bool]$r.Fork) }
        'ready'   { Write-SavesReady $r.Key }
        'edit'    { Edit-SavesTimeline $r.Key { param($t) Set-VersionInfo $t $r.Version $r } }
        'branch'  { Edit-SavesTimeline $r.Key { param($t) foreach ($b in $t.Branches) { if ($b.Id -eq $r.Branch -and "$($r.Name)".Trim()) { $b.Name = "$($r.Name)".Trim() } } } }
        'ignore'  { Set-SavesIgnored $r.Key ([bool]$r.On) }
        'rename'  { Invoke-SavesLocked 'Guardando el cambio...' { Rename-SavesGame $r.Key $r.Name } }
        # La configuración. La app pide después un repaso si hace falta
        'set'     { if ($r.Name -notin 'Versions', 'Interval') { throw "Ajuste desconocido: $($r.Name)" }; Set-SavesSetting $r.Name ([int]$r.Value) }
        'list'    { if ($r.List -notin 'Off', 'EmuFolders') { throw "Lista desconocida: $($r.List)" }; Set-SavesListItem $r.List $r.Value ([bool]$r.On) }
        'custom'  { if ($r.On) { Add-SavesFolder $r.Path } else { Set-SavesSetting 'Custom' @((Get-SavesConfig).Custom | Where-Object { $_.Name -ne $r.Name }) } }
        'folder'  { Move-SavesFolder $r.Folder }
        default   { throw "Encargo desconocido: $($r.Action)" }
    }
} catch {
    Set-SavesError $_.Exception.Message
    exit 1
}
