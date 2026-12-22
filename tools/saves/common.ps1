# common.ps1 - Dónde está la app Partidas, su versión y cómo descargarla, arrancarla y pararla. Lo cargan
# con "." install.ps1, update.ps1, disable.ps1, Partidas.ps1 y, dentro del gestor, home.ps1. Funciones "script:"
# para que sigan vivas en los botones.
#
# La app es independiente (tiene dentro el motor, la vigilancia y sus ajustes); aquí solo se instala, se arranca y se
# actualiza. Es la de tools\saves\app (Tauri): el CI de PC Toolkit la compila en Windows y publica su instalador
# NSIS en las releases del repo con etiqueta "partidas-v<versión>". Se instala para el usuario actual, en
# %LOCALAPPDATA%\Partidas, y vive en la bandeja (con --hidden arranca sin abrir la ventana).

$script:PartidasData = Join-Path $env:LOCALAPPDATA 'PcToolkit\data\saves'
$script:PartidasRepo = 'ikerlorente11/pc-toolkit'
$script:PartidasUninstallKey = 'HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Partidas'
# el "Iniciar con Windows" de la propia app (tauri-plugin-autostart): con la herramienta lo hace la tarea
$script:PartidasRunKey = 'HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\Run'

function script:Write-PartidasLog([string]$Text) {
    New-Item -ItemType Directory -Force -Path $script:PartidasData | Out-Null
    Add-Content (Join-Path $script:PartidasData 'Partidas.log') "$(Get-Date -Format 'yyyy-MM-dd HH:mm:ss') $Text"
}

function script:Get-PartidasExe {
    $e = Get-ItemProperty $script:PartidasUninstallKey -ErrorAction SilentlyContinue
    if ($e.InstallLocation) {
        $exe = Join-Path $e.InstallLocation.Trim('"') 'partidas.exe'   # NSIS la guarda entre comillas
        if (Test-Path $exe) { return $exe }
    }
    $exe = Join-Path $env:LOCALAPPDATA 'Partidas\partidas.exe'
    if (Test-Path $exe) { return $exe }
}

function script:Get-PartidasVersion {
    $exe = Get-PartidasExe
    if ($exe) { ((Get-Item $exe).VersionInfo.ProductVersion -split '\.')[0..2] -join '.' }
}

function script:Test-PartidasRunning {
    [bool](Get-Process partidas -ErrorAction SilentlyContinue)
}

# La última release de la app (etiqueta partidas-v*): versión y dirección de su instalador
function script:Get-PartidasLatest {
    # Las releases de todas las apps del repo van mezcladas: se recorren por páginas hasta dar con la suya (con una
    # sola página de 30, una app que lleva tiempo sin publicar se quedaba fuera y parecía no tener ninguna)
    $release = $null
    for ($page = 1; -not $release -and $page -le 10; $page++) {
        $releases = @((Invoke-RestMethod "https://api.github.com/repos/$script:PartidasRepo/releases?per_page=100&page=$page" -UseBasicParsing) | ForEach-Object { $_ })   # PS 5.1 da el array JSON como un solo objeto
        $release = $releases | Where-Object { $_.tag_name -like 'partidas-v*' -and -not $_.draft } | Select-Object -First 1
        if ($releases.Count -lt 100) { break }
    }
    if (-not $release) { throw 'No hay ninguna release de Partidas todavía.' }
    $asset = $release.assets | Where-Object { $_.name -like '*setup.exe' } | Select-Object -First 1
    if (-not $asset) { throw "La release $($release.tag_name) no trae instalador." }
    [pscustomobject]@{ Version = $release.tag_name -replace '^partidas-v', ''; Url = $asset.browser_download_url; Name = $asset.name }
}

function script:Start-Partidas([switch]$Hidden) {
    $exe = Get-PartidasExe
    if (-not $exe) { throw 'Partidas no está instalado.' }
    if ($Hidden) { Start-Process $exe -ArgumentList '--hidden' } else { Start-Process $exe }
}

function script:Stop-Partidas {
    Get-Process partidas -ErrorAction SilentlyContinue | Stop-Process -Force
}

# Con la herramienta, la tarea lo arranca al iniciar sesión: fuera el arranque propio de la app (no se duplica
# y, al desactivar la herramienta, deja de arrancar de verdad)
function script:Remove-PartidasAutostart {
    Remove-ItemProperty $script:PartidasRunKey -Name 'Partidas' -ErrorAction SilentlyContinue
}

# Descarga e instala (o actualiza) la app en silencio, para el usuario actual. Solo hacia arriba. Si estaba
# arrancada, la para para instalar y la vuelve a arrancar oculta (está en la bandeja: no se pierde nada).
function script:Install-Partidas {
    $latest = Get-PartidasLatest
    $current = Get-PartidasVersion
    if ($current -and ([version]$current -ge [version]$latest.Version)) { return $false }
    New-Item -ItemType Directory -Force -Path $script:PartidasData | Out-Null
    $setup = Join-Path $script:PartidasData $latest.Name
    Invoke-WebRequest $latest.Url -OutFile $setup -UseBasicParsing
    $wasRunning = Test-PartidasRunning
    Stop-Partidas
    $p = Start-Process $setup -ArgumentList '/S', '/currentuser' -PassThru -Wait
    Remove-Item $setup -ErrorAction SilentlyContinue
    if ($p.ExitCode -ne 0) { throw "El instalador de Partidas terminó con el código $($p.ExitCode)." }
    if (-not (Get-PartidasExe)) { throw 'No se encuentra Partidas después de instalarlo.' }
    Write-PartidasLog "Partidas $($latest.Version) instalado en $(Get-PartidasExe)"
    if ($wasRunning) { Start-Partidas -Hidden }
    $true
}
