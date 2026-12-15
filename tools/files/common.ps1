# common.ps1 - Dónde está Files, su instalación y cómo se queda (o deja) las carpetas y Win+E.
# Lo cargan con "." install.ps1, Files.ps1 (la tarea), disable.ps1, update.ps1 y, dentro del gestor, settings.ps1 y home.ps1.
#
# Files (files.community, MPL-2.0) es un paquete MSIX: winget lo instala para el usuario, sin administrador.
# Para hacerse predeterminado, Files (Ajustes › Avanzado) copia su lanzador Files.App.Launcher.exe del paquete a
# %LOCALAPPDATA%\Files, con Branch.txt diciendo qué Files abre, y aplica SetFilesAsDefault.reg: las órdenes de
# Folder\shell\open, Folder\shell\explore y Win+E apuntando al lanzador (src\Files.App\ViewModels\Settings\
# AdvancedViewModel.cs). Aquí se hace lo mismo, pero solo para el usuario: Files lo hace con regedit como
# administrador, y para quitarlo escribe en HKEY_CLASSES_ROOT. Files ve su interruptor encendido igual (mira si
# la orden de Folder\shell\open lleva Files.App.Launcher.exe).

. (Join-Path $PSScriptRoot '..\..\core\FileManagers.ps1')

$script:FilesData     = Join-Path $env:LOCALAPPDATA 'PcToolkit\data\files'
$script:FilesWingetId = 'FilesCommunity.Files'
$script:FilesLauncherDir = Join-Path $env:LOCALAPPDATA 'Files'
$script:FilesLauncherCmd = '"%LOCALAPPDATA%\Files\Files.App.Launcher.exe" "%1"'
$script:FilesWinECmd     = '"%LOCALAPPDATA%\Files\Files.App.Launcher.exe"'

function script:Write-FilesLog([string]$Text) { Write-FileManagerLog $script:FilesData 'Files.log' $Text }

# El paquete instalado de Files estable (familia Files_*: la versión Preview es otro paquete y no se usa)
function script:Get-FilesPackage {
    Get-AppxPackage -Name 'Files' -ErrorAction SilentlyContinue | Where-Object { $_.PackageFamilyName -like 'Files_*' } |
        Sort-Object Version -Descending | Select-Object -First 1
}

function script:Get-FilesVersion {
    $p = Get-FilesPackage
    if ($p) { ([version]$p.Version).ToString(3) }
}

function script:Test-FilesRunning {
    $session = (Get-Process -Id $PID).SessionId
    [bool](Get-Process Files -ErrorAction SilentlyContinue | Where-Object { $_.SessionId -eq $session -and $_.Path -like '*\WindowsApps\Files_*' })
}

# Abre Files (con una carpeta, por su protocolo files-stable:, como su lanzador)
function script:Start-Files([string]$Path) {
    $p = Get-FilesPackage
    if (-not $p) { throw 'Files no está instalado.' }
    if ($Path) { Start-Process "files-stable:?folder=$([Uri]::EscapeDataString($Path))" }
    else { Start-Process "shell:AppsFolder\$($p.PackageFamilyName)!App" }
}

function script:Install-Files {
    Install-WingetPackage $script:FilesWingetId
    if (-not (Get-FilesPackage)) { throw 'No se encuentra Files después de instalarlo.' }
    Write-FilesLog "Files $(Get-FilesVersion) instalado con winget"
}

# Copia el lanzador del paquete (también tras actualizar Files: el de %LOCALAPPDATA%\Files sería el viejo)
function script:Copy-FilesLauncher {
    $p = Get-FilesPackage
    if (-not $p) { throw 'Files no está instalado.' }
    $src = Join-Path $p.InstallLocation 'Assets\FilesOpenDialog\Files.App.Launcher.exe'
    if (-not (Test-Path $src)) { throw 'Esta versión de Files no trae su lanzador (Assets\FilesOpenDialog\Files.App.Launcher.exe).' }
    New-Item -ItemType Directory -Force -Path $script:FilesLauncherDir | Out-Null
    Copy-Item $src (Join-Path $script:FilesLauncherDir 'Files.App.Launcher.exe') -Force
    [IO.File]::WriteAllText((Join-Path $script:FilesLauncherDir 'Branch.txt'), 'files-stable', (New-Object Text.UTF8Encoding $false))
}

function script:Enable-FilesDefault {
    Copy-FilesLauncher
    Set-ClassCommand 'Folder\shell\open' $script:FilesLauncherCmd -Expand
    Set-ClassCommand 'Folder\shell\explore' $script:FilesLauncherCmd -Expand
    Set-ClassCommand "$script:WinEClsid\shell\opennewwindow" $script:FilesWinECmd -Expand
}

# Sus órdenes fuera (las de otros programas se quedan) y su lanzador también, como hace Files al apagarlo
function script:Disable-FilesDefault {
    [void](Remove-ClassVerbIfOurs 'Folder\shell\open' 'Files.App.Launcher' 'Folder')
    [void](Remove-ClassVerbIfOurs 'Folder\shell\explore' 'Files.App.Launcher' 'Folder')
    [void](Remove-ClassVerbIfOurs "$script:WinEClsid\shell\opennewwindow" 'Files.App.Launcher' 'CLSID')
    if (Test-Path (Join-Path $script:FilesLauncherDir 'Files.App.Launcher.exe')) {
        Remove-Item $script:FilesLauncherDir -Recurse -Force -ErrorAction SilentlyContinue
    }
}
