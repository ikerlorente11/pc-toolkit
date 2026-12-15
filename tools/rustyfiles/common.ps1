# common.ps1 - Dónde está rustyfiles, su instalación y cómo se queda (o deja) las carpetas y Win+E.
# Lo cargan con "." install.ps1, RustyFiles.ps1 (la tarea), disable.ps1 y, dentro del gestor, settings.ps1 y home.ps1.
#
# rustyfiles (github.com/gelenmedya/rustyfiles, MIT) se instala con Velopack para el usuario, sin administrador,
# en %LOCALAPPDATA%\rustyfiles, y se actualiza solo. Las claves con las que se hace predeterminado son las de su
# crates\rf-win\src\default_fm.rs (las mismas que su interruptor Ajustes › Avanzado › "Set as default file manager"),
# así que la herramienta y ese interruptor no se pisan.

. (Join-Path $PSScriptRoot '..\..\core\FileManagers.ps1')

$script:RustyData = Join-Path $env:LOCALAPPDATA 'PcToolkit\data\rustyfiles'
$script:RustyRepo = 'gelenmedya/rustyfiles'
# Papelera y Este equipo: sus iconos del escritorio usan el verbo open (su issue 2577)
$script:RustyShellClasses = [ordered]@{
    'CLSID\{645FF040-5081-101B-9F08-00AA002F954E}' = 'shell:RecycleBinFolder'
    'CLSID\{20D04FE0-3AEA-1069-A2D8-08002B30309D}' = 'shell:MyComputerFolder'
}
# Los diálogos Abrir y Guardar de los demás programas (rustyfiles los cambia por los suyos al instalarse)
$script:RustyDialogClsids = @('{DC1C5A9C-E88A-4dde-A5A1-60F82A20AEF7}', '{C0B4E2F3-BA21-4773-8DBA-335EC946EB8B}')
$script:RustyArchiveExts = @('.zip', '.7z', '.rar', '.tar', '.tgz', '.txz', '.tzst', '.tbz2', '.tbz', '.gz', '.bz2', '.xz', '.zst')

function script:Write-RustyLog([string]$Text) { Write-FileManagerLog $script:RustyData 'rustyfiles.log' $Text }

function script:Get-RustyExe {
    $exe = Join-Path $env:LOCALAPPDATA 'rustyfiles\current\rustyfiles.exe'
    if (Test-Path $exe) { $exe }
}

# Versión instalada: la que apunta Velopack en current\sq.version (el exe no la lleva en sus propiedades)
function script:Get-RustyVersion {
    $exe = Get-RustyExe
    if (-not $exe) { return $null }
    $nuspec = Join-Path (Split-Path $exe) 'sq.version'
    if (Test-Path $nuspec) {
        try { return ([xml](Get-Content $nuspec -Raw -Encoding UTF8)).package.metadata.version } catch {}
    }
    $v = (Get-Item $exe).VersionInfo.ProductVersion
    if ($v) { $v.Trim() }
}

function script:Test-RustyRunning {
    $session = (Get-Process -Id $PID).SessionId
    [bool](Get-Process rustyfiles -ErrorAction SilentlyContinue | Where-Object SessionId -eq $session)
}

function script:Start-RustyFiles([string]$Path) {
    $exe = Get-RustyExe
    if (-not $exe) { throw 'rustyfiles no está instalado.' }
    if ($Path) { Start-Process $exe -ArgumentList "`"$Path`"" } else { Start-Process $exe }
}

# Descarga la última versión estable (sin las beta), comprueba su SHA-256 y la instala en silencio. Antes deja
# apuntado en sus ajustes que ya ha arrancado alguna vez: si no, en su primer arranque se haría predeterminado él
# solo, sin preguntar, aunque la herramienta esté desactivada (installer.rs, first_start_defaults). Después quita
# los diálogos Abrir/Guardar propios que activa al instalarse (se pueden poner en sus Ajustes › Avanzado).
function script:Install-RustyFiles {
    $settings = Join-Path $env:APPDATA 'rustyfiles\settings.toml'
    if (-not (Test-Path $settings)) {
        New-Item -ItemType Directory -Force -Path (Split-Path $settings) | Out-Null
        $now = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
        [IO.File]::WriteAllText($settings, "first_start_ms = $now`n", (New-Object Text.UTF8Encoding $false))
    }
    $installer = Get-GitHubInstaller $script:RustyRepo '^rustyfiles-win(-arm64)?-Setup\.exe$'
    $setup = Save-GitHubInstaller $installer $script:RustyData
    try {
        $p = Start-Process $setup -ArgumentList '--silent' -PassThru -Wait
        if ($p.ExitCode -ne 0) { throw "El instalador de rustyfiles terminó con el código $($p.ExitCode)." }
    } finally { Remove-Item $setup -Force -ErrorAction SilentlyContinue }
    for ($i = 0; $i -lt 20 -and -not (Get-RustyExe); $i++) { Start-Sleep -Milliseconds 500 }
    if (-not (Get-RustyExe)) { throw 'No se encuentra rustyfiles después de instalarlo.' }
    Start-Sleep -Seconds 2   # el instalador puede seguir registrando cosas un momento después de salir
    if (Remove-RustyDialogs) { Write-RustyLog 'Quitados los diálogos Abrir/Guardar de rustyfiles que activa al instalarse' }
    # Velopack deja un acceso en el escritorio: fuera (el del menú Inicio se queda)
    Remove-Item (Join-Path ([Environment]::GetFolderPath('Desktop')) 'rustyfiles.lnk') -Force -ErrorAction SilentlyContinue
    Write-RustyLog "rustyfiles $($installer.Version) instalado en $(Get-RustyExe)"
}

