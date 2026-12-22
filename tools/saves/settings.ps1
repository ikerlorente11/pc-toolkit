# settings.ps1 - Configuración de Partidas en el gestor: los sistemas (tiendas y emuladores) que se guardan, dónde van
# las copias y cuántas. Los juegos, su historial y sus ramas se ven en la app Partidas (app\).
# Lo que tarda lo hace Action.ps1 en otro proceso; la página se repinta sola al terminar.

. (Join-Path $PSScriptRoot 'common.ps1')

$script:PageSignature = { Get-SavesSignature }

function script:Request-Saves([hashtable]$Request) {
    if (Get-SavesBusy) { throw 'Espera a que termine lo que está haciendo ahora.' }
    Start-SavesAction $Request
    Update-Page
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

$cfg   = Get-SavesConfig
$state = Get-SavesState

$panel = New-Ui '<StackPanel/>'

# 1. La app
$total = ($state.Games | Measure-Object Bytes -Sum).Sum
$detail = if ($state.LastScan) { "Tus juegos, su historial, sus ramas y volver a cualquier punto. Último repaso: $((Format-SavesDate $state.LastScan).ToLower())  ·  $(@($state.Games | Where-Object Count).Count) juegos, $(Format-SavesSize $total)." } else { 'El primer repaso tarda unos segundos.' }
[void]$panel.Children.Add((New-SectionHeader 'Partidas' $detail))
Add-SavesStatus $panel
$open = New-Ui '<StackPanel Orientation="Horizontal" Margin="0,0,0,8"/>'
if (Get-PartidasExe) { [void]$open.Children.Add((New-SavesButton 'Abrir Partidas' { Start-Partidas } $null 'AccentButton')) }
[void]$open.Children.Add((New-SavesButton 'Guardar todo ahora' { Request-Saves @{ Action = 'scan' } } $null))
[void]$panel.Children.Add($open)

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
[void]$panel.Children.Add((New-SectionHeader 'Versiones de cada juego' 'Las más antiguas se borran solas. Las que tienen nombre, etiqueta o nota se quedan.'))
foreach ($n in 20, 50, 100, 200) {
    [void]$panel.Children.Add((New-ChoiceRow "Al menos $n" '' ($cfg.Versions -eq $n) { param($v) Set-SavesSetting 'Versions' $v; Update-Page } $n -Compact))
}
[void]$panel.Children.Add((New-SectionHeader 'Mientras juegas' 'Cada cuánto se guarda, como mucho, una versión nueva del mismo juego.'))
foreach ($n in 10, 30, 60) {
    [void]$panel.Children.Add((New-ChoiceRow $(if ($n -eq 60) { 'Cada hora' } else { "Cada $n minutos" }) '' ($cfg.Interval -eq $n) { param($v) Set-SavesSetting 'Interval' $v; Update-Page } $n -Compact))
}
$panel
