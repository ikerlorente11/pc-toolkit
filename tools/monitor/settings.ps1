# settings.ps1 - Página del Monitor en el gestor: ver u ocultar, temperaturas y FPS (parte con administrador),
# perfiles (cuál se ve, nombre, atajo, qué datos, aspecto y posición) y ajustes generales. Todo se guarda en
# config.json y la ventana lo aplica sola en menos de medio segundo.

. (Join-Path $PSScriptRoot 'common.ps1')

function script:Set-MonitorValue([string]$Name, $Value) { Update-MonitorConfig { param($c) $c[$Name] = $Value } }
function script:Set-MonitorProfileValue([string]$Name, $Value) { Update-MonitorConfig { param($c) (Get-MonitorProfile $c)[$Name] = $Value } }

function script:New-MonitorProfileCopy([bool]$Copy) {
    Update-MonitorConfig {
        param($c)
        $src = Get-MonitorProfile $c
        $n = 1
        while ($c.Profiles | Where-Object { $_.Id -eq "perfil$n" }) { $n++ }
        $p = if ($Copy) {
            New-MonitorProfile "perfil$n" "$($src.Name) (copia)" '' @($src.Metrics) $src.Layout
        } else { New-MonitorProfile "perfil$n" "Perfil $n" '' @('cpu.load', 'gpu.load', 'ram.load') }
        if ($Copy) { $p.Size = $src.Size; $p.Opacity = $src.Opacity; $p.Position = $src.Position }
        $c.Profiles = @($c.Profiles) + $p
        $c.Active = $p.Id
    }
    Update-Page
}

function script:Remove-MonitorProfile {
    Update-MonitorConfig {
        param($c)
        $c.Profiles = @($c.Profiles | Where-Object { $_.Id -ne $c.Active })
        $c.Active = $c.Profiles[0].Id
    }
    Update-Page
}

function script:Switch-MonitorMetric([string]$Id, [bool]$On) {
    Update-MonitorConfig {
        param($c)
        $p = Get-MonitorProfile $c
        $set = @($p.Metrics | Where-Object { $_ -ne $Id })
        if ($On) { $set += $Id }
        $p.Metrics = @($script:MonitorMetrics.Keys | Where-Object { $set -contains $_ })   # en el orden del catálogo
    }
}

# Esquina de la pantalla principal (DIP, como la ventana)
function script:Set-MonitorCorner([string]$Corner) {
    $wa = [Windows.SystemParameters]::WorkArea
    $gap = 8
    $right = $Corner -like '*right'; $bottom = $Corner -like 'bottom*'
    $pos = [ordered]@{
        X = if ($right) { $wa.Right - $gap } else { $wa.Left + $gap }
        Y = if ($bottom) { $wa.Bottom - $gap } else { $wa.Top + $gap }
        Right = $right; Bottom = $bottom
    }
    Set-MonitorProfileValue 'Position' $pos
}