# Quita sus diálogos Abrir/Guardar (solo si son suyos)
function script:Remove-RustyDialogs {
    $removed = $false
    foreach ($c in $script:RustyDialogClsids) {
        $k = Open-ClassKey "CLSID\$c\InprocServer32"
        if (-not $k) { continue }
        $dll = [string]$k.GetValue('')
        $k.Close()
        if ($dll -match 'rustyfiles') {
            [Microsoft.Win32.Registry]::CurrentUser.DeleteSubKeyTree("Software\Classes\CLSID\$c", $false)
            $removed = $true
        }
    }
    $removed
}

function script:Test-RustyDialogs {
    foreach ($c in $script:RustyDialogClsids) {
        $k = Open-ClassKey "CLSID\$c\InprocServer32"
        if ($k) { $dll = [string]$k.GetValue(''); $k.Close(); if ($dll -match 'rustyfiles') { return $true } }
    }
    $false
}

# rustyfiles abre las carpetas, Win+E, la Papelera y Este equipo (default_fm::enable). El registro como programa
# para comprimidos (Aplicaciones predeterminadas) lo completa el propio rustyfiles al arrancar (default_fm::add_archives).
function script:Enable-RustyDefault {
    $exe = Get-RustyExe
    if (-not $exe) { throw 'rustyfiles no está instalado.' }
    $cmd = "`"$exe`" `"%1`""
    Set-ClassCommand 'Folder\shell\open' $cmd
    Set-ClassCommand 'Folder\shell\explore' $cmd
    Set-ClassCommand "$script:WinEClsid\shell\opennewwindow" "`"$exe`""
    foreach ($clsid in $script:RustyShellClasses.Keys) {
        Set-ClassCommand "$clsid\shell\open" "`"$exe`" `"$($script:RustyShellClasses[$clsid])`""
    }
}

# Todo vuelve a como estaba (default_fm::disable): sus órdenes (las de otros programas se quedan), la orden de
# Directory\shell que hubiera guardado su "Hacerse con las carpetas" y su registro para comprimidos.
function script:Disable-RustyDefault {
    [void](Remove-ClassVerbIfOurs 'Folder\shell\open' 'rustyfiles' 'Folder')
    [void](Remove-ClassVerbIfOurs 'Folder\shell\explore' 'rustyfiles' 'Folder')
    [void](Remove-ClassVerbIfOurs "$script:WinEClsid\shell\opennewwindow" 'rustyfiles' 'CLSID')
    foreach ($clsid in $script:RustyShellClasses.Keys) { [void](Remove-ClassVerbIfOurs "$clsid\shell\open" 'rustyfiles' 'CLSID') }
    foreach ($v in 'CompressedFolder\shell\open', 'ArchiveFolder\shell\open') { [void](Remove-ClassVerbIfOurs $v 'rustyfiles') }

    $hkcu = [Microsoft.Win32.Registry]::CurrentUser
    $backup = $hkcu.OpenSubKey('Software\rustyfiles\FolderHandlerBackup')
    if ($backup) {
        if ($backup.GetValue('Saved')) {
            $default = [string]$backup.GetValue('ShellDefault')
            $open = [string]$backup.GetValue('OpenCommand')
            if ($open) {
                $k = $hkcu.CreateSubKey('Software\Classes\Directory\shell\open\command')
                $k.SetValue('', $open); $k.DeleteValue('DelegateExecute', $false); $k.Close()
            } else { $hkcu.DeleteSubKeyTree('Software\Classes\Directory\shell\open', $false) }
            $shell = $hkcu.CreateSubKey('Software\Classes\Directory\shell')
            if ($default) { $shell.SetValue('', $default) } else { $shell.DeleteValue('', $false) }
            $shell.Close()
        }
        $backup.Close()
    }

    $hkcu.DeleteSubKeyTree('Software\Classes\rustyfiles.Archive', $false)
    foreach ($e in $script:RustyArchiveExts) {
        $k = $hkcu.OpenSubKey("Software\Classes\$e\OpenWithProgids", $true)
        if ($k) { $k.DeleteValue('rustyfiles.Archive', $false); $k.Close() }
    }
    $hkcu.DeleteSubKeyTree('Software\rustyfiles', $false)
    $k = $hkcu.OpenSubKey('Software\RegisteredApplications', $true)
    if ($k) { $k.DeleteValue('rustyfiles', $false); $k.Close() }
}
