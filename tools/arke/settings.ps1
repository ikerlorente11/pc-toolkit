# settings.ps1 - Página de ajustes de Arke dentro del gestor (la construye core\FileManagers.ps1).

. (Join-Path $PSScriptRoot 'common.ps1')

$notes = @(
    'Se actualiza solo (desde GitHub, sin pasar por PC Toolkit). Sus ajustes están en Arke › Settings.',
    'Activado, Arke se queda en segundo plano para abrir al momento; se puede quitar en Ajustes › Aplicaciones de arranque.',
    'Al desactivarlo (o al activar otro explorador) Arke se cierra, ventanas incluidas: si siguiera abierto, volvería a quedarse con las carpetas.',
    'Los programas que se ejecutan como administrador (p. ej. «Abrir ubicación del archivo» del Administrador de tareas) siguen abriendo el Explorador: para eso Arke pide permisos de administrador desde su propio ajuste «Open folders in Arke».',
    'El icono del Explorador de la barra de tareas sigue abriendo el Explorador: si quieres, desánclalo y ancla Arke.'
)
New-FileManagerSettings @{ Id = 'arke'; Name = 'Arke'; Version = Get-ArkeVersion; Open = { Start-Arke }; Notes = $notes }
