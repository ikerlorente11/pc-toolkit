# Monitor.ps1 - Ventana del Monitor: acción de la tarea "PcToolkitMonitor" (al iniciar sesión y al activarla).
# Una ventanita encima de todo con los datos del perfil activo, una línea por grupo (FPS, CPU, GPU...) o todo en
# una fila. Se arrastra con el ratón a cualquier sitio de cualquier pantalla y recuerda dónde está para cada
# perfil (pegada al borde más cercano: si crece, crece hacia dentro). Los atajos de los perfiles los registra
# ella misma; el de mostrar u ocultar es el del gestor (hotkey.ps1). Todo lo demás lo lee de config.json.
#
# No sale encima de los juegos en pantalla completa exclusiva (los que cambian la resolución de la pantalla):
# para eso, ponlos en ventana sin bordes (la herramienta Juegos lo hace sola).

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase, System.Windows.Forms
Import-Module (Join-Path $PSScriptRoot '..\..\core\Toolkit.psm1')
. (Join-Path $PSScriptRoot 'common.ps1')

$mutex = New-Object Threading.Mutex($false, 'PcToolkit.Monitor')
try { $owned = $mutex.WaitOne(0) } catch [Threading.AbandonedMutexException] { $owned = $true }
if (-not $owned) { return }

$sensors = New-Object PcToolkit.Monitor.Sensors
$app = New-Object Windows.Application
$app.ShutdownMode = 'OnExplicitShutdown'

