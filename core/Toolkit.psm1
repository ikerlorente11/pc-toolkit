# Toolkit.psm1 - Funciones comunes de PC Toolkit (instalador global, gestor y herramientas)
#
# Cada herramienta vive en tools\<id>\ con:
#   tool.json      manifiesto (id, name, description, task, process opcional, log opcional, installNote
#                  opcional: aviso junto al boton Instalar si no es "para el usuario, sin admin"; exclusive
#                  opcional: grupo de herramientas de las que solo puede haber una activa, ver Disable-ExclusiveTools)
#   install.ps1    registra su tarea programada (obligatorio)
#   settings.ps1   pagina de ajustes dentro del gestor (opcional; ver manager\PcToolkit.ps1)
#   home.ps1       bloque dentro de su tarjeta en la portada del gestor (opcional)
#   disable.ps1    deja el sistema como estaba al desactivarla (opcional)
#   uninstall.ps1  limpieza extra al desinstalarla, antes de borrar su tarea y sus datos (opcional)
#   update.ps1     actualizaciones de la app que instala (opcional; con "updates": true en tool.json).
#                  Recibe -Action:
#                    info     -> @{ Installed = '0.5.0' o $null; InUse = <abierta: actualizar obligaria a
#                                cerrarla>; Elevated = <actualizar pide permisos de administrador> } (local, rapido)
#                    latest   -> ultima version publicada (consulta la red)
#                    update   -> la actualiza y devuelve la version instalada. Con -Auto nunca cierra la app
#                                abierta (lanza un error) y no pide permisos de administrador.
# Estado: sin tarea = no instalada; tarea deshabilitada = desactivada; si no, activa.

$ErrorActionPreference = 'Stop'

$Root    = Join-Path $env:LOCALAPPDATA 'PcToolkit'
$AppDir  = Split-Path $PSScriptRoot -Parent
$RepoRaw = 'https://raw.githubusercontent.com/ikerlorente11/pc-toolkit/main'
$RunKey  = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$AppsKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\PcToolkit'

function Get-ToolkitRoot { $Root }

function Get-ToolkitVersion { (Get-Content (Join-Path $AppDir 'VERSION') -Raw).Trim() }

function Get-ToolkitRemoteVersion {
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    (Invoke-RestMethod "$RepoRaw/VERSION" -UseBasicParsing).Trim()
}

# Lanza el instalador de GitHub en modo -Update, sin ventana (al terminar vuelve a abrir el gestor).
# -NoShow: el gestor vuelve solo a la bandeja, sin abrir el panel (actualizacion automatica). Solo se
# pasa si el install.ps1 descargado ya lo admite.
function Start-ToolkitUpdate([switch]$NoShow) {
    $log = Join-Path $Root 'update.log'
    $quiet = if ($NoShow) { '$true' } else { '$false' }
    $cmd = "[Net.ServicePointManager]::SecurityProtocol = 'Tls12'; " +
           "try { `$s = Invoke-RestMethod '$RepoRaw/install.ps1' -UseBasicParsing; `$a = @{ Update = `$true }; " +
           "if ($quiet -and `$s -match 'switch\]\`$NoShow') { `$a.NoShow = `$true }; " +
           "& ([scriptblock]::Create(`$s)) @a *> '$log' } " +
           "catch { `$_ | Out-File '$log' -Append }"
    Start-Process powershell.exe -WindowStyle Hidden -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-Command', $cmd
}

# --- Actualizaciones de las apps de las herramientas (update.ps1, ver arriba) ---

# "1.18.2+64", "v0.5.1" o "1.4.1.1032" -> [version] (o $null si no se entiende)
function ConvertTo-AppVersion([string]$Text) {
    if ($Text -match '(\d+(\.\d+){1,3})') { [version]$Matches[1] }
}

# $true si $Latest es mas nueva que $Installed (si falta alguna de las dos, $false)
function Test-NewerVersion([string]$Latest, [string]$Installed) {
    $l = ConvertTo-AppVersion $Latest
    $i = ConvertTo-AppVersion $Installed
    [bool]($l -and $i -and $l -gt $i)
}

