//! The engine in Rust: finds the games' saves, copies them, goes back to a version. Linux uses it; Windows still uses the
//! one in PowerShell (engine/*.ps1), whose files, copies and texts these are too.
//!
//! Ludusavi (https://github.com/mtkennerly/ludusavi, MIT) knows where each PC game saves (its list updates itself) and
//! keeps the versions: whole copies and, between them, only what changes.
//!
//! - others.rs: other devices with their copies in the same folder.
//! - store.rs: the data folder. timeline.rs: branches, names and tags. systems.rs: stores and emulators of this system.
//! - watch.rs: copies each game when its saves change.

#![cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]

mod others;
pub mod store;
mod systems;
mod timeline;
pub mod watch;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use store::{history_name, Config, Custom, Game, State, Store, System};
use systems::{Found, Systems};
use timeline::{Branch, Copy, Mark, Timeline};

const VERSION: &str = "0.31.0";
#[cfg(target_os = "linux")]
const PACKAGE: (&str, &str) = ("ludusavi-v0.31.0-linux.tar.gz", "7322ff45d41eae7ae064a80d8c9ecccc5b8fb6fc090a603a66369cd4b054068d");
#[cfg(not(target_os = "linux"))]
const PACKAGE: (&str, &str) = ("ludusavi-v0.31.0-win64.zip", "f47a8ad8c708f01d2eb124704973beffab205e292f5287a10fc4a101f8d68706");
const PROGRAM: &str = if cfg!(windows) { "ludusavi.exe" } else { "ludusavi" };

type Res<T> = Result<T, String>;

/// A game in what Ludusavi answers.
type Answer = Map<String, Value>;

/// What the window shows of a game: its history file.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct History {
    key: String,
    path: Option<String>,
    at: Option<String>,
    active: String,
    branches: Vec<Branch>,
    versions: Vec<Version>,
}

#[derive(Serialize, Deserialize)]
struct Version {
    #[serde(flatten)]
    copy: Copy,
    #[serde(flatten)]
    mark: Mark,
}

#[derive(Clone, Default)]
struct Summary {
    count: usize,
    last: Option<String>,
    bytes: u64,
    path: Option<String>,
    branches: usize,
    moved: bool,
    tags: Vec<String>,
}

impl Summary {
    fn put(self, g: &mut Game) {
        (g.count, g.last, g.bytes, g.path, g.branches, g.moved, g.tags) = (self.count, self.last, self.bytes, self.path, self.branches.max(1), self.moved, self.tags);
    }
}

pub struct Engine {
    pub store: Store,
    systems: Systems,
    /// one thing at a time between the watcher and what the window asks
    one: Mutex<()>,
    /// the settings do not wait for a scan
    settings: Mutex<()>,
}

fn files(answer: &Value) -> impl Iterator<Item = (&String, &Value)> {
    answer["files"].as_object().into_iter().flatten()
}

/// Files Ludusavi could not copy or restore.
fn failed(answer: &Answer) -> Vec<String> {
    answer.iter().flat_map(|(k, g)| files(g).filter(|(_, f)| f["failed"] == true).map(move |(f, _)| format!("{k}: {f}"))).collect()
}

/// Brackets in a path are wildcards for Ludusavi.
fn literal(path: &str) -> String {
    let path = if cfg!(windows) { path.replace('\\', "/") } else { path.to_string() };
    path.chars().flat_map(|c| if "[]*?".contains(c) { vec!['[', c, ']'] } else { vec![c] }).collect()
}

fn same_path(a: &Path, b: &Path) -> bool {
    a == b || matches!((fs::canonicalize(a), fs::canonicalize(b)), (Ok(a), Ok(b)) if a == b)
}

/// Without links, even if (its end) does not exist yet: `canonicalize` alone would leave it as it was, and nothing would
/// seem to be inside anything.
fn real(p: &Path) -> PathBuf {
    match (fs::canonicalize(p), p.parent(), p.file_name()) {
        (Ok(r), ..) => r,
        (_, Some(up), Some(name)) => real(up).join(name),
        _ => p.into(),
    }
}

fn when(text: &str) -> Option<chrono::DateTime<chrono::Utc>> {
    chrono::DateTime::parse_from_rfc3339(text).ok().map(|d| d.to_utc())
}

/// A program without a window nor the AppImage's libraries.
fn program(path: &Path) -> Command {
    #[cfg(target_os = "linux")]
    {
        // with low priority: there may be a game open
        let mut c = crate::linux::system("nice");
        c.args(["-n", "10"]).arg(path);
        c
    }
    #[cfg(not(target_os = "linux"))]
    {
        let mut c = Command::new(path);
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
        c.stdin(Stdio::null());
        c
    }
}

impl Engine {
    pub fn new(data: PathBuf, home: PathBuf) -> Self {
        let _ = fs::create_dir_all(&data);
        Engine { store: Store { data, home: home.clone() }, systems: Systems { home }, one: Mutex::new(()), settings: Mutex::new(()) }
    }

