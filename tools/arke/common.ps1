# common.ps1 - Dónde está Arke, su instalación y cómo se queda (o deja) las carpetas y Win+E.
# Lo cargan con "." install.ps1, Arke.ps1 (la tarea), disable.ps1 y, dentro del gestor, settings.ps1 y home.ps1.
#
# Arke (github.com/Koimsurai/Arke, AGPL-3.0) se instala con su instalador Inno Setup para el usuario, sin
# administrador, y se actualiza solo. Para hacerse predeterminado no se tocan sus claves a mano: se encienden sus
# propios ajustes "Open folders in Arke" y "Win+E ... open Arke too" (open_folders_in_arke y win_e_opens_arke en
# %APPDATA%\Arke\settings.json) y Arke, al arrancar, registra lo que haga falta (guarda antes lo que hubiera en
# %APPDATA%\Arke\folder-handler-backup.json). Para devolverlo todo, "arke --restore-explorer", que además apaga
# el ajuste. Arke solo lee sus ajustes al arrancar, así que para cambiarlos se cierra antes ("arke --quit").
# Se queda en segundo plano: en las versiones nuevas de Windows, Win+E solo llega a Arke por su gancho de teclado.

. (Join-Path $PSScriptRoot '..\..\core\FileManagers.ps1')

$script:ArkeData     = Join-Path $env:LOCALAPPDATA 'PcToolkit\data\arke'
$script:ArkeRepo     = 'Koimsurai/Arke'
$script:ArkeSettings = Join-Path $env:APPDATA 'Arke\settings.json'
$script:ArkeUninstallKey = '{3593FF9D-559F-4CAF-98F5-21A310C846D4}_is1'   # AppId de su instalador (installer\arke.iss)

function script:Write-ArkeLog([string]$Text) { Write-FileManagerLog $script:ArkeData 'Arke.log' $Text }

# arke.exe instalado (o $null): para el usuario (lo normal), para todos o donde diga el registro de desinstalación
function script:Get-ArkeExe {
    foreach ($d in (Join-Path $env:LOCALAPPDATA 'Programs\Arke'), (Join-Path $env:ProgramFiles 'Arke')) {
        $exe = Join-Path $d 'arke.exe'
        if (Test-Path $exe) { return $exe }
    }
    foreach ($hive in 'HKCU', 'HKLM') {
        $e = Get-ItemProperty "$($hive):\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\$script:ArkeUninstallKey" -ErrorAction SilentlyContinue
        if ($e.InstallLocation) {
            $exe = Join-Path $e.InstallLocation 'arke.exe'
            if (Test-Path $exe) { return $exe }
        }
    }
}

function script:Get-ArkeVersion {
    $exe = Get-ArkeExe
    if ($exe) { ((Get-Item $exe).VersionInfo.ProductVersion -split '[+ ]')[0].Trim() }
}

function script:Get-ArkeProcesses {
    $session = (Get-Process -Id $PID).SessionId
    @(Get-Process arke -ErrorAction SilentlyContinue | Where-Object SessionId -eq $session)
}

function script:Test-ArkeRunning { [bool](Get-ArkeProcesses) }

# Ejecuta arke.exe con argumentos y espera a que termine (como mucho $Seconds)
function script:Invoke-Arke([string[]]$Arguments, [int]$Seconds = 20) {
    $exe = Get-ArkeExe
    if (-not $exe) { throw 'Arke no está instalado.' }
    $p = Start-Process $exe -ArgumentList $Arguments -PassThru
    if (-not $p.WaitForExit($Seconds * 1000)) { Write-ArkeLog "arke $($Arguments -join ' ') no ha terminado en $Seconds s" }
}

