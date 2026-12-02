// Monitor.cs - Lecturas del Monitor que no necesitan permisos de administrador y utilidades de su ventana.
// C# 5 (el compilador de Add-Type en PowerShell 5.1). Lo carga common.ps1 con Import-ToolkitType.
//   Sensors      uso de CPU, memoria, disco, red, GPU (contadores de Windows en inglés, sirven en cualquier idioma),
//                NVIDIA por NVML (temperatura, consumo, relojes, ventilador, VRAM) y batería. Solo se lee lo que se pide.
//   Overlay      estilos de la ventana: siempre encima, fuera de Alt+Tab, sin robar el foco, clics que la atraviesan.
//   HotkeyHost   atajos globales (RegisterHotKey) en una ventana de solo mensajes.
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
using System.Windows.Interop;

namespace PcToolkit.Monitor {

public sealed class Pdh : IDisposable {
    [DllImport("pdh.dll", CharSet = CharSet.Unicode)] static extern uint PdhOpenQuery(string src, IntPtr user, out IntPtr query);
    [DllImport("pdh.dll", CharSet = CharSet.Unicode)] static extern uint PdhAddEnglishCounter(IntPtr query, string path, IntPtr user, out IntPtr counter);
    [DllImport("pdh.dll")] static extern uint PdhCollectQueryData(IntPtr query);
    [DllImport("pdh.dll")] static extern uint PdhCloseQuery(IntPtr query);
    [DllImport("pdh.dll")] static extern uint PdhGetFormattedCounterValue(IntPtr counter, uint fmt, IntPtr type, out FmtValue value);
    [DllImport("pdh.dll", CharSet = CharSet.Unicode)] static extern uint PdhGetFormattedCounterArray(IntPtr counter, uint fmt, ref uint size, out uint count, IntPtr buffer);

    [StructLayout(LayoutKind.Explicit)]
    struct FmtValue { [FieldOffset(0)] public uint Status; [FieldOffset(8)] public double Value; }

    const uint Double = 0x200, NoCap100 = 0x8000, MoreData = 0x800007D2;
    IntPtr query;
    readonly Dictionary<string, IntPtr> counters = new Dictionary<string, IntPtr>();

    public Pdh() { if (PdhOpenQuery(null, IntPtr.Zero, out query) != 0) query = IntPtr.Zero; }

    // Lo añade la primera vez (los de velocidad dan su primer valor en la segunda lectura)
    public IntPtr Counter(string path) {
        IntPtr c;
        if (counters.TryGetValue(path, out c)) return c;
        if (query == IntPtr.Zero || PdhAddEnglishCounter(query, path, IntPtr.Zero, out c) != 0) c = IntPtr.Zero;
        counters[path] = c;
        return c;
    }

    public void Collect() { if (query != IntPtr.Zero && counters.Count > 0) PdhCollectQueryData(query); }

    public double Value(string path) {
        IntPtr c = Counter(path);
        FmtValue v;
        if (c == IntPtr.Zero || PdhGetFormattedCounterValue(c, Double | NoCap100, IntPtr.Zero, out v) != 0 || v.Status > 1) return double.NaN;
        return v.Value;
    }

    // Contador con comodín (instancia -> valor)
    public Dictionary<string, double> Values(string path) {
        var result = new Dictionary<string, double>();
        IntPtr c = Counter(path);
        if (c == IntPtr.Zero) return result;
        uint size = 0, count;
        if (PdhGetFormattedCounterArray(c, Double | NoCap100, ref size, out count, IntPtr.Zero) != MoreData || size == 0) return result;
        IntPtr buffer = Marshal.AllocHGlobal((int)size);
        try {
            if (PdhGetFormattedCounterArray(c, Double | NoCap100, ref size, out count, buffer) != 0) return result;
            int item = IntPtr.Size + 16;   // PDH_FMT_COUNTERVALUE_ITEM_W: nombre + estado + valor
            for (int i = 0; i < count; i++) {
                IntPtr at = new IntPtr(buffer.ToInt64() + (long)i * item);
                string name = Marshal.PtrToStringUni(Marshal.ReadIntPtr(at));
                uint status = (uint)Marshal.ReadInt32(at, IntPtr.Size);
                if (status > 1 || name == null) continue;
                double value = BitConverter.Int64BitsToDouble(Marshal.ReadInt64(at, IntPtr.Size + 8));
                double old;
                result[name] = result.TryGetValue(name, out old) ? old + value : value;   // nombres repetidos: se suman
            }
        } finally { Marshal.FreeHGlobal(buffer); }
        return result;
    }

