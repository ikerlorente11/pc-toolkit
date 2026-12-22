# Action.ps1 - Lo que se pide desde el gestor (Start-SavesAction), en un proceso aparte para no congelarlo.
# El encargo va en un .json de la carpeta de datos: evita líos de comillas con los nombres de los juegos.
param([Parameter(Mandatory)][string]$Request)

. (Join-Path $PSScriptRoot 'engine.ps1')
try {
    $r = Read-SavesJson $Request
    Remove-Item (Join-Path $script:SavesData $Request) -Force -ErrorAction SilentlyContinue
    Set-SavesError ''
    switch ($r.Action) {
        'scan'    { Invoke-SavesScan }
        'backup'  { Invoke-SavesBackup @($r.Key) }
        'restore' { Invoke-SavesRestore $r.Key $r.Version }
        'lock'    { Invoke-SavesLock $r.Key $r.Version $true }
        'unlock'  { Invoke-SavesLock $r.Key $r.Version $false }
        'folder'  { Move-SavesFolder $r.Folder }
        default   { throw "Encargo desconocido: $($r.Action)" }
    }
} catch {
    Set-SavesError $_.Exception.Message
    exit 1
}
