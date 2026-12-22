# install.ps1 - Instala Partidas (lo llaman el instalador global y el gestor): descarga Ludusavi, comprueba que es
# exactamente la versión esperada, instala la app y registra la tarea del vigilante.

$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot '..\..\core\Toolkit.psm1')
. (Join-Path $PSScriptRoot 'common.ps1')

$Version = '0.31.0'
$Sha256  = 'f47a8ad8c708f01d2eb124704973beffab205e292f5287a10fc4a101f8d68706'

$bin  = Split-Path $script:SavesExe
$mark = Join-Path $bin 'version.txt'
if (-not (Test-Path $script:SavesExe) -or -not (Test-Path $mark) -or (Get-Content $mark -Raw).Trim() -ne $Version) {
    Set-ToolStatus 'Descargando Ludusavi...'
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    $ProgressPreference = 'SilentlyContinue'
    $tmp = Join-Path $env:TEMP "pctoolkit-ludusavi-$([guid]::NewGuid().ToString('N'))"
    New-Item -ItemType Directory $tmp | Out-Null
    try {
        $zip = Join-Path $tmp 'ludusavi.zip'
        Invoke-WebRequest "https://github.com/mtkennerly/ludusavi/releases/download/v$Version/ludusavi-v$Version-win64.zip" -OutFile $zip -UseBasicParsing
        if ((Get-FileHash $zip -Algorithm SHA256).Hash -ne $Sha256) { throw 'La descarga de Ludusavi no es la esperada. No se ha instalado.' }
        Expand-Archive $zip (Join-Path $tmp 'out')
        New-Item -ItemType Directory -Force $bin | Out-Null
        Copy-Item (Join-Path $tmp 'out\ludusavi.exe') $script:SavesExe -Force
        Set-Content $mark $Version
    } finally { Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue }
}

Set-ToolStatus 'Instalando la app Partidas...'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
# Sin la app, las partidas se guardan igual: se podrá instalar luego desde su página
try { Install-Partidas } catch { Write-SavesLog "ERROR al instalar la app: $($_.Exception.Message)"; if (-not (Get-PartidasExe)) { Write-Warning "La app Partidas no se ha podido instalar: $($_.Exception.Message)" } }

Register-ScheduledTask -TaskName 'PcToolkitSaves' -Force `
    -Action (New-HiddenTaskAction (Join-Path $PSScriptRoot 'Saves.ps1')) `
    -Trigger (New-ScheduledTaskTrigger -AtLogOn -User (Get-CurrentUserId)) `
    -Settings (New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit ([TimeSpan]::Zero)) `
    -Description 'PC Toolkit: guarda las partidas de los juegos con historial' | Out-Null