    /// What the window asks (the same requests as engine/action.ps1). The error is left for the window too.
    pub fn request(&self, r: &Value) -> Res<()> {
        self.store.error("");
        let text = |name: &str| r[name].as_str().unwrap_or_default().to_string();
        let (key, on) = (text("Key"), r["On"] == true);
        let done = match r["Action"].as_str().unwrap_or_default() {
            "scan" => self.scan(),
            "backup" => self.point(&key, r),
            "restore" => self.restore(&key, &text("Version"), text("Branch").trim(), r["Fork"] == true),
            "edit" => self.edit(&key, |t| t.describe(&text("Version"), r)),
            "branch" => self.edit(&key, |t| {
                let (id, name) = (text("Branch"), text("Name"));
                if let Some(b) = t.branches.iter_mut().find(|b| b.id == id && !name.trim().is_empty()) {
                    b.name = name.trim().into();
                }
                Ok(())
            }),
            "bring" => self.bring(&key, Path::new(&text("Store")), &text("Version"), text("Device").trim()),
            "delete" => self.delete(&key, &text("Version")),
            "ignore" => self.list("Ignored", &key, on),
            "rename" => self.rename(&key, text("Name").trim()),
            "set" => match (r["Name"].as_str(), r["Value"].as_u64().or_else(|| r["Value"].as_str()?.parse().ok())) {
                (Some("Versions"), Some(n)) => self.set(|c| c.versions = n.clamp(1, 2000) as u32),
                (Some("Interval"), Some(n)) => self.set(|c| c.interval = n.clamp(1, 10_000) as u32),
                _ => Err(format!("Ajuste desconocido: {}", text("Name"))),
            },
            "list" => self.list(&text("List"), &text("Value"), on),
            "custom" if on => self.add_folder(&text("Path")),
            "custom" => self.set(|c| c.custom.retain(|x| x.name != text("Name"))),
            "folder" => self.move_folder(&text("Folder")),
            other => Err(format!("Encargo desconocido: {other}")),
        };
        if let Err(e) = &done {
            self.store.error(e);
        }
        done
    }

    fn locked<T>(&self, text: &str, run: impl FnOnce() -> Res<T>) -> Res<T> {
        let _one = self.one.lock().unwrap_or_else(|e| e.into_inner());
        self.store.busy(Some(text));
        let out = run();
        self.store.busy(None);
        out
    }

    /// Waits for what is being done (a copy, a restore) to end: before the process does.
    #[cfg(target_os = "linux")]
    pub fn finish(&self) {
        drop(self.one.lock());
    }

    // ---- the settings ----

    fn set(&self, change: impl FnOnce(&mut Config)) -> Res<()> {
        let _one = self.settings.lock().unwrap_or_else(|e| e.into_inner());
        self.store.change_config(change)
    }

    fn list(&self, list: &str, value: &str, on: bool) -> Res<()> {
        if !matches!(list, "Off" | "EmuFolders" | "Ignored") {
            return Err(format!("Lista desconocida: {list}"));
        }
        self.set(|c| {
            let items = match list {
                "Off" => &mut c.off,
                "Ignored" => &mut c.ignored,
                _ => &mut c.emu_folders,
            };
            items.retain(|x| x != value);
            if on {
                items.push(value.into());
            }
        })
    }

    /// A game that is not found by itself: the folder of its saves.
    fn add_folder(&self, path: &str) -> Res<()> {
        let dir = Path::new(path);
        if dir.parent().is_none() || same_path(dir, &self.store.home) {
            return Err("Elige la carpeta de las partidas, no un disco entero.".into());
        }
        if !dir.is_dir() {
            return Err("Esa carpeta no existe.".into());
        }
        let custom = self.store.config()?.custom;
        if custom.iter().any(|c| same_path(Path::new(&c.path), dir)) {
            return Err("Esa carpeta ya está añadida.".into());
        }
        let taken: HashSet<String> = self.store.state().games.into_iter().map(|g| g.key).chain(custom.into_iter().map(|c| c.name)).collect();
        let base = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let name = std::iter::once(base.clone()).chain((2..).map(|i| format!("{base} ({i})"))).find(|n| !taken.contains(n)).unwrap();
        self.set(|c| c.custom.push(Custom { name, path: path.into() }))
    }

    /// A name given by hand: of some emulators only the game's code is known.
    fn rename(&self, key: &str, name: &str) -> Res<()> {
        if name.is_empty() {
            return Ok(());
        }
        self.locked("Guardando el cambio...", || {
            self.set(|c| {
                c.names.insert(key.into(), name.into());
            })?;
            let mut s = self.store.state();
            for g in s.games.iter_mut().filter(|g| g.key == key) {
                g.name = name.into();
            }
            self.store.write("state.json", &s)
        })
    }

    // ---- Ludusavi ----

    fn engine_dir(&self) -> PathBuf {
        self.store.data.join("engine")
    }

