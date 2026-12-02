// FrameStats.cs - FPS con PresentMon (Intel, MIT) para la tarea elevada del Monitor (SensorHost.ps1).
// PresentMon escribe una línea CSV por cada fotograma presentado de cualquier programa; aquí se guardan los
// últimos 5 s de cada proceso y se calculan los FPS, el tiempo por fotograma y el 1 % más lento del programa
// en primer plano (o, si ese no dibuja nada, del que más fotogramas presenta). C# 5.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.Runtime.InteropServices;

namespace PcToolkit.Monitor {

public sealed class FrameStats : IDisposable {
    [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);

    const string Session = "PcToolkitMonitor";
    readonly object sync = new object();
    readonly Dictionary<int, List<double[]>> frames = new Dictionary<int, List<double[]>>();   // pid -> [segundo, ms]
    readonly Dictionary<int, string> names = new Dictionary<int, string>();
    readonly Stopwatch clock = Stopwatch.StartNew();
    Process proc;
    string exe;
    int colPid = -1, colMs = -1, colApp = -1;
    public string LastError;

    public bool Running { get { try { return proc != null && !proc.HasExited; } catch (Exception) { return false; } } }

    public void Start(string presentMon) {
        if (Running) return;
        exe = presentMon;
        colPid = colMs = colApp = -1;
        var psi = new ProcessStartInfo(exe, "--output_stdout --no_console_stats --stop_existing_session --session_name " + Session +
            " --v1_metrics --no_track_display --no_track_input --no_track_gpu --exclude dwm.exe");
        psi.UseShellExecute = false;
        psi.CreateNoWindow = true;
        psi.RedirectStandardOutput = true;
        psi.RedirectStandardError = true;
        proc = new Process();
        proc.StartInfo = psi;
        proc.OutputDataReceived += (s, e) => { if (e.Data != null) OnLine(e.Data); };
        LastError = null;
        proc.ErrorDataReceived += (s, e) => {   // las primeras líneas dicen qué pasó (luego viene la ayuda de uso)
            if (string.IsNullOrEmpty(e.Data) || (LastError != null && LastError.Length > 240)) return;
            LastError = LastError == null ? e.Data.Trim() : LastError + " " + e.Data.Trim();
        };
        proc.Start();
        KillWithMe(proc);
        proc.BeginOutputReadLine();
        proc.BeginErrorReadLine();
    }

    void OnLine(string line) {
        string[] f = line.Split(',');
        if (colPid < 0 || f[0] == "Application") {
            for (int i = 0; i < f.Length; i++) {
                string c = f[i].Trim();
                if (c == "ProcessID") colPid = i;
                else if (string.Equals(c, "msBetweenPresents", StringComparison.OrdinalIgnoreCase)) colMs = i;
                else if (c == "Application") colApp = i;
            }
            return;
        }
        if (colMs < 0 || f.Length <= Math.Max(colPid, colMs)) return;
        int pid; double ms;
        if (!int.TryParse(f[colPid], out pid) || !double.TryParse(f[colMs], NumberStyles.Float, CultureInfo.InvariantCulture, out ms) || ms <= 0) return;
        double now = clock.Elapsed.TotalSeconds;
        lock (sync) {
            List<double[]> l;
            if (!frames.TryGetValue(pid, out l)) { l = new List<double[]>(); frames[pid] = l; }
            l.Add(new double[] { now, ms });
            int drop = 0;
            while (drop < l.Count && now - l[drop][0] > 5) drop++;
            if (drop > 0) l.RemoveRange(0, drop);
            if (colApp >= 0 && colApp < f.Length) names[pid] = f[colApp];
        }
    }

    // PresentMon en un Job Object que se cierra con este proceso: si la tarea muere de golpe, Windows lo cierra
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern IntPtr CreateJobObject(IntPtr attributes, string name);
    [DllImport("kernel32.dll")] static extern bool SetInformationJobObject(IntPtr job, int infoClass, ref ExtendedLimits info, int size);
    [DllImport("kernel32.dll")] static extern bool AssignProcessToJobObject(IntPtr job, IntPtr process);