# Cuadro para grabar un atajo: se pulsa y luego la combinación. & $Save <texto> ("" = sin atajo)
function script:New-MonitorHotkeyBox([string]$Keys, [scriptblock]$Save) {
    $row = New-Ui @'
<Grid Margin="0,0,0,4">
  <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
  <TextBox x:Name="Box" Style="{StaticResource Input}" IsReadOnly="True" IsReadOnlyCaretVisible="False" Cursor="Hand"
           Tag="Pulsa aquí y después la combinación" AutomationProperties.Name="Atajo de teclado"/>
  <Button x:Name="Clear" Grid.Column="1" Style="{StaticResource SubtleButton}" Content="Quitar" Margin="8,0,0,0"/>
</Grid>
'@
    $box = $row.FindName('Box')
    $box.Text = if ($Keys) { Format-MonitorHotkey $Keys } else { '' }
    $box.Tag = 'Pulsa aquí y después la combinación'
    $box.ToolTip = 'Ctrl, Alt o Win (y Shift si quieres) con una letra, un número o una tecla F'
    $row.FindName('Clear').IsEnabled = [bool]$Keys
    $row.FindName('Clear').Tag = $Save
    $row.FindName('Clear').Add_Click({ param($s, $e) Invoke-Safe { & $s.Tag ''; Update-Page } })
    $box.Resources['Save'] = $Save
    $box.Add_GotKeyboardFocus({ param($s, $e) $s.Text = 'Pulsa la combinación...' })
    $box.Add_LostKeyboardFocus({ param($s, $e) Update-Page })
    $box.Add_PreviewKeyDown({
        param($s, $e)
        $e.Handled = $true
        $key = [string]$(if ($e.Key -eq 'System') { $e.SystemKey } else { $e.Key })
        if ($key -in 'Escape', 'Tab') { [Windows.Input.Keyboard]::ClearFocus(); return }
        if ($key -match '^(Left|Right)(Ctrl|Alt|Shift)$|^[LR]Win$') { return }
        $name = if ($key -match '^[A-Z]$') { $key } elseif ($key -match '^D(\d)$|^NumPad(\d)$') { "$($Matches[1])$($Matches[2])" } elseif ($key -match '^F(\d{1,2})$') { $key }
        $mods = [Windows.Input.Keyboard]::Modifiers
        $parts = @()
        if ($mods -band [Windows.Input.ModifierKeys]::Control) { $parts += 'Ctrl' }
        if ($mods -band [Windows.Input.ModifierKeys]::Shift)   { $parts += 'Shift' }
        if ($mods -band [Windows.Input.ModifierKeys]::Alt)     { $parts += 'Alt' }
        if ($mods -band [Windows.Input.ModifierKeys]::Windows) { $parts += 'Win' }
        if (-not $name -or -not ($parts | Where-Object { $_ -ne 'Shift' })) {
            $s.Text = 'Con Ctrl, Alt o Win y una letra, número o tecla F'
            return
        }
        $save = $s.Resources['Save']
        Invoke-Safe { & $save (($parts + $name) -join '+') }
        [Windows.Input.Keyboard]::ClearFocus()
    })
    $row
}

$cfg = Get-MonitorConfig
$prof = Get-MonitorProfile $cfg
$tool = $tools | Where-Object id -eq 'monitor'
$panel = New-Ui '<StackPanel/>'

# 1. Ventana
[void]$panel.Children.Add((New-SectionHeader 'Ventana' 'Arrástrala con el ratón a cualquier sitio de cualquier pantalla: se queda encima de todo y recuerda dónde la pones en cada perfil.'))
$state = New-Ui @'
<Border Style="{StaticResource Card}">
  <Grid>
    <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
    <StackPanel VerticalAlignment="Center" Margin="0,0,12,0">
      <TextBlock x:Name="T" Style="{StaticResource Body}"/>
      <TextBlock x:Name="D" Style="{StaticResource Caption}" TextWrapping="Wrap"/>
    </StackPanel>
    <Button x:Name="Go" Grid.Column="1" Style="{StaticResource AccentButton}" VerticalAlignment="Center"/>
  </Grid>
</Border>
'@
$running = [bool](Get-ToolProcess $tool)
$state.FindName('T').Text = if (-not $running) { 'No está en marcha' } elseif ($cfg.Visible) { "Se ve el perfil «$($prof.Name)»" } else { 'Oculta' }
$state.FindName('D').Text = if (-not $running) { 'Actívala arriba o pulsa su atajo.' } else { 'Los atajos de los perfiles la muestran aunque esté oculta.' }
$state.FindName('Go').Content = if ($cfg.Visible -and $running) { 'Ocultar' } else { 'Mostrar' }
$state.FindName('Go').Tag = $tool
$state.FindName('Go').Add_Click({
    param($s, $e)
    Invoke-Safe {
        $show = $s.Content -eq 'Mostrar'
        Set-MonitorValue 'Visible' $show
        if ($show -and -not (Get-ToolProcess $s.Tag) -and (Get-ToolState $s.Tag) -eq 'Enabled') { [void](Get-ToolTask $s.Tag).Run($null) }
        Update-Page
    }
})
[void]$panel.Children.Add($state)