    public void Dispose() { if (query != IntPtr.Zero) { PdhCloseQuery(query); query = IntPtr.Zero; } }
}

public static class Nvml {
    [DllImport("nvml.dll")] static extern int nvmlInit_v2();
    [DllImport("nvml.dll")] static extern int nvmlDeviceGetCount_v2(out uint count);
    [DllImport("nvml.dll")] static extern int nvmlDeviceGetHandleByIndex_v2(uint index, out IntPtr device);
    [DllImport("nvml.dll")] static extern int nvmlDeviceGetTemperature(IntPtr device, int sensor, out uint temp);
    [DllImport("nvml.dll")] static extern int nvmlDeviceGetUtilizationRates(IntPtr device, out Utilization util);
    [DllImport("nvml.dll")] static extern int nvmlDeviceGetPowerUsage(IntPtr device, out uint milliwatts);
    [DllImport("nvml.dll")] static extern int nvmlDeviceGetClockInfo(IntPtr device, int type, out uint mhz);
    [DllImport("nvml.dll")] static extern int nvmlDeviceGetFanSpeed(IntPtr device, out uint percent);
    [DllImport("nvml.dll")] static extern int nvmlDeviceGetMemoryInfo(IntPtr device, out Memory memory);
    [DllImport("nvml.dll", CharSet = CharSet.Ansi)] static extern int nvmlDeviceGetName(IntPtr device, StringBuilder name, uint length);

    [StructLayout(LayoutKind.Sequential)] struct Utilization { public uint Gpu, Memory; }
    [StructLayout(LayoutKind.Sequential)] struct Memory { public ulong Total, Free, Used; }

    static bool tried;
    static IntPtr device = IntPtr.Zero;
    public static string Name;

    public static bool Available {
        get {
            if (!tried) {
                tried = true;
                try {
                    uint n;
                    if (nvmlInit_v2() == 0 && nvmlDeviceGetCount_v2(out n) == 0 && n > 0 && nvmlDeviceGetHandleByIndex_v2(0, out device) == 0) {
                        var sb = new StringBuilder(96);
                        if (nvmlDeviceGetName(device, sb, 96) == 0) Name = sb.ToString();
                    } else device = IntPtr.Zero;
                } catch (Exception) { device = IntPtr.Zero; }   // sin NVIDIA no hay nvml.dll
            }
            return device != IntPtr.Zero;
        }
    }

    public static void Read(ICollection<string> wants, IDictionary<string, double> into) {
        if (!Available) return;
        uint v;
        if (wants.Contains("gpu.temp") && nvmlDeviceGetTemperature(device, 0, out v) == 0) into["gpu.temp"] = v;
        if (wants.Contains("gpu.load")) { Utilization u; if (nvmlDeviceGetUtilizationRates(device, out u) == 0) into["gpu.load"] = u.Gpu; }
        if (wants.Contains("gpu.power") && nvmlDeviceGetPowerUsage(device, out v) == 0) into["gpu.power"] = v / 1000.0;
        if (wants.Contains("gpu.clock") && nvmlDeviceGetClockInfo(device, 0, out v) == 0) into["gpu.clock"] = v;
        if (wants.Contains("gpu.fan") && nvmlDeviceGetFanSpeed(device, out v) == 0) into["gpu.fan"] = v;   // portátiles: no hay
        if (wants.Contains("gpu.vram")) {
            Memory m;
            if (nvmlDeviceGetMemoryInfo(device, out m) == 0) { into["gpu.vram"] = m.Used / 1073741824.0; into["gpu.vramTotal"] = m.Total / 1073741824.0; }
        }
    }
}

public sealed class Sensors : IDisposable {
    [DllImport("kernel32.dll")] static extern bool GetSystemTimes(out long idle, out long kernel, out long user);
    [DllImport("kernel32.dll")] static extern bool GlobalMemoryStatusEx(ref MemoryStatus status);
    [DllImport("kernel32.dll")] static extern bool GetSystemPowerStatus(out PowerStatus status);

    [StructLayout(LayoutKind.Sequential)]
    struct MemoryStatus {
        public uint Length, Load;
        public ulong Total, Avail, TotalPage, AvailPage, TotalVirtual, AvailVirtual, AvailExtended;
    }
    [StructLayout(LayoutKind.Sequential)]
    struct PowerStatus { public byte AcLine, Flag, Percent, Saver; public int LifeTime, FullLifeTime; }

    readonly Pdh pdh = new Pdh();
    long lastIdle, lastKernel, lastUser;
    double baseMhz = double.NaN;

    public bool HasNvidia { get { return Nvml.Available; } }
    public string GpuName { get { return Nvml.Name; } }

