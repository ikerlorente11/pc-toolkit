//! The synced folders: each one has a thread of its own that does a round (engine.rs) when something changes
//! here (Windows tells: ReadDirectoryChangesW, through `notify`; a round two seconds after the last change), when
//! the cloud changed (its folder's etag, looked at every 30 seconds), when asked, and every hour anyway.

#[cfg(test)]
mod e2e;
mod engine;
mod journal;
mod reconcile;
mod scan;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::State;

pub use journal::Journal;
pub use engine::local_path;
pub use scan::{ignored_name, slashes};

use crate::config::{Mode, Pair};
use crate::dav::{self, DavError};
use crate::Core;

const REMOTE_EVERY: Duration = Duration::from_secs(30);
const FULL_EVERY: Duration = Duration::from_secs(3600);
const SETTLE: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// up to date
    #[default]
    Idle,
    Syncing,
    Paused,
    /// waiting for the account (not connected, or its password refused)
    Waiting,
    /// the cloud does not answer: later
    Offline,
    Error,
    /// deletions held back until the user says
    Confirm,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct Status {
    pub phase: Phase,
    pub message: Option<String>,
    pub last_sync: Option<i64>,
    pub done: usize,
    pub todo: usize,
    pub files: usize,
    pub bytes: u64,
    /// this PC's copies set aside in conflicts, still in the folder
    pub conflicts: Vec<String>,
    pub failures: Vec<(String, String)>,
    pub skipped: Vec<(String, String)>,
    /// deletions held back: on this PC (deleted on the cloud), and on the cloud (deleted here)
    pub confirm_here: Vec<String>,
    pub confirm_there: Vec<String>,
}

#[derive(Default)]
struct Flags {
    /// something changed here
    dirty: bool,
    last_event: Option<Instant>,
    /// a round now, whole
    force: bool,
    stop: bool,
    /// the deletions held back may go
    confirmed: bool,
    /// another round at this time (files being written)
    again_at: Option<Instant>,
}

struct Runner {
    flags: Mutex<Flags>,
    wake: Condvar,
    status: Mutex<Status>,
    watcher: Mutex<Option<notify::RecommendedWatcher>>,
}

impl Runner {
    fn poke(&self, f: impl FnOnce(&mut Flags)) {
        f(&mut self.flags.lock().unwrap());
        self.wake.notify_all();
    }
}

pub struct Manager {
    journal: Option<Journal>,
    runners: Mutex<HashMap<u64, Arc<Runner>>>,
}

impl Manager {
    pub fn new(db: &Path) -> Self {
        Manager { journal: Journal::open(db).ok(), runners: Mutex::new(HashMap::new()) }
    }

    pub fn wake_all(&self) {
        for r in self.runners.lock().unwrap().values() {
            r.poke(|f| f.force = true);
        }
    }

    fn runner(&self, id: u64) -> Option<Arc<Runner>> {
        self.runners.lock().unwrap().get(&id).cloned()
    }

    pub fn statuses(&self) -> HashMap<u64, Status> {
        self.runners.lock().unwrap().iter().map(|(id, r)| (*id, r.status.lock().unwrap().clone())).collect()
    }
}

/// A thread for every synced folder.
pub fn start(core: Arc<Core>) {
    for pair in core.store.get().pairs {
        spawn(&core, pair.id);
    }
}

fn spawn(core: &Arc<Core>, id: u64) {
    let runner = Arc::new(Runner { flags: Mutex::new(Flags { force: true, ..Default::default() }), wake: Condvar::new(), status: Mutex::new(Status::default()), watcher: Mutex::new(None) });
    core.sync.runners.lock().unwrap().insert(id, runner.clone());
    let core = core.clone();
    std::thread::spawn(move || {
        // the icon of El Archivador on the folder of this PC (Explorer, rustyfiles…)
        if let Some(p) = core.store.get().pairs.into_iter().find(|p| p.id == id) {
            crate::folder_icon::set(Path::new(&p.local), p.id);
        }
        run(core, id, runner)
    });
}

/// Windows tells of every change in the folder; a round goes two seconds after the last one.
fn watch(runner: &Arc<Runner>, root: &Path) {
    use notify::Watcher;
    let mut slot = runner.watcher.lock().unwrap();
    if slot.is_some() {
        return;
    }
    let weak = Arc::downgrade(runner);
    let watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        let Ok(event) = res else { return };
        if matches!(event.kind, notify::EventKind::Access(_)) {
            return;
        }
        // the app's own downloads being written are not changes
        if !event.paths.is_empty() && event.paths.iter().all(|p| p.file_name().is_some_and(|n| ignored_name(&n.to_string_lossy()))) {
            return;
        }
        if let Some(r) = weak.upgrade() {
            r.poke(|f| {
                f.dirty = true;
                f.last_event = Some(Instant::now());
            });
        }
    });
    if let Ok(mut w) = watcher {
        if w.watch(root, notify::RecursiveMode::Recursive).is_ok() {
            *slot = Some(w);
        }
    }
}