    /// Downloaded the first time (or when its version changes), and checked to be exactly the one expected.
    fn ludusavi(&self) -> Res<PathBuf> {
        let bin = self.store.data.join("bin");
        let (exe, mark) = (bin.join(PROGRAM), bin.join("version.txt"));
        if exe.is_file() && fs::read_to_string(&mark).is_ok_and(|v| v.trim() == VERSION) {
            return Ok(exe);
        }
        let busy: Option<Value> = self.store.read("busy.json").ok().flatten();
        self.store.busy(Some("Descargando Ludusavi..."));
        let tmp = self.store.data.join(format!("ludusavi-{}", std::process::id()));
        let run = || -> Res<()> {
            fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
            let no = |e: String| format!("No se ha podido descargar Ludusavi, que hace falta para guardar las partidas. ¿Hay internet? ({e})");
            let url = format!("https://github.com/mtkennerly/ludusavi/releases/download/v{VERSION}/{}", PACKAGE.0);
            let res = ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(20)).timeout_read(Duration::from_secs(60)).build().get(&url).call().map_err(|e| no(e.to_string()))?;
            let mut bytes = vec![];
            std::io::Read::read_to_end(&mut std::io::Read::take(res.into_reader(), 200 << 20), &mut bytes).map_err(|e| no(e.to_string()))?;
            use sha2::Digest;
            if sha2::Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect::<String>() != PACKAGE.1 {
                return Err("La descarga de Ludusavi no es la esperada. No se ha instalado.".into());
            }
            let pack = tmp.join(PACKAGE.0);
            fs::write(&pack, bytes).map_err(|e| e.to_string())?;
            let ok = program(Path::new("tar")).arg("-xf").arg(&pack).arg("-C").arg(&tmp).status().is_ok_and(|s| s.success());
            if !ok || !tmp.join(PROGRAM).is_file() {
                return Err("No se ha podido descomprimir Ludusavi.".into());
            }
            fs::create_dir_all(&bin).and_then(|_| fs::rename(tmp.join(PROGRAM), &exe)).and_then(|_| fs::write(&mark, VERSION)).map_err(|e| e.to_string())
        };
        let out = run();
        let _ = fs::remove_dir_all(&tmp);
        self.store.busy(busy.as_ref().and_then(|b| b["Text"].as_str()));
        out.map(|_| exe)
    }

    fn call(&self, args: &[&str], keys: &[String]) -> Res<String> {
        let exe = self.ludusavi()?;
        let mut c = program(&exe);
        // Reading its list of games (17 MB) takes it almost a second, and is only needed to look for saves: with the
        // copies there are, a configuration apart without it
        if args[0] == "backup" {
            // (the tests, without its list: it would look at the real games of whoever runs them)
            c.arg("--config").arg(self.engine_dir()).arg(if cfg!(test) { "--no-manifest-update" } else { "--try-manifest-update" });
        } else {
            c.arg("--config").arg(self.lite()?).arg("--no-manifest-update");
        }
        c.args(args);
        if !keys.is_empty() {
            c.arg("--").args(keys);
        }
        let mut child = c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("Ludusavi no arranca: {e}"))?;
        let reader = |mut r: Box<dyn std::io::Read + Send>| {
            std::thread::spawn(move || {
                let mut b = vec![];
                let _ = r.read_to_end(&mut b);
                String::from_utf8_lossy(&b).into_owned()
            })
        };
        let out = reader(Box::new(child.stdout.take().unwrap()));
        let err = reader(Box::new(child.stderr.take().unwrap()));
        let start = Instant::now();
        let status = loop {
            match child.try_wait().map_err(|e| e.to_string())? {
                Some(s) => break s,
                None if start.elapsed() > Duration::from_secs(900) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err("Ludusavi no ha respondido a tiempo.".into());
                }
                None => std::thread::sleep(Duration::from_millis(20)),
            }
        };
        let (out, err) = (out.join().unwrap_or_default(), err.join().unwrap_or_default());
        // (with games that failed it also ends with an error, and the answer says which)
        if out.trim().is_empty() && !status.success() {
            return Err(format!("Ludusavi ha fallado: {}", err.trim()));
        }
        Ok(out)
    }

    fn ask(&self, args: &[&str], keys: &[String]) -> Res<Answer> {
        let text = self.call(args, keys)?;
        if text.trim().is_empty() {
            return Ok(Map::new());
        }
        let mut v: Value = serde_json::from_str(&text).map_err(|e| format!("No se entiende la respuesta de Ludusavi: {e}"))?;
        Ok(match v["games"].take() {
            Value::Object(games) => games,
            _ => Map::new(),
        })
    }

    fn lite(&self) -> Res<PathBuf> {
        let dir = self.engine_dir().join("lite");
        let folder = self.store.config()?.folder;
        let config = json!({ "release": { "check": false }, "manifest": { "enable": false }, "backup": { "path": folder }, "restore": { "path": folder }, "cloud": { "synchronize": false } });
        store::write(&dir.join("config.yaml"), &config.to_string())?;
        Ok(dir)
    }

    /// Looks for stores and emulators and writes Ludusavi's configuration. `skip`: games not copied this time.
    fn prepare(&self, skip: &[String]) -> Res<(Config, Found)> {
        let c = self.store.config()?;
        let found = self.systems.find(&self.store, &c.emu_folders);
        let on = |id: &str| !c.off.iter().any(|o| o == id);
        let mut custom: Vec<Value> = vec![];
        for e in found.emulators.iter().filter(|e| on(&e.system.id)) {
            custom.extend(e.games.iter().map(|g| json!({ "name": g.key, "files": g.files.iter().map(|f| literal(&f.to_string_lossy())).collect::<Vec<_>>() })));
        }
        if on("custom") {
            custom.extend(c.custom.iter().map(|x| json!({ "name": x.name, "files": [literal(&x.path)] })));
        }
        let roots: Vec<Value> = found.stores.iter().filter(|s| on(&s.system.id)).flat_map(|s| s.roots.iter().map(|(store, path)| json!({ "store": store, "path": path }))).collect();
        // Games of the stores turned off are also found by their saves in Documents and the like
        let off = self.store.state().games.into_iter().filter(|g| !on(&g.system)).map(|g| g.key);
        let ignored: BTreeSet<String> = c.ignored.iter().chain(skip).cloned().chain(off).collect();
        // Each whole copy carries up to 9 behind with only what changes, which go with it when deleted: with one more
        // there are always, at least, the versions chosen
        let config = json!({
            "release": { "check": false },
            "manifest": { "enable": !cfg!(test) },
            "roots": roots,
            "customGames": custom,
            "backup": {
                "path": c.folder, "ignoredGames": ignored,
                "filter": { "excludeStoreScreenshots": true, "ignoredPaths": ["**/*.log"] },
                "format": { "chosen": "zip", "zip": { "compression": "deflate" } },
                "retention": { "full": (c.versions.div_ceil(10) + 1).min(255), "differential": 9 },
            },
            "restore": { "path": c.folder },
            "cloud": { "synchronize": false },
        });
        store::write(&self.engine_dir().join("config.yaml"), &config.to_string())?; // JSON is YAML too
        Ok((c, found))
    }

    // ---- the history ----

    fn timeline_path(&self, key: &str) -> Res<PathBuf> {
        Ok(Path::new(&self.store.config()?.folder).join(".partidas").join(history_name(key)))
    }

    /// (broken, better to stop than to lose names and branches)
    fn timeline(&self, key: &str) -> Res<Timeline> {
        Ok(store::read(&self.timeline_path(key)?)?.unwrap_or_else(|| Timeline::fresh(key)))
    }

    fn save_timeline(&self, t: &Timeline) -> Res<()> {
        store::write(&self.timeline_path(&t.key)?, &serde_json::to_string(t).map_err(|e| e.to_string())?)
    }

    fn history(&self, key: &str) -> Res<Option<History>> {
        self.store.read(&format!("history/{}", history_name(key)))
    }

    fn lock_copy(&self, key: &str, version: &str, on: bool) -> Res<()> {
        self.call(&["backups", "edit", if on { "--lock" } else { "--unlock" }, "--backup", version], &[key.into()]).map(|_| ())
    }

    /// Writes down the versions there are of those games (or of all): key -> summary.
    fn histories(&self, keys: &[String], hold: Option<&str>) -> Res<HashMap<String, Summary>> {
        let mut out = HashMap::new();
        if !Path::new(&self.store.config()?.folder).is_dir() {
            return Ok(out);
        }
        for (key, g) in self.ask(&["backups", "--api"], keys)? {
            let path = g["backupPath"].as_str().unwrap_or_default().to_string();
            let mut list: Vec<Copy> = g["backups"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|b| {
                    let id = b["name"].as_str().unwrap_or_default().to_string();
                    let bytes = fs::metadata(Path::new(&path).join(&id)).map(|m| m.len()).unwrap_or(0);
                    Copy { bytes, when: b["when"].as_str().unwrap_or_default().into(), locked: b["locked"] == true, id }
                })
                .collect();
            if list.is_empty() {
                continue;
            }
            list.sort_by_key(|c| std::cmp::Reverse(when(&c.when)));
            let t = self.timeline(&key)?;
            let sum = self.write_history(list, Some(path), t, hold)?;
            out.insert(key, sum);
        }
        Ok(out)
    }

    /// The timeline up to date, and the game's history for the window.
    fn write_history(&self, mut list: Vec<Copy>, path: Option<String>, mut t: Timeline, hold: Option<&str>) -> Res<Summary> {
        t.sync(&list);
        let keep = t.locks(&list, hold);
        for v in list.iter_mut() {
            let want = keep.contains(&v.id);
            if v.locked != want {
                self.lock_copy(&t.key, &v.id, want)?;
                v.locked = want;
            }
        }
        self.save_timeline(&t)?;
        let mut tags: Vec<String> = vec![];
        for tag in list.iter().filter_map(|v| t.versions.get(&v.id)).flat_map(|m| &m.tags) {
            if !tags.contains(tag) {
                tags.push(tag.clone());
            }
        }
        let first = list.first();
        let sum = Summary {
            count: list.len(),
            last: first.map(|v| v.when.clone()),
            bytes: list.iter().map(|v| v.bytes).sum(),
            path: path.clone(),
            branches: t.branches.len(),
            moved: first.map(|v| &v.id) != t.at.as_ref(),
            tags,
        };
        let versions = list.into_iter().map(|copy| Version { mark: t.versions.get(&copy.id).cloned().unwrap_or_default(), copy }).collect();
        let name = format!("history/{}", history_name(&t.key));
        self.store.write(&name, &History { key: t.key, path, at: t.at, active: t.active, branches: t.branches, versions })?;
        Ok(sum)
    }

    /// Changes something of a game's timeline (names, tags…) without looking at its saves again.
    fn edit(&self, key: &str, change: impl FnOnce(&mut Timeline) -> Res<()>) -> Res<()> {
        self.locked("Guardando el cambio...", || {
            let h = self.history(key)?.filter(|h| !h.versions.is_empty()).ok_or("Ese juego no tiene versiones todavía.")?;
            let mut t = self.timeline(key)?;
            change(&mut t)?;
            let sum = self.write_history(h.versions.into_iter().map(|v| v.copy).collect(), h.path, t, None)?;
            let mut s = self.store.state();
            if let Some(g) = s.games.iter_mut().find(|g| g.key == key) {
                sum.put(g);
            }
            self.store.write("state.json", &s)
        })
    }

    /// Adds to the games known the result of a copy and its versions.
    fn merge(&self, games: Vec<Game>, config: &Config, found: &Found, answer: &Answer, mut sums: HashMap<String, Summary>) -> Vec<Game> {
        let mut out: Vec<Game> = games;
        let mut emu = HashMap::new();
        for e in &found.emulators {
            for g in &e.games {
                emu.insert(g.key.as_str(), (e, g));
            }
        }
        let keys: BTreeSet<String> = answer.keys().chain(sums.keys()).cloned().collect();
        for key in keys {
            let list: Vec<&str> = answer.get(&key).into_iter().flat_map(|g| files(g).map(|(f, _)| f.as_str())).collect();
            let sum = sums.remove(&key);
            if sum.is_none() && list.is_empty() {
                continue;
            }
            let at = out.iter().position(|g| g.key == key);
            let old = at.map(|i| out[i].clone());
            let mut g = Game { key: key.clone(), history: history_name(&key), kind: "game".into(), branches: 1, ..Default::default() };
            if let Some((e, save)) = emu.get(key.as_str()) {
                let console = e.system.console.clone().unwrap_or_default();
                (g.name, g.system, g.label, g.platform) = (save.name.clone(), e.system.id.clone(), format!("{console}  ·  {}", e.system.name), console);
                if save.id == "perfiles" {
                    g.kind = "system".into();
                }
            } else if config.custom.iter().any(|c| c.name == key) {
                (g.name, g.system, g.label) = (key.clone(), "custom".into(), "Carpeta tuya".into());
            } else if let (true, Some(old)) = (list.is_empty(), &old) {
                (g.name, g.system, g.label, g.platform, g.kind) = (old.name.clone(), old.system.clone(), old.label.clone(), old.platform.clone(), old.kind.clone());
            } else {
                g.system = found.store_of(&key, &list);
                g.label = found.stores.iter().find(|s| s.system.id == g.system).map(|s| s.system.name.clone()).unwrap_or_else(|| "PC".into());
                g.name = key.clone();
            }
            if g.platform.is_empty() {
                g.platform = g.label.clone();
            }
            if let Some(mine) = config.names.get(&key) {
                g.name = mine.clone();
            }
            g.dirs = if list.is_empty() {
                old.map(|o| o.dirs).unwrap_or_default()
            } else {
                list.iter().filter_map(|f| Path::new(f).parent()).map(|d| d.to_string_lossy().into_owned()).collect::<BTreeSet<_>>().into_iter().collect()
            };
            // (Syncthing leaves this folder at the top of the ones it syncs)
            g.synced = g.dirs.iter().any(|d| fs::canonicalize(d).is_ok_and(|d| d.ancestors().any(|a| a.join(".stfolder").exists())));
            if let Some(sum) = sum {
                sum.put(&mut g);
            }
            match at {
                Some(i) => out[i] = g,
                None => out.push(g),
            }
        }
        out
    }

    fn log_result(&self, answer: &Answer, games: &[Game]) {
        for (key, g) in answer {
            if g["decision"] != "Processed" {
                continue;
            }
            let what = match g["change"].as_str() {
                Some("New") => "primera copia",
                Some("Different") => "versión nueva",
                _ => continue,
            };
            let name = games.iter().find(|x| x.key == *key).map(|x| x.name.as_str()).unwrap_or(key);
            self.store.log(&format!("{name}: {what}"));
        }
        for f in failed(answer) {
            self.store.log(&format!("No se ha podido copiar: {f}"));
        }
    }

    // ---- copying ----

    fn make_folder(&self, c: &Config) -> Res<()> {
        fs::create_dir_all(&c.folder).map_err(|e| format!("No se puede usar la carpeta de las copias, {}: {e}", c.folder))?;
        others::claim(Path::new(&c.folder), &device_name())
    }

    /// Looks for systems and games and copies whatever has changed.
    pub fn scan(&self) -> Res<()> {
        self.locked("Buscando partidas...", || {
            let (mut c, mut found) = self.prepare(&[])?;
            let mut still = vec![];
            for g in self.store.state().games {
                if g.moved && !c.ignored.contains(&g.key) && self.unplayed(&g.key)? {
                    still.push(g.key);
                }
            }
            if !still.is_empty() {
                (c, found) = self.prepare(&still)?;
            }
            self.make_folder(&c)?;
            let answer = self.ask(&["backup", "--force", "--no-cloud-sync", "--api"], &[])?;
            let sums = self.histories(&[], None)?;
            let mut games = self.store.state().games;
            // What has no saves nor copies any more (the folder of the copies was changed…) is forgotten
            games.retain(|g| sums.contains_key(&g.key) || answer.contains_key(&g.key) || c.ignored.contains(&g.key) || c.off.contains(&g.system));
            for g in games.iter_mut().filter(|g| !sums.contains_key(&g.key)) {
                (g.count, g.last, g.bytes, g.path) = (0, None, 0, None);
            }
            let games = self.merge(games, &c, &found, &answer, sums);
            self.log_result(&answer, &games);
            let systems: Vec<System> = found.stores.into_iter().map(|s| s.system).chain(found.emulators.into_iter().map(|e| e.system)).collect();
            self.store.write("state.json", &State { last_scan: Some(chrono::Utc::now().to_rfc3339()), systems, games })
        })
    }

    /// After going back to a version, Ludusavi would see «changes» against the last copy although nothing was played, and
    /// would keep it again. Whether what the game has is exactly the version it is at.
    fn unplayed(&self, key: &str) -> Res<bool> {
        let Some(at) = self.timeline(key)?.at else { return Ok(false) };
        let plan = self.ask(&["restore", "--preview", "--force", "--no-cloud-sync", "--api", "--backup", &at], &[key.into()])?;
        let Some(plan) = plan.get(key).filter(|p| p["change"] == "Same") else { return Ok(false) };
        Ok(self.live(key)?.iter().all(|f| plan["files"].get(f).is_some()))
    }

    /// The files of saves the game has now.
    fn live(&self, key: &str) -> Res<Vec<String>> {
        let r = self.ask(&["backup", "--preview", "--force", "--no-cloud-sync", "--api"], &[key.into()])?;
        Ok(r.get(key).into_iter().flat_map(files).filter(|(_, f)| f["change"] != "Removed").map(|(f, _)| f.clone()).collect())
    }

    /// Copies only those games.
    pub fn backup(&self, keys: &[String]) -> Res<()> {
        self.locked("Guardando partidas...", || self.copy(keys, None).map(|_| ()))
    }

    fn copy(&self, keys: &[String], hold: Option<&str>) -> Res<Answer> {
        let (c, found) = self.prepare(&[])?;
        self.make_folder(&c)?;
        let moved: HashSet<String> = self.store.state().games.into_iter().filter(|g| g.moved).map(|g| g.key).collect();
        let mut todo = vec![];
        for k in keys {
            if !moved.contains(k) || !self.unplayed(k)? {
                todo.push(k.clone());
            }
        }
        if todo.is_empty() {
            return Ok(Map::new());
        }
        let answer = self.ask(&["backup", "--force", "--no-cloud-sync", "--api"], &todo)?;
        let games = self.update(&todo, &c, &found, &answer, hold)?;
        self.log_result(&answer, &games);
        Ok(answer)
    }

    fn update(&self, keys: &[String], c: &Config, found: &Found, answer: &Answer, hold: Option<&str>) -> Res<Vec<Game>> {
        let sums = self.histories(keys, hold)?;
        let mut s = self.store.state();
        s.games = self.merge(s.games, c, found, answer, sums);
        self.store.write("state.json", &s)?;
        Ok(s.games)
    }

    /// Copies now and, if asked, names the point it is left at (even if nothing had changed).
    fn point(&self, key: &str, info: &Value) -> Res<()> {
        self.backup(&[key.into()])?;
        if info["Name"].as_str().is_none_or(str::is_empty) && info["Tags"].as_array().is_none_or(Vec::is_empty) {
            return Ok(());
        }
        self.edit(key, |t| {
            let at = t.at.clone().unwrap_or_default();
            t.describe(&at, &json!({ "Name": info["Name"], "Tags": info["Tags"] }))
        })
    }

    /// Leaves a game's saves exactly as they were in that version. First it copies the ones there are, to be able to undo it.
    /// `fork`: go on from there in a new branch, even if it is the end of its own.
    fn restore(&self, key: &str, version: &str, branch: &str, fork: bool) -> Res<()> {
        self.locked("Volviendo a la versión elegida...", || {
            let state = self.store.state();
            let gone = "Esa versión ya no existe.";
            let game = state.games.iter().find(|g| g.key == key).ok_or(gone)?;
            let target = self.history(key)?.and_then(|h| h.versions.into_iter().find(|v| v.copy.id == version)).ok_or(gone)?;
            if let Some(open) = self.systems.open(game, &state.systems) {
                return Err(format!("{open} está abierto. Ciérralo y vuelve a intentarlo."));
            }
            // Locked meanwhile: copying what there is now could delete it for being the oldest
            self.lock_copy(key, version, true)?;
            let done = self.go_back(key, version, branch, fork);
            let after = self.prepare(&[]).and_then(|(c, found)| self.update(&[key.into()], &c, &found, &Map::new(), None));
            let extra = done?;
            after?;
            let date = when(&target.copy.when).map(|d| d.with_timezone(&chrono::Local).format("%d/%m/%Y, %H:%M").to_string()).unwrap_or_default();
            let bin = if extra > 0 { format!(" ({extra} archivos posteriores a la papelera)") } else { String::new() };
            self.store.log(&format!("{}: partidas devueltas a la versión de {date}{bin}", game.name));
            Ok(())
        })
    }

    fn go_back(&self, key: &str, version: &str, branch: &str, fork: bool) -> Res<usize> {
        let keys = [key.to_string()];
        if let Some(f) = failed(&self.copy(&keys, Some(version))?).first() {
            return Err(format!("No se ha cambiado nada: no se han podido copiar antes las partidas de ahora ({f})."));
        }
        let live = self.live(key)?;
        let plan = self.ask(&["restore", "--preview", "--force", "--no-cloud-sync", "--api", "--backup", version], &keys)?;
        let keep: HashSet<String> = plan.get(key).into_iter().flat_map(files).map(|(f, _)| f.clone()).collect();
        let registry = plan.get(key).and_then(|g| g["registry"].as_object()).is_some_and(|r| !r.is_empty());
        if keep.is_empty() && !registry {
            return Err("Esa versión no se puede leer. No se ha cambiado nada.".into());
        }
        let r = self.ask(&["restore", "--force", "--no-cloud-sync", "--api", "--backup", version], &keys)?;
        if let Some(f) = failed(&r).first() {
            return Err(format!("No se han podido restaurar todos los archivos ({f}). La versión de antes está en el historial."));
        }
        if !r.contains_key(key) {
            return Err("Ludusavi no ha restaurado nada. La versión de antes está en el historial.".into());
        }
        // Ludusavi leaves what was made after that version (and the game would load, say, the newest autosave). It goes to
        // the bin, and it is in the copy just made
        let mut extra = 0;
        for f in live.iter().filter(|f| !keep.contains(*f)) {
            let path = Path::new(f);
            if path.is_file() {
                to_bin(path).map_err(|e| format!("No se ha podido quitar {f}, que es posterior a esa versión: {e}"))?;
                extra += 1;
            }
        }
        let list: Vec<Copy> = self.history(key)?.into_iter().flat_map(|h| h.versions).map(|v| v.copy).collect();
        let mut t = self.timeline(key)?;
        t.go(&list, version, branch, fork);
        self.save_timeline(&t)?;
        Ok(extra)
    }

    // ---- other devices, and deleting ----

    /// What the other devices that share the folder have of a game.
    pub fn elsewhere(&self, key: &str) -> Value {
        self.store.config().map(|c| others::list(Path::new(&c.folder), key)).unwrap_or(json!([]))
    }

    /// The saves of a version of another device, here. What there is now is copied before, and the result after.
    /// What only this device has stays.
    fn bring(&self, key: &str, from: &Path, version: &str, device: &str) -> Res<()> {
        self.locked("Trayendo la partida del otro equipo...", || {
            let state = self.store.state();
            if let Some(open) = state.games.iter().find(|g| g.key == key).and_then(|g| self.systems.open(g, &state.systems)) {
                return Err(format!("{open} está abierto. Ciérralo y vuelve a intentarlo."));
            }
            let items = others::files(Path::new(&self.store.config()?.folder), from, key, version)?;
            let keys = [key.to_string()];
            if let Some(f) = failed(&self.copy(&keys, None)?).first() {
                return Err(format!("No se ha cambiado nada: no se han podido copiar antes las partidas de ahora ({f})."));
            }
            let live = self.live(key)?;
            let places = others::place(&items, &live, self.systems.prefix(key, &live).as_deref());
            if places.is_empty() {
                return Err("Todavía no se sabe dónde guarda este juego en este equipo. Ábrelo una vez, crea una partida y vuelve a intentarlo.".into());
            }
            others::write(&items, &places)?;
            // Ludusavi names its copies by the second: in the same one, this would overwrite the one just made
            std::thread::sleep(Duration::from_millis(1100));
            self.copy(&keys, None)?;
            self.store.log(&format!("{key}: traída de {device} la versión {version} ({} archivos)", places.len()));
            Ok(())
        })?;
        self.edit(key, |t| {
            let at = t.at.clone().unwrap_or_default();
            if t.versions.get(&at).is_some_and(|m| m.name.is_empty()) {
                t.describe(&at, &json!({ "Name": format!("Traída de {device}") }))?;
            }
            Ok(())
        })
    }

    /// Deletes a copy for good. Not the one the game is at: the next look would make it again.
    fn delete(&self, key: &str, version: &str) -> Res<()> {
        self.locked("Borrando la copia...", || {
            let h = self.history(key)?.ok_or("Esa versión ya no existe.")?;
            if h.at.as_deref() == Some(version) {
                return Err("El juego está en este punto. Vuelve antes a otro y luego borra este.".into());
            }
            others::delete(Path::new(h.path.as_deref().ok_or("Esa versión ya no existe.")?), version)?;
            let sum = self.histories(&[key.into()], None)?.remove(key);
            let mut s = self.store.state();
            if let (Some(g), Some(sum)) = (s.games.iter_mut().find(|g| g.key == key), sum) {
                sum.put(g);
            }
            self.store.write("state.json", &s)
        })
    }

    /// Another folder for the copies. The ones there are get copied to the new one; those of the old one are not deleted.
    fn move_folder(&self, folder: &str) -> Res<()> {
        self.locked("Copiando el historial a la carpeta nueva...", || {
            let old = PathBuf::from(self.store.config()?.folder);
            let mut new = PathBuf::from(folder);
            if !new.is_absolute() {
                return Err("Elige una carpeta.".into());
            }
            if same_path(&old, &new) {
                return Ok(());
            }
            if real(&new).starts_with(real(&old)) || real(&old).starts_with(real(&new)) {
                return Err("La carpeta nueva no puede estar dentro de la actual, ni al revés.".into());
            }
            let entries = |p: &Path| fs::read_dir(p).map(|d| d.flatten().map(|e| e.path()).collect::<Vec<_>>()).unwrap_or_default();
            let has = |p: &Path| entries(p).iter().any(|d| d.join("mapping.yaml").is_file());
            // A folder with other things: one of its own inside
            if !entries(&new).is_empty() && !has(&new) {
                new = new.join("Partidas guardadas");
            }
            // Another device's: one of its own inside, or they would overwrite each other's list
            if others::foreign(&new, &device_name()) {
                new = new.join(others::DEVICES).join(device_name());
            }
            let taken = has(&new);
            fs::create_dir_all(&new).map_err(|e| format!("No se puede usar esa carpeta: {e}"))?;
            if !taken && old.is_dir() {
                copy_tree(&old, &new).map_err(|e| format!("No se ha podido copiar el historial a {}. Se sigue usando {}. ({e})", new.display(), old.display()))?;
            }
            self.set(|c| c.folder = new.display().to_string())?;
            self.store.log(&format!("Las copias van ahora a {}", new.display()));
            Ok(())
        })?;
        self.scan()
    }
}

