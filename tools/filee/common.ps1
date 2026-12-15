# common.ps1 - Dónde está Filee, su instalación y cómo se arranca y se para.
# Lo cargan con "." install.ps1, Filee.ps1 (la tarea), disable.ps1 y, dentro del gestor, settings.ps1 y home.ps1.
#
# Filee (github.com/KnifeLemon/Filee, MIT) convierte archivos: círculo de formatos al arrastrar con Ctrl, menú
# contextual (HKCU\Software\Classes\*\shell\Filee y Enviar a), carpetas vigiladas y el comando "filee". Su
# instalador (propio, con las opciones de Inno Setup: src\Filee.Setup\SetupOptions.cs) se lanza para el usuario,
# sin administrador. Se actualiza solo. Su arranque con Windows es el valor "Filee" de la clave Run, que él mismo
# lee al abrirse (SystemIntegrationService.SyncFromSystem): la herramienta lo enciende y apaga con sus opciones
# "--start-with-windows=on" y "--quit", sin tocar sus ajustes a mano.

. (Join-Path $PSScriptRoot '..\..\core\FileManagers.ps1')

$script:FileeData = Join-Path $env:LOCALAPPDATA 'PcToolkit\data\filee'
$script:FileeRepo = 'KnifeLemon/Filee'
$script:FileeRunKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'

function script:Write-FileeLog([string]$Text) { Write-FileManagerLog $script:FileeData 'Filee.log' $Text }

# Filee.exe instalado (o $null): para el usuario (lo normal) o para todos
function script:Get-FileeExe {
    foreach ($d in (Join-Path $env:LOCALAPPDATA 'Programs\Filee'), (Join-Path $env:ProgramFiles 'Filee')) {
        $exe = Join-Path $d 'Filee.exe'
        if (Test-Path $exe) { return $exe }
    }
}

# "2.6.0+c85d7a8..." -> "2.6.0"
function script:Get-FileeVersion {
    $exe = Get-FileeExe
    if ($exe) { ((Get-Item $exe).VersionInfo.ProductVersion -split '\+')[0].Trim() }
}

function script:Test-FileeRunning {
    $session = (Get-Process -Id $PID).SessionId
    [bool](Get-Process Filee -ErrorAction SilentlyContinue | Where-Object SessionId -eq $session)
}

function script:Test-FileeStartup { [bool](Get-ItemProperty $script:FileeRunKey -ErrorAction SilentlyContinue).Filee }

function script:Test-FileeMenu { Test-Path -LiteralPath 'HKCU:\Software\Classes\*\shell\Filee' }

# Abre su ventana (o, con -Background, solo en la bandeja; con -StartWithWindows, además enciende su arranque)
function script:Start-Filee([switch]$Background, [switch]$StartWithWindows) {
    $exe = Get-FileeExe
    if (-not $exe) { throw 'Filee no está instalado.' }
    $argv = @()
    if ($Background) { $argv += '--background' }
    if ($StartWithWindows) { $argv += '--start-with-windows=on' }
    if ($argv) { Start-Process $exe -ArgumentList $argv } else { Start-Process $exe }
}

# Lo cierra ("--quit" espera a que haya salido) y quita su arranque con Windows: al volver a abrirlo lo adopta
function script:Stop-Filee {
    $exe = Get-FileeExe
    if ($exe -and (Test-FileeRunning)) {
        $p = Start-Process $exe -ArgumentList '--quit' -PassThru
        if (-not $p.WaitForExit(20000)) { Write-FileeLog 'Filee --quit no ha terminado en 20 s' }
    }
    Remove-ItemProperty $script:FileeRunKey -Name Filee -ErrorAction SilentlyContinue
}

# Descarga la última versión estable, comprueba su SHA-256 y la instala en silencio para el usuario, con el menú
# contextual y el comando "filee", sin abrirlo ni ponerlo en el escritorio (su arranque lo enciende la tarea)
function script:Install-Filee {
    $installer = Get-GitHubInstaller $script:FileeRepo '^Filee-[\d.]+-win(-arm64)?-Setup\.exe$'
    $setup = Save-GitHubInstaller $installer $script:FileeData
    try {
        $argv = '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/CURRENTUSER', '/NOLAUNCH', '/TASKS="contextmenu,cli"'
        $p = Start-Process $setup -ArgumentList $argv -PassThru -Wait
        if ($p.ExitCode -ne 0) { throw "El instalador de Filee terminó con el código $($p.ExitCode)." }
    } finally { Remove-Item $setup -Force -ErrorAction SilentlyContinue }
    if (-not (Get-FileeExe)) { throw 'No se encuentra Filee después de instalarlo.' }
    Write-FileeLog "Filee $($installer.Version) instalado en $(Get-FileeExe)"
}

# Elegir archivos (diálogo de Windows, como LocalSend) y abrir el círculo de formatos de Filee con ellos. Solo en el gestor.
function script:Invoke-FileePick {
    $exe = Get-FileeExe
    if (-not $exe) { throw 'Filee no está instalado.' }
    $dlg = New-Object Microsoft.Win32.OpenFileDialog
    $dlg.Multiselect = $true
    $dlg.Title = 'Elige los archivos que quieres convertir con Filee'
    if (-not $dlg.ShowDialog()) { return }
    # Entre comillas y con las barras finales dobladas (una "\" antes de la comilla la escaparía)
    $argv = @('--convert') + @($dlg.FileNames | ForEach-Object { '"' + ($_ -replace '(\\+)$', '$1$1') + '"' })
    Start-Process $exe -ArgumentList ($argv -join ' ')
}