    public Dictionary<string, double> Read(ICollection<string> wants) {
        var r = new Dictionary<string, double>();
        bool any = false;
        foreach (string w in wants) if (w.StartsWith("disk.") || w.StartsWith("net.") || w == "cpu.clock" || (w.StartsWith("gpu.") && !Nvml.Available)) any = true;
        if (any) {
            // Se dan de alta antes de leer: su primer valor llega en la lectura siguiente
            if (wants.Contains("cpu.clock")) pdh.Counter(@"\Processor Information(_Total)\% Processor Performance");
            if (wants.Contains("disk.active")) pdh.Counter(@"\PhysicalDisk(_Total)\% Idle Time");
            if (wants.Contains("disk.read")) pdh.Counter(@"\PhysicalDisk(_Total)\Disk Read Bytes/sec");
            if (wants.Contains("disk.write")) pdh.Counter(@"\PhysicalDisk(_Total)\Disk Write Bytes/sec");
            if (wants.Contains("net.down")) pdh.Counter(@"\Network Interface(*)\Bytes Received/sec");
            if (wants.Contains("net.up")) pdh.Counter(@"\Network Interface(*)\Bytes Sent/sec");
            if (!Nvml.Available && wants.Contains("gpu.load")) pdh.Counter(@"\GPU Engine(*)\Utilization Percentage");
            if (!Nvml.Available && wants.Contains("gpu.vram")) pdh.Counter(@"\GPU Adapter Memory(*)\Dedicated Usage");
            pdh.Collect();
        }

        if (wants.Contains("cpu.load")) {
            long idle, kernel, user;
            if (GetSystemTimes(out idle, out kernel, out user)) {
                long di = idle - lastIdle, total = (kernel - lastKernel) + (user - lastUser);   // kernel incluye idle
                if (lastKernel != 0 && total > 0) r["cpu.load"] = Math.Max(0, Math.Min(100, 100.0 * (total - di) / total));
                lastIdle = idle; lastKernel = kernel; lastUser = user;
            }
        }
        if (wants.Contains("cpu.clock")) {
            if (double.IsNaN(baseMhz)) {
                object mhz = Microsoft.Win32.Registry.GetValue(@"HKEY_LOCAL_MACHINE\HARDWARE\DESCRIPTION\System\CentralProcessor\0", "~MHz", null);
                baseMhz = mhz is int ? (int)mhz : 0;
            }
            double perf = pdh.Value(@"\Processor Information(_Total)\% Processor Performance");
            if (!double.IsNaN(perf) && baseMhz > 0) r["cpu.clock"] = perf * baseMhz / 100.0;
        }
        if (wants.Contains("ram.load") || wants.Contains("ram.used")) {
            var m = new MemoryStatus();
            m.Length = (uint)Marshal.SizeOf(typeof(MemoryStatus));
            if (GlobalMemoryStatusEx(ref m)) {
                r["ram.load"] = 100.0 * (m.Total - m.Avail) / m.Total;
                r["ram.used"] = (m.Total - m.Avail) / 1073741824.0;
                r["ram.total"] = m.Total / 1073741824.0;
            }
        }
        if (wants.Contains("disk.active")) {
            double idle = pdh.Value(@"\PhysicalDisk(_Total)\% Idle Time");
            if (!double.IsNaN(idle)) r["disk.active"] = Math.Max(0, Math.Min(100, 100 - idle));
        }
        if (wants.Contains("disk.read")) Put(r, "disk.read", pdh.Value(@"\PhysicalDisk(_Total)\Disk Read Bytes/sec"));
        if (wants.Contains("disk.write")) Put(r, "disk.write", pdh.Value(@"\PhysicalDisk(_Total)\Disk Write Bytes/sec"));
        if (wants.Contains("net.down")) PutSum(r, "net.down", pdh.Values(@"\Network Interface(*)\Bytes Received/sec"));
        if (wants.Contains("net.up")) PutSum(r, "net.up", pdh.Values(@"\Network Interface(*)\Bytes Sent/sec"));

        if (Nvml.Available) Nvml.Read(wants, r);
        else {
            if (wants.Contains("gpu.load")) {
                // Como el Administrador de tareas: por tarjeta, el motor (3D, copia, vídeo...) más ocupado; y la tarjeta más ocupada
                var engines = new Dictionary<string, double>();
                foreach (var kv in pdh.Values(@"\GPU Engine(*)\Utilization Percentage")) {
                    // pid_1234_luid_0x0000_0x0000D7C1_phys_0_eng_0_engtype_3D
                    string name = kv.Key;
                    int l = name.IndexOf("luid_"), t = name.IndexOf("engtype_");
                    if (l < 0 || t < 0) continue;
                    int p = name.IndexOf("_phys", l);
                    string key = name.Substring(l, (p > l ? p : t) - l) + "|" + name.Substring(t);
                    double old;
                    engines[key] = engines.TryGetValue(key, out old) ? old + kv.Value : kv.Value;
                }
                double max = engines.Count > 0 ? 0 : double.NaN;
                foreach (double v in engines.Values) max = Math.Max(max, v);
                if (!double.IsNaN(max)) r["gpu.load"] = Math.Min(100, max);
            }
            if (wants.Contains("gpu.vram")) {
                double max = double.NaN;
                foreach (double v in pdh.Values(@"\GPU Adapter Memory(*)\Dedicated Usage").Values) max = double.IsNaN(max) ? v : Math.Max(max, v);
                if (!double.IsNaN(max)) r["gpu.vram"] = max / 1073741824.0;
            }
        }

        if (wants.Contains("bat.level")) {
            PowerStatus p;
            if (GetSystemPowerStatus(out p) && p.Percent <= 100 && (p.Flag & 128) == 0) {   // 128: sin batería
                r["bat.level"] = p.Percent;
                r["bat.charging"] = p.AcLine == 1 ? 1 : 0;
            }
        }
        return r;
    }

