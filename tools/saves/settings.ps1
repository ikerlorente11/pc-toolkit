# settings.ps1 - Página de Partidas en el gestor. Vista principal: los juegos encontrados, los sistemas (tiendas y
# emuladores) y las opciones. Al pulsar un juego se abre su subpágina con el historial, para volver a una versión.
# Lo que tarda (copiar, restaurar...) lo hace Action.ps1 en otro proceso; la página se repinta sola al terminar.

. (Join-Path $PSScriptRoot 'common.ps1')

if ($first) { $script:SavesGame = $null; $script:SavesFilter = ''; $script:SavesAll = $false }
$script:PageSignature = { Get-SavesSignature }

function script:Request-Saves([hashtable]$Request) {
    if (Get-SavesBusy) { throw 'Espera a que termine lo que está haciendo ahora.' }
    Start-SavesAction $Request
    Update-Page
}
# Añade o quita un valor de una lista de la configuración (Off, Ignored, EmuFolders)
function script:Set-SavesListItem([string]$List, [string]$Value, [bool]$In) {
    $items = @((Get-SavesConfig)[$List] | Where-Object { $_ -ne $Value })
    if ($In) { $items += $Value }
    Set-SavesSetting $List $items
}
function script:Select-SavesFolder([string]$Text, [string]$Start) {
    Add-Type -AssemblyName System.Windows.Forms
    $dlg = New-Object Windows.Forms.FolderBrowserDialog
    $dlg.Description = $Text
    if ($Start -and (Test-Path -LiteralPath $Start)) { $dlg.SelectedPath = $Start }
    try { if ($dlg.ShowDialog() -eq 'OK') { $dlg.SelectedPath } } finally { $dlg.Dispose() }
}
function script:New-SavesButton([string]$Text, [scriptblock]$Action, $Arg, [string]$Style = 'SubtleButton') {
    $b = New-Ui "<Button Style=`"{StaticResource $Style}`" Margin=`"0,0,6,0`"/>"
    $b.Content = $Text
    $b.Tag = @{ Action = $Action; Arg = $Arg }
    $b.Add_Click({ param($s, $e) $e.Handled = $true; Invoke-Safe { & $s.Tag.Action $s.Tag.Arg } })
    $b
}
# Fila con título, detalle y un botón de icono a la derecha
function script:New-SavesItemRow([string]$Title, [string]$Detail, [string]$Glyph, [string]$Tip, [scriptblock]$Action, $Arg) {
    $row = New-Ui @'
<Border Style="{StaticResource Card}">
  <Grid>
    <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
    <StackPanel VerticalAlignment="Center" Margin="0,0,12,0">
      <TextBlock x:Name="T" Style="{StaticResource Body}" TextTrimming="CharacterEllipsis"/>
      <TextBlock x:Name="D" Style="{StaticResource Caption}"/>
    </StackPanel>
    <Button x:Name="B" Grid.Column="1" Style="{StaticResource IconButton}"/>
  </Grid>
</Border>
'@
    $row.FindName('T').Text = $Title
    $row.FindName('D').Text = $Detail
    $b = $row.FindName('B')
    $b.Content = $Glyph; $b.ToolTip = $Tip
    [Windows.Automation.AutomationProperties]::SetName($b, "${Tip}: $Title")
    $b.Tag = @{ Action = $Action; Arg = $Arg }
    $b.Add_Click({ param($s, $e) Invoke-Safe { & $s.Tag.Action $s.Tag.Arg } })
    $row
}

# Lo que está haciendo o el último error, arriba en las dos vistas
function script:Add-SavesStatus($Panel) {
    $busy = Get-SavesBusy
    if ($busy) {
        [void]$Panel.Children.Add((New-Hint $busy))
        $bar = New-ProgressBar
        $bar.Margin = '4,0,4,8'
        [void]$Panel.Children.Add($bar)
    } elseif ($err = Get-SavesError) {
        $h = New-Hint $err
        $h.Foreground = $app.Resources['WarnBrush']
        [void]$Panel.Children.Add($h)
    }
}

# --- Un juego: su historial ---

