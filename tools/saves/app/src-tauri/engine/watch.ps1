# watch.ps1 - Vigilante de Partidas. Lo tiene en marcha la app y se cierra con ella (al acabar lo que esté
# haciendo). Repaso completo al arrancar, cada 3 horas, al cerrar un
# juego de Steam y al aparecer algo nuevo en un emulador. Entre medias, copia cada juego cuando cambian sus partidas:
# al llevar 30 s quietas (que el juego haya terminado de escribir) y, como mucho, una versión cada config.Interval
# minutos. Lo que quede pendiente se copia al cumplirse, o en el repaso del próximo arranque.

param([int]$Parent)

. (Join-Path $PSScriptRoot 'engine.ps1')

$parentProcess = if ($Parent) { try { [Diagnostics.Process]::GetProcessById($Parent) } catch { exit } }

$mutex = New-Object Threading.Mutex($false, "$script:SavesScope.Watch")
try { if (-not $mutex.WaitOne(0)) { exit } } catch [Threading.AbandonedMutexException] {}

$Quiet    = 30     # segundos sin cambios antes de copiar
$ScanGap  = 10     # minutos entre repasos completos pedidos por un cambio
$watcher  = New-Object Partidas.Watcher
$pending  = @{}    # clave -> último cambio (UTC)
$lastRun  = @{}    # clave -> última copia (UTC)
$stamp    = $null
$lastScan = [datetime]::MinValue
$steamApp = 0
$retryAt  = [datetime]::MinValue

function Update-Watch {
    $state = Get-SavesState
    $c = Get-SavesConfig
    $dirs = @(); $keys = @()
    foreach ($g in $state.Games) {
        if ($c.Ignored -contains $g.Key -or $c.Off -contains $g.System) { continue }
        foreach ($d in $g.Dirs) { if ($d) { $dirs += $d; $keys += $g.Key } }
    }
    $roots = @($state.Systems | Where-Object { $c.Off -notcontains $_.Id } | ForEach-Object { $_.Watch } | Where-Object { $_ })
    $watcher.Set([string[]]$dirs, [string[]]$keys, [string[]]$roots)
}

Write-SavesLog 'Vigilante iniciado'
while (-not $parentProcess -or -not $parentProcess.HasExited) {
    try {
        $now = [datetime]::UtcNow
        # Otro proceso (o este) ha cambiado los juegos o la configuración
        $s = "$([IO.File]::GetLastWriteTimeUtc((Join-Path $script:SavesData 'state.json')).Ticks)|$([IO.File]::GetLastWriteTimeUtc((Join-Path $script:SavesData 'config.json')).Ticks)"
        if ($s -ne $stamp) { Update-Watch; $stamp = $s }

        foreach ($p in $watcher.Take().GetEnumerator()) { $pending[$p.Key] = $p.Value }
        $app = [int](Get-RegValue 'HKCU:\Software\Valve\Steam' 'RunningAppID')
        if ($steamApp -and -not $app) { $pending['*'] = $now }   # puede ser un juego nuevo, con partidas aún sin conocer
        $steamApp = $app

        if ($now -ge $retryAt) {
            $newGame = $pending.ContainsKey('*') -and ($now - $pending['*']).TotalSeconds -ge $Quiet -and ($now - $lastScan).TotalMinutes -ge $ScanGap
            if ($newGame -or ($now - $lastScan).TotalHours -ge 3) {
                $lastScan = $now
                $pending.Remove('*')
                Invoke-SavesScan
                Set-SavesError ''
            }
            $gap = (Get-SavesConfig).Interval
            $due = @($pending.Keys | Where-Object {
                $_ -ne '*' -and ($now - $pending[$_]).TotalSeconds -ge $Quiet -and (-not $lastRun[$_] -or ($now - $lastRun[$_]).TotalMinutes -ge $gap)
            })
            if ($due) {
                Invoke-SavesBackup $due
                foreach ($k in $due) { $pending.Remove($k); $lastRun[$k] = $now }
            }
        }
    } catch {
        Set-SavesError $_.Exception.Message
        $retryAt = [datetime]::UtcNow.AddMinutes(5)   # p. ej., el disco de las copias desconectado
    }
    Start-Sleep -Seconds 5
}