# 2. Temperaturas de la CPU, ventiladores y FPS (parte con administrador)
$setup = Get-MonitorSetupState
if (-not (Test-MonitorSetupCurrent)) {
    $adv = New-Ui @'
<Border Style="{StaticResource Card}">
  <StackPanel>
    <TextBlock Style="{StaticResource Body}" Text="Faltan la temperatura de la CPU y los FPS" Foreground="{StaticResource WarnBrush}"/>
    <TextBlock Style="{StaticResource Caption}" TextWrapping="Wrap" Margin="0,2,0,8"
               Text="Para leerlos hace falta permiso de administrador una vez: instala el driver PawnIO y descarga LibreHardwareMonitor y PresentMon. Lo demás ya funciona."/>
    <Button x:Name="Go" Style="{StaticResource AccentButton}" Content="Activarlos" HorizontalAlignment="Left"/>
  </StackPanel>
</Border>
'@
    $adv.FindName('Go').Tag = $tool
    $adv.FindName('Go').IsEnabled = -not $busy.ContainsKey('monitor')
    $adv.FindName('Go').Add_Click({ param($s, $e) Start-Action $s.Tag 'install' })   # install.ps1 pide el UAC
    [void]$panel.Children.Add($adv)
} elseif (-not $setup.PawnIO) {
    $h = New-Hint "Sin el driver PawnIO no hay temperatura ni consumo de la CPU ni ventiladores ($($setup.PawnIONote)). Los FPS sí funcionan. Reinstala la herramienta para volver a intentarlo."
    $h.TextWrapping = 'Wrap'; $h.Foreground = $app.Resources['WarnBrush']
    [void]$panel.Children.Add($h)
}

# 3. Perfiles
$detail = "Su atajo lo muestra y, si ya se ve, lo oculta. $(Format-MonitorHotkey $cfg.NextHotkey) pasa al siguiente."
if (-not $cfg.NextHotkey) { $detail = 'Su atajo lo muestra y, si ya se ve, lo oculta.' }
[void]$panel.Children.Add((New-SectionHeader 'Perfiles' $detail))
foreach ($p in $cfg.Profiles) {
    $keys = if ($p.Hotkey) { Format-MonitorHotkey $p.Hotkey } else { 'sin atajo' }
    [void]$panel.Children.Add((New-ChoiceRow $p.Name "$keys  ·  $(@($p.Metrics).Count) datos" ($p.Id -eq $cfg.Active) {
        param($id) Set-MonitorValue 'Active' $id; Update-Page } $p.Id))
}
$buttons = New-Ui '<StackPanel Orientation="Horizontal" Margin="0,4,0,0"/>'
$bNew = New-Ui '<Button Style="{StaticResource SubtleButton}" Content="Nuevo"/>'
$bNew.Add_Click({ Invoke-Safe { New-MonitorProfileCopy $false } })
$bCopy = New-Ui '<Button Style="{StaticResource SubtleButton}" Content="Duplicar"/>'
$bCopy.Add_Click({ Invoke-Safe { New-MonitorProfileCopy $true } })
$bDel = New-Ui '<Button Style="{StaticResource DangerButton}" Content="Borrar"/>'
$bDel.IsEnabled = @($cfg.Profiles).Count -gt 1
$bDel.Add_Click({
    param($s, $e)
    if ($s.Content -eq 'Borrar') { $s.Content = 'Pulsa otra vez para borrarlo'; return }
    Invoke-Safe { Remove-MonitorProfile }
})
foreach ($b in $bNew, $bCopy, $bDel) { [void]$buttons.Children.Add($b) }
[void]$panel.Children.Add($buttons)

# 4. El perfil elegido
[void]$panel.Children.Add((New-SectionHeader "Perfil «$($prof.Name)»"))
$nameBox = New-Ui '<TextBox Style="{StaticResource Input}" Tag="Nombre del perfil" Margin="0,0,0,8" AutomationProperties.Name="Nombre del perfil" MaxLength="30"/>'
$nameBox.Text = $prof.Name
$saveName = { param($s, $e) $n = $s.Text.Trim(); if ($n -and $n -ne (Get-MonitorProfile (Get-MonitorConfig)).Name) { Invoke-Safe { Set-MonitorProfileValue 'Name' $n; Update-Page } } }
$nameBox.Add_LostFocus($saveName)
$nameBox.Add_KeyDown({ param($s, $e) if ($e.Key -eq 'Return') { [Windows.Input.Keyboard]::ClearFocus() } })
[void]$panel.Children.Add($nameBox)
$hint = New-Hint 'Atajo de este perfil'
$hint.Margin = '4,0,0,4'
[void]$panel.Children.Add($hint)
[void]$panel.Children.Add((New-MonitorHotkeyBox $prof.Hotkey { param($k) Set-MonitorProfileValue 'Hotkey' $k }))

