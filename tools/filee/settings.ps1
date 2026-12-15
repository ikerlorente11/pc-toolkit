# settings.ps1 - Página de ajustes de Filee dentro del gestor: convertir, estado y cómo se usa.

. (Join-Path $PSScriptRoot 'common.ps1')

$exe   = Get-FileeExe
$panel = New-Ui '<StackPanel/>'
$script:PageSignature = { "$(Test-FileeRunning)|$(Test-FileeStartup)|$(Test-FileeMenu)|$([bool](Get-FileeExe))" }

$buttons = New-Ui @'
<StackPanel Orientation="Horizontal" Margin="0,4,0,0">
  <Button x:Name="Convert" Style="{StaticResource AccentButton}" AutomationProperties.Name="Convertir archivos">
    <StackPanel Orientation="Horizontal">
      <TextBlock Style="{StaticResource Icon}" Text="&#xE8AB;" FontSize="13" Foreground="{StaticResource OnAccentBrush}"/>
      <TextBlock Text="Convertir archivos..." Margin="8,0,0,0" VerticalAlignment="Center"/>
    </StackPanel>
  </Button>
  <Button x:Name="Open" Style="{StaticResource SubtleButton}" Content="Abrir Filee" Margin="6,0,0,0"/>
</StackPanel>
'@
$buttons.FindName('Convert').Add_Click({ Invoke-Safe { Invoke-FileePick } })
$buttons.FindName('Open').Add_Click({ Invoke-Safe { Start-Filee } })
$buttons.IsEnabled = [bool]$exe
[void]$panel.Children.Add($buttons)

[void]$panel.Children.Add((New-SectionHeader 'Filee' 'Con la herramienta activada, Filee se queda en la bandeja al iniciar sesión: lo necesita para el círculo de formatos al arrastrar y para las carpetas vigiladas.'))
$card = New-Ui @'
<Border Style="{StaticResource Card}">
  <Grid>
    <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
    <StackPanel VerticalAlignment="Center" Margin="0,0,12,0">
      <TextBlock x:Name="T" Style="{StaticResource Body}"/>
      <TextBlock x:Name="D" Style="{StaticResource Caption}" TextWrapping="Wrap"/>
    </StackPanel>
    <Button x:Name="Start" Grid.Column="1" Style="{StaticResource SubtleButton}" Content="Iniciar" VerticalAlignment="Center" Visibility="Collapsed"/>
  </Grid>
</Border>
'@
if ($exe) {
    $card.FindName('T').Text = "Filee $(Get-FileeVersion)"
    if (Test-FileeRunning) {
        $card.FindName('D').Text = 'En la bandeja · Ctrl + arrastrar archivos para convertirlos'
    } else {
        $card.FindName('D').Text = 'No está en marcha: el círculo al arrastrar y las carpetas vigiladas no funcionan.'
        $card.FindName('D').Foreground = $app.Resources['WarnBrush']
        $start = $card.FindName('Start')
        $start.Visibility = 'Visible'
        $start.Add_Click({ Invoke-Safe { Start-Filee -Background; Update-Page } })
    }
} else {
    $card.FindName('T').Text = 'Filee no está instalado'
    $card.FindName('D').Text = 'Desinstala y vuelve a instalar esta herramienta para instalarlo.'
    $card.FindName('D').Foreground = $app.Resources['WarnBrush']
}
[void]$panel.Children.Add($card)

[void]$panel.Children.Add((New-SectionHeader 'Cómo se usa'))
$menu = if (Test-FileeMenu) { 'Clic derecho en archivos › Convertir con Filee (en Windows 11, dentro de «Mostrar más opciones»; para tenerlo en el menú principal, Filee › Ajustes › General, que pide administrador una vez). También en Enviar a.' }
        else { 'El menú contextual (clic derecho › Convertir con Filee) está apagado: se enciende en Filee › Ajustes › General.' }
foreach ($n in @(
    'Mantén Ctrl mientras arrastras archivos en el Explorador y suéltalos en un formato del círculo que sale junto al ratón. Lo convertido se guarda junto al original.',
    $menu,
    'Carpetas vigiladas: Filee convierte solo lo que entra en ellas (en Filee › Carpetas vigiladas).',
    'Terminal: filee convert foto.heic --to jpg (filee help para ver todo).',
    'Vídeo, audio, documentos de Office antiguos y libros electrónicos necesitan motores (FFmpeg, LibreOffice, calibre...): Filee los descarga cuando hacen falta, o en Filee › Ajustes › Motores.',
    'Se actualiza solo (desde GitHub, sin pasar por PC Toolkit). Todo se convierte en el PC: no sube nada a Internet.'
)) {
    $h = New-Hint $n
    $h.TextWrapping = 'Wrap'
    [void]$panel.Children.Add($h)
}

$panel
