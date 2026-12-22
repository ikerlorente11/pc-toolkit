# update.ps1 - Actualizaciones de la app Partidas ("updates" en tool.json; el contrato está en core\Toolkit.psm1). La
# última versión es la última release "partidas-v*" de GitHub.
param(
    [Parameter(Mandatory)][ValidateSet('info', 'latest', 'update')][string]$Action,
    [switch]$Auto
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'common.ps1')
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

switch ($Action) {
    'info'   { [pscustomobject]@{ Installed = Get-PartidasVersion; InUse = Test-PartidasRunning; Elevated = $false } }
    'latest' { (Get-PartidasLatest).Version }
    'update' {
        if ($Auto -and (Test-PartidasRunning)) { throw 'Partidas está abierta: se actualizará cuando la cierres.' }
        Set-ToolStatus 'Descargando e instalando Partidas...'
        try { Install-Partidas } catch { Write-SavesLog "ERROR al actualizar la app: $($_.Exception.Message)"; throw }
        Get-PartidasVersion
    }
}