function script:New-SavesVersionRow($Game, $Version, [bool]$Newest) {
    $row = New-Ui @'
<Border Style="{StaticResource Card}">
  <Grid>
    <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
    <StackPanel VerticalAlignment="Center" Margin="0,0,8,0">
      <TextBlock x:Name="T" Style="{StaticResource Body}" TextTrimming="CharacterEllipsis"/>
      <TextBlock x:Name="D" Style="{StaticResource Caption}"/>
    </StackPanel>
    <Button x:Name="Lock" Grid.Column="1" Style="{StaticResource IconButton}" Margin="0,0,4,0"/>
    <Button x:Name="Back" Grid.Column="2" Style="{StaticResource SubtleButton}" Content="Volver a esta"/>
  </Grid>
</Border>
'@
    $date = Format-SavesDate $Version.When
    $row.FindName('T').Text = $date
    $row.FindName('D').Text = (@($(if ($Newest) { 'La más reciente' }), (Format-SavesSize $Version.Bytes), $(if ($Version.Locked) { 'protegida' }), $Version.Comment) | Where-Object { $_ }) -join '  ·  '
    $lock = $row.FindName('Lock')
    $lock.Content = [string][char]$(if ($Version.Locked) { 0xE72E } else { 0xE785 })
    $lock.ToolTip = if ($Version.Locked) { 'Protegida: no se borra nunca. Pulsa para dejar de protegerla' } else { 'Proteger: no se borrará aunque haya muchas más nuevas' }
    if ($Version.Locked) { $lock.Foreground = $app.Resources['AccentBrush'] }
    [Windows.Automation.AutomationProperties]::SetName($lock, "$(if ($Version.Locked) { 'Dejar de proteger' } else { 'Proteger' }) la del $date")
    $lock.Tag = @{ Action = $(if ($Version.Locked) { 'unlock' } else { 'lock' }); Key = $Game.Key; Version = $Version.Id }
    $lock.Add_Click({ param($s, $e) Invoke-Safe { Request-Saves $s.Tag } })
    $back = $row.FindName('Back')
    [Windows.Automation.AutomationProperties]::SetName($back, "Volver a la del $date")
    $back.Tag = @{ Action = 'restore'; Key = $Game.Key; Version = $Version.Id }
    # Dos pulsaciones, como al desinstalar
    $back.Add_Click({
        param($s, $e)
        if ($s.Content -eq 'Volver a esta') { $s.Content = '¿Seguro? Pulsa otra vez'; $s.Foreground = $app.Resources['WarnBrush']; return }
        Invoke-Safe { Request-Saves $s.Tag }
    })
    $row
}

