# home.ps1 - Bloque del Monitor en la portada del gestor: una fila con el perfil que se ve; al pulsarla se
# despliega la lista de perfiles (y «Ocultar») para cambiar sin abrir sus ajustes. Mide siempre lo mismo, haya
# los perfiles que haya.

. (Join-Path $PSScriptRoot 'common.ps1')

$script:HomeSignatures['monitor'] = { "$([IO.File]::GetLastWriteTimeUtc($script:MonitorConfigFile).Ticks)" }

function script:Switch-MonitorHome([string]$Id, [bool]$Show) {
    $c = Get-MonitorConfig
    $c.Visible = $Show
    $c.Active = $Id
    Save-MonitorConfig $c
    $t = $tools | Where-Object id -eq 'monitor'
    if ($c.Visible -and (Get-ToolState $t) -eq 'Enabled' -and -not (Get-ToolProcess $t)) { [void](Get-ToolTask $t).Run($null) }
    Show-Home
}

$cfg = Get-MonitorConfig
$active = Get-MonitorProfile $cfg
$root = New-Ui @'
<Grid Margin="28,8,0,0">
  <Button x:Name="Pick" Style="{StaticResource SubtleButton}" HorizontalContentAlignment="Stretch" Padding="8,5"
          AutomationProperties.Name="Elegir perfil del Monitor">
    <Grid>
      <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
      <StackPanel VerticalAlignment="Center">
        <TextBlock x:Name="Name" FontSize="12.5" Foreground="{StaticResource TextBrush}" TextTrimming="CharacterEllipsis"/>
        <TextBlock x:Name="Info" Style="{StaticResource Caption}" TextWrapping="NoWrap" TextTrimming="CharacterEllipsis"/>
      </StackPanel>
      <TextBlock Grid.Column="1" Style="{StaticResource Icon}" Text="&#xE70D;" FontSize="10" Margin="10,0,2,0" Foreground="{StaticResource SubBrush}"/>
    </Grid>
  </Button>
  <Popup x:Name="Menu" PlacementTarget="{Binding ElementName=Pick}" Placement="Bottom" StaysOpen="False"
         AllowsTransparency="True" PopupAnimation="Fade" VerticalOffset="4">
    <Border Background="{StaticResource OsdBrush}" BorderBrush="{StaticResource StrokeBrush}" BorderThickness="1" CornerRadius="8" Padding="4">
      <ScrollViewer MaxHeight="260" VerticalScrollBarVisibility="Auto">
        <StackPanel x:Name="List"/>
      </ScrollViewer>
    </Border>
  </Popup>
</Grid>
'@
$root.FindName('Name').Text = if ($cfg.Visible) { $active.Name } else { 'Oculta' }
$root.FindName('Info').Text = if ($cfg.Visible) { "Se ve  ·  $(@($cfg.Profiles).Count) perfiles" } else { "Último perfil: $($active.Name)" }
foreach ($p in $cfg.Profiles) {
    $detail = if ($p.Hotkey) { Format-MonitorHotkey $p.Hotkey }
    [void]$root.FindName('List').Children.Add((New-ChoiceRow $p.Name $detail ($cfg.Visible -and $p.Id -eq $cfg.Active) {
        param($id) Switch-MonitorHome $id $true } $p.Id -Compact))
}
[void]$root.FindName('List').Children.Add((New-ChoiceRow 'Ocultar la ventana' '' (-not $cfg.Visible) {
    param($id) Switch-MonitorHome $id $false } $cfg.Active -Compact))
$pick = $root.FindName('Pick')
$pick.Tag = $root.FindName('Menu')
$pick.Add_Click({
    param($s, $e)
    $s.Tag.Child.Width = [Math]::Max($s.ActualWidth, 240)   # el menú, como la fila (o más ancho en un mosaico estrecho)
    $s.Tag.IsOpen = -not $s.Tag.IsOpen
    $e.Handled = $true   # que no abra la página de la herramienta
})
$root
