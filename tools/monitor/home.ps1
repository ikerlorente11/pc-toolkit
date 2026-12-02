# home.ps1 - Bloque del Monitor en la portada del gestor: un botón por perfil (el que se ve, resaltado; pulsar
# el que se ve lo oculta) para cambiar de perfil sin abrir sus ajustes.

. (Join-Path $PSScriptRoot 'common.ps1')

$script:HomeSignatures['monitor'] = { "$([IO.File]::GetLastWriteTimeUtc($script:MonitorConfigFile).Ticks)" }

function script:Switch-MonitorHome([string]$Id) {
    $c = Get-MonitorConfig
    $c.Visible = -not ($c.Visible -and $c.Active -eq $Id)
    $c.Active = $Id
    Save-MonitorConfig $c
    $t = $tools | Where-Object id -eq 'monitor'
    if ($c.Visible -and (Get-ToolState $t) -eq 'Enabled' -and -not (Get-ToolProcess $t)) { [void](Get-ToolTask $t).Run($null) }
    Show-Home
}

$cfg = Get-MonitorConfig
$wrap = New-Ui '<WrapPanel Margin="36,8,0,0"/>'
foreach ($p in $cfg.Profiles) {
    $on = $cfg.Visible -and $p.Id -eq $cfg.Active
    $b = New-Ui $(if ($on) { '<Button Style="{StaticResource AccentButton}" Padding="10,4" Margin="0,0,6,4" FontSize="12"/>' }
                  else { '<Button Style="{StaticResource SubtleButton}" Padding="10,4" Margin="0,0,6,4" FontSize="12"/>' })
    $b.Content = $p.Name
    $b.Tag = $p.Id
    $b.ToolTip = if ($on) { 'Ocultar' } else { "Mostrar $($p.Name)" + $(if ($p.Hotkey) { " ($(Format-MonitorHotkey $p.Hotkey))" }) }
    $b.Add_Click({
        param($s, $e)
        $e.Handled = $true   # que no abra la página de la herramienta
        Invoke-Safe { Switch-MonitorHome $s.Tag }
    })
    [void]$wrap.Children.Add($b)
}
$wrap