function script:New-SavesGamePage($Game) {
    $panel = New-Ui '<StackPanel/>'
    $c = Get-SavesConfig
    $info = New-Hint "$($Game.Label)$(if ($Game.Count) { "  ·  $($Game.Count) $(if ($Game.Count -eq 1) { 'versión' } else { 'versiones' }), $(Format-SavesSize $Game.Bytes)" })"
    $info.Margin = '4,4,0,8'
    [void]$panel.Children.Add($info)
    Add-SavesStatus $panel

    $buttons = New-Ui '<StackPanel Orientation="Horizontal" Margin="0,0,0,8"/>'
    [void]$buttons.Children.Add((New-SavesButton 'Guardar ahora' { param($k) Request-Saves @{ Action = 'backup'; Key = $k } } $Game.Key 'AccentButton'))
    if (@($Game.Dirs)[0]) { [void]$buttons.Children.Add((New-SavesButton 'Ver partidas' { param($d) Start-Process explorer.exe "`"$d`"" } @($Game.Dirs)[0])) }
    if ($Game.Path) { [void]$buttons.Children.Add((New-SavesButton 'Ver copias' { param($d) Start-Process explorer.exe "`"$($d -replace '/', '\')`"" } $Game.Path)) }
    [void]$panel.Children.Add($buttons)

    [void]$panel.Children.Add((New-ToggleRow 'Guardar este juego' 'Si lo quitas, no se hacen más copias; las que ya hay se quedan.' ($c.Ignored -notcontains $Game.Key) {
        param($k, $on) Set-SavesListItem 'Ignored' $k (-not $on)
    } $Game.Key))

    [void]$panel.Children.Add((New-SectionHeader 'Historial' 'Cierra el juego antes de volver a una versión. La partida de ahora se guarda primero, así que se puede deshacer. Si luego Steam pregunta por la nube, elige los archivos de este PC.'))
    $history = @(Get-SavesHistory $Game.Key)
    if (-not $history) { [void]$panel.Children.Add((New-Hint 'Todavía no hay ninguna versión.')) }
    $max = if ($script:SavesAll) { $history.Count } else { 20 }
    for ($i = 0; $i -lt [Math]::Min($max, $history.Count); $i++) { [void]$panel.Children.Add((New-SavesVersionRow $Game $history[$i] ($i -eq 0))) }
    if ($history.Count -gt $max) {
        [void]$panel.Children.Add((New-SavesButton "Ver las $($history.Count - $max) más antiguas" { $script:SavesAll = $true; Update-Page } $null))
    }

    # Nombre: de algunos emuladores solo se sabe el código del juego
    [void]$panel.Children.Add((New-SectionHeader 'Nombre'))
    $name = New-Ui @'
<Grid Margin="0,0,0,8">
  <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
  <TextBox x:Name="Box" Style="{StaticResource Input}" AutomationProperties.Name="Nombre del juego"/>
  <Button x:Name="Save" Grid.Column="1" Style="{StaticResource SubtleButton}" Content="Cambiar" Margin="8,0,0,0"/>
</Grid>
'@
    $name.FindName('Box').Text = $Game.Name
    $save = $name.FindName('Save')
    $save.Tag = @{ Box = $name.FindName('Box'); Key = $Game.Key }
    $save.Add_Click({ param($s, $e) Invoke-Safe { Rename-SavesGame $s.Tag.Key $s.Tag.Box.Text } })
    [void]$panel.Children.Add($name)
    $panel
}

function script:Rename-SavesGame([string]$Key, [string]$Name) {
    $Name = $Name.Trim()
    if (-not $Name) { return }
    if (Get-SavesBusy) { throw 'Espera a que termine lo que está haciendo ahora.' }
    $names = @{}
    $old = (Get-SavesConfig).Names
    if ($old) { $old.PSObject.Properties | ForEach-Object { $names[$_.Name] = $_.Value } }
    $names[$Key] = $Name
    Set-SavesSetting 'Names' $names
    $s = Read-SavesJson 'state.json'
    foreach ($g in $s.Games) { if ($g.Key -eq $Key) { $g.Name = $Name } }
    Write-SavesJson 'state.json' $s
    Update-Page
}

# --- Lista de juegos ---

function script:Open-SavesGame([string]$Key) { $script:SavesGame = $Key; $script:SavesAll = $false; Update-Page }

function script:New-SavesGameRow($Game, [bool]$Ignored) {
    $row = New-Ui @'
<Button Style="{StaticResource CardButton}">
  <Grid>
    <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
    <StackPanel Margin="0,0,12,0">
      <TextBlock x:Name="T" Style="{StaticResource Body}" TextTrimming="CharacterEllipsis"/>
      <TextBlock x:Name="D" Style="{StaticResource Caption}" TextWrapping="NoWrap" TextTrimming="CharacterEllipsis"/>
    </StackPanel>
    <TextBlock Grid.Column="1" Style="{StaticResource Icon}" Text="&#xE76C;" FontSize="11" Foreground="{StaticResource SubBrush}"/>
  </Grid>
</Button>
'@
    $row.FindName('T').Text = $Game.Name
    $row.FindName('D').Text = "$($Game.Label)  ·  " + $(if ($Ignored) { 'no se guarda' } elseif ($Game.Last) { "$(Format-SavesDate $Game.Last)$(if ($Game.Count -gt 1) { "  ·  $($Game.Count) versiones" })" } else { 'sin copias' })
    [Windows.Automation.AutomationProperties]::SetName($row, "$($Game.Name), $($Game.Label)")
    $row.Tag = $Game.Key
    $row.Add_Click({ param($s, $e) Invoke-Safe { Open-SavesGame $s.Tag } })
    $row
}

function script:Update-SavesList {
    $list = $script:SavesListPanel
    $list.Children.Clear()
    $c = Get-SavesConfig
    $state = Get-SavesState
    $f = $script:SavesFilter.Trim()
    $games = @($state.Games | Where-Object { $c.Off -notcontains $_.System -and (-not $f -or "$($_.Name) $($_.Label)".IndexOf($f, [StringComparison]::CurrentCultureIgnoreCase) -ge 0) } |
        Sort-Object @{ Expression = { if ($_.Last) { (ConvertTo-SavesDate $_.Last).ToString('yyyyMMddHHmm') } else { '' } }; Descending = $true }, Name)
    if (-not $games) { [void]$list.Children.Add((New-Hint $(if ($f) { 'Ningún juego coincide.' } else { 'Todavía no se ha encontrado ninguna partida.' }))); return }
    $max = if ($f -or $script:SavesAll) { $games.Count } else { 8 }
    foreach ($g in ($games | Select-Object -First $max)) { [void]$list.Children.Add((New-SavesGameRow $g ($c.Ignored -contains $g.Key))) }
    if ($games.Count -gt $max) { [void]$list.Children.Add((New-SavesButton "Ver los $($games.Count) juegos" { $script:SavesAll = $true; Update-Page } $null)) }
}

$cfg   = Get-SavesConfig
$state = Get-SavesState

if ($script:SavesGame) {
    $game = $state.Games | Where-Object { $_.Key -eq $script:SavesGame } | Select-Object -First 1
    if ($game) {
        $script:ToolSubPage = @{ Title = $game.Name; Back = { $script:SavesGame = $null; $script:SavesAll = $false } }
        New-SavesGamePage $game
        return
    }
    $script:SavesGame = $null
}

$panel = New-Ui '<StackPanel/>'

# 1. Juegos
$total = ($state.Games | Measure-Object Bytes -Sum).Sum
$detail = if ($state.LastScan) { "Pulsa un juego para ver su historial y volver a una versión. Último repaso: $((Format-SavesDate $state.LastScan).ToLower())  ·  $(Format-SavesSize $total) en total." } else { 'El primer repaso tarda unos segundos.' }
[void]$panel.Children.Add((New-SectionHeader 'Juegos' $detail))
Add-SavesStatus $panel
$bar = New-Ui @'
<Grid Margin="0,0,0,8">
  <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
  <TextBox x:Name="Filter" Style="{StaticResource Input}" Tag="Buscar juego o consola" AutomationProperties.Name="Buscar juego"/>
  <Button x:Name="Scan" Grid.Column="1" Style="{StaticResource AccentButton}" Content="Guardar todo ahora" Margin="8,0,0,0"/>
</Grid>
'@
$bar.FindName('Scan').Add_Click({ param($s, $e) Invoke-Safe { Request-Saves @{ Action = 'scan' } } })
$bar.FindName('Filter').Text = $script:SavesFilter
$bar.FindName('Filter').Add_TextChanged({ param($s, $e) Invoke-Safe { $script:SavesFilter = $s.Text; Update-SavesList } })
[void]$panel.Children.Add($bar)
$script:SavesListPanel = New-Ui '<StackPanel/>'
[void]$panel.Children.Add($script:SavesListPanel)
Update-SavesList

# 2. Sistemas
[void]$panel.Children.Add((New-SectionHeader 'Sistemas' 'Lo que se ha encontrado en este PC. Quita los que no quieras guardar.'))
$count = @{}; foreach ($g in $state.Games) { $count[$g.System] = 1 + $count[$g.System] }
$toggle = { param($id, $on) Set-SavesListItem 'Off' $id (-not $on); if (-not (Get-SavesBusy)) { Start-SavesAction @{ Action = 'scan' } }; Update-Page }
foreach ($s in $state.Systems) {
    $n = [int]$count[$s.Id]
    $title = if ($s.Console) { "$($s.Console)  ·  $($s.Name)" } else { $s.Name }
    $row = New-ToggleRow $title "$(if ($n -eq 1) { '1 juego' } elseif ($n) { "$n juegos" } else { 'Sin partidas todavía' })  ·  $($s.Detail)" ($cfg.Off -notcontains $s.Id) $toggle $s.Id
    [void]$panel.Children.Add($row)
}
if ($state.Systems) {
    [void]$panel.Children.Add((New-ToggleRow 'Otros juegos de PC' "$([int]$count['pc']) $(if ($count['pc'] -eq 1) { 'juego' } else { 'juegos' })  ·  de otras tiendas o ya desinstalados, con partidas en Documentos o AppData" ($cfg.Off -notcontains 'pc') $toggle 'pc'))
}

# 3. Lo que no se encuentra solo
[void]$panel.Children.Add((New-SectionHeader 'Añadir' '¿Falta un emulador? Elige la carpeta donde esté. Para un juego que no salga, elige la carpeta de sus partidas.'))
foreach ($f in $cfg.EmuFolders) {
    [void]$panel.Children.Add((New-SavesItemRow (Split-Path $f -Leaf) "Emuladores en $f" ([string][char]0xE74D) 'Quitar' { param($p) Set-SavesListItem 'EmuFolders' $p $false; Update-Page } $f))
}
foreach ($g in $cfg.Custom) {
    [void]$panel.Children.Add((New-SavesItemRow $g.Name $g.Path ([string][char]0xE74D) 'Quitar' {
        param($n) Set-SavesSetting 'Custom' @((Get-SavesConfig).Custom | Where-Object { $_.Name -ne $n }); Update-Page
    } $g.Name))
}
$add = New-Ui '<StackPanel Orientation="Horizontal" Margin="0,0,0,8"/>'
[void]$add.Children.Add((New-SavesButton 'Carpeta de emuladores...' {
    $p = Select-SavesFolder 'Carpeta donde tienes el emulador (o varios)'
    if ($p) { Set-SavesListItem 'EmuFolders' $p $true; Request-Saves @{ Action = 'scan' } }
} $null))
[void]$add.Children.Add((New-SavesButton 'Partidas de un juego...' {
    $p = Select-SavesFolder 'Carpeta con las partidas del juego'
    if (-not $p) { return }
    if ($p -match '^[A-Za-z]:\\?$') { throw 'Elige la carpeta de las partidas, no un disco entero.' }
    $taken = @((Get-SavesState).Games | ForEach-Object { $_.Key }) + @((Get-SavesConfig).Custom | ForEach-Object { $_.Name })
    $name = Split-Path $p -Leaf
    for ($i = 2; $taken -contains $name; $i++) { $name = "$(Split-Path $p -Leaf) ($i)" }
    Set-SavesSetting 'Custom' (@((Get-SavesConfig).Custom) + @{ Name = $name; Path = $p })
    Request-Saves @{ Action = 'scan' }
} $null))
[void]$panel.Children.Add($add)

# 4. Dónde y cuánto
[void]$panel.Children.Add((New-SectionHeader 'Copias' 'Mejor en un disco distinto al de los juegos, o en una carpeta sincronizada con tu nube.'))
[void]$panel.Children.Add((New-SavesItemRow 'Carpeta de las copias' $cfg.Folder ([string][char]0xE8B7) 'Cambiar carpeta' {
    $p = Select-SavesFolder 'Carpeta para las copias de las partidas (se lleva allí el historial que ya hay)' (Get-SavesConfig).Folder
    if ($p) { Request-Saves @{ Action = 'folder'; Folder = $p } }
} $null))
[void]$panel.Children.Add((New-SectionHeader 'Versiones de cada juego' 'Las más antiguas se borran solas, menos las protegidas.'))
foreach ($n in 20, 50, 100, 200) {
    [void]$panel.Children.Add((New-ChoiceRow "Al menos $n" '' ($cfg.Versions -eq $n) { param($v) Set-SavesSetting 'Versions' $v; Update-Page } $n -Compact))
}
[void]$panel.Children.Add((New-SectionHeader 'Mientras juegas' 'Cada cuánto se guarda, como mucho, una versión nueva del mismo juego.'))
foreach ($n in 10, 30, 60) {
    [void]$panel.Children.Add((New-ChoiceRow $(if ($n -eq 60) { 'Cada hora' } else { "Cada $n minutos" }) '' ($cfg.Interval -eq $n) { param($v) Set-SavesSetting 'Interval' $v; Update-Page } $n -Compact))
}
$panel
