# update.ps1 - Actualizaciones de la app El Archivador ("updates" en tool.json; el contrato está en
# core\Toolkit.psm1). La última versión es la última release "archivador-v*" de GitHub (una llamada a la API).
# No cuenta como «en uso»: vive en la bandeja, así que se para, se actualiza y se vuelve a arrancar oculta.
param(
    [Parameter(Mandatory)][ValidateSet('info', 'latest', 'update')][string]$Action,
    [switch]$Auto
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'common.ps1')

switch ($Action) {
    'info' {
        [pscustomobject]@{ Installed = Get-ArchivadorVersion; InUse = $false; Elevated = $false }
    }
    'latest' {
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        (Get-ArchivadorLatest).Version
    }
    'update' {
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        $before = Get-ArchivadorVersion
        Set-ToolStatus 'Descargando e instalando El Archivador...'
        try {
            if (-not (Install-Archivador)) { Write-ArchivadorLog "El Archivador $before ya estaba al día" }
        } catch {
            Write-ArchivadorLog "ERROR al actualizar El Archivador: $($_.Exception.Message)"
            throw
        }
        Get-ArchivadorVersion
    }
}