fn set_status(core: &Core, runner: &Runner, change: impl FnOnce(&mut Status)) {
    change(&mut runner.status.lock().unwrap());
    emit(core);
}

pub fn emit(core: &Core) {
    core.emit("pairs", views(core));
    crate::status::changed(core);
}

fn run(core: Arc<Core>, id: u64, runner: Arc<Runner>) {
    let mut next_remote = Instant::now();
    let mut next_full = Instant::now() + FULL_EVERY;
    let mut last_error: Option<String> = None;
    loop {
        // wait for a reason
        let (full, confirmed) = {
            let mut f = runner.flags.lock().unwrap();
            loop {
                if f.stop {
                    return;
                }
                let now = Instant::now();
                let settled = f.dirty && f.last_event.is_none_or(|t| now >= t + SETTLE);
                let again = f.again_at.is_some_and(|t| now >= t);
                if f.force || settled || again || now >= next_remote || now >= next_full {
                    break;
                }
                let mut until = next_remote.min(next_full);
                if f.dirty {
                    until = until.min(f.last_event.map(|t| t + SETTLE).unwrap_or(now));
                }
                if let Some(t) = f.again_at {
                    until = until.min(t);
                }
                f = runner.wake.wait_timeout(f, until.saturating_duration_since(now).max(Duration::from_millis(50))).unwrap().0;
            }
            let now = Instant::now();
            let full = f.force || f.dirty || f.again_at.is_some_and(|t| now >= t) || now >= next_full;
            f.force = false;
            f.dirty = false;
            f.again_at = None;
            (full, std::mem::take(&mut f.confirmed))
        };
        next_remote = Instant::now() + REMOTE_EVERY;

        let Some(pair) = core.store.get().pairs.into_iter().find(|p| p.id == id) else { return };
        if pair.paused {
            set_status(&core, &runner, |s| {
                s.phase = Phase::Paused;
                s.message = None;
            });
            continue;
        }
        if core.store.get().account.is_none() || core.account.lock().unwrap().refused {
            set_status(&core, &runner, |s| {
                s.phase = Phase::Waiting;
                s.message = Some("Conecta tu cuenta del Archivador".into());
            });
            continue;
        }
        let Some(journal) = core.sync.journal.as_ref() else {
            set_status(&core, &runner, |s| {
                s.phase = Phase::Error;
                s.message = Some("No se pudo abrir el registro de sincronización".into());
            });
            continue;
        };
        let root = PathBuf::from(&pair.local);
        if root.is_dir() {
            watch(&runner, &root);
        }

        // nothing changed here: is anything new on the cloud? (one request)
        if !full {
            let unchanged = core.conn().map_err(engine::Stop::Cloud).and_then(|c| engine::remote_unchanged(&c, &pair, journal));
            match unchanged {
                Ok(true) => continue,
                Ok(false) => {}
                Err(stop) => {
                    stopped(&core, &runner, &pair, stop, &mut last_error);
                    continue;
                }
            }
        }

        set_status(&core, &runner, |s| {
            s.phase = Phase::Syncing;
            s.message = None;
            s.done = 0;
            s.todo = 0;
        });
        let progress = |done: usize, todo: usize| {
            set_status(&core, &runner, |s| {
                s.done = done;
                s.todo = todo;
            })
        };
        match engine::round(&core, &pair, journal, confirmed, &progress) {
            Ok(out) => {
                last_error = None;
                next_full = Instant::now() + FULL_EVERY;
                if out.settling {
                    runner.poke(|f| f.again_at = Some(Instant::now() + Duration::from_secs(4)));
                }
                let label = engine::label(&pair);
                if !out.conflicts.is_empty() {
                    let names: Vec<&str> = out.conflicts.iter().map(|p| p.rsplit('/').next().unwrap_or(p)).collect();
                    crate::notify(&core, &format!("Conflicto en {label}"), &format!("{} cambió aquí y en El Archivador: se guardaron las dos versiones.", names.join(", ")));
                }
                if let Some((here, there)) = &out.held {
                    let was = runner.status.lock().unwrap().phase == Phase::Confirm;
                    if !was {
                        crate::notify(&core, &format!("¿Borrar {} archivos de {label} en El Archivador?", here.len() + there.len()), "Se borraron en este PC. Abre El Archivador para confirmarlo o recuperarlos.");
                    }
                }
                let changes = out.uploaded + out.downloaded + out.deleted + out.moved;
                set_status(&core, &runner, |s| {
                    s.phase = if out.held.is_some() { Phase::Confirm } else { Phase::Idle };
                    s.message = None;
                    s.last_sync = Some(crate::now());
                    s.files = out.files;
                    s.bytes = out.bytes;
                    s.conflicts = out.conflict_copies.clone();
                    s.failures = out.failures.clone();
                    s.skipped = out.skipped.clone();
                    let (here, there) = out.held.clone().unwrap_or_default();
                    s.confirm_here = here;
                    s.confirm_there = there;
                    if changes > 0 || !out.failures.is_empty() {
                        s.message = Some(summary(&out));
                    }
                });
                // something failed: tried again in a minute (the cloud's etags of those folders were not written)
                if !out.failures.is_empty() {
                    runner.poke(|f| f.again_at = Some(Instant::now() + Duration::from_secs(60)));
                }
            }
            Err(stop) => stopped(&core, &runner, &pair, stop, &mut last_error),
        }
    }
}