/// What this device is called, as a folder's name.
fn device_name() -> String {
    #[cfg(target_os = "linux")]
    let name = fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default();
    #[cfg(not(target_os = "linux"))]
    let name = std::env::var("COMPUTERNAME").unwrap_or_default();
    let name: String = name.trim().chars().map(|c| if c.is_alphanumeric() || "-_ ".contains(c) { c } else { '_' }).collect();
    if name.is_empty() { "Este equipo".into() } else { name }
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for e in fs::read_dir(from)? {
        let e = e?;
        // (the other devices' are not this one's to take)
        if e.file_name() == others::DEVICES {
            continue;
        }
        let target = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_tree(&e.path(), &target)?;
        } else {
            fs::copy(e.path(), target)?;
        }
    }
    Ok(())
}

/// (the tests delete for real, so as not to fill the user's bin)
fn to_bin(path: &Path) -> Result<(), String> {
    if cfg!(test) {
        return fs::remove_file(path).map_err(|e| e.to_string());
    }
    trash::delete(path).map_err(|e| e.to_string())
}

/// Steam's folder, for the covers.
#[cfg(not(windows))]
pub fn steam() -> Option<PathBuf> {
    Systems::steam(Path::new(&std::env::var_os("HOME")?))
}

/// Used by systems.rs
type Names = BTreeMap<String, String>;

#[cfg(test)]
mod tests;