    [StructLayout(LayoutKind.Sequential)]
    struct ExtendedLimits {
        public long PerProcessUserTimeLimit, PerJobUserTimeLimit;
        public uint LimitFlags;
        public UIntPtr MinimumWorkingSetSize, MaximumWorkingSetSize;
        public uint ActiveProcessLimit;
        public UIntPtr Affinity;
        public uint PriorityClass, SchedulingClass;
        public ulong ReadOperationCount, WriteOperationCount, OtherOperationCount, ReadTransferCount, WriteTransferCount, OtherTransferCount;
        public UIntPtr ProcessMemoryLimit, JobMemoryLimit, PeakProcessMemoryUsed, PeakJobMemoryUsed;
    }

    static IntPtr job = IntPtr.Zero;

    static void KillWithMe(Process p) {
        try {
            if (job == IntPtr.Zero) {
                job = CreateJobObject(IntPtr.Zero, null);
                var info = new ExtendedLimits();
                info.LimitFlags = 0x2000;   // JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
                SetInformationJobObject(job, 9, ref info, Marshal.SizeOf(typeof(ExtendedLimits)));   // 9: JobObjectExtendedLimitInformation
            }
            AssignProcessToJobObject(job, p.Handle);
        } catch (Exception) { }
    }

    static int Recent(List<double[]> l, double now, double seconds) {
        int n = 0;
        for (int i = l.Count - 1; i >= 0 && now - l[i][0] <= seconds; i--) n++;
        return n;
    }

    public static int ForegroundPid() {
        uint pid;
        GetWindowThreadProcessId(GetForegroundWindow(), out pid);
        return (int)pid;
    }

    // FPS del último segundo, tiempo medio por fotograma (ms) y FPS del 1 % de fotogramas más lentos (5 s)
    public bool Read(out double fps, out double frametime, out double low, out string app) {
        fps = frametime = low = double.NaN; app = null;
        lock (sync) {
            double now = clock.Elapsed.TotalSeconds;
            var stale = new List<int>();
            foreach (var kv in frames) if (kv.Value.Count == 0 || now - kv.Value[kv.Value.Count - 1][0] > 5) stale.Add(kv.Key);
            foreach (int p in stale) { frames.Remove(p); names.Remove(p); }

            int pid = ForegroundPid();
            List<double[]> l;
            if (!frames.TryGetValue(pid, out l) || Recent(l, now, 1.5) < 2) {
                l = null;
                int best = 1;
                foreach (var kv in frames) { int n = Recent(kv.Value, now, 1.5); if (n > best) { best = n; l = kv.Value; pid = kv.Key; } }
            }
            if (l == null) return false;
            double sum = 0; int count = 0;
            for (int i = l.Count - 1; i >= 0 && now - l[i][0] <= 1.0; i--) { sum += l[i][1]; count++; }
            if (count == 0) return false;
            frametime = sum / count;
            fps = 1000.0 / frametime;
            var all = new List<double>();
            foreach (double[] x in l) all.Add(x[1]);
            all.Sort();
            int worst = Math.Max(1, all.Count / 100);
            double s = 0;
            for (int i = all.Count - worst; i < all.Count; i++) s += all[i];
            low = 1000.0 / (s / worst);
            names.TryGetValue(pid, out app);
            return true;
        }
    }

    public void Stop() {
        if (proc == null) return;
        try { if (!proc.HasExited) proc.Kill(); } catch (Exception) { }
        try { proc.Dispose(); } catch (Exception) { }
        proc = null;
        // La sesión de ETW sigue viva si PresentMon se cierra a la fuerza: se cierra aparte
        try {
            var psi = new ProcessStartInfo(exe, "--terminate_existing_session --session_name " + Session);
            psi.UseShellExecute = false; psi.CreateNoWindow = true;
            using (var p = Process.Start(psi)) p.WaitForExit(3000);
        } catch (Exception) { }
        lock (sync) { frames.Clear(); names.Clear(); }
    }

    public void Dispose() { Stop(); }
}
}