fn summary(out: &engine::Outcome) -> String {
    let mut parts = Vec::new();
    let n = |k: usize, one: &str, many: &str| if k == 1 { format!("1 {one}") } else { format!("{k} {many}") };
    if out.uploaded > 0 {
        parts.push(n(out.uploaded, "subido", "subidos"));
    }
    if out.downloaded > 0 {
        parts.push(n(out.downloaded, "bajado", "bajados"));
    }
    if out.moved > 0 {
        parts.push(n(out.moved, "movido", "movidos"));
    }
    if out.deleted > 0 {
        parts.push(n(out.deleted, "borrado", "borrados"));
    }
    if !out.failures.is_empty() {
        parts.push(n(out.failures.len(), "pendiente", "pendientes"));
    }
    parts.join(" · ")
}

fn stopped(core: &Core, runner: &Runner, pair: &Pair, stop: engine::Stop, last_error: &mut Option<String>) {
    let (phase, message) = match stop {
        engine::Stop::NoLocal(path) => (Phase::Error, format!("No se encuentra la carpeta {path} (¿un disco sin conectar?). No se toca nada hasta que vuelva.")),
        engine::Stop::NoRemote => (Phase::Error, format!("La carpeta {} ya no está en El Archivador. No se toca nada de este PC.", dav::clean(&pair.remote))),
        engine::Stop::Cloud(DavError::Auth) => (Phase::Waiting, "El Archivador no acepta la contraseña de esta app: vuelve a conectar la cuenta.".into()),
        engine::Stop::Cloud(DavError::Net(_)) => (Phase::Offline, "Sin conexión con El Archivador; se vuelve a intentar sola.".into()),
        engine::Stop::Cloud(e) => (Phase::Error, e.to_string()),
    };
    if phase == Phase::Error && last_error.as_deref() != Some(message.as_str()) {
        crate::notify(core, &format!("{} no se sincroniza", engine::label(pair)), &message);
    }
    *last_error = Some(message.clone());
    set_status(core, runner, |s| {
        s.phase = phase;
        s.message = Some(message);
    });
}

// ---- the window ----

#[derive(Serialize, Clone)]
pub struct PairView {
    #[serde(flatten)]
    pair: Pair,
    status: Status,
}

pub fn views(core: &Core) -> Vec<PairView> {
    let statuses = core.sync.statuses();
    core.store.get().pairs.into_iter().map(|p| PairView { status: statuses.get(&p.id).cloned().unwrap_or_default(), pair: p }).collect()
}

#[tauri::command]
pub fn pairs_get(core: State<'_, Arc<Core>>) -> Vec<PairView> {
    views(&core)
}

fn norm(path: &str) -> String {
    if !cfg!(windows) {
        return format!("{}/", path.trim().trim_end_matches('/'));
    }
    let p = path.trim().trim_end_matches(['\\', '/']).replace('/', "\\").to_lowercase();
    format!("{p}\\")
}