function script:Start-Arke([string]$Path, [switch]$Background) {
    $exe = Get-ArkeExe
    if (-not $exe) { throw 'Arke no está instalado.' }
    if ($Background) { Start-Process $exe -ArgumentList '--background' }
    elseif ($Path) { Start-Process $exe -ArgumentList "`"$Path`"" }
    else { Start-Process $exe }
}

# Cierra el Arke en segundo plano (y sus ventanas) para que lea o deje de pisar sus ajustes
function script:Stop-Arke {
    if (-not (Test-ArkeRunning)) { return }
    Invoke-Arke @('--quit') 15
    $procs = Get-ArkeProcesses
    if ($procs) {
        $procs | ForEach-Object { [void]$_.CloseMainWindow() }
        $procs | ForEach-Object { [void]$_.WaitForExit(5000) }
        Get-ArkeProcesses | Stop-Process -Force -ErrorAction SilentlyContinue
    }
}

# Descarga la última versión estable, comprueba su SHA-256 y la instala en silencio para el usuario
function script:Install-Arke {
    $installer = Get-GitHubInstaller $script:ArkeRepo '^arke-[\d.]+(-arm64)?-setup\.exe$'
    $setup = Save-GitHubInstaller $installer $script:ArkeData
    try {
        $p = Start-Process $setup -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/CURRENTUSER' -PassThru -Wait
        if ($p.ExitCode -ne 0) { throw "El instalador de Arke terminó con el código $($p.ExitCode)." }
    } finally { Remove-Item $setup -Force -ErrorAction SilentlyContinue }
    if (-not (Get-ArkeExe)) { throw 'No se encuentra Arke después de instalarlo.' }
    Write-ArkeLog "Arke $($installer.Version) instalado en $(Get-ArkeExe)"
}

# Pone sus dos interruptores en settings.json tocando solo esos valores (el resto del archivo se deja tal cual)
function script:Set-ArkeTakeover([bool]$On) {
    $value = if ($On) { 'true' } else { 'false' }
    $text = if (Test-Path $script:ArkeSettings) { [IO.File]::ReadAllText($script:ArkeSettings) } else { '{}' }
    if (-not $text.Trim()) { $text = '{}' }
    foreach ($key in 'open_folders_in_arke', 'win_e_opens_arke') {
        $pattern = '"' + $key + '"\s*:\s*(true|false)'
        if ($text -match $pattern) { $text = [regex]::Replace($text, $pattern, "`"$key`":$value") }
        else {
            $i = $text.IndexOf('{')
            if ($i -lt 0) { throw "No se entiende $script:ArkeSettings." }
            $sep = if ($text.Substring($i + 1).Trim().StartsWith('}')) { '' } else { ',' }
            $text = $text.Insert($i + 1, "`"$key`":$value$sep")
        }
    }
    New-Item -ItemType Directory -Force -Path (Split-Path $script:ArkeSettings) | Out-Null
    [IO.File]::WriteAllText($script:ArkeSettings, $text, (New-Object Text.UTF8Encoding $false))
}

function script:Test-ArkeTakeover {
    if (-not (Test-Path $script:ArkeSettings)) { return $false }
    [IO.File]::ReadAllText($script:ArkeSettings) -match '"open_folders_in_arke"\s*:\s*true'
}

# Arke pasa a abrir las carpetas y Win+E y se queda en segundo plano (si ya estaba en marcha, se reinicia para que
# lea el ajuste). Al arrancar con el ajuste encendido solo registra lo de este usuario: no pide administrador.
function script:Enable-ArkeDefault {
    if (-not (Get-ArkeExe)) { throw 'Arke no está instalado.' }
    if (-not (Test-ArkeTakeover) -or (Get-FolderHandler) -ne 'arke') { Stop-Arke }
    Set-ArkeTakeover $true
    if (-not (Test-ArkeRunning)) { Start-Arke -Background }
    for ($i = 0; $i -lt 20 -and (Get-FolderHandler) -ne 'arke'; $i++) { Start-Sleep -Milliseconds 500 }
    if ((Get-FolderHandler) -ne 'arke') { throw 'Arke no se ha registrado para abrir las carpetas (mira su log en %LOCALAPPDATA%\Arke).' }
}

# Todo vuelve a como estaba antes de Arke (su copia de seguridad) y el ajuste se apaga. Se cierra Arke antes: si
# siguiera abierto, al guardar sus ajustes volvería a encender el interruptor.
function script:Disable-ArkeDefault {
    if (-not (Get-ArkeExe)) { return }
    # Sin nada suyo (p. ej. al reinstalar la herramienta ya desactivada al actualizar PC Toolkit), no se toca nada:
    # ni se cierra un Arke que se haya abierto a mano
    $backup = Join-Path (Split-Path $script:ArkeSettings) 'folder-handler-backup.json'
    if (-not (Test-ArkeTakeover) -and -not (Test-Path $backup) -and 'arke' -notin (Get-FolderHandler), (Get-WinEHandler)) { return }
    Stop-Arke
    Invoke-Arke @('--restore-explorer') 30
    Get-ArkeProcesses | Stop-Process -Force -ErrorAction SilentlyContinue
    if (Test-ArkeTakeover) { Set-ArkeTakeover $false }
}
