# startup.ps1 - Página «Aplicaciones de arranque» del gestor (Ajustes). La carga PcToolkit.ps1 con ".".
#
# Arriba, lo de PC Toolkit: el propio gestor y cada herramienta instalada con "startup" en su tool.json (ver
# Toolkit.psm1). Debajo, el resto de lo que arranca con Windows, con un interruptor como en el Administrador de
# tareas: no se borra nada, solo se marca como deshabilitado igual que lo hace Windows (StartupApproved), así que
# lo que se toque aquí se ve también en el Administrador de tareas y en Configuración › Aplicaciones › Inicio.
#   - Registro Run de este usuario y carpeta Inicio del usuario: sin permisos.
#   - Registro Run y carpeta Inicio de todos los usuarios: pide permisos de administrador al cambiarlos.
#   - Apps de la Tienda (StartupTask de su paquete): sin permisos.

$StartupSources = @(
    @{ Kind = 'run';    Hive = 'HKCU'; Key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run';             Approved = 'Run' }
    @{ Kind = 'run';    Hive = 'HKLM'; Key = 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Run';             Approved = 'Run' }
    @{ Kind = 'run';    Hive = 'HKLM'; Key = 'HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run'; Approved = 'Run32' }
    @{ Kind = 'folder'; Hive = 'HKCU'; Dir = [Environment]::GetFolderPath('Startup');       Approved = 'StartupFolder' }
    @{ Kind = 'folder'; Hive = 'HKLM'; Dir = [Environment]::GetFolderPath('CommonStartup'); Approved = 'StartupFolder' }
)
$PackagedStartupKey = 'HKCU:\Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\SystemAppData'
$script:startupNames = @{}   # orden o archivo -> nombre para mostrar
$script:startupIcons = @{}   # exe -> icono (o $false si no tiene)
$script:startApps    = $null # familia de paquete -> nombre (de Get-StartApps; guardado en $StartupNamesFile)
$StartupNamesFile = Join-Path (Get-ToolkitRoot) 'data\startup-names.json'

function Save-StartupNames {
    if (-not $script:startAppsDirty) { return }
    $script:startAppsDirty = $false
    try {
        [void][IO.Directory]::CreateDirectory((Split-Path $StartupNamesFile))
        [IO.File]::WriteAllText($StartupNamesFile, ($script:startApps | ConvertTo-Json -Compress), (New-Object Text.UTF8Encoding $false))
    } catch {}
}

function Get-ApprovedKey([string]$Hive, [string]$Name) { "$($Hive):\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\$Name" }

# Ejecutable de una orden de Run ("C:\x\a.exe" --b, C:\x\a.exe /b, %ProgramFiles%\...)
function Get-CommandExe([string]$Command) {
    $c = [Environment]::ExpandEnvironmentVariables($Command.Trim())
    if ($c -match '^"([^"]+)"') { return $Matches[1] }
    if ($c -match '^(.+?\.(exe|cmd|bat|com|vbs|lnk))(\s|$)') { return $Matches[1] }
    ($c -split '\s')[0]
}

# Clave del registro abierta para leer (o $null), con .NET: los cmdlets tardaban medio segundo en todo
function Open-RegKey([string]$Path) {
    $hive, $sub = $Path -split ':\\', 2
    $root = if ($hive -eq 'HKLM') { [Microsoft.Win32.Registry]::LocalMachine } else { [Microsoft.Win32.Registry]::CurrentUser }
    $root.OpenSubKey($sub)
}

function Test-ApprovedOff($Key, [string]$Name) {
    if (-not $Key) { return $false }
    $a = $Key.GetValue($Name) -as [byte[]]
    [bool]($a -and ($a[0] -band 1))   # primer byte impar = deshabilitado
}

# Todo lo que arranca con Windows, sin nombres ni iconos (rápido: es la firma de la página)
function Get-StartupRaw {
    $list = New-Object Collections.Generic.List[object]
    foreach ($s in $StartupSources) {
        $approved = Open-RegKey (Get-ApprovedKey $s.Hive $s.Approved)
        try {
            if ($s.Kind -eq 'run') {
                $k = Open-RegKey $s.Key
                if (-not $k) { continue }
                try {
                    foreach ($n in $k.GetValueNames()) {
                        $v = $k.GetValue($n, $null, 'DoNotExpandEnvironmentNames') -as [string]
                        if (-not $n -or -not $v) { continue }
                        if ($s.Hive -eq 'HKCU' -and ($n -eq 'PcToolkit' -or $n -like 'PcToolkit-*')) { continue }   # arriba, en PC Toolkit
                        $list.Add([pscustomobject]@{ Kind = 'run'; Hive = $s.Hive; Approved = $s.Approved; Name = $n
                            Command = $v; Exe = Get-CommandExe $v; Enabled = -not (Test-ApprovedOff $approved $n); Locked = $false })
                    }
                } finally { $k.Close() }
            } else {
                if (-not $s.Dir -or -not [IO.Directory]::Exists($s.Dir)) { continue }
                foreach ($f in [IO.Directory]::GetFiles($s.Dir)) {
                    $name = [IO.Path]::GetFileName($f)
                    if ($name -eq 'desktop.ini') { continue }
                    $list.Add([pscustomobject]@{ Kind = 'folder'; Hive = $s.Hive; Approved = $s.Approved; Name = $name
                        Command = $f; Exe = $f; Enabled = -not (Test-ApprovedOff $approved $name); Locked = $false })
                }
            }
        } finally { if ($approved) { $approved.Close() } }
    }
    $apps = Open-RegKey $PackagedStartupKey
    if ($apps) {
        try {
            foreach ($pkg in $apps.GetSubKeyNames()) {
                $pk = $apps.OpenSubKey($pkg)
                if (-not $pk) { continue }
                try {
                    foreach ($task in $pk.GetSubKeyNames()) {
                        $tk = $pk.OpenSubKey($task)
                        if (-not $tk) { continue }
                        $state = $tk.GetValue('State'); $tk.Close()
                        if ($null -eq $state) { continue }
                        # 0 deshabilitada (nunca activada), 1 deshabilitada por el usuario, 2 habilitada, 3/4 la decide una directiva
                        $list.Add([pscustomobject]@{ Kind = 'packaged'; Hive = 'HKCU'; Approved = $null; Name = $pkg; Command = $task; Exe = $null
                            Enabled = ($state -in 2, 4); Locked = ($state -in 3, 4); Path = "$PackagedStartupKey\$pkg\$task" })
                    }
                } finally { $pk.Close() }
            }
        } finally { $apps.Close() }
    }
    $list
}

function Get-StartupSignature {
    $states = Get-ToolStates $tools
    (@(Get-StartupRaw | ForEach-Object { "$($_.Hive)|$($_.Name)|$($_.Command)|$($_.Enabled)" }) -join "`n") + "|" +
        (@($tools | ForEach-Object { if (Get-ToolStartupKind $_) { "$($_.id)=$($states[$_.id])" } }) -join ',') + "|$(Test-ManagerAutostart)"
}

function Get-StartupName($Entry) {
    $key = "$($Entry.Kind)|$($Entry.Name)|$($Entry.Command)"
    if ($script:startupNames.ContainsKey($key)) { return $script:startupNames[$key] }
    $name = $null
    switch ($Entry.Kind) {
        'run' {
            # Con un intérprete (python, powershell, wscript...) el nombre del valor dice más que el del exe
            $generic = [IO.Path]::GetFileNameWithoutExtension([string]$Entry.Exe) -match '^(pythonw?|py|powershell|pwsh|wscript|cscript|cmd|javaw?|node|rundll32|conhost|explorer)$'
            try {
                if (-not $generic -and [IO.File]::Exists($Entry.Exe)) {
                    $v = [Diagnostics.FileVersionInfo]::GetVersionInfo($Entry.Exe)
                    $name = @($v.FileDescription, $v.ProductName) | Where-Object { $_ -and $_.Trim() -and $_.Length -le 48 } | Select-Object -First 1
                }
            } catch {}
            # Nombres de valor con un sufijo raro (MicrosoftEdgeAutoLaunch_71C3...)
            if (-not $name) { $name = $Entry.Name -replace '_[0-9A-F]{16,}$', '' -replace '^electron\.app\.', '' }
            $name = $name.Trim() -replace '\s*(\(R\)|®)$', ''
        }
        'folder' { $name = [IO.Path]::GetFileNameWithoutExtension($Entry.Name) }
        'packaged' {
            # Get-StartApps tarda casi 2 s: los nombres se guardan en disco y solo se vuelve a preguntar (una vez por
            # sesión) si aparece un paquete nuevo
            if (-not $script:startApps) {
                $script:startApps = @{}
                try { (Get-Content $StartupNamesFile -Raw -Encoding UTF8 | ConvertFrom-Json).PSObject.Properties | ForEach-Object { $script:startApps[$_.Name] = $_.Value } } catch {}
            }
            if (-not $script:startApps.ContainsKey($Entry.Name) -and -not $script:startAppsAsked) {
                $script:startAppsAsked = $true
                try {
                    foreach ($a in @(Get-StartApps)) {
                        if ($a.AppID -match '^([^!]+_[a-z0-9]{13})!') { if (-not $script:startApps[$Matches[1]]) { $script:startApps[$Matches[1]] = $a.Name } }
                    }
                } catch {}
                $script:startAppsDirty = $true
            }
            $name = $script:startApps[$Entry.Name]
            # Microsoft.WindowsTerminal_8wek... -> WindowsTerminal; LocalSend.App_jmy6... -> LocalSend
            if (-not $name) { $name = ($Entry.Name -split '_')[0] -replace '^(Microsoft|MicrosoftWindows|MicrosoftCorporationII)\.', '' -replace '\.App$', '' }
            if (-not $script:startApps.ContainsKey($Entry.Name)) { $script:startApps[$Entry.Name] = $name; $script:startAppsDirty = $true }
        }
    }
    $script:startupNames[$key] = $name
    $name
}

# Icono del programa (o $null): el del exe, o el que muestra el Explorador para el acceso directo
function Get-StartupIcon([string]$Path) {
    if (-not $Path) { return }
    if ($script:startupIcons.ContainsKey($Path)) { $i = $script:startupIcons[$Path]; if ($i) { return $i } else { return } }
    $img = $null
    try {
        if ([IO.File]::Exists($Path)) {
            $ico = [Drawing.Icon]::ExtractAssociatedIcon($Path)
            $img = [Windows.Interop.Imaging]::CreateBitmapSourceFromHIcon($ico.Handle, [Windows.Int32Rect]::Empty,
                [Windows.Media.Imaging.BitmapSizeOptions]::FromEmptyOptions())
            $img.Freeze()
            $ico.Dispose()
        }
    } catch {}
    $script:startupIcons[$Path] = if ($img) { $img } else { $false }
    $img
}

# Marca de StartupApproved: 12 bytes, el primero 2 (habilitado) o 3 (deshabilitado) y la fecha del cambio
function New-ApprovedValue([bool]$On) {
    $bytes = New-Object byte[] 12
    $bytes[0] = if ($On) { 2 } else { 3 }
    if (-not $On) { [BitConverter]::GetBytes([DateTime]::UtcNow.ToFileTimeUtc()).CopyTo($bytes, 4) }
    , $bytes
}

function Set-StartupEntry($Entry, [bool]$On) {
    if ($Entry.Kind -eq 'packaged') {
        Set-ItemProperty $Entry.Path -Name State -Value $(if ($On) { 2 } else { 1 }) -Type DWord
        return
    }
    $key = Get-ApprovedKey $Entry.Hive $Entry.Approved
    $bytes = New-ApprovedValue $On
    if ($Entry.Hive -eq 'HKCU') {
        if (-not (Test-Path $key)) { New-Item $key -Force | Out-Null }
        Set-ItemProperty $key -Name $Entry.Name -Value $bytes -Type Binary
        return
    }
    # Para todos los usuarios: en otro proceso con permisos de administrador (Windows pregunta); la página se
    # repinta sola cuando cambie (su firma)
    $hex = ($bytes | ForEach-Object { '0x{0:X2}' -f $_ }) -join ','
    $name = $Entry.Name.Replace("'", "''")
    $cmd = "if (-not (Test-Path '$key')) { New-Item '$key' -Force | Out-Null }; " +
           "Set-ItemProperty '$key' -Name '$name' -Value ([byte[]]@($hex)) -Type Binary"
    $enc = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($cmd))
    try { Start-Process powershell.exe -Verb RunAs -WindowStyle Hidden -ArgumentList '-NoProfile', '-EncodedCommand', $enc }
    catch { throw 'No se ha cambiado: hacen falta permisos de administrador.' }
    Set-SignatureCheck 1500
}

function Set-StartupRowIcon($Row, $Image) {
    $Row.FindName('Glyph').Visibility = 'Collapsed'
    $img = $Row.FindName('Img'); $img.Source = $Image; $img.Visibility = 'Visible'
}

# Fila con icono (glifo o imagen), título, detalle e interruptor. Al cambiarlo: & $Action $Arg $activado
function New-StartupRow($Icon, [string]$Title, [string]$Detail, [bool]$Checked, [bool]$CanChange, [scriptblock]$Action, $Arg) {
    $row = New-Ui @'
<Border Style="{StaticResource Card}" Padding="14,10">
  <Grid>
    <Grid.ColumnDefinitions><ColumnDefinition Width="Auto"/><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
    <Grid Width="24" Height="24" VerticalAlignment="Center">
      <TextBlock x:Name="Glyph" Style="{StaticResource ToolIcon}"/>
      <Image x:Name="Img" Width="24" Height="24" Visibility="Collapsed" RenderOptions.BitmapScalingMode="HighQuality"/>
    </Grid>
    <StackPanel Grid.Column="1" Margin="12,0" VerticalAlignment="Center">
      <TextBlock x:Name="T" Style="{StaticResource Body}" TextTrimming="CharacterEllipsis"/>
      <TextBlock x:Name="D" Style="{StaticResource Caption}" TextTrimming="CharacterEllipsis"/>
    </StackPanel>
    <CheckBox x:Name="Toggle" Grid.Column="2" Style="{StaticResource Toggle}"/>
  </Grid>
</Border>
'@
    if ($Icon -is [string]) { $row.FindName('Glyph').Text = $Icon } else { Set-StartupRowIcon $row $Icon }
    $row.FindName('T').Text = $Title
    $row.ToolTip = $Title
    if ($Detail) { $row.FindName('D').Text = $Detail } else { $row.FindName('D').Visibility = 'Collapsed' }
    $toggle = $row.FindName('Toggle')
    $toggle.IsChecked = $Checked
    $toggle.IsEnabled = $CanChange
    [Windows.Automation.AutomationProperties]::SetName($toggle, "$Title al iniciar sesión")
    $toggle.Tag = @{ Action = $Action; Arg = $Arg }
    $onToggle = { param($s, $e) Invoke-Safe { & $s.Tag.Action $s.Tag.Arg ([bool]$s.IsChecked) }; Set-SignatureCheck 300 }
    $toggle.Add_Checked($onToggle)
    $toggle.Add_Unchecked($onToggle)
    $row
}

function Show-StartupPage {
    $first = $script:page -ne 'startup'
    $script:page = 'startup'
    $script:PageSignature = $null
    $panel = New-Ui '<StackPanel/>'
    $hint = New-Hint 'Elige qué se abre solo al iniciar sesión en Windows. Lo que quites aquí no se desinstala: puedes abrirlo cuando quieras.'
    $hint.Margin = '4,4,0,4'
    $hint.TextWrapping = 'Wrap'
    [void]$panel.Children.Add($hint)

    # PC Toolkit: el gestor y sus herramientas
    [void]$panel.Children.Add((New-SectionHeader 'PC Toolkit'))
    $logo = New-Object Windows.Media.Imaging.BitmapImage
    $logo.BeginInit(); $logo.UriSource = [Uri](Join-Path $PSScriptRoot '..\assets\pc-toolkit.png'); $logo.CacheOption = 'OnLoad'; $logo.EndInit()
    [void]$panel.Children.Add((New-StartupRow $logo 'PC Toolkit' 'El gestor en la bandeja, con los atajos de teclado de las herramientas.' (Test-ManagerAutostart) $true {
        param($a, $on) Set-ManagerAutostart $on } $null))
    $states = Get-ToolStates $tools
    $listed = 0
    foreach ($t in ($tools | Sort-Object name)) {
        if (-not (Get-ToolStartupKind $t) -or $states[$t.id] -eq 'NotInstalled') { continue }
        $enabled = $states[$t.id] -eq 'Enabled'
        $isTask = (Get-ToolStartupKind $t) -eq 'task'
        $detail = if (-not $enabled -and $isTask) { 'Desactivada: aunque esto siga encendido, no arranca hasta que la actives.' }
                  elseif (-not $enabled) { 'Desactivada: actívala en la portada para que pueda arrancar.' }
                  elseif ((Get-ToolStartupKind $t) -eq 'app' -and -not [IO.File]::Exists((Get-ToolStartupExe $t))) { 'La app no está instalada en su carpeta de siempre.' }
                  else { $t.startupDetail }
        $on = if ($enabled -or $isTask) { Test-ToolStartup $t } else { Test-ToolStartupPref $t }
        # El arranque de una tarea se puede quitar o poner con la herramienta desactivada (es su disparador)
        [void]$panel.Children.Add((New-StartupRow (ConvertTo-Glyph $t.icon) $t.name $detail $on ($enabled -or $isTask) {
            param($tool, $on) Set-ToolStartup $tool $on } $t))
        $listed++
    }
    if (-not $listed) { [void]$panel.Children.Add((New-Hint 'Ninguna herramienta instalada tiene nada que arrancar.')) }

    # El resto
    [void]$panel.Children.Add((New-SectionHeader 'Otras aplicaciones' 'Lo que han puesto otros programas. Las de «todos los usuarios» piden permisos de administrador al cambiarlas.'))
    $pendingIcons = New-Object Collections.Generic.List[object]
    $entries = @(Get-StartupRaw | ForEach-Object { $_ | Add-Member -NotePropertyName Title -NotePropertyValue (Get-StartupName $_) -PassThru })
    foreach ($e in ($entries | Sort-Object { -not $_.Enabled }, Title)) {
        $where = switch ($e.Kind) {
            'run'      { if ($e.Hive -eq 'HKCU') { 'Registro' } else { 'Registro, todos los usuarios' } }
            'folder'   { if ($e.Hive -eq 'HKCU') { 'Carpeta Inicio' } else { 'Carpeta Inicio, todos los usuarios' } }
            'packaged' { 'App de la Tienda' }
        }
        $file = if ($e.Exe) { [IO.Path]::GetFileName($e.Exe) }
        $detail = (@($where, $file) | Where-Object { $_ }) -join '  ·  '
        if ($e.Locked) { $detail = "$where  ·  lo decide una directiva de la empresa" }
        # Los iconos que no estén ya a mano se sacan con la página ya en pantalla (cada uno cuesta ~20 ms)
        $icon = if ($e.Exe -and $script:startupIcons.ContainsKey($e.Exe)) { Get-StartupIcon $e.Exe }
        if (-not $icon) { $icon = [string][char]0xE7B8 }
        $row = New-StartupRow $icon $e.Title $detail $e.Enabled (-not $e.Locked) { param($entry, $on) Set-StartupEntry $entry $on } $e
        if ($e.Exe -and -not $script:startupIcons.ContainsKey($e.Exe)) { $pendingIcons.Add(@{ Row = $row; Exe = $e.Exe }) }
        [void]$panel.Children.Add($row)
    }
    Save-StartupNames
    if (-not $entries.Count) { [void]$panel.Children.Add((New-Hint 'No hay nada más que arranque con Windows.')) }

    $more = New-Ui '<StackPanel Orientation="Horizontal" Margin="0,8,0,0"/>'
    $btnFolder = New-Ui '<Button Style="{StaticResource SubtleButton}" Content="Abrir carpeta Inicio" Margin="0,0,6,0"/>'
    $btnFolder.Add_Click({ Start-Process explorer.exe ([Environment]::GetFolderPath('Startup')) })
    $btnSettings = New-Ui '<Button Style="{StaticResource SubtleButton}" Content="Inicio en Configuración"/>'
    $btnSettings.Add_Click({ Start-Process 'ms-settings:startupapps' })
    foreach ($b in $btnFolder, $btnSettings) { [void]$more.Children.Add($b) }
    [void]$panel.Children.Add($more)

    # Se repinta sola si algo cambia fuera (Administrador de tareas, el aviso de administrador...)
    $script:PageSignature = { Get-StartupSignature }
    $script:lastSignature = Get-StartupSignature
    Set-Page $panel 'Aplicaciones de arranque' $true
    if ($first) { $ui.Scroll.ScrollToTop() }
    foreach ($p in $pendingIcons) {
        [void]$win.Dispatcher.BeginInvoke([Windows.Threading.DispatcherPriority]::Background, [Action[object]]{
            param($p)
            if ($script:page -ne 'startup') { return }
            try { $i = Get-StartupIcon $p.Exe; if ($i) { Set-StartupRowIcon $p.Row $i } } catch {}
        }, $p)
    }
}
