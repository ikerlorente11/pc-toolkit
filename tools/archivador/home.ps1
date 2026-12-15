# home.ps1 - Bloque de El Archivador en la portada del gestor: versión y cómo va (lo que la app escribe en
# status.json: «Al día», «Subiendo 3 · 12 MB/s», «2 conflictos»…), con un botón para abrir su ventana.

. (Join-Path $PSScriptRoot 'common.ps1')

# Lo que dice la app de sí misma (src-tauri\src\status.rs), si está en marcha
function script:Get-ArchivadorState {
    if (-not (Test-ArchivadorRunning)) { return $null }
    $file = Join-Path $env:LOCALAPPDATA 'com.ikerlorente11.archivador\status.json'
    try { Get-Content $file -Raw -Encoding UTF8 -ErrorAction Stop | ConvertFrom-Json } catch { $null }
}

$script:HomeSignatures['archivador'] = { $st = Get-ArchivadorState; "$(Get-ArchivadorVersion)|$(Test-ArchivadorRunning)|$($st.state)|$($st.text)" }

$version = Get-ArchivadorVersion
$row = New-Ui @'
<Grid Margin="36,8,0,0">
  <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
  <StackPanel VerticalAlignment="Center" Margin="0,0,8,0">
    <TextBlock x:Name="Name" FontSize="12.5" Foreground="{StaticResource TextBrush}" TextTrimming="CharacterEllipsis"/>
    <TextBlock x:Name="Info" Style="{StaticResource Caption}" TextWrapping="NoWrap" TextTrimming="CharacterEllipsis"/>
  </StackPanel>
  <Button x:Name="Open" Grid.Column="1" Style="{StaticResource SubtleButton}" Padding="8,4" VerticalAlignment="Center"
          AutomationProperties.Name="Abrir El Archivador" ToolTip="La nube, las transferencias y las carpetas sincronizadas">
    <StackPanel Orientation="Horizontal">
      <TextBlock Style="{StaticResource Icon}" Text="&#xE8A7;" FontSize="12"/>
      <TextBlock Text="Abrir" FontSize="12" Margin="6,0,0,0" VerticalAlignment="Center"/>
    </StackPanel>
  </Button>
</Grid>
'@
if ($version) {
    $row.FindName('Name').Text = "El Archivador $version"
    $state = Get-ArchivadorState
    $row.FindName('Info').Text = if (-not (Test-ArchivadorRunning)) { 'Parado: las carpetas no se sincronizan en este PC' }
        elseif ($state.text) { $state.text } else { 'En la bandeja' }
    if ($state.state -in 'error', 'confirm') { $row.FindName('Info').Foreground = $app.Resources['WarnBrush'] }
} else {
    $row.FindName('Name').Text = 'El Archivador no está instalado'
    $row.FindName('Name').Foreground = $app.Resources['WarnBrush']
    $row.FindName('Info').Text = 'Reinstala la herramienta para instalarlo'
    $row.FindName('Open').Visibility = 'Collapsed'
}
$row.FindName('Open').Add_Click({
    param($s, $e)
    $e.Handled = $true   # que no abra la página de la herramienta
    Invoke-Safe { Start-Archivador }
})
$row