/// A new synced folder. This PC's folder is made if it is not there; the cloud's too. The first round only adds
/// (nothing is deleted on either side: what is on only one side is copied to the other).
#[tauri::command]
pub async fn pair_add(core: State<'_, Arc<Core>>, local: String, space: String, space_name: String, remote: String, mode: Mode, excludes: Vec<String>) -> Result<PairView, String> {
    let core = core.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let local = local.trim().trim_end_matches(['\\', '/']).to_string();
        let path = PathBuf::from(&local);
        if !path.is_absolute() {
            return Err("Elige una carpeta de este PC.".to_string());
        }
        let remote = dav::clean(&remote);
        for p in core.store.get().pairs {
            let (a, b) = (norm(&p.local), norm(&local));
            if a.starts_with(&b) || b.starts_with(&a) {
                return Err(format!("Esa carpeta ya se sincroniza, o está dentro de una que sí ({}).", p.local));
            }
            let (ra, rb) = (format!("{}/", p.remote.trim_end_matches('/')), format!("{}/", remote.trim_end_matches('/')));
            if p.space == space && (ra.starts_with(&rb) || rb.starts_with(&ra)) {
                return Err(format!("Esa carpeta del Archivador ya se sincroniza con {} (o una que la contiene).", p.local));
            }
        }
        std::fs::create_dir_all(&path).map_err(|e| format!("No se pudo crear {local}: {e}"))?;
        let conn = core.conn().map_err(|e| e.to_string())?;
        conn.mkcol_all(&space, &remote).map_err(|e| e.to_string())?;
        let id = core.store.new_id();
        let pair = Pair { id, local, space, space_name, remote, mode, excludes, paused: false, created: crate::now() };
        if let Some(j) = core.sync.journal.as_ref() {
            j.clear(id);
        }
        core.store.update(|c| c.pairs.push(pair.clone()));
        spawn(&core, id);
        emit(&core);
        Ok(PairView { pair, status: Status { phase: Phase::Syncing, ..Default::default() } })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Mode, what is left out, paused. A change of mode or of what is left out lists the whole cloud's folder again.
#[tauri::command]
pub fn pair_update(core: State<'_, Arc<Core>>, id: u64, mode: Mode, excludes: Vec<String>, paused: bool) {
    let relist = core.store.update(|c| {
        let Some(p) = c.pairs.iter_mut().find(|p| p.id == id) else { return false };
        let relist = p.mode != mode || p.excludes != excludes;
        p.mode = mode;
        p.excludes = excludes;
        p.paused = paused;
        relist
    });
    if relist {
        if let Some(j) = core.sync.journal.as_ref() {
            for (path, rec) in j.load(id) {
                if rec.is_dir {
                    j.set_etag(id, &path, "");
                }
            }
        }
    }
    if paused {
        core.transfers.cancel_where(Some(id));
    }
    if let Some(r) = core.sync.runner(id) {
        r.poke(|f| f.force = true);
    }
    emit(&core);
}

/// Stops syncing it. Nothing is deleted on either side.
#[tauri::command]
pub fn pair_remove(core: State<'_, Arc<Core>>, id: u64) {
    if let Some(r) = core.sync.runners.lock().unwrap().remove(&id) {
        r.poke(|f| f.stop = true);
        *r.watcher.lock().unwrap() = None;
    }
    core.transfers.cancel_where(Some(id));
    if let Some(p) = core.store.get().pairs.into_iter().find(|p| p.id == id) {
        crate::folder_icon::clear(Path::new(&p.local), p.id);
    }
    core.store.update(|c| c.pairs.retain(|p| p.id != id));
    if let Some(j) = core.sync.journal.as_ref() {
        j.clear(id);
    }
    emit(&core);
}

#[tauri::command]
pub fn pair_sync_now(core: State<'_, Arc<Core>>, id: u64) {
    if let Some(r) = core.sync.runner(id) {
        r.poke(|f| f.force = true);
    }
}

/// The deletions held back: `true` deletes them; `false` brings them back (what was deleted here comes down from
/// the cloud again, what was deleted there goes up again).
#[tauri::command]
pub fn pair_confirm(core: State<'_, Arc<Core>>, id: u64, delete: bool) {
    let Some(r) = core.sync.runner(id) else { return };
    if !delete {
        let (here, there) = {
            let s = r.status.lock().unwrap();
            (s.confirm_here.clone(), s.confirm_there.clone())
        };
        if let Some(j) = core.sync.journal.as_ref() {
            // forgotten: on the next round they are new on the side that still has them, and copied back (a folder
            // deleted with them is made again: something inside it is being copied, see reconcile::folders)
            for p in here.iter().chain(there.iter()) {
                j.forget(id, p);
            }
        }
    }
    r.poke(|f| {
        f.confirmed = delete;
        f.force = true;
    });
}