    static void Put(IDictionary<string, double> r, string key, double v) { if (!double.IsNaN(v)) r[key] = v; }
    static void PutSum(IDictionary<string, double> r, string key, Dictionary<string, double> values) {
        if (values.Count == 0) return;
        double sum = 0;
        foreach (double v in values.Values) sum += v;
        r[key] = sum;
    }

    public void Dispose() { pdh.Dispose(); }
}

public static class Overlay {
    [DllImport("user32.dll")] static extern int GetWindowLong(IntPtr hwnd, int index);
    [DllImport("user32.dll")] static extern int SetWindowLong(IntPtr hwnd, int index, int value);
    [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr hwnd, IntPtr after, int x, int y, int cx, int cy, uint flags);
    [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);

    const int ExStyle = -20, ToolWindow = 0x80, NoActivate = 0x08000000, Transparent = 0x20, Layered = 0x80000;

    // Fuera de Alt+Tab y de la barra de tareas, sin robar el foco al juego al pulsarla; con ClickThrough, los
    // clics la atraviesan (no se puede mover)
    public static void SetStyle(IntPtr hwnd, bool clickThrough) {
        int s = GetWindowLong(hwnd, ExStyle) | ToolWindow | NoActivate | Layered;
        s = clickThrough ? (s | Transparent) : (s & ~Transparent);
        SetWindowLong(hwnd, ExStyle, s);
    }

    // Otra vez encima de todo (las ventanas en pantalla completa sin bordes y otras "siempre encima" la tapan)
    public static void BringToTop(IntPtr hwnd) {
        SetWindowPos(hwnd, new IntPtr(-1), 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0010 | 0x0200);   // TOPMOST; NOSIZE NOMOVE NOACTIVATE NOOWNERZORDER
    }

    public static int ForegroundPid() {
        uint pid;
        GetWindowThreadProcessId(GetForegroundWindow(), out pid);
        return (int)pid;
    }
}

public sealed class HotkeyHost : IDisposable {
    [DllImport("user32.dll")] static extern bool RegisterHotKey(IntPtr hwnd, int id, uint mods, uint vk);
    [DllImport("user32.dll")] static extern bool UnregisterHotKey(IntPtr hwnd, int id);
    readonly HwndSource source;
    readonly List<int> ids = new List<int>();
    public int LastId;
    public event EventHandler Pressed;

    public HotkeyHost() {
        var p = new HwndSourceParameters("PcToolkitMonitorHotkeys");
        p.ParentWindow = new IntPtr(-3);   // HWND_MESSAGE
        p.WindowStyle = 0;
        source = new HwndSource(p);
        source.AddHook(Hook);
    }

    public bool Register(int id, uint mods, uint vk) {
        bool ok = RegisterHotKey(source.Handle, id, mods | 0x4000, vk);   // MOD_NOREPEAT
        if (ok) ids.Add(id);
        return ok;
    }

    public void Clear() { foreach (int id in ids) UnregisterHotKey(source.Handle, id); ids.Clear(); }

    IntPtr Hook(IntPtr hwnd, int msg, IntPtr wParam, IntPtr lParam, ref bool handled) {
        if (msg == 0x0312) {   // WM_HOTKEY
            LastId = wParam.ToInt32();
            if (Pressed != null) Pressed(this, EventArgs.Empty);
            handled = true;
        }
        return IntPtr.Zero;
    }

    public void Dispose() { Clear(); source.Dispose(); }
}
}
