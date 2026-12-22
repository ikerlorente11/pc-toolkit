# Action.ps1 - Lo que se pide desde la app Partidas o el gestor (Start-SavesAction), en un proceso aparte para no congelarlo.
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
        'edit'    { Edit-SavesTimeline $r.Key { param($t) Set-VersionInfo $t $r.Version $r } }
        'branch'  { Edit-SavesTimeline $r.Key { param($t) foreach ($b in $t.Branches) { if ($b.Id -eq $r.Branch -and "$($r.Name)".Trim()) { $b.Name = "$($r.Name)".Trim() } } } }
        'ignore'  { Set-SavesIgnored $r.Key ([bool]$r.On) }
        'rename'  { Rename-SavesGame $r.Key $r.Name }
        'folder'  { Move-SavesFolder $r.Folder }
        default   { throw "Encargo desconocido: $($r.Action)" }
    }
} catch {
    Set-SavesError $_.Exception.Message
    exit 1
}