function Get-ToolAppInfo($Tool)   { & (Join-Path $Tool.Dir 'update.ps1') -Action info }
function Get-ToolAppLatest($Tool) { [string](& (Join-Path $Tool.Dir 'update.ps1') -Action latest) }
function Update-ToolApp($Tool, [switch]$Auto) { [string](@(& (Join-Path $Tool.Dir 'update.ps1') -Action update -Auto:$Auto)[-1]) }

# Carga un tipo de C# compilandolo solo la primera vez: la DLL se guarda en %LOCALAPPDATA%\PcToolkit\cache con
# el hash del codigo en el nombre (si el codigo cambia, se compila otra). Compilar con Add-Type cuesta de 150 a
# 500 ms por archivo en cada arranque; cargar la DLL, unos pocos. Si algo falla, se compila como siempre.
function Import-ToolkitType {
    param(
        [Parameter(Mandatory)][string]$TypeName,
        [string]$Path,
        [string]$Source,
        [string[]]$ReferencedAssemblies = @()
    )
    if ($TypeName -as [type]) { return }
    if ($Path) { $Source = [IO.File]::ReadAllText($Path) }
    $refs = @($ReferencedAssemblies | Where-Object { $_ })
    try {
        $sha = [Security.Cryptography.SHA256]::Create()
        $bytes = [Text.Encoding]::UTF8.GetBytes("$Source|$($refs -join '|')|$($PSVersionTable.CLRVersion)")
        $hash = -join ($sha.ComputeHash($bytes)[0..7] | ForEach-Object { $_.ToString('x2') })
        # Con .NET y no con cmdlets (Test-Path, Add-Type -Path...): en un proceso recien abierto, el primer uso de
        # cada cmdlet cuesta mas que cargar la DLL
        $dir = Join-Path $Root 'cache'
        $base = $TypeName -replace '[^\w]', '-'
        $dll = Join-Path $dir "$base-$hash.dll"
        if (-not [IO.File]::Exists($dll)) {
            [void][IO.Directory]::CreateDirectory($dir)
            # Se compila con otro nombre y se renombra: otro proceso puede estar compilando el mismo a la vez
            $tmp = Join-Path $dir "$base-$hash-$PID.dll"
            $p = @{ TypeDefinition = $Source; OutputAssembly = $tmp; OutputType = 'Library' }
            if ($refs) { $p.ReferencedAssemblies = $refs }
            Add-Type @p
            try { [IO.File]::Move($tmp, $dll) } catch { try { [IO.File]::Delete($tmp) } catch {} }
            # Las de versiones anteriores del mismo tipo
            foreach ($old in [IO.Directory]::GetFiles($dir, "$base-*.dll")) {
                if ($old -ne $dll) { try { [IO.File]::Delete($old) } catch {} }
            }
        }
        # Desde memoria: el archivo no queda bloqueado (se puede desinstalar o limpiar la cache con procesos abiertos)
        [void][Reflection.Assembly]::Load([IO.File]::ReadAllBytes($dll))
        if (-not ($TypeName -as [type])) { throw "La DLL $dll no tiene el tipo $TypeName." }
    } catch {
        if ($TypeName -as [type]) { return }
        $p = @{ TypeDefinition = $Source }
        if ($refs) { $p.ReferencedAssemblies = $refs }
        Add-Type @p
    }
}

function Get-ToolDataDir([string]$Id) {
    $dir = Join-Path $Root "data\$Id"
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
    $dir
}

function Get-Tools {
    Get-ChildItem (Join-Path $AppDir 'tools') -Directory | ForEach-Object {
        $manifest = Join-Path $_.FullName 'tool.json'
        if (Test-Path $manifest) {
            $tool = Get-Content $manifest -Raw -Encoding UTF8 | ConvertFrom-Json
            $tool | Add-Member -NotePropertyMembers @{
                Dir          = $_.FullName
                HasSettings  = Test-Path (Join-Path $_.FullName 'settings.ps1')
                HasHome      = Test-Path (Join-Path $_.FullName 'home.ps1')
                HasUpdates   = [bool]$tool.updates -and (Test-Path (Join-Path $_.FullName 'update.ps1'))
            }
            $tool
        }
    }
}

function Get-CurrentUserId { [Security.Principal.WindowsIdentity]::GetCurrent().Name }

