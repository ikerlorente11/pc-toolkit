# FileManagers.ps1 - Lo común a las herramientas de exploradores de archivos (rustyfiles, Arke y Files, con
# "exclusive": "explorador" en su tool.json): quién abre ahora las carpetas y Win+E, las órdenes de
# HKCU\Software\Classes con las que un explorador se queda con ellas y la descarga de instaladores de GitHub
# comprobando su SHA-256. Lo cargan con "." los common.ps1 de esas herramientas. Funciones "script:" para que
# sigan vivas en los botones del gestor.
#
# Cómo se hace predeterminado un explorador (los tres usan las mismas claves, solo del usuario, sin administrador):
#   Folder\shell\open y Folder\shell\explore        carpetas, "Mostrar en carpeta" de otros programas...
#   CLSID\{52205fd8-...}\shell\opennewwindow          Win+E y el icono del Explorador
# Cada orden lleva DelegateExecute vacío para ganar a la de Windows (HKLM). Sin nada en HKCU, abre el Explorador.

$script:WinEClsid    = 'CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}'
$script:ArkeComClsid = '{8F3B6C21-4E7A-4D2B-9C5E-A1D04F7E3340}'   # Arke puede abrir las carpetas por COM, sin orden

function script:Open-ClassKey([string]$Sub, [switch]$Write) {
    [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey("Software\Classes\$Sub", [bool]$Write)
}

# Orden (sin expandir las variables) y DelegateExecute de HKCU\Software\Classes\<Sub>\command, o $null
function script:Get-ClassCommand([string]$Sub) {
    $k = Open-ClassKey "$Sub\command"
    if (-not $k) { return $null }
    try {
        [pscustomobject]@{
            Command  = [string]$k.GetValue('', $null, [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
            Delegate = [string]$k.GetValue('DelegateExecute', $null)
        }
    } finally { $k.Close() }
}

# -Expand: REG_EXPAND_SZ (con %LOCALAPPDATA% y demás, como lo escribe Files)
function script:Set-ClassCommand([string]$Sub, [string]$Command, [switch]$Expand) {
    $k = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey("Software\Classes\$Sub\command")
    try {
        $kind = if ($Expand) { [Microsoft.Win32.RegistryValueKind]::ExpandString } else { [Microsoft.Win32.RegistryValueKind]::String }
        $k.SetValue('', $Command, $kind)
        $k.SetValue('DelegateExecute', '', [Microsoft.Win32.RegistryValueKind]::String)
    } finally { $k.Close() }
}

# Borra HKCU\Software\Classes\<Sub> si su orden es de este programa ($Match en la orden): la de otro se queda.
# Después quita las claves padre que se hayan quedado vacías, hasta $Stop (sin incluirla).
function script:Remove-ClassVerbIfOurs([string]$Sub, [string]$Match, [string]$Stop = '') {
    $c = Get-ClassCommand $Sub
    if (-not $c -or $c.Command -notlike "*$Match*") { return $false }
    [Microsoft.Win32.Registry]::CurrentUser.DeleteSubKeyTree("Software\Classes\$Sub", $false)
    $parent = Split-Path $Sub
    while ($parent -and $parent -ne $Stop) {
        $k = Open-ClassKey $parent
        if (-not $k) { break }
        $empty = $k.SubKeyCount -eq 0 -and $k.ValueCount -eq 0
        $k.Close()
        if (-not $empty) { break }
        [Microsoft.Win32.Registry]::CurrentUser.DeleteSubKey("Software\Classes\$parent", $false)
        $parent = Split-Path $parent
    }
    $true
}

# Quién abre ahora las carpetas de este usuario: 'rustyfiles', 'arke', 'files', 'explorer' (nada en HKCU: el de
# Windows) u 'other' (otro programa)
function script:Get-FolderHandler {
    $c = Get-ClassCommand 'Folder\shell\open'
    if (-not $c -or (-not $c.Command -and -not $c.Delegate)) { return 'explorer' }
    $all = "$($c.Command) $($c.Delegate)"
    if ($all -match 'rustyfiles') { 'rustyfiles' }
    elseif ($all -match '\\arke\.exe' -or $c.Delegate -eq $script:ArkeComClsid) { 'arke' }
    elseif ($all -match 'Files\.App\.Launcher') { 'files' }
    elseif ($all -match 'explorer\.exe') { 'explorer' }
    else { 'other' }
}

function script:Get-FolderHandlerName([string]$Id = (Get-FolderHandler)) {
    switch ($Id) {
        'rustyfiles' { 'rustyfiles' } 'arke' { 'Arke' } 'files' { 'Files' }
        'explorer' { 'el Explorador de Windows' } default { 'otro programa' }
    }
}

# Win+E: quién lo tiene (mismos valores que Get-FolderHandler; sin nada en HKCU, el Explorador)
function script:Get-WinEHandler {
    $c = Get-ClassCommand "$script:WinEClsid\shell\opennewwindow"
    if (-not $c -or -not $c.Command) { return 'explorer' }
    if ($c.Command -match 'rustyfiles') { 'rustyfiles' }
    elseif ($c.Command -match '\\arke\.exe') { 'arke' }
    elseif ($c.Command -match 'Files\.App\.Launcher') { 'files' }
    else { 'other' }
}

# Última versión estable de un repo de GitHub y el instalador que casa con $Pattern (para este procesador: en ARM,
# el que lleva "arm64"; en x64, el que no). Con el SHA-256 que publica GitHub para comprobar la descarga.
function script:Get-GitHubInstaller([string]$Repo, [string]$Pattern) {
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    $release = Invoke-RestMethod "https://api.github.com/repos/$Repo/releases/latest" -UseBasicParsing
    $arm = ($env:PROCESSOR_ARCHITEW6432, $env:PROCESSOR_ARCHITECTURE) -contains 'ARM64'
    $asset = $release.assets | Where-Object { $_.name -match $Pattern -and (($_.name -match 'arm64') -eq $arm) } | Select-Object -First 1
    if (-not $asset) { throw "La versión $($release.tag_name) de $Repo no trae instalador para este PC." }
    [pscustomobject]@{
        Version = $release.tag_name -replace '^v', ''
        Name    = $asset.name
        Url     = $asset.browser_download_url
        Sha256  = ([string]$asset.digest) -replace '^sha256:', ''
    }
}

# Descarga el instalador a $Dir y comprueba que su SHA-256 es el publicado; si no, lo borra y falla
function script:Save-GitHubInstaller($Installer, [string]$Dir) {
    if (-not $Installer.Sha256) { throw "GitHub no da el SHA-256 de $($Installer.Name): no se instala sin poder comprobarlo." }
    New-Item -ItemType Directory -Force -Path $Dir | Out-Null
    $file = Join-Path $Dir $Installer.Name
    $old = $ProgressPreference
    $ProgressPreference = 'SilentlyContinue'   # con la barra de progreso, Invoke-WebRequest va muchísimo más lento
    try { Invoke-WebRequest $Installer.Url -OutFile $file -UseBasicParsing } finally { $ProgressPreference = $old }
    if ((Get-FileHash $file -Algorithm SHA256).Hash -ne $Installer.Sha256) {
        Remove-Item $file -Force -ErrorAction SilentlyContinue
        throw "La descarga de $($Installer.Name) no coincide con el SHA-256 publicado en GitHub: no se instala."
    }
    $file
}

# Aviso para el log de cada herramienta
function script:Write-FileManagerLog([string]$Dir, [string]$Name, [string]$Text) {
    try {
        New-Item -ItemType Directory -Force -Path $Dir | Out-Null
        $log = Join-Path $Dir $Name
        if ((Test-Path $log) -and (Get-Item $log).Length -gt 100KB) { Clear-Content $log }
        Add-Content -Path $log -Value ("{0}  {1}" -f (Get-Date -Format 'yyyy-MM-dd HH:mm:ss'), $Text) -Encoding UTF8
    } catch {}
}

# --- En el gestor: página de ajustes y bloque de la portada, iguales en los tres ---
# $Info: @{ Id = 'rustyfiles'; Name = 'rustyfiles'; Version = '1.2.2' (o $null si no está instalado);
#           Open = { lo abre }; Notes = @(avisos propios para la página de ajustes) }
# Los botones guardan en Tag lo que necesitan: los manejadores de WPF no ven las variables de aquí.

# Qué decir de este explorador: Text, Warn (en color de aviso) y Fix (activo, pero otro programa se ha quedado con
# las carpetas o con Win+E: botón para recuperarlas)
function script:Get-FileManagerStatus($Info) {
    if (-not $Info.Version) {
        return [pscustomobject]@{ Text = "$($Info.Name) no está instalado"; Warn = $true; Fix = $false
                                  Detail = 'Desinstala y vuelve a instalar esta herramienta para instalarlo.' }
    }
    $tool = $tools | Where-Object id -eq $Info.Id
    $enabled = (Get-ToolState $tool) -eq 'Enabled'
    $folders = Get-FolderHandler
    $winE = Get-WinEHandler
    if (-not $enabled) {
        $who = if ($folders -eq $winE) { "las abre $(Get-FolderHandlerName $folders)" } else { "las carpetas las abre $(Get-FolderHandlerName $folders) y Win+E, $(Get-FolderHandlerName $winE)" }
        return [pscustomobject]@{ Text = 'Desactivado'; Warn = $false; Fix = $false
                                  Detail = "Las carpetas y Win+E $who. Actívalo para que se abran en $($Info.Name)." }
    }
    if ($folders -eq $Info.Id -and $winE -eq $Info.Id) {
        return [pscustomobject]@{ Text = 'Abre las carpetas y Win+E'; Warn = $false; Fix = $false
                                  Detail = 'Desactívalo para volver al Explorador de Windows.' }
    }
    $lost = if ($folders -ne $Info.Id) { "Las carpetas las abre ahora $(Get-FolderHandlerName $folders)" } else { "Win+E lo abre ahora $(Get-FolderHandlerName $winE)" }
    [pscustomobject]@{ Text = $lost; Warn = $true; Fix = $true
                       Detail = "Otro programa se ha quedado con ellas. Pulsa Recuperar para que vuelvan a $($Info.Name)." }
}

function script:New-FileManagerSettings($Info) {
    $status = Get-FileManagerStatus $Info
    $panel = New-Ui '<StackPanel/>'
    $script:PageSignature = { "$(Get-FolderHandler)|$(Get-WinEHandler)" }

    $buttons = New-Ui @'
<StackPanel Orientation="Horizontal" Margin="0,4,0,0">
  <Button x:Name="Open" Style="{StaticResource AccentButton}">
    <StackPanel Orientation="Horizontal">
      <TextBlock Style="{StaticResource Icon}" Text="&#xE838;" FontSize="13" Foreground="{StaticResource OnAccentBrush}"/>
      <TextBlock x:Name="OpenText" Margin="8,0,0,0" VerticalAlignment="Center"/>
    </StackPanel>
  </Button>
</StackPanel>
'@
    $open = $buttons.FindName('Open')
    $buttons.FindName('OpenText').Text = "Abrir $($Info.Name)"
    $open.Tag = $Info.Open
    $open.Add_Click({ param($s) Invoke-Safe { & $s.Tag } })
    $buttons.IsEnabled = [bool]$Info.Version
    [void]$panel.Children.Add($buttons)

    [void]$panel.Children.Add((New-SectionHeader 'Explorador predeterminado' 'Solo puede haber uno activo entre rustyfiles, Arke y Files: al activar uno, los demás se desactivan solos y le devuelven las carpetas.'))
    $card = New-Ui @'
<Border Style="{StaticResource Card}">
  <Grid>
    <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
    <StackPanel VerticalAlignment="Center" Margin="0,0,12,0">
      <TextBlock x:Name="T" Style="{StaticResource Body}"/>
      <TextBlock x:Name="S" Style="{StaticResource Body}"/>
      <TextBlock x:Name="D" Style="{StaticResource Caption}" TextWrapping="Wrap"/>
    </StackPanel>
    <Button x:Name="Fix" Grid.Column="1" Style="{StaticResource SubtleButton}" Content="Recuperar" VerticalAlignment="Center" Visibility="Collapsed"/>
  </Grid>
</Border>
'@
    $card.FindName('T').Text = if ($Info.Version) { "$($Info.Name) $($Info.Version)" } else { $Info.Name }
    $card.FindName('S').Text = $status.Text
    $card.FindName('D').Text = $status.Detail
    if ($status.Warn) { $card.FindName('S').Foreground = $app.Resources['WarnBrush'] }
    if ($status.Fix) {
        $fix = $card.FindName('Fix')
        $fix.Visibility = 'Visible'
        $fix.Tag = $Info.Id
        $fix.Add_Click({ param($s) Invoke-Safe { Start-Action ($tools | Where-Object id -eq $s.Tag) 'enable' } })
    }
    [void]$panel.Children.Add($card)

    if ($Info.Notes) {
        [void]$panel.Children.Add((New-SectionHeader 'A tener en cuenta'))
        foreach ($n in $Info.Notes) {
            $h = New-Hint $n
            $h.TextWrapping = 'Wrap'
            [void]$panel.Children.Add($h)
        }
    }
    $panel
}

function script:New-FileManagerHomeRow($Info) {
    $script:HomeSignatures[$Info.Id] = { "$(Get-FolderHandler)|$(Get-WinEHandler)" }
    $status = Get-FileManagerStatus $Info
    $row = New-Ui @'
<Grid Margin="36,8,0,0">
  <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
  <StackPanel VerticalAlignment="Center" Margin="0,0,8,0">
    <TextBlock x:Name="Name" FontSize="12.5" Foreground="{StaticResource TextBrush}" TextTrimming="CharacterEllipsis"/>
    <TextBlock x:Name="Info" Style="{StaticResource Caption}" TextWrapping="NoWrap" TextTrimming="CharacterEllipsis"/>
  </StackPanel>
  <Button x:Name="Open" Grid.Column="1" Style="{StaticResource SubtleButton}" Padding="8,4" VerticalAlignment="Center">
    <StackPanel Orientation="Horizontal">
      <TextBlock Style="{StaticResource Icon}" Text="&#xE838;" FontSize="12"/>
      <TextBlock Text="Abrir" FontSize="12" Margin="6,0,0,0" VerticalAlignment="Center"/>
    </StackPanel>
  </Button>
</Grid>
'@
    $row.FindName('Name').Text = $status.Text
    if ($status.Warn) { $row.FindName('Name').Foreground = $app.Resources['WarnBrush'] }
    $row.FindName('Info').Text = if (-not $Info.Version) { 'Reinstala la herramienta para instalarlo' }
                                 elseif ($status.Fix) { 'Entra para recuperarlas' }
                                 else { "$($Info.Name) $($Info.Version)" }
    $open = $row.FindName('Open')
    $open.ToolTip = "Abrir $($Info.Name)"
    $open.Tag = $Info.Open
    if (-not $Info.Version) { $open.Visibility = 'Collapsed' }
    $open.Add_Click({
        param($s, $e)
        $e.Handled = $true   # que no abra la página de la herramienta
        Invoke-Safe { & $s.Tag }
    })
    $row
}