# Datos, por grupos
foreach ($g in $script:MonitorGroups.Keys) {
    $card = New-Ui '<Border Style="{StaticResource Card}" Padding="14,8,14,8"><StackPanel x:Name="List"/></Border>'
    $list = $card.FindName('List')
    $head = New-Ui '<TextBlock Style="{StaticResource Caption}" FontWeight="SemiBold" Margin="0,0,0,2"/>'
    $head.Text = $script:MonitorGroups[$g].Name
    $head.Foreground = New-Object Windows.Media.SolidColorBrush ([Windows.Media.ColorConverter]::ConvertFromString($script:MonitorGroups[$g].Color))
    [void]$list.Children.Add($head)
    foreach ($id in $script:MonitorMetrics.Keys) {
        $d = $script:MonitorMetrics[$id]
        if ($d.Group -ne $g) { continue }
        $row = New-Ui @'
<Grid Margin="0,3,0,0">
  <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
  <StackPanel VerticalAlignment="Center">
    <TextBlock x:Name="T" FontSize="12.5" Foreground="{StaticResource TextBrush}"/>
    <TextBlock x:Name="D" Style="{StaticResource Caption}" Visibility="Collapsed"/>
  </StackPanel>
  <CheckBox x:Name="Toggle" Grid.Column="1" Style="{StaticResource Toggle}"/>
</Grid>
'@
        $row.FindName('T').Text = $d.Name
        $needsAdmin = $d.Host -and -not $setup
        if ($needsAdmin) { $row.FindName('D').Text = 'Necesita activar las temperaturas y FPS'; $row.FindName('D').Visibility = 'Visible' }
        $toggle = $row.FindName('Toggle')
        $toggle.IsChecked = $prof.Metrics -contains $id
        $toggle.Tag = $id
        [Windows.Automation.AutomationProperties]::SetName($toggle, "$($script:MonitorGroups[$g].Name): $($d.Name)")
        $onToggle = { param($s, $e) Invoke-Safe { Switch-MonitorMetric $s.Tag ([bool]$s.IsChecked) } }
        $toggle.Add_Checked($onToggle)
        $toggle.Add_Unchecked($onToggle)
        [void]$list.Children.Add($row)
    }
    [void]$panel.Children.Add($card)
}

# Aspecto
[void]$panel.Children.Add((New-SectionHeader 'Aspecto'))
$look = New-Ui '<Border Style="{StaticResource Card}" Padding="8,8,8,10"><StackPanel x:Name="List"/></Border>'
$lookList = $look.FindName('List')
foreach ($l in @(@('vertical', 'Una línea por grupo'), @('horizontal', 'Todo en una fila'))) {
    [void]$lookList.Children.Add((New-ChoiceRow $l[1] '' ($prof.Layout -eq $l[0]) { param($v) Set-MonitorProfileValue 'Layout' $v; Update-Page } $l[0] -Compact))
}
$sizes = New-Ui '<StackPanel Orientation="Horizontal" Margin="0,6,0,0"/>'
foreach ($k in $script:MonitorSizes.Keys) {
    $c = New-ChoiceRow $script:MonitorSizes[$k] '' ($prof.Size -eq $k) { param($v) Set-MonitorProfileValue 'Size' $v; Update-Page } $k -Compact
    [void]$sizes.Children.Add($c)
}
[void]$lookList.Children.Add($sizes)
$op = New-Ui @'
<Grid Margin="8,10,8,0">
  <Grid.ColumnDefinitions><ColumnDefinition Width="Auto"/><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
  <TextBlock Text="Fondo" FontSize="12.5" Foreground="{StaticResource TextBrush}" VerticalAlignment="Center"/>
  <Slider x:Name="S" Grid.Column="1" Style="{StaticResource Slider}" Minimum="0" Maximum="100" SmallChange="5" LargeChange="10" Margin="12,0"
          AutomationProperties.Name="Opacidad del fondo"/>
  <TextBlock x:Name="V" Grid.Column="2" FontSize="12.5" Foreground="{StaticResource SubBrush}" Width="38" TextAlignment="Right" VerticalAlignment="Center"/>
