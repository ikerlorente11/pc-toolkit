// SaveWatcher.cs - Vigila las carpetas de las partidas y apunta qué juego ha cambiado y cuándo. También lee el
// título de los PARAM.SFO de las partidas de PlayStation.
using System;
using System.Collections.Generic;
using System.IO;
using System.Text;

namespace PcToolkit.Saves {
    public class Watcher : IDisposable {
        public const string NewGame = "*";   // cambio en la carpeta de un emulador que no es de ningún juego conocido
        readonly object gate = new object();
        readonly List<FileSystemWatcher> watchers = new List<FileSystemWatcher>();
        Dictionary<string, List<string>> dirs = NewMap();
        Dictionary<string, DateTime> changed = new Dictionary<string, DateTime>();

        static Dictionary<string, List<string>> NewMap() { return new Dictionary<string, List<string>>(StringComparer.OrdinalIgnoreCase); }
        static string Clean(string dir) { return dir.Replace('/', '\\').TrimEnd('\\'); }

        // folders y keys van en paralelo (una carpeta puede ser de varios juegos: tarjetas de memoria).
        // roots: carpetas de emuladores, vigiladas con todo lo que tengan dentro
        public void Set(string[] folders, string[] keys, string[] roots) {
            var map = NewMap();
            for (int i = 0; i < folders.Length; i++) {
                string d = Clean(folders[i]);
                List<string> list;
                if (!map.TryGetValue(d, out list)) { list = new List<string>(); map[d] = list; }
                if (!list.Contains(keys[i])) list.Add(keys[i]);
            }
            Stop();
            lock (gate) dirs = map;
            var top = new List<string>();
            foreach (string r in roots) { string d = Clean(r); if (!top.Exists(t => Inside(d, t))) top.Add(d); }
            foreach (string d in top) Add(d, true);
            foreach (string d in map.Keys) if (!top.Exists(t => Inside(d, t))) Add(d, false);
        }

        static bool Inside(string path, string dir) {
            return path.Equals(dir, StringComparison.OrdinalIgnoreCase) || path.StartsWith(dir + "\\", StringComparison.OrdinalIgnoreCase);
        }

        void Add(string dir, bool deep) {
            try {
                if (!Directory.Exists(dir)) return;
                var w = new FileSystemWatcher(dir);
                w.IncludeSubdirectories = deep;
                w.NotifyFilter = NotifyFilters.FileName | NotifyFilters.DirectoryName | NotifyFilters.LastWrite | NotifyFilters.Size;
                w.Changed += OnChange; w.Created += OnChange; w.Deleted += OnChange;
                w.Renamed += delegate(object s, RenamedEventArgs e) { OnChange(s, e); };
                // Demasiados cambios de golpe (o la carpeta ya no está): no se sabe cuáles, se marca todo lo suyo
                w.Error += delegate { MarkAll(dir); };
                w.EnableRaisingEvents = true;
                watchers.Add(w);
            } catch { }
        }

        void OnChange(object sender, FileSystemEventArgs e) {
            if (e.FullPath.EndsWith(".log", StringComparison.OrdinalIgnoreCase)) return;
            lock (gate) {
                // La carpeta conocida más cercana hacia arriba
                for (string d = Path.GetDirectoryName(e.FullPath); d != null; d = Path.GetDirectoryName(d)) {
                    List<string> keys;
                    if (dirs.TryGetValue(d, out keys)) { foreach (string k in keys) changed[k] = DateTime.UtcNow; return; }
                }
                changed[NewGame] = DateTime.UtcNow;
            }
        }

        void MarkAll(string dir) {
            lock (gate) foreach (var p in dirs) if (Inside(p.Key, dir)) foreach (string k in p.Value) changed[k] = DateTime.UtcNow;
        }

        // Lo que ha cambiado desde la última vez: juego -> hora (UTC) del último cambio
        public Dictionary<string, DateTime> Take() {
            lock (gate) { var c = changed; changed = new Dictionary<string, DateTime>(); return c; }
        }

        void Stop() { foreach (var w in watchers) w.Dispose(); watchers.Clear(); }
        public int Count { get { return watchers.Count; } }
        public void Dispose() { Stop(); }
    }

    public static class Sfo {
        // Valor de una clave de texto de un PARAM.SFO (o null)
        public static string Read(string path, params string[] names) {
            try {
                byte[] b = File.ReadAllBytes(path);
                if (b.Length < 20 || b[0] != 0 || b[1] != (byte)'P' || b[2] != (byte)'S' || b[3] != (byte)'F') return null;
                int keyTable = BitConverter.ToInt32(b, 8), dataTable = BitConverter.ToInt32(b, 12), n = BitConverter.ToInt32(b, 16);
                var values = new Dictionary<string, string>();
                for (int i = 0; i < n; i++) {
                    int e = 20 + i * 16;
                    if (b[e + 3] != 2) continue;   // solo textos
                    int k = keyTable + BitConverter.ToUInt16(b, e), end = k;
                    while (b[end] != 0) end++;
                    int len = BitConverter.ToInt32(b, e + 4), pos = dataTable + BitConverter.ToInt32(b, e + 12);
                    values[Encoding.ASCII.GetString(b, k, end - k)] = Encoding.UTF8.GetString(b, pos, len).TrimEnd('\0').Replace("\n", " ").Trim();
                }
                foreach (string name in names) { string v; if (values.TryGetValue(name, out v) && v.Length > 0) return v; }
            } catch { }
            return null;
        }
    }
}
