# home.ps1 - Bloque de Partidas en la portada del gestor: versión y cuántos juegos guarda, con un botón para abrirla.

. (Join-Path $PSScriptRoot 'common.ps1')

$script:PartidasState = Join-Path $env:LOCALAPPDATA 'com.ikerlorente11.partidas\data\state.json'
$script:HomeSignatures['saves'] = { "$(Get-PartidasVersion)|$(Test-PartidasRunning)|$([IO.File]::GetLastWriteTimeUtc($script:PartidasState).Ticks)" }

$version = Get-PartidasVersion
$row = New-Ui @'
<Grid Margin="36,8,0,0">
  <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
  <StackPanel VerticalAlignment="Center" Margin="0,0,8,0">
    <TextBlock x:Name="Name" FontSize="12.5" Foreground="{StaticResource TextBrush}" TextTrimming="CharacterEllipsis"/>
    <TextBlock x:Name="Info" Style="{StaticResource Caption}" TextWrapping="NoWrap" TextTrimming="CharacterEllipsis"/>
  </StackPanel>
  <Button x:Name="Open" Grid.Column="1" Style="{StaticResource SubtleButton}" Padding="8,4" VerticalAlignment="Center"
          AutomationProperties.Name="Abrir Partidas" ToolTip="Tus juegos, su historial y sus ajustes">
    <StackPanel Orientation="Horizontal">
      <TextBlock Style="{StaticResource Icon}" Text="&#xE8A7;" FontSize="12"/>
      <TextBlock Text="Abrir" FontSize="12" Margin="6,0,0,0" VerticalAlignment="Center"/>
    </StackPanel>
  </Button>
</Grid>
'@
if ($version) {
    $row.FindName('Name').Text = "Partidas $version"
    $games = try { @((Get-Content -LiteralPath $script:PartidasState -Raw -Encoding UTF8 -ErrorAction Stop | ConvertFrom-Json).Games | Where-Object { $_.Count }).Count } catch { 0 }
    $row.FindName('Info').Text = if (-not (Test-PartidasRunning)) { 'Cerrada: no se guardan las partidas' }
        elseif ($games) { "$games $(if ($games -eq 1) { 'juego guardado' } else { 'juegos guardados' })" } else { 'En la bandeja' }
} else {
    $row.FindName('Name').Text = 'Partidas no está instalada'
    $row.FindName('Name').Foreground = $app.Resources['WarnBrush']
    $row.FindName('Info').Text = 'Reinstala la herramienta para instalarla'
    $row.FindName('Open').Visibility = 'Collapsed'
}
$row.FindName('Open').Add_Click({
    param($s, $e)
    $e.Handled = $true   # que no abra la página de la herramienta
    Invoke-Safe { Start-Partidas }
})
$row