</Grid>
'@
$slider = $op.FindName('S')
$slider.Value = $prof.Opacity
$slider.Tag = $op.FindName('V')
$slider.Tag.Text = "$($prof.Opacity) %"
if (-not $script:MonitorOpacityTimer) {
    # Se guarda 0,3 s después del último cambio, no en cada paso del arrastre
    $script:MonitorOpacityTimer = New-Object Windows.Threading.DispatcherTimer
    $script:MonitorOpacityTimer.Interval = [TimeSpan]::FromMilliseconds(300)
    $script:MonitorOpacityTimer.Add_Tick({ $script:MonitorOpacityTimer.Stop(); Invoke-Safe { Set-MonitorProfileValue 'Opacity' $script:MonitorPendingOpacity } })
}
$slider.Add_ValueChanged({
    param($s, $e)
    $s.Tag.Text = "$([int]$s.Value) %"
    $script:MonitorPendingOpacity = [int]$s.Value
    $script:MonitorOpacityTimer.Stop(); $script:MonitorOpacityTimer.Start()
})
[void]$lookList.Children.Add($op)
[void]$panel.Children.Add($look)

# Posición rápida
$hint = New-Hint 'O llévala a una esquina de la pantalla principal:'
$hint.Margin = '4,8,0,4'
[void]$panel.Children.Add($hint)
$corners = New-Ui '<WrapPanel/>'
foreach ($c in @(@('top-left', 'Arriba a la izquierda'), @('top-right', 'Arriba a la derecha'),
                 @('bottom-left', 'Abajo a la izquierda'), @('bottom-right', 'Abajo a la derecha'))) {
    $b = New-Ui '<Button Style="{StaticResource SubtleButton}" Padding="10,5" Margin="0,0,6,6"/>'
    $b.Content = $c[1]
    $b.Tag = $c[0]
    $b.Add_Click({ param($s, $e) Invoke-Safe { Set-MonitorCorner $s.Tag } })
    [void]$corners.Children.Add($b)
}
[void]$panel.Children.Add($corners)

# 5. General
[void]$panel.Children.Add((New-SectionHeader 'General'))
[void]$panel.Children.Add((New-ToggleRow 'Dejar pasar los clics' 'Los clics van a lo que haya debajo. Mientras esté activado no se puede arrastrar.' $cfg.ClickThrough {
    param($a, $on) Set-MonitorValue 'ClickThrough' $on } $null))
$every = New-Ui '<Border Style="{StaticResource Card}" Padding="8,8,8,8"><StackPanel x:Name="List"/></Border>'
$everyHead = New-Ui '<TextBlock Style="{StaticResource Body}" Text="Actualizar cada" Margin="8,0,0,2"/>'
[void]$every.FindName('List').Children.Add($everyHead)
$intervals = New-Ui '<StackPanel Orientation="Horizontal"/>'
foreach ($i in @(@(500, 'Medio segundo'), @(1000, '1 segundo'), @(2000, '2 segundos'))) {
    [void]$intervals.Children.Add((New-ChoiceRow $i[1] '' ($cfg.Interval -eq $i[0]) { param($v) Set-MonitorValue 'Interval' $v; Update-Page } $i[0] -Compact))
}
[void]$every.FindName('List').Children.Add($intervals)
[void]$panel.Children.Add($every)
$hint = New-Hint 'Atajo para pasar al siguiente perfil'
$hint.Margin = '4,8,0,4'
[void]$panel.Children.Add($hint)
[void]$panel.Children.Add((New-MonitorHotkeyBox $cfg.NextHotkey { param($k) Set-MonitorValue 'NextHotkey' $k }))
$note = New-Hint 'No sale encima de los juegos en pantalla completa exclusiva: ponlos en ventana sin bordes (la herramienta Juegos lo hace sola al abrirlos).'
$note.TextWrapping = 'Wrap'
$note.Margin = '4,8,0,8'
[void]$panel.Children.Add($note)

# Se repinta si cambia algo desde fuera (los atajos de los perfiles o el de mostrar u ocultar). No mira el fondo
# ni la posición: si no, se repintaría mientras se arrastra el control del fondo.
$script:PageSignature = {
    $c = Get-MonitorConfig
    "$($c.Active)|$($c.Visible)|$($c.NextHotkey)|" + (@($c.Profiles | ForEach-Object { "$($_.Name)=$($_.Hotkey)" }) -join ',') +
        "|$([bool](Get-ToolProcess ($tools | Where-Object id -eq 'monitor')))|$(Test-MonitorSetupCurrent)"
}
$panel