# Texto de progreso de una instalacion: en el gestor sale bajo la herramienta (tool-action.ps1 deja la
# ruta en PCTOOLKIT_STATUS); en el instalador global, en la consola
function Set-ToolStatus([string]$Text) {
    if ($env:PCTOOLKIT_STATUS) { Set-Content -Path $env:PCTOOLKIT_STATUS -Value $Text -Encoding UTF8 }
    else { Write-Host "  $Text" }
}

# Instala un programa de otro fabricante con winget. -Elevated: lo lanza como administrador, asi que
# Windows muestra el aviso de permisos (UAC) y el usuario decide; si lo rechaza, se cancela.
# -Upgrade: actualiza el que ya esta instalado ("winget upgrade"); si winget aun no tiene una version
# nueva, no hace nada (quien lo llama compara la version antes y despues).
function Install-WingetPackage([string]$Id, [string[]]$Arguments = @(), [switch]$Elevated, [switch]$Upgrade) {
    $winget = Get-Command winget.exe -ErrorAction SilentlyContinue
    if (-not $winget) { throw 'Falta winget (el Instalador de aplicacion de Microsoft Store). Instalalo y vuelve a intentarlo.' }
    $verb = if ($Upgrade) { 'upgrade' } else { 'install' }
    $argv = @($verb, '--id', $Id, '--exact', '--source', 'winget', '--silent', '--disable-interactivity',
              '--accept-package-agreements', '--accept-source-agreements') + $Arguments
    if ($Elevated) {
        try { $p = Start-Process $winget.Source -ArgumentList $argv -Verb RunAs -WindowStyle Hidden -Wait -PassThru }
        catch { throw 'Instalacion cancelada: no se concedieron permisos de administrador.' }
    } else {
        $p = Start-Process $winget.Source -ArgumentList $argv -WindowStyle Hidden -Wait -PassThru
    }
    # 0x8A150061: ya estaba instalado; 0x8A15002B: no hay nada que actualizar
    if ($p.ExitCode -notin 0, -1978335135, -1978335189) {
        throw ('winget no pudo instalar {0} (codigo 0x{1:X8}).' -f $Id, $p.ExitCode)
    }
}

# Accion de tarea programada que ejecuta un script de PowerShell sin mostrar ventana
function New-HiddenTaskAction([string]$Script) {
    $vbs = Join-Path $PSScriptRoot 'run-hidden.vbs'
    New-ScheduledTaskAction -Execute 'wscript.exe' -Argument "`"$vbs`" `"$Script`""
}

