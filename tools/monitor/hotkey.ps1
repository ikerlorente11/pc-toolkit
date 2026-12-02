# hotkey.ps1 - Atajo del Monitor: muestra u oculta la ventana. Lo ejecuta el gestor al pulsar el atajo y devuelve
# el texto del aviso. La ventana se entera sola (lee config.json); si no estaba en marcha, se lanza su tarea.

. (Join-Path $PSScriptRoot 'common.ps1')

$cfg = Get-MonitorConfig
$cfg.Visible = -not $cfg.Visible
Save-MonitorConfig $cfg
$tool = [pscustomobject]@{ task = 'PcToolkitMonitor'; process = 'monitor\\Monitor\.ps1' }
if ($cfg.Visible -and -not (Get-ToolProcess $tool)) { $t = Get-ToolTask $tool; if ($t) { [void]$t.Run($null) } }
if ($cfg.Visible) { "Monitor: $((Get-MonitorProfile $cfg).Name)" } else { 'Monitor oculto' }
