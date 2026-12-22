# home.ps1 - Bloque de Partidas en la portada del gestor: cuántos juegos hay guardados y la última copia.

. (Join-Path $PSScriptRoot 'common.ps1')

$script:HomeSignatures['saves'] = { "$(Get-SavesSignature)|$([datetime]::Now.ToString('yyyyMMddHH'))" }

$games = @((Get-SavesState).Games | Where-Object { $_.Count })
$busy  = Get-SavesBusy
$last  = $games | Sort-Object { ConvertTo-SavesDate $_.Last } -Descending | Select-Object -First 1
$row = New-Ui @'
<StackPanel Margin="36,8,0,0">
  <TextBlock x:Name="Name" FontSize="12.5" Foreground="{StaticResource TextBrush}" TextTrimming="CharacterEllipsis"/>
  <TextBlock x:Name="Info" Style="{StaticResource Caption}" TextWrapping="NoWrap" TextTrimming="CharacterEllipsis"/>
</StackPanel>
'@
$row.FindName('Name').Text = if ($games.Count -eq 1) { '1 juego guardado' } elseif ($games) { "$($games.Count) juegos guardados" } else { 'Aún no hay partidas guardadas' }
$row.FindName('Info').Text = if ($busy) { $busy } elseif (Get-SavesError) { 'La última copia ha fallado: ábrela para ver por qué' }
                             elseif ($last) { "$($last.Name)  ·  $(Format-SavesDate $last.Last)" } else { 'El primer repaso tarda unos segundos' }
if (-not $busy -and (Get-SavesError)) { $row.FindName('Info').Foreground = $app.Resources['WarnBrush'] }
$row