$win = [Windows.Markup.XamlReader]::Parse(@'
<Window xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
        xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
        Title="PC Toolkit · Monitor" WindowStyle="None" AllowsTransparency="True" Background="Transparent"
        ResizeMode="NoResize" Topmost="True" ShowInTaskbar="False" ShowActivated="False" SizeToContent="WidthAndHeight"
        UseLayoutRounding="True" FontFamily="Segoe UI" TextOptions.TextFormattingMode="Display">
  <Window.Resources>
    <!-- Los avisos al pasar el ratón, oscuros y redondeados como la ventana -->
    <Style TargetType="ToolTip">
      <Setter Property="Foreground" Value="#FFFFFF"/>
      <Setter Property="FontFamily" Value="Segoe UI"/>
      <Setter Property="FontSize" Value="12"/>
      <Setter Property="Template">
        <Setter.Value>
          <ControlTemplate TargetType="ToolTip">
            <Border Background="#F51C1C20" BorderBrush="#40FFFFFF" BorderThickness="1" CornerRadius="6" Padding="10,7,10,8" MaxWidth="300">
              <ContentPresenter/>
            </Border>
          </ControlTemplate>
        </Setter.Value>
      </Setter>
    </Style>
  </Window.Resources>
  <Border x:Name="Card" CornerRadius="8" Padding="10,5,10,6" BorderThickness="1">
    <StackPanel>
      <TextBlock x:Name="Banner" Visibility="Collapsed" Foreground="#FFFFFF" FontWeight="SemiBold" Margin="0,0,0,3"/>
      <StackPanel x:Name="Rows">
        <StackPanel.Effect><DropShadowEffect BlurRadius="4" ShadowDepth="0" Opacity="0.9" Color="Black"/></StackPanel.Effect>
      </StackPanel>
    </StackPanel>
  </Border>
</Window>
'@)
$card   = $win.FindName('Card')
$rows   = $win.FindName('Rows')
$banner = $win.FindName('Banner')

$script:cfg       = $null
$script:cfgStamp  = [DateTime]::MinValue
$script:profile   = $null
$script:layoutSig = $null
$script:posSig    = $null
$script:keysSig   = $null
$script:cells     = @{}
$script:wants     = New-Object 'System.Collections.Generic.HashSet[string]'
$script:hostWants = @()
$script:dragging  = $false
$script:bannerUntil = $null
$script:hostStartAt = [DateTime]::MinValue
$script:setupCheck  = @{ At = [DateTime]::MinValue; Ok = $false }
$script:screenSig = $null
$script:lastError = $null

function Write-Error2([string]$Where, $Err) {
    $msg = "$Where`: $($Err.Exception.Message)"
    if ($msg -ne $script:lastError) { Write-MonitorLog "ERROR $msg"; $script:lastError = $msg }   # sin repetirlo en cada vuelta
}

function New-Brush([string]$Color) { $b = New-Object Windows.Media.SolidColorBrush ([Windows.Media.ColorConverter]::ConvertFromString($Color)); $b.Freeze(); $b }
$White = New-Brush '#FFFFFF'
$Dim   = New-Brush '#A6FFFFFF'
$Warn  = New-Brush '#FFC857'
$Crit  = New-Brush '#FF5C5C'
$Na    = New-Brush '#66FFFFFF'
$Figure = [string][char]0x2007   # espacio del ancho de una cifra: los números no bailan

# --- Avisos al pasar el ratón: qué es cada dato y su detalle (ahora, máximo y mínimo, totales...) ---

$script:stats   = @{}   # id -> @{ Min; Max }: desde que se abrió la ventana
$script:lastVal = @{}   # id -> último valor (NaN si no hay)
$script:seen = Get-MonitorSeen   # lo que este PC ha dado alguna vez: lo demás no se pinta
$script:lastRaw = @{}   # lo último que dio el lector (para los totales: ram.total, gpu.vramTotal)
$script:tips    = @{}   # id (o 'group:<grupo>') -> @{ Tip; Live }
$script:fpsApp  = $null
$script:since   = Get-Date

function New-Tip([string]$Title, [string]$Help) {
    $panel = New-Object Windows.Controls.StackPanel
    $t = New-Object Windows.Controls.TextBlock
    $t.Text = $Title; $t.FontWeight = 'SemiBold'
    [void]$panel.Children.Add($t)
    $h = New-Object Windows.Controls.TextBlock
    $h.Text = $Help; $h.TextWrapping = 'Wrap'; $h.Foreground = $Dim; $h.Margin = '0,2,0,0'
    [void]$panel.Children.Add($h)
    $live = New-Object Windows.Controls.TextBlock
    $live.TextWrapping = 'Wrap'; $live.Margin = '0,6,0,0'; $live.Visibility = 'Collapsed'
    [void]$panel.Children.Add($live)
    $tip = New-Object Windows.Controls.ToolTip
    $tip.Content = $panel
    @{ Tip = $tip; Live = $live }
}

function Set-TipOn($Element, $Tip, [string]$Key) {
    $Element.ToolTip = $Tip.Tip
    $Element.Tag = $Key
    [Windows.Controls.ToolTipService]::SetInitialShowDelay($Element, 300)
    [Windows.Controls.ToolTipService]::SetShowDuration($Element, 60000)
    # Debajo de la ventana (encima si no cabe), para no tapar los datos
    [Windows.Controls.ToolTipService]::SetPlacementTarget($Element, $card)
    [Windows.Controls.ToolTipService]::SetPlacement($Element, 'Bottom')
    [Windows.Controls.ToolTipService]::SetVerticalOffset($Element, 4)
    $Element.Add_ToolTipOpening({ param($s, $e) try { Update-Tip $s.Tag } catch {} })
}

function Format-Full([string]$Id, [double]$V) {
    $f = Format-Value $Id $V @{}
    ("$($f[0]) $($f[1])").Trim()
}

# Detalle de un dato ('group:<grupo>' para la etiqueta de un grupo)
function Get-TipLive([string]$Key) {
    if ($Key -like 'group:*') {
        switch ($Key.Substring(6)) {
            'game' { if ($script:fpsApp) { return "Ahora: $($script:fpsApp)" } else { return 'Ahora no hay ningún programa pintando.' } }
            'gpu'  { if ($sensors.GpuName) { return $sensors.GpuName } }
        }
        return $null
    }
    if ($Key -eq 'time') { return (Get-Date).ToString("dddd, d 'de' MMMM") }
    $v = $script:lastVal[$Key]
    if ($null -eq $v -or [double]::IsNaN($v)) {
        $d = $script:MonitorMetrics[$Key]
        if ($d.Group -eq 'game') { return 'Sin dato: el programa en primer plano no está pintando nada.' }
        if ($d.Host -and -not $script:setupCheck.Ok) { return 'Sin dato: hay que activar las temperaturas y FPS en PC Toolkit (página del Monitor).' }
        return 'Sin dato ahora mismo.'
    }
    $lines = @()
    $total = if ($Key -eq 'ram.used') { $script:lastRaw['ram.total'] } elseif ($Key -eq 'gpu.vram') { $script:lastRaw['gpu.vramTotal'] }
    if ($total) {
        $lines += "$($v.ToString('0.0')) de $($total.ToString('0.0')) GB ocupados ($([Math]::Round(100 * $v / $total)) %); libres, $(($total - $v).ToString('0.0')) GB."
    } else {
        $lines += "Ahora: $(Format-Full $Key $v)"
    }
    if ($script:MonitorMetrics[$Key].Group -eq 'game' -and $script:fpsApp) { $lines += "Programa: $($script:fpsApp)" }
    $st = $script:stats[$Key]
    if ($st) { $lines += "Máximo: $(Format-Full $Key $st.Max)  ·  mínimo: $(Format-Full $Key $st.Min) (desde las $($script:since.ToString('HH:mm')))" }
    $lines -join "`n"
}

function Update-Tip([string]$Key) {
    $t = $script:tips[$Key]
    if (-not $t) { return }
    $text = Get-TipLive $Key
    $t.Live.Text = [string]$text
    $t.Live.Visibility = if ($text) { 'Visible' } else { 'Collapsed' }
}

# --- La ventana con los datos del perfil activo ---

function Build-Overlay {
    $p = $script:profile
    $fs = $script:MonitorFontSizes[$p.Size]
    $alpha = [byte][Math]::Round($p.Opacity * 2.55)
    $card.Background = New-Object Windows.Media.SolidColorBrush ([Windows.Media.Color]::FromArgb($alpha, 18, 18, 20))
    $card.BorderBrush = New-Object Windows.Media.SolidColorBrush ([Windows.Media.Color]::FromArgb([byte][Math]::Min(255, $alpha / 3), 255, 255, 255))
    $banner.FontSize = $fs
    $rows.Children.Clear()
    $rows.Orientation = if ($p.Layout -eq 'horizontal') { 'Horizontal' } else { 'Vertical' }
    $script:cells = @{}
    $script:tips = @{}
    # Solo lo que este PC sabe dar; lo demás se sigue leyendo y aparece en cuanto llegue un dato
    $shown = @($p.Metrics | Where-Object { $script:seen.Contains($_) })
    $groups = @($script:MonitorGroups.Keys | Where-Object { $g = $_; $shown | Where-Object { $script:MonitorMetrics[$_].Group -eq $g } })
    if (-not $groups) {
        $t = New-Object Windows.Controls.TextBlock
        $t.Text = if ($p.Metrics) { "$($p.Name): leyendo datos..." } else { "$($p.Name): elige qué mostrar en PC Toolkit" }
        $t.Foreground = $Dim; $t.FontSize = $fs
        [void]$rows.Children.Add($t)
    }
    # Una línea por grupo: una tabla en la que cada dato ocupa dos columnas (número con su prefijo, alineado a la
    # derecha, y unidad, a la izquierda), así el 1.er dato de cada grupo, el 2.º... cuadran en todas las filas. El
    # relleno para que el número no baile va delante del prefijo, que queda pegado al número. Todo en una fila:
    # grupo tras grupo, cada dato en un solo texto.
    $vertical = $p.Layout -ne 'horizontal'
    if ($vertical) {
        $table = New-Object Windows.Controls.Grid
        $slots = 0
        foreach ($gk in $groups) { $slots = [Math]::Max($slots, @($shown | Where-Object { $script:MonitorMetrics[$_].Group -eq $gk }).Count) }
        for ($c = 0; $c -lt 1 + 2 * $slots; $c++) {
            $cd = New-Object Windows.Controls.ColumnDefinition; $cd.Width = [Windows.GridLength]::Auto
            [void]$table.ColumnDefinitions.Add($cd)
        }
        [void]$rows.Children.Add($table)
    }
    for ($gi = 0; $gi -lt $groups.Count; $gi++) {
        $g = $script:MonitorGroups[$groups[$gi]]
        if ($vertical) {
            $rd = New-Object Windows.Controls.RowDefinition; $rd.Height = [Windows.GridLength]::Auto
            [void]$table.RowDefinitions.Add($rd)
            $line = $table
        } else {
            $line = New-Object Windows.Controls.StackPanel
            $line.Orientation = 'Horizontal'
            $line.Margin = if ($gi -lt $groups.Count - 1) { '0,0,16,0' } else { '0' }
        }
        $col = 0
        $label = New-Object Windows.Controls.TextBlock
        $label.Text = $g.Label
        $label.Foreground = New-Brush $g.Color
        $label.FontWeight = 'Bold'
        $label.FontSize = $fs * 0.82
        $label.VerticalAlignment = 'Center'
        if ($vertical) {
            $label.Margin = '0,1,4,1'; $label.VerticalAlignment = 'Bottom'
            [Windows.Controls.Grid]::SetRow($label, $gi); [Windows.Controls.Grid]::SetColumn($label, $col)
        }
        $col++
        $tip = New-Tip $g.Name $g.Help
        $script:tips["group:$($groups[$gi])"] = $tip
        Set-TipOn $label $tip "group:$($groups[$gi])"
        [void]$line.Children.Add($label)
        foreach ($id in $script:MonitorMetrics.Keys) {
            $d = $script:MonitorMetrics[$id]
            if ($d.Group -ne $groups[$gi] -or $shown -notcontains $id) { continue }
            $tip = New-Tip "$($g.Name): $($d.Name)" $d.Help
            $script:tips[$id] = $tip
            if ($vertical) {
                # Una zona invisible bajo las dos columnas lleva el aviso del ratón
                $hit = New-Object Windows.Controls.Border
                $hit.Background = [Windows.Media.Brushes]::Transparent
                $hit.Margin = '10,0,0,0'
                [Windows.Controls.Grid]::SetRow($hit, $gi); [Windows.Controls.Grid]::SetColumn($hit, $col); [Windows.Controls.Grid]::SetColumnSpan($hit, 2)
                Set-TipOn $hit $tip $id
                [void]$table.Children.Add($hit)
                $parts = foreach ($k in 0..1) {
                    $t = New-Object Windows.Controls.TextBlock
                    $t.IsHitTestVisible = $false
                    $t.VerticalAlignment = 'Bottom'
                    $t.Margin = '0,1,0,1'
                    [Windows.Controls.Grid]::SetRow($t, $gi); [Windows.Controls.Grid]::SetColumn($t, $col + $k)
                    [void]$table.Children.Add($t)
                    $t
                }
                $col += 2
                $numTb, $unit = $parts
                $numTb.FontSize = $fs; $numTb.HorizontalAlignment = 'Right'; $numTb.Margin = '10,1,0,1'
                [Windows.Documents.Typography]::SetNumeralAlignment($numTb, 'Tabular')
                $pad = New-Object Windows.Documents.Run
                $pre = New-Object Windows.Documents.Run
                $pre.FontSize = $fs * 0.78; $pre.Foreground = $Dim
                $num = New-Object Windows.Documents.Run
                $num.FontWeight = 'SemiBold'; $num.Foreground = $White
                $numTb.Inlines.Add($pad); $numTb.Inlines.Add($pre); $numTb.Inlines.Add($num)
                $unit.FontSize = $fs * 0.78; $unit.Foreground = $Dim
                if ($d.Prefix) { $pre.Text = "$($d.Prefix) " }
                if ($d.Unit) { $unit.Text = " $($d.Unit)" }
                $pad.Text = $Figure * $d.Digits
                $script:cells[$id] = @{ Num = $num; Unit = $unit; Pre = $pre; Pad = $pad; Def = $d }
                continue
            }
            $tb = New-Object Windows.Controls.TextBlock
            $tb.Margin = '8,0,0,0'
            $tb.FontSize = $fs
            $tb.VerticalAlignment = 'Center'
            [Windows.Documents.Typography]::SetNumeralAlignment($tb, 'Tabular')
            $pre = New-Object Windows.Documents.Run
            $pre.FontSize = $fs * 0.78; $pre.Foreground = $Dim
            $num = New-Object Windows.Documents.Run
            $num.FontWeight = 'SemiBold'; $num.Foreground = $White
            $unit = New-Object Windows.Documents.Run
            $unit.FontSize = $fs * 0.78; $unit.Foreground = $Dim
            if ($d.Prefix) { $pre.Text = "$($d.Prefix) " }
            if ($d.Unit) { $unit.Text = " $($d.Unit)" }
            $tb.Inlines.Add($pre); $tb.Inlines.Add($num); $tb.Inlines.Add($unit)
            $num.Text = $Figure * $d.Digits
            Set-TipOn $tb $tip $id
            [void]$line.Children.Add($tb)
            $script:cells[$id] = @{ Num = $num; Unit = $unit; Pre = $pre; Def = $d }
        }
        if (-not $vertical) { [void]$rows.Children.Add($line) }
    }
}

# Valor -> texto del número y su unidad
function Format-Value([string]$Id, [double]$V, $Values) {
    switch ($Id) {
        'cpu.clock' { return @(($V / 1000).ToString('0.0'), 'GHz') }
        { $_ -in 'gpu.vram', 'ram.used' } {
            # Con el total al lado (20,0 /32 GB) si se sabe
            $total = if ($Id -eq 'ram.used') { $Values['ram.total'] } else { $Values['gpu.vramTotal'] }
            if ($total) { return @($V.ToString('0.0'), "/$($total.ToString($(if ($total -ge 10) { '0' } else { '0.#' }))) GB") }
            return @($V.ToString('0.0'), 'GB')
        }
        'frametime' { return @($V.ToString('0.0'), 'ms') }
        { $_ -in 'disk.read', 'disk.write', 'net.down', 'net.up' } {
            if ($V -ge 1048576) { return @(($V / 1048576).ToString('0.0'), 'MB/s') }
            return @(($V / 1024).ToString('0'), 'KB/s')
        }
        default { return @($V.ToString('0'), $script:MonitorMetrics[$Id].Unit) }
    }
}

function Get-Level($Def, [double]$V) {
    if ($null -eq $Def.Warn) { return $White }
    if ($Def.Low) { if ($V -le $Def.Crit) { $Crit } elseif ($V -le $Def.Warn) { $Warn } else { $White } }
    else { if ($V -ge $Def.Crit) { $Crit } elseif ($V -ge $Def.Warn) { $Warn } else { $White } }
}

$Inv = [Globalization.CultureInfo]::InvariantCulture

# Lecturas de la tarea elevada, guardando cada una unos segundos: si una vuelta no se puede leer el archivo (la
# tarea lo está cambiando justo entonces) o un dato no viene (un juego que deja de pintar un momento), se sigue
# viendo el último en vez de parpadear a «–»
$script:hostCache = @{}
function Get-HostValues {
    $now = [DateTime]::UtcNow
    $fresh = Read-MonitorHostValues
    if ($fresh) { foreach ($k in $fresh.Keys) { $script:hostCache[$k] = @{ V = $fresh[$k]; At = $now } } }
    $h = @{}
    foreach ($k in @($script:hostCache.Keys)) {
        $e = $script:hostCache[$k]
        if (($now - $e.At).TotalSeconds -le 5) { $h[$k] = $e.V } else { $script:hostCache.Remove($k) }
    }
    if ($h.Count) { $h }
}

# Número de una celda, rellenado con espacios de cifra hasta su ancho (delante del prefijo si va en tabla)
function Set-CellNumber($Cell, [string]$Text) {
    $fill = [Math]::Max(0, $Cell.Def.Digits - $Text.Length)
    if ($Cell.Pad) { $Cell.Pad.Text = $Figure * $fill; $Cell.Num.Text = $Text }
    else { $Cell.Num.Text = $Text.PadLeft($Cell.Def.Digits, [char]0x2007) }
}

function Update-Values {
    $vals = $sensors.Read($script:wants)
    $script:lastRaw = $vals
    $hostVals = if ($script:hostWants) { Get-HostValues }
    $script:fpsApp = if ($hostVals) { $hostVals['fps.app'] }
    # Todo lo del perfil, también lo que aún no sale: si llega un dato nuevo para este PC, se apunta y se rehace
    $newSeen = @()
    foreach ($id in $script:profile.Metrics) {
        $d = $script:MonitorMetrics[$id]
        if (-not $d -or $id -eq 'time') { continue }
        $v = [double]::NaN
        if ($vals.ContainsKey($id)) { $v = $vals[$id] }
        # De la tarea elevada: lo suyo, la frecuencia real de la CPU y la temperatura de las GPU que no son NVIDIA
        if ($hostVals -and $hostVals.ContainsKey($id) -and ($d.Host -or $id -eq 'cpu.clock' -or [double]::IsNaN($v))) {
            $hv = 0.0
            if ([double]::TryParse($hostVals[$id], [Globalization.NumberStyles]::Float, $Inv, [ref]$hv)) { $v = $hv }
        }
        $script:lastVal[$id] = $v
        if (-not [double]::IsNaN($v)) {
            $st = $script:stats[$id]
            if (-not $st) { $script:stats[$id] = @{ Min = $v; Max = $v } }
            else { if ($v -gt $st.Max) { $st.Max = $v }; if ($v -lt $st.Min) { $st.Min = $v } }
            if ($script:seen.Add($id)) { $newSeen += $id }
        }
    }
    if ($newSeen) {
        try {
            [void][IO.Directory]::CreateDirectory($script:MonitorData)
            [IO.File]::AppendAllText($script:MonitorSeenFile, (($newSeen | ForEach-Object { "$_`r`n" }) -join ''))
        } catch { Write-Error2 'apuntar los datos de este PC' $_ }
        Build-Overlay
        $script:posSig = $null   # cambia de tamaño: se recoloca contra su borde
    }
    foreach ($id in @($script:cells.Keys)) {
        $c = $script:cells[$id]; $d = $c.Def
        if ($id -eq 'time') { Set-CellNumber $c (Get-Date).ToString('HH:mm'); continue }
        $v = $script:lastVal[$id]
        if ($null -eq $v -or [double]::IsNaN($v)) {
            Set-CellNumber $c '–'
            $c.Num.Foreground = $Na
            continue
        }
        $f = Format-Value $id $v $vals
        Set-CellNumber $c $f[0]
        if ($f[1] -ne $d.Unit -or $c.Unit.Text) { $c.Unit.Text = if ($f[1]) { " $($f[1])" } else { '' } }
        $level = Get-Level $d $v
        if ($id -eq 'bat.level') {
            $charging = $vals.ContainsKey('bat.charging') -and $vals['bat.charging'] -gt 0
            $c.Pre.Text = if ($charging) { 'bat ⚡ ' } else { 'bat ' }
            if ($charging) { $level = $White }
        }
        $c.Num.Foreground = $level
    }
    # El aviso que esté abierto se va actualizando
    foreach ($k in @($script:tips.Keys)) { if ($script:tips[$k].Tip.IsOpen) { Update-Tip $k } }
}

# --- Posición: guardada por perfil, pegada al borde más cercano de su pantalla ---

function Get-Scale {
    $src = [Windows.PresentationSource]::FromVisual($win)
    if ($src) { $src.CompositionTarget.TransformToDevice.M11 } else { 1.0 }
}

# Zona útil (sin la barra de tareas) de la pantalla en la que está ese punto, o la más cercana, en DIP
function Get-WorkArea([double]$X, [double]$Y) {
    $s = Get-Scale
    $wa = [Windows.Forms.Screen]::FromPoint((New-Object Drawing.Point ([int]($X * $s)), ([int]($Y * $s)))).WorkingArea
    New-Object Windows.Rect ($wa.X / $s), ($wa.Y / $s), ($wa.Width / $s), ($wa.Height / $s)
}

function Get-PositionSig($Pos) {
    if (-not $Pos) { return 'none' }
    [string]::Format($Inv, '{0:0.#}|{1:0.#}|{2}|{3}', $Pos.X, $Pos.Y, $Pos.Right, $Pos.Bottom)
}

function Set-OverlayPosition {
    $w = $win.ActualWidth; $h = $win.ActualHeight
    if ($w -le 0) { return }
    $pos = $script:profile.Position
    if ($pos) {
        $left = if ($pos.Right) { $pos.X - $w } else { $pos.X }
        $top  = if ($pos.Bottom) { $pos.Y - $h } else { $pos.Y }
    } else {
        $wa = [Windows.SystemParameters]::WorkArea
        $left = $wa.Left + 16; $top = $wa.Top + 16
    }
    # Dentro de su pantalla (si se desconectó, en la más cercana)
    $wa = Get-WorkArea ($left + $w / 2) ($top + $h / 2)
    $left = [Math]::Max($wa.Left, [Math]::Min($left, $wa.Right - $w))
    $top  = [Math]::Max($wa.Top, [Math]::Min($top, $wa.Bottom - $h))
    $win.Left = $left; $win.Top = $top
}

function Save-OverlayPosition {
    $w = $win.ActualWidth; $h = $win.ActualHeight
    $left = $win.Left; $top = $win.Top
    $wa = Get-WorkArea ($left + $w / 2) ($top + $h / 2)
    $snap = 24; $gap = 8
    if ($left - $wa.Left -lt $snap) { $left = $wa.Left + $gap }
    if ($wa.Right - ($left + $w) -lt $snap) { $left = $wa.Right - $w - $gap }
    if ($top - $wa.Top -lt $snap) { $top = $wa.Top + $gap }
    if ($wa.Bottom - ($top + $h) -lt $snap) { $top = $wa.Bottom - $h - $gap }
    $right  = ($left + $w / 2) -gt ($wa.Left + $wa.Width / 2)
    $bottom = ($top + $h / 2) -gt ($wa.Top + $wa.Height / 2)
    $pos = [ordered]@{
        X = [Math]::Round($(if ($right) { $left + $w } else { $left }), 1)
        Y = [Math]::Round($(if ($bottom) { $top + $h } else { $top }), 1)
        Right = $right; Bottom = $bottom
    }
    $script:profile.Position = $pos
    $script:posSig = Get-PositionSig $pos
    Set-OverlayPosition
    $id = $script:profile.Id
    Update-MonitorConfig { param($c) (Get-MonitorProfile $c $id).Position = $pos }
}

$card.Add_MouseLeftButtonDown({
    param($s, $e)
    $script:dragging = $true
    try { $win.DragMove() } catch {}
    $script:dragging = $false
    try { Save-OverlayPosition } catch { Write-Error2 'guardar posición' $_ }
})
$win.Add_SizeChanged({ if (-not $script:dragging) { Set-OverlayPosition } })
$win.Add_SourceInitialized({
    $script:hwnd = (New-Object Windows.Interop.WindowInteropHelper $win).Handle
    [PcToolkit.Monitor.Overlay]::SetStyle($script:hwnd, [bool]$script:cfg.ClickThrough)
})

# --- Perfiles y atajos ---

$hotkeys = New-Object PcToolkit.Monitor.HotkeyHost
$script:hotkeyMap = @{}

function Register-ProfileHotkeys {
    $hotkeys.Clear()
    $script:hotkeyMap = @{}
    $list = @(@{ Keys = $script:cfg.NextHotkey; Target = '>next' })
    foreach ($p in $script:cfg.Profiles) { $list += @{ Keys = $p.Hotkey; Target = $p.Id } }
    $id = 1
    foreach ($h in $list) {
        if (-not $h.Keys) { continue }
        $k = ConvertFrom-MonitorHotkey $h.Keys
        if ($k[1] -and $hotkeys.Register($id, $k[0], $k[1])) { $script:hotkeyMap[$id] = $h.Target }
        elseif ($k[1]) { Write-MonitorLog "Atajo $($h.Keys) ocupado por otra aplicación" }
        $id++
    }
}

# Muestra un perfil (">next": el siguiente). Si ya se está viendo, el atajo de ese perfil lo oculta.
function Switch-Profile([string]$Target) {
    $ids = @($script:cfg.Profiles | ForEach-Object { $_.Id })
    $current = $script:cfg.Active
    if ($Target -eq '>next') { $Target = $ids[([array]::IndexOf($ids, $current) + 1) % $ids.Count] }
    $visible = -not ($Target -eq $current -and $script:cfg.Visible -and $win.IsVisible)
    Update-MonitorConfig { param($c) $c.Active = $Target; $c.Visible = $visible }
    Sync-Config
    if ($visible) { Show-Banner (Get-MonitorProfile $script:cfg).Name }
}

function Show-Banner([string]$Text) {
    $banner.Text = $Text
    $banner.Visibility = 'Visible'
    $script:bannerUntil = (Get-Date).AddSeconds(1.5)
}

$hotkeys.Add_Pressed({
    try { $t = $script:hotkeyMap[$hotkeys.LastId]; if ($t) { Switch-Profile $t } } catch { Write-Error2 'atajo' $_ }
})

# --- Configuración: se vuelve a leer cuando cambia el archivo ---

function Sync-Config {
    $stamp = [IO.File]::GetLastWriteTimeUtc($script:MonitorConfigFile)
    if ($script:cfg -and $stamp -eq $script:cfgStamp) { return }
    $script:cfgStamp = $stamp
    $script:cfg = Get-MonitorConfig
    $p = Get-MonitorProfile $script:cfg
    $script:profile = $p

    $layout = "$($p.Id)|$($p.Metrics -join ',')|$($p.Layout)|$($p.Size)|$($p.Opacity)"
    if ($layout -ne $script:layoutSig) {
        $script:layoutSig = $layout
        Build-Overlay
        $script:wants.Clear()
        foreach ($m in $p.Metrics) { [void]$script:wants.Add($m) }
        if ($p.Metrics -contains 'gpu.vram') { [void]$script:wants.Add('gpu.vram') }
        # A la tarea elevada solo se le pide lo que no se puede leer sin permisos
        $script:hostWants = @($p.Metrics | Where-Object { $script:MonitorMetrics[$_].Host -or ($_ -eq 'gpu.temp' -and -not $sensors.HasNvidia) -or $_ -eq 'cpu.clock' })
        if (-not ($script:hostWants | Where-Object { $_ -ne 'cpu.clock' })) { $script:hostWants = @() }   # solo por la frecuencia no se lanza
        $script:posSig = $null
        if ($win.IsVisible) { Update-Values }
    }
    $keys = "$($script:cfg.NextHotkey)|" + (@($script:cfg.Profiles | ForEach-Object { "$($_.Id)=$($_.Hotkey)" }) -join ',')
    if ($keys -ne $script:keysSig) { $script:keysSig = $keys; Register-ProfileHotkeys }
    if ($script:hwnd) { [PcToolkit.Monitor.Overlay]::SetStyle($script:hwnd, [bool]$script:cfg.ClickThrough) }
    $dataTimer.Interval = [TimeSpan]::FromMilliseconds($script:cfg.Interval)

    if ($script:cfg.Visible -and -not $win.IsVisible) {
        $win.Show()
        Update-Values
        $dataTimer.Start()
    } elseif (-not $script:cfg.Visible -and $win.IsVisible) {
        $win.Hide()
        $dataTimer.Stop()
    }
    $sig = Get-PositionSig $p.Position
    if ($sig -ne $script:posSig -and -not $script:dragging) { $script:posSig = $sig; $win.UpdateLayout(); Set-OverlayPosition }
}

# --- Tarea elevada (temperaturas de la CPU, ventiladores, FPS) ---

function Test-SetupReady {
    if (([DateTime]::UtcNow - $script:setupCheck.At).TotalSeconds -gt 60) {
        $script:setupCheck = @{ At = [DateTime]::UtcNow; Ok = (Test-MonitorSetupCurrent) }
    }
    $script:setupCheck.Ok
}

function Update-HostRequest {
    if (-not $script:hostWants -or -not $win.IsVisible) { return }
    [void][IO.Directory]::CreateDirectory($script:MonitorData)
    [IO.File]::WriteAllText((Join-Path $script:MonitorData 'request.txt'), "pid=$PID`nwants=$($script:hostWants -join ',')")
    if ((Read-MonitorHostValues) -or ([DateTime]::UtcNow - $script:hostStartAt).TotalSeconds -lt 20 -or -not (Test-SetupReady)) { return }
    $script:hostStartAt = [DateTime]::UtcNow
    try {
        $svc = New-Object -ComObject Schedule.Service
        $svc.Connect()
        [void]$svc.GetFolder('\').GetTask($script:MonitorSensorsTask).Run($null)
    } catch { Write-Error2 'lanzar la tarea de sensores' $_ }
}

# --- Relojes ---

$dataTimer = New-Object Windows.Threading.DispatcherTimer
$dataTimer.Interval = [TimeSpan]::FromSeconds(1)
$script:requestAt = [DateTime]::MinValue
$dataTimer.Add_Tick({
    try { Update-Values } catch { Write-Error2 'lecturas' $_ }
    if (([DateTime]::UtcNow - $script:requestAt).TotalSeconds -ge 2) {
        $script:requestAt = [DateTime]::UtcNow
        try { Update-HostRequest } catch { Write-Error2 'petición a la tarea de sensores' $_ }
    }
})

$fastTimer = New-Object Windows.Threading.DispatcherTimer
$fastTimer.Interval = [TimeSpan]::FromMilliseconds(400)
$script:tick = 0
$fastTimer.Add_Tick({
    try {
        Sync-Config
        $script:tick++
        if ($script:bannerUntil -and (Get-Date) -ge $script:bannerUntil) { $script:bannerUntil = $null; $banner.Visibility = 'Collapsed' }
        if ($win.IsVisible -and $script:tick % 3 -eq 0 -and $script:hwnd -and -not $script:dragging) {
            [PcToolkit.Monitor.Overlay]::BringToTop($script:hwnd)
            # Si cambian las pantallas (se conecta o desconecta una), se recoloca
            $screens = "$([Windows.SystemParameters]::VirtualScreenWidth)x$([Windows.SystemParameters]::VirtualScreenHeight)|$([Windows.SystemParameters]::WorkArea)"
            if ($screens -ne $script:screenSig) { if ($script:screenSig) { Set-OverlayPosition }; $script:screenSig = $screens }
        }
    } catch { Write-Error2 'reloj' $_ }
})

[void]$sensors.Read($script:wants)   # la primera lectura prepara NVML y los contadores (tarda un poco)
Sync-Config
$fastTimer.Start()
Write-MonitorLog "Monitor en marcha (perfil $($script:cfg.Active), GPU NVIDIA: $($sensors.HasNvidia))"
$app.Run()
