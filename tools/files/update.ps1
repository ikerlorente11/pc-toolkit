# update.ps1 - Actualizaciones de Files ("updates" en tool.json; el contrato está en core\Toolkit.psm1).
# La última versión es la última release estable de github.com/files-community/Files (una llamada a la API) y se
# actualiza con winget, igual que se instaló. Después, si Files es el explorador predeterminado, se vuelve a copiar
# su lanzador (el de %LOCALAPPDATA%\Files sería el de la versión anterior).

param(
    [Parameter(Mandatory)][ValidateSet('info', 'latest', 'update')][string]$Action,
    [switch]$Auto
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'common.ps1')

switch ($Action) {
    'info' {
        [pscustomobject]@{ Installed = Get-FilesVersion; InUse = Test-FilesRunning; Elevated = $false }
    }
    'latest' {
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        $release = Invoke-RestMethod 'https://api.github.com/repos/files-community/Files/releases/latest' -UseBasicParsing
        $release.tag_name -replace '^v', ''
    }
    'update' {
        if (-not (Get-FilesPackage)) { throw 'Files no está instalado.' }
        if ($Auto -and (Test-FilesRunning)) { throw 'Files está abierto: se actualizará cuando lo cierres.' }
        $before = Get-FilesVersion
        Set-ToolStatus 'Actualizando Files con winget...'
        try {
            Install-WingetPackage $script:FilesWingetId -Upgrade
        } catch {
            Write-FilesLog "ERROR al actualizar Files: $($_.Exception.Message)"
            throw
        }
        $after = Get-FilesVersion
        if (-not (Test-NewerVersion $after $before)) {
            throw "winget todavía no ofrece una versión de Files más nueva que la $before; se reintentará más tarde."
        }
        if ((Get-FolderHandler) -eq 'files') { Copy-FilesLauncher }
        Write-FilesLog "Files actualizado de $before a $after"
        $after
    }
}
