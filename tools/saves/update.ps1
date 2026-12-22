# update.ps1 - Actualizaciones de la app Partidas ("updates" en tool.json; el contrato está en
# core\Toolkit.psm1). La última versión es la última release "partidas-v*" de GitHub (una llamada a la API).
# No cuenta como «en uso»: vive en la bandeja, así que se para, se actualiza y se vuelve a arrancar oculta.
param(
    [Parameter(Mandatory)][ValidateSet('info', 'latest', 'update')][string]$Action,
    [switch]$Auto
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'common.ps1')

switch ($Action) {
    'info' {
        [pscustomobject]@{ Installed = Get-PartidasVersion; InUse = $false; Elevated = $false }
    }
    'latest' {
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        (Get-PartidasLatest).Version
    }
    'update' {
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        $before = Get-PartidasVersion
        Set-ToolStatus 'Descargando e instalando Partidas...'
        try {
            if (-not (Install-Partidas)) { Write-PartidasLog "Partidas $before ya estaba al día" }
        } catch {
            Write-PartidasLog "ERROR al actualizar Partidas: $($_.Exception.Message)"
            throw
        }
        Get-PartidasVersion
    }
}