# Tarea de la herramienta por COM del Programador de tareas (o $null si no existe): mucho mas rapido que
# Get-ScheduledTask, que ademas tiene que cargar su modulo (casi un segundo la primera vez)
function Get-TaskFolder {
    if (-not $script:taskFolder) {
        $scheduler = New-Object -ComObject Schedule.Service
        $scheduler.Connect()
        $script:taskFolder = $scheduler.GetFolder('\')
    }
    $script:taskFolder
}

function Get-ToolTask($Tool) {
    for ($try = 0; $try -lt 2; $try++) {
        try { return (Get-TaskFolder).GetTask($Tool.task) }
        catch {
            if ($_.Exception.HResult -eq -2147024894) { return $null }   # 0x80070002: no existe
            $script:taskFolder = $null   # conexion perdida (p. ej., se reinicio el servicio): se reconecta
        }
    }
    $null
}

function Get-ToolState($Tool) {
    $task = Get-ToolTask $Tool
    if (-not $task) { 'NotInstalled' } elseif ($task.Enabled) { 'Enabled' } else { 'Disabled' }
}

# Estado de varias herramientas (id -> estado) con una sola consulta: mas rapido que Get-ToolState con cada una,
# sobre todo con las no instaladas (cada una es una excepcion)
function Get-ToolStates($Tools) {
    $enabled = @{}   # tarea -> activada (las claves no distinguen mayusculas, como los nombres de tarea)
    for ($try = 0; $try -lt 2; $try++) {
        try { foreach ($t in (Get-TaskFolder).GetTasks(1)) { $enabled[$t.Name] = [bool]$t.Enabled }; break }   # 1: tambien las ocultas
        catch { $enabled = @{}; $script:taskFolder = $null }
    }
    $states = @{}
    foreach ($t in $Tools) {
        $states[$t.id] = if (-not $enabled.ContainsKey($t.task)) { 'NotInstalled' } elseif ($enabled[$t.task]) { 'Enabled' } else { 'Disabled' }
    }
    $states
}

# Si hay algun proceso con ese nombre (sin .exe); con -ThisSession, en la sesion de este proceso. La lista de
# procesos se toma como mucho una vez por segundo: las firmas del gestor preguntan por varios programas seguidos
# y cada vuelta a todos los procesos del sistema cuesta ~7 ms en C# (recorrerlos en PowerShell, mas de 100 ms
# con ~400 procesos, y el gestor lo hace cada 2 s)
$ProcSnapshotSource = @'
using System;
using System.Collections.Generic;
using System.Diagnostics;
namespace PcToolkit.Core {
    public static class ProcSnapshot {
        public static Dictionary<string, List<int>> Take() {
            var names = new Dictionary<string, List<int>>(StringComparer.OrdinalIgnoreCase);
            foreach (var p in Process.GetProcesses()) {
                try {
                    List<int> sessions;
                    if (!names.TryGetValue(p.ProcessName, out sessions)) { sessions = new List<int>(); names[p.ProcessName] = sessions; }
                    sessions.Add(p.SessionId);
                } catch { }
                finally { p.Dispose(); }
            }
            return names;
        }
    }
}
'@

function Test-ProcessRunning([string]$Name, [switch]$ThisSession) {
    $now = [DateTime]::UtcNow
    if (-not $script:procSnapshot -or ($now - $script:procSnapshot.At).TotalMilliseconds -gt 1000) {
        Import-ToolkitType -TypeName 'PcToolkit.Core.ProcSnapshot' -Source $ProcSnapshotSource
        if ($null -eq $script:mySession) { $script:mySession = [Diagnostics.Process]::GetCurrentProcess().SessionId }
        $script:procSnapshot = @{ At = $now; Names = [PcToolkit.Core.ProcSnapshot]::Take() }
    }
    $sessions = $script:procSnapshot.Names[$Name]
    if (-not $sessions) { return $false }
    if (-not $ThisSession) { return $true }
    $sessions.Contains($script:mySession)
}

# Ejecuta install/uninstall/enable/disable en otro proceso para no bloquear el gestor.
# Devuelve el proceso y el archivo donde va escribiendo el progreso.
# update: actualiza la app de la herramienta (update.ps1); autoupdate: lo mismo sin cerrar la app ni pedir
# permisos de administrador (si esta abierta, sale con el codigo 2 para reintentarlo mas tarde).
function Start-ToolAction($Tool, [ValidateSet('install', 'uninstall', 'enable', 'disable', 'update', 'autoupdate')][string]$Action) {
    $status = Join-Path $env:TEMP "pctoolkit-$($Tool.id)-$Action-$([guid]::NewGuid().ToString('N')).txt"
    $psi = New-Object Diagnostics.ProcessStartInfo 'powershell.exe'
    $psi.Arguments = "-NoProfile -ExecutionPolicy Bypass -File `"$(Join-Path $PSScriptRoot 'tool-action.ps1')`" " +
                     "-Action $Action -Id $($Tool.id) -StatusFile `"$status`""
    $psi.UseShellExecute = $false
    $psi.CreateNoWindow  = $true
    [pscustomobject]@{ Process = [Diagnostics.Process]::Start($psi); StatusFile = $status; Action = $Action }
}

# Procesos powershell.exe en marcha con su linea de comandos: @{ ProcessId; CommandLine }. Preguntarlo a WMI
# cuesta 100-200 ms, asi que solo se hace cuando cambia la lista de powershell.exe (mirarla cuesta ~1 ms)
function Get-PowerShellProcesses {
    $procs = [Diagnostics.Process]::GetProcessesByName('powershell')
    $key = (@($procs | ForEach-Object {
        $start = try { $_.StartTime.Ticks } catch { 0 }   # por si se reutiliza un PID
        "$($_.Id):$start"
    }) | Sort-Object) -join ','
    foreach ($p in $procs) { $p.Dispose() }
    if ($script:psProcKey -ne $key) {
        $script:psProcList = @(Get-CimInstance Win32_Process -Filter "Name = 'powershell.exe'" -Property ProcessId, CommandLine |
            ForEach-Object { [pscustomobject]@{ ProcessId = $_.ProcessId; CommandLine = $_.CommandLine } })
        $script:psProcKey = $key
    }
    $script:psProcList
}

function Get-ToolProcess($Tool) {
    if (-not $Tool.process) { return }
    $pattern = $Tool.process
    Get-PowerShellProcesses | Where-Object { $_.CommandLine -match $pattern }
}

function Stop-ToolProcess($Tool) {
    Get-ToolProcess $Tool | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
}

function Get-ToolLog($Tool) {
    if ($Tool.log) { Join-Path $Root "data\$($Tool.id)\$($Tool.log)" }
}

# -Disabled: la deja instalada pero desactivada sin llegar a lanzarla (al actualizar una que estaba
# desactivada; si se lanzara, su tarea podria terminar despues de disable.ps1 y deshacerlo)
function Install-Tool($Tool, [switch]$Disabled) {
    Stop-ToolProcess $Tool
    & (Join-Path $Tool.Dir 'install.ps1')
    Sync-ToolStartup $Tool   # install.ps1 vuelve a registrar la tarea con su disparador de siempre
    if ($Disabled) { Disable-Tool $Tool } else { Disable-ExclusiveTools $Tool; Start-ScheduledTask -TaskName $Tool.task }
}

# "exclusive" en tool.json: herramientas que no pueden estar activas a la vez, las del mismo grupo (p. ej. los
# exploradores de archivos, que se quedan con las mismas claves del registro). Al activar o instalar una, las
# demas del grupo que esten activas se desactivan (con su disable.ps1) antes de que arranque la nueva.
function Disable-ExclusiveTools($Tool) {
    if (-not $Tool.exclusive) { return }
    foreach ($t in Get-Tools) {
        if ($t.id -ne $Tool.id -and $t.exclusive -eq $Tool.exclusive -and (Get-ToolState $t) -eq 'Enabled') { Disable-Tool $t }
    }
}

# Activar y desactivar van por COM (Get-ToolTask): con Enable-/Disable-ScheduledTask, cargar su modulo
# hacia que el interruptor tardara un par de segundos en responder
function Enable-Tool($Tool) {
    $task = Get-ToolTask $Tool
    if (-not $task) { throw "No se encuentra la tarea programada $($Tool.task)." }
    Disable-ExclusiveTools $Tool
    $task.Enabled = $true
    Sync-ToolStartup $Tool
    [void]$task.Run($null)
}

function Disable-Tool($Tool) {
    $task = Get-ToolTask $Tool
    if (-not $task) { throw "No se encuentra la tarea programada $($Tool.task)." }
    $task.Enabled = $false
    Stop-ToolProcess $Tool
    Sync-ToolStartup $Tool
    $hook = Join-Path $Tool.Dir 'disable.ps1'
    if (Test-Path $hook) { & $hook }
}

# Quita la tarea y borra su configuracion y log
function Uninstall-Tool($Tool) {
    if (Get-ToolTask $Tool) {
        Disable-Tool $Tool
        $hook = Join-Path $Tool.Dir 'uninstall.ps1'
        if (Test-Path $hook) { & $hook }
        $script:taskFolder.DeleteTask($Tool.task, 0)
    }
    Sync-ToolStartup $Tool   # sin tarea: fuera su valor de Run, si lo tenia
    $data = Join-Path $Root "data\$($Tool.id)"
    if (Test-Path $data) { Remove-Item $data -Recurse -Force }
}

# --- Arranque con Windows (Ajustes > Aplicaciones de arranque del gestor) ---
# "startup" en tool.json:
#   "task"   su tarea arranca al iniciar sesion (disparador AtLogOn). Se puede quitar sin desactivar la
#            herramienta: entonces no arranca sola, pero sigue funcionando si se lanza a mano.
#   { "exe": "%LOCALAPPDATA%\\...\\app.exe", "args": "..." }   abre esa app al iniciar sesion (valor
#            PcToolkit-<id> en Run), solo mientras la herramienta este activa.
# "startupDetail": texto bajo su interruptor. Lo elegido se guarda en data\startup.json (id -> true/false) y se
# vuelve a aplicar al instalar, actualizar, activar y desactivar. Sin elegir nada: las tareas arrancan y las apps no.

$StartupFile     = Join-Path $Root 'data\startup.json'
$ApprovedRunKey  = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run'
$LogonTrigger    = 9   # TASK_TRIGGER_LOGON

function Get-StartupPrefs {
    $h = @{}
    if ([IO.File]::Exists($StartupFile)) {
        try { (Get-Content $StartupFile -Raw -Encoding UTF8 | ConvertFrom-Json).PSObject.Properties | ForEach-Object { $h[$_.Name] = [bool]$_.Value } } catch {}
    }
    $h
}

function Save-StartupPref([string]$Id, [bool]$On) {
    $h = Get-StartupPrefs
    $h[$Id] = $On
    New-Item -ItemType Directory -Force -Path (Split-Path $StartupFile) | Out-Null
    [pscustomobject]$h | ConvertTo-Json | Set-Content $StartupFile -Encoding UTF8
}

# 'task', 'app' o $null (no tiene nada que arrancar)
function Get-ToolStartupKind($Tool) {
    if ($Tool.startup -is [string]) { if ($Tool.startup -eq 'task') { 'task' } }
    elseif ($Tool.startup.exe) { 'app' }
}

function Get-ToolStartupExe($Tool) { [Environment]::ExpandEnvironmentVariables([string]$Tool.startup.exe) }

function Test-ToolStartupPref($Tool) {
    $h = Get-StartupPrefs
    if ($h.ContainsKey($Tool.id)) { $h[$Tool.id] } else { (Get-ToolStartupKind $Tool) -eq 'task' }
}

# Si de verdad arranca: el disparador de inicio de sesion en su tarea o su valor en Run (aprobado)
function Test-ToolStartup($Tool) {
    switch (Get-ToolStartupKind $Tool) {
        'task' {
            $task = Get-ToolTask $Tool
            if (-not $task) { return $false }
            foreach ($t in $task.Definition.Triggers) { if ($t.Type -eq $LogonTrigger) { return $true } }
            $false
        }
        'app'   { Test-RunEntry "PcToolkit-$($Tool.id)" }
        default { $false }
    }
}

# Un valor de HKCU\...\Run existe y no esta deshabilitado (en el Administrador de tareas o en Configuracion)
function Test-RunEntry([string]$Name) {
    if ($null -eq (Get-ItemProperty $RunKey -Name $Name -ErrorAction SilentlyContinue)) { return $false }
    $a = (Get-ItemProperty $ApprovedRunKey -Name $Name -ErrorAction SilentlyContinue).$Name
    -not ($a -and ($a[0] -band 1))   # primer byte impar = deshabilitado
}

function Set-RunEntry([string]$Name, [string]$Command) {
    if ($Command) {
        Set-ItemProperty $RunKey -Name $Name -Value $Command
        Remove-ItemProperty $ApprovedRunKey -Name $Name -ErrorAction SilentlyContinue   # sin marca = habilitado
    } else {
        Remove-ItemProperty $RunKey -Name $Name -ErrorAction SilentlyContinue
        Remove-ItemProperty $ApprovedRunKey -Name $Name -ErrorAction SilentlyContinue
    }
}

# Pone o quita el arranque segun lo elegido
function Sync-ToolStartup($Tool) {
    $kind = Get-ToolStartupKind $Tool
    if (-not $kind) { return }
    $want = Test-ToolStartupPref $Tool
    $task = Get-ToolTask $Tool
    if ($kind -eq 'app') {
        $exe = Get-ToolStartupExe $Tool
        $cmd = if ($want -and $task -and $task.Enabled -and [IO.File]::Exists($exe)) { ("`"$exe`" $($Tool.startup.args)").Trim() }
        Set-RunEntry "PcToolkit-$($Tool.id)" $cmd
        return
    }
    if (-not $task) { return }
    $def = $task.Definition
    $found = $false; $changed = $false
    for ($i = $def.Triggers.Count; $i -ge 1; $i--) {   # coleccion COM: de 1 a Count
        if ($def.Triggers.Item($i).Type -ne $LogonTrigger) { continue }
        $found = $true
        if (-not $want) { $def.Triggers.Remove($i); $changed = $true }
    }
    if ($want -and -not $found) {
        $t = $def.Triggers.Create($LogonTrigger)
        $t.UserId = Get-CurrentUserId
        $changed = $true
    }
    if ($changed) {
        # El usuario de la tarea llega sin dominio ("iker"). Si el equipo se llama igual que el usuario, Windows lo
        # toma por la cuenta del equipo y RegisterTaskDefinition falla ("(13,8):UserId:"): va con EQUIPO\usuario
        $user = $def.Principal.UserId
        $me = Get-CurrentUserId
        if (-not $user -or $user -eq ($me -split '\\')[-1] -or $user -match '^S-1-') { $user = $me }
        [void](Get-TaskFolder).RegisterTaskDefinition($task.Name, $def, 6, $user, $null, $def.Principal.LogonType)   # 6: crear o actualizar
    }
}

function Set-ToolStartup($Tool, [bool]$On) {
    Save-StartupPref $Tool.id $On
    Sync-ToolStartup $Tool
}

# --- Gestor (icono en la bandeja) ---

function Get-ManagerArguments {
    $vbs = Join-Path $PSScriptRoot 'run-hidden.vbs'
    $mgr = Join-Path $AppDir 'manager\PcToolkit.ps1'
    "`"$vbs`" `"$mgr`""
}

function Get-StartMenuShortcut { Join-Path ([Environment]::GetFolderPath('Programs')) 'PC Toolkit.lnk' }

# Identidad del gestor para Windows (AppUserModelID): sin ella, su ventana es la de powershell.exe y la barra de
# tareas la agrupa con PowerShell y le pone su icono. Con ella, y la misma en el acceso directo del menu Inicio, la
# barra toma de ese acceso directo el icono y el nombre (PC Toolkit), y anclarla ancla el gestor.
$ManagerAppId = 'ikerlorente11.PcToolkit'
$AppIdSource = @"
using System;
using System.Runtime.InteropServices;
namespace PcToolkit.Core {
    public static class AppId {
        [DllImport("shell32.dll", CharSet = CharSet.Unicode)] static extern int SetCurrentProcessExplicitAppUserModelID(string id);
        public static void SetProcess(string id) { Marshal.ThrowExceptionForHR(SetCurrentProcessExplicitAppUserModelID(id)); }

        [ComImport, Guid("00021401-0000-0000-C000-000000000046")] class ShellLink {}
        [ComImport, Guid("0000010b-0000-0000-C000-000000000046"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
        interface IPersistFile {
            void GetClassID(out Guid id);
            [PreserveSig] int IsDirty();
            void Load([MarshalAs(UnmanagedType.LPWStr)] string file, int mode);
            void Save([MarshalAs(UnmanagedType.LPWStr)] string file, bool remember);
            void SaveCompleted([MarshalAs(UnmanagedType.LPWStr)] string file);
            void GetCurFile(out IntPtr file);
        }
        [StructLayout(LayoutKind.Sequential, Pack = 4)] struct PropertyKey { public Guid fmtid; public int pid; }
        [StructLayout(LayoutKind.Explicit)] struct PropVariant { [FieldOffset(0)] public ushort vt; [FieldOffset(8)] public IntPtr p; [FieldOffset(16)] public IntPtr pad; }
        [ComImport, Guid("886D8EEB-8CF2-4446-8D02-CDBA1DBDCF99"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
        interface IPropertyStore {
            void GetCount(out int count);
            void GetAt(int index, out PropertyKey key);
            void GetValue(ref PropertyKey key, out PropVariant value);
            void SetValue(ref PropertyKey key, ref PropVariant value);
            void Commit();
        }
        [DllImport("ole32.dll")] static extern int PropVariantClear(ref PropVariant value);
        /* System.AppUserModel.ID */
        static PropertyKey Key() { PropertyKey k; k.fmtid = new Guid("9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3"); k.pid = 5; return k; }

        /* El AppUserModelID de un acceso directo ("" si no tiene) */
        public static string GetShortcut(string path) {
            object link = new ShellLink();
            try {
                ((IPersistFile)link).Load(path, 0);
                PropertyKey k = Key(); PropVariant v;
                ((IPropertyStore)link).GetValue(ref k, out v);
                try { return v.vt == 31 ? Marshal.PtrToStringUni(v.p) : ""; } finally { PropVariantClear(ref v); }
            } finally { Marshal.ReleaseComObject(link); }
        }
        public static void SetShortcut(string path, string id) {
            object link = new ShellLink();
            try {
                ((IPersistFile)link).Load(path, 2);   /* STGM_READWRITE */
                PropertyKey k = Key();
                PropVariant v = new PropVariant(); v.vt = 31; v.p = Marshal.StringToCoTaskMemUni(id);   /* VT_LPWSTR */
                try { ((IPropertyStore)link).SetValue(ref k, ref v); ((IPropertyStore)link).Commit(); } finally { PropVariantClear(ref v); }
                ((IPersistFile)link).Save(path, true);
            } finally { Marshal.ReleaseComObject(link); }
        }
    }
}
"@

# Pone la identidad del gestor a su acceso directo del menu Inicio (si no la tiene ya) y, con -Process, a este proceso
function Set-ManagerAppId([switch]$Process) {
    Import-ToolkitType 'PcToolkit.Core.AppId' -Source $AppIdSource
    if ($Process) { [PcToolkit.Core.AppId]::SetProcess($ManagerAppId) }
    $lnk = Get-StartMenuShortcut
    if ([IO.File]::Exists($lnk) -and [PcToolkit.Core.AppId]::GetShortcut($lnk) -ne $ManagerAppId) {
        [PcToolkit.Core.AppId]::SetShortcut($lnk, $ManagerAppId)
    }
}

function Test-ManagerAutostart { Test-RunEntry 'PcToolkit' }

function Set-ManagerAutostart([bool]$Enabled) {
    Set-RunEntry 'PcToolkit' $(if ($Enabled) { "wscript.exe $(Get-ManagerArguments)" })
}

function Register-Manager([bool]$Autostart = $true) {
    $shell = New-Object -ComObject WScript.Shell
    $lnk = $shell.CreateShortcut((Get-StartMenuShortcut))
    $lnk.TargetPath   = 'wscript.exe'
    $lnk.Arguments    = "$(Get-ManagerArguments) -Show"
    $lnk.IconLocation = Join-Path $AppDir 'assets\pc-toolkit.ico'
    $lnk.Description  = 'Gestor de utilidades de PC Toolkit'
    $lnk.Save()
    try { Set-ManagerAppId } catch {}   # su icono en la barra de tareas (si falla, se instala igual)
    Set-ManagerAutostart $Autostart

    # Entrada en Configuracion > Aplicaciones para desinstalar como cualquier programa
    $uninstall = Join-Path $AppDir 'uninstall.ps1'
    New-Item $AppsKey -Force | Out-Null
    $strings = @{
        DisplayName     = 'PC Toolkit'
        DisplayVersion  = Get-ToolkitVersion
        Publisher       = 'ikerlorente11'
        DisplayIcon     = Join-Path $AppDir 'assets\pc-toolkit.ico'
        InstallLocation = $Root
        URLInfoAbout    = 'https://github.com/ikerlorente11/pc-toolkit'
        UninstallString = "powershell.exe -NoProfile -ExecutionPolicy Bypass -File `"$uninstall`""
    }
    foreach ($name in $strings.Keys) { New-ItemProperty $AppsKey -Name $name -Value $strings[$name] -PropertyType String -Force | Out-Null }
    foreach ($name in 'NoModify', 'NoRepair') { New-ItemProperty $AppsKey -Name $name -Value 1 -PropertyType DWord -Force | Out-Null }
}

function Start-Manager([switch]$Show) {
    $arguments = Get-ManagerArguments
    if ($Show) { $arguments += ' -Show' }
    Start-Process wscript.exe -ArgumentList $arguments
}

function Stop-Manager {
    Get-CimInstance Win32_Process -Filter "Name = 'powershell.exe'" |
        Where-Object { $_.CommandLine -match 'manager\\PcToolkit\.ps1' -and $_.ProcessId -ne $PID } |
        ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
}

function Unregister-Manager {
    Stop-Manager
    Set-ManagerAutostart $false
    Remove-Item (Get-StartMenuShortcut) -ErrorAction SilentlyContinue
    Remove-Item $AppsKey -Recurse -ErrorAction SilentlyContinue
}

Export-ModuleMember -Function *
