# common.ps1 - Dónde está la app El Archivador, su versión y cómo descargarla, arrancarla y pararla. Lo cargan
# con "." install.ps1, update.ps1, disable.ps1, Archivador.ps1 y, dentro del gestor, home.ps1. Funciones "script:"
# para que sigan vivas en los botones.
#
# La app es la de tools\archivador\app (Tauri): el CI de PC Toolkit la compila en Windows y publica su instalador
# NSIS en las releases del repo con etiqueta "archivador-v<versión>". Se instala para el usuario actual, en
# %LOCALAPPDATA%\El Archivador, y vive en la bandeja (con --hidden arranca sin abrir la ventana).

$script:ArchivadorData = Join-Path $env:LOCALAPPDATA 'PcToolkit\data\archivador'
$script:ArchivadorRepo = 'ikerlorente11/pc-toolkit'
$script:ArchivadorUninstallKey = 'HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\El Archivador'
# el "Iniciar con Windows" de la propia app (tauri-plugin-autostart): con la herramienta lo hace la tarea
$script:ArchivadorRunKey = 'HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\Run'

function script:Write-ArchivadorLog([string]$Text) {
    New-Item -ItemType Directory -Force -Path $script:ArchivadorData | Out-Null
    Add-Content (Join-Path $script:ArchivadorData 'Archivador.log') "$(Get-Date -Format 'yyyy-MM-dd HH:mm:ss') $Text"
}

function script:Get-ArchivadorExe {
    $e = Get-ItemProperty $script:ArchivadorUninstallKey -ErrorAction SilentlyContinue
    if ($e.InstallLocation) {
        $exe = Join-Path $e.InstallLocation.Trim('"') 'el-archivador.exe'   # NSIS la guarda entre comillas
        if (Test-Path $exe) { return $exe }
    }
    $exe = Join-Path $env:LOCALAPPDATA 'El Archivador\el-archivador.exe'
    if (Test-Path $exe) { return $exe }
}

function script:Get-ArchivadorVersion {
    $exe = Get-ArchivadorExe
    if ($exe) { ((Get-Item $exe).VersionInfo.ProductVersion -split '\.')[0..2] -join '.' }
}

function script:Test-ArchivadorRunning {
    [bool](Get-Process el-archivador -ErrorAction SilentlyContinue)
}

# La última release de la app (etiqueta archivador-v*): versión y dirección de su instalador
function script:Get-ArchivadorLatest {
    # Las releases de todas las apps del repo van mezcladas: se recorren por páginas hasta dar con la suya (con una
    # sola página de 30, una app que lleva tiempo sin publicar se quedaba fuera y parecía no tener ninguna)
    $release = $null
    for ($page = 1; -not $release -and $page -le 10; $page++) {
        $releases = @((Invoke-RestMethod "https://api.github.com/repos/$script:ArchivadorRepo/releases?per_page=100&page=$page" -UseBasicParsing) | ForEach-Object { $_ })   # PS 5.1 da el array JSON como un solo objeto
        $release = $releases | Where-Object { $_.tag_name -like 'archivador-v*' -and -not $_.draft } | Select-Object -First 1
        if ($releases.Count -lt 100) { break }
    }
    if (-not $release) { throw 'No hay ninguna release de El Archivador todavía.' }
    $asset = $release.assets | Where-Object { $_.name -like '*setup.exe' } | Select-Object -First 1
    if (-not $asset) { throw "La release $($release.tag_name) no trae instalador." }
    [pscustomobject]@{ Version = $release.tag_name -replace '^archivador-v', ''; Url = $asset.browser_download_url; Name = $asset.name }
}

function script:Start-Archivador([switch]$Hidden) {
    $exe = Get-ArchivadorExe
    if (-not $exe) { throw 'El Archivador no está instalado.' }
    if ($Hidden) { Start-Process $exe -ArgumentList '--hidden' } else { Start-Process $exe }
}

function script:Stop-Archivador {
    Get-Process el-archivador -ErrorAction SilentlyContinue | Stop-Process -Force
}

# Con la herramienta, la tarea lo arranca al iniciar sesión: fuera el arranque propio de la app (no se duplica
# y, al desactivar la herramienta, deja de arrancar de verdad)
function script:Remove-ArchivadorAutostart {
    Remove-ItemProperty $script:ArchivadorRunKey -Name 'El Archivador' -ErrorAction SilentlyContinue
}

# Descarga e instala (o actualiza) la app en silencio, para el usuario actual. Solo hacia arriba. Si estaba
# arrancada, la para para instalar y la vuelve a arrancar oculta (está en la bandeja: no se pierde nada).
function script:Install-Archivador {
    $latest = Get-ArchivadorLatest
    $current = Get-ArchivadorVersion
    if ($current -and ([version]$current -ge [version]$latest.Version)) { return $false }
    New-Item -ItemType Directory -Force -Path $script:ArchivadorData | Out-Null
    $setup = Join-Path $script:ArchivadorData $latest.Name
    Invoke-WebRequest $latest.Url -OutFile $setup -UseBasicParsing
    $wasRunning = Test-ArchivadorRunning
    Stop-Archivador
    $p = Start-Process $setup -ArgumentList '/S', '/currentuser' -PassThru -Wait
    Remove-Item $setup -ErrorAction SilentlyContinue
    if ($p.ExitCode -ne 0) { throw "El instalador de El Archivador terminó con el código $($p.ExitCode)." }
    if (-not (Get-ArchivadorExe)) { throw 'No se encuentra El Archivador después de instalarlo.' }
    Write-ArchivadorLog "El Archivador $($latest.Version) instalado en $(Get-ArchivadorExe)"
    if ($wasRunning) { Start-Archivador -Hidden }
    $true
}
