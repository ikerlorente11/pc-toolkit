# home.ps1 - Bloque de Filee en la portada del gestor: si está en la bandeja y botones Convertir y Abrir.
# Los botones llevan algo menos de relleno que los demás para que los dos quepan en una línea en la cuadrícula.

. (Join-Path $PSScriptRoot 'common.ps1')

$script:HomeSignatures['filee'] = { "$([bool](Get-FileeExe))|$(Test-ProcessRunning Filee -ThisSession)" }

$installed = [bool](Get-FileeExe)
$row = New-Ui @'
<Grid Margin="36,8,0,0">
  <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
  <StackPanel VerticalAlignment="Center" Margin="0,0,8,0">
    <TextBlock x:Name="Name" FontSize="12.5" Foreground="{StaticResource TextBrush}" TextTrimming="CharacterEllipsis"/>
    <TextBlock x:Name="Info" Style="{StaticResource Caption}" TextWrapping="NoWrap" TextTrimming="CharacterEllipsis"/>
  </StackPanel>
  <Button x:Name="Convert" Grid.Column="1" Style="{StaticResource SubtleButton}" Padding="6,4" VerticalAlignment="Center"
          AutomationProperties.Name="Convertir archivos con Filee" ToolTip="Elegir archivos y convertirlos">
    <StackPanel Orientation="Horizontal">
      <TextBlock Style="{StaticResource Icon}" Text="&#xE8AB;" FontSize="12"/>
      <TextBlock Text="Convertir" FontSize="12" Margin="6,0,0,0" VerticalAlignment="Center"/>
    </StackPanel>
  </Button>
  <Button x:Name="Open" Grid.Column="2" Style="{StaticResource SubtleButton}" Padding="6,4" Margin="6,0,0,0" VerticalAlignment="Center"
          AutomationProperties.Name="Abrir Filee" ToolTip="Abrir Filee">
    <StackPanel Orientation="Horizontal">
      <TextBlock Style="{StaticResource Icon}" Text="&#xE8A7;" FontSize="12"/>
      <TextBlock Text="Abrir" FontSize="12" Margin="6,0,0,0" VerticalAlignment="Center"/>
    </StackPanel>
  </Button>
</Grid>
'@
if (-not $installed) {
    $row.FindName('Name').Text = 'Filee no está instalado'
    $row.FindName('Name').Foreground = $app.Resources['WarnBrush']
    $row.FindName('Info').Text = 'Reinstala la herramienta para instalarlo'
    $row.FindName('Convert').Visibility = 'Collapsed'
    $row.FindName('Open').Visibility = 'Collapsed'
} elseif (Test-FileeRunning) {
    $row.FindName('Name').Text = 'Ctrl + arrastrar para convertir'
    $row.FindName('Info').Text = 'O clic derecho › Convertir con Filee'
} else {
    $row.FindName('Name').Text = 'Filee no está en marcha'
    $row.FindName('Name').Foreground = $app.Resources['WarnBrush']
    $row.FindName('Info').Text = 'Sin el círculo al arrastrar; el clic derecho sí funciona'
}
$row.FindName('Convert').Add_Click({
    param($s, $e)
    $e.Handled = $true   # que no abra la página de la herramienta
    Invoke-Safe { Invoke-FileePick }
})
$row.FindName('Open').Add_Click({
    param($s, $e)
    $e.Handled = $true
    Invoke-Safe { Start-Filee }
})
$row
