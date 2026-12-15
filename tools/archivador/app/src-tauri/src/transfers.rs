//! The transfers: every upload and download, the ones asked for by hand and the ones of the synced folders, in one
//! queue with a few at a time.
//!
//! - Uploads: one PUT up to 90 MB; TUS in 10 MB pieces above, which survives a cut (the address of the upload is
//!   kept and HEAD says how far it got).
//! - Downloads go to `<name>.~archivador` next to where they end, by ranges from where they stopped, and take the
//!   file's place only when whole, with the cloud's date.
//! - Each one can be paused, resumed and cancelled; all of them too. Speed limits for each direction.
//! - Whoever queued it may wait for its end (`reply`): the synced folders do, to write down what was agreed.

use std::collections::{HashMap, VecDeque};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::State as TauriState;

use crate::dav::{self, Cond, Conn, DavError, Written};
use crate::Core;

/// The suffix of a download not finished yet (the synced folders leave these out).
pub const PART: &str = ".~archivador";
const WORKERS: usize = 8;
/// Finished transfers kept in the list.
const KEEP_FINISHED: usize = 300;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Upload,
    Download,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Queued,
    Running,
    Paused,
    Done,
    Failed,
    Cancelled,
}

/// What a download may find where it goes, at the moment it takes its place.
#[derive(Debug, Clone, PartialEq)]
pub enum Expect {
    /// nothing (a new file)
    Absent,
    /// the file as it was when its download was decided (size, date in ms): a file changed meanwhile is not replaced
    Same(u64, i64),
}

/// The end of a transfer, for whoever waits for it.
#[derive(Debug, Clone)]
pub struct Finished {
    pub written: Written,
    /// for a download: the size and date (ms) of the file left on this PC
    pub size: u64,
    pub mtime_ms: i64,
}

pub type Reply = Sender<(u64, Result<Finished, DavError>)>;

/// A transfer to queue.
pub struct Job {
    pub kind: Kind,
    pub local: PathBuf,
    pub space: String,
    /// inside its space
    pub remote: String,
    pub size: u64,
    /// upload: how it may replace what is on the cloud
    pub cond: Cond,
    /// download: the cloud's version and date (seconds)
    pub etag: Option<String>,
    pub mtime: i64,
    pub expect: Expect,
    /// the synced folder it is for
    pub pair: Option<u64>,
    pub reply: Option<Reply>,
}

impl Job {
    pub fn upload(local: PathBuf, space: &str, remote: &str, size: u64) -> Self {
        Job { kind: Kind::Upload, local, space: space.into(), remote: remote.into(), size, cond: Cond::Any, etag: None, mtime: 0, expect: Expect::Absent, pair: None, reply: None }
    }
    pub fn download(local: PathBuf, space: &str, remote: &str, size: u64, mtime: i64, etag: Option<String>) -> Self {
        Job { kind: Kind::Download, local, space: space.into(), remote: remote.into(), size, cond: Cond::Any, etag, mtime, expect: Expect::Absent, pair: None, reply: None }
    }
}

const GO: u8 = 0;
const PAUSE: u8 = 1;
const CANCEL: u8 = 2;

struct Item {
    id: u64,
    job: Job,
    status: Status,
    error: Option<String>,
    done: Arc<AtomicU64>,
    stop: Arc<AtomicU8>,
    /// a TUS upload under way: its address
    tus: Option<String>,
    attempts: u32,
    /// not before (a retry waits a little)
    after: Option<Instant>,
    started: Option<Instant>,
    finished_at: Option<i64>,
    speed: f64,
    last: (u64, Instant),
}

/// What the window shows of each one (the finished ones are also what is kept of them between runs: history.json).
#[derive(Serialize, Deserialize, Clone)]
pub struct View {
    id: u64,
    kind: Kind,
    name: String,
    local: String,
    space: String,
    remote: String,
    size: u64,
    done: u64,
    status: Status,
    error: Option<String>,
    pair: Option<u64>,
    speed: f64,
    finished: Option<i64>,
}

#[derive(Serialize, Clone, Default)]
pub struct Snapshot {
    pub items: Vec<View>,
    pub queued: usize,
    pub running: usize,
    pub failed: usize,
    /// bytes per second
    pub speed_up: f64,
    pub speed_down: f64,
    pub paused: bool,
    /// still to go, bytes
    pub left_up: u64,
    pub left_down: u64,
    /// uploads and downloads queued or running
    pub uploads: usize,
    pub downloads: usize,
}

/// A speed limit (bytes per second; 0 is none), shared by every transfer in one direction.
pub struct Limiter {
    rate: AtomicU64,
    bucket: Mutex<(Instant, f64)>,
}

impl Limiter {
    fn new() -> Self {
        Limiter { rate: AtomicU64::new(0), bucket: Mutex::new((Instant::now(), 0.0)) }
    }
    pub fn set(&self, bytes_per_s: u64) {
        self.rate.store(bytes_per_s, Ordering::Relaxed);
    }
    fn take(&self, n: usize) {
        let rate = self.rate.load(Ordering::Relaxed) as f64;
        if rate <= 0.0 {
            return;
        }
        let wait = {
            let mut b = self.bucket.lock().unwrap();
            let now = Instant::now();
            b.1 = (b.1 + now.duration_since(b.0).as_secs_f64() * rate).min(rate);
            b.0 = now;
            b.1 -= n as f64;
            if b.1 < 0.0 { -b.1 / rate } else { 0.0 }
        };
        if wait > 0.0 {
            std::thread::sleep(Duration::from_secs_f64(wait));
        }
    }
}

pub struct Transfers {
    items: Mutex<Inner>,
    wake: Condvar,
    pub paused: AtomicBool,
    pub up: Limiter,
    pub down: Limiter,
    parallel: AtomicU64,
    dirty: AtomicBool,
    /// where the finished ones are kept between runs, and whether that changed since it was written
    history: Mutex<Option<PathBuf>>,
    history_dirty: AtomicBool,
    history_saved: Mutex<Option<Instant>>,
}

#[derive(Default)]
struct Inner {
    next: u64,
    order: VecDeque<u64>,
    map: HashMap<u64, Item>,
    running: usize,
    /// finished in an earlier run of the app (newest first): only to be seen
    past: Vec<View>,
}

/// How many finished ones are kept between runs.
const KEEP_HISTORY: usize = 150;

impl Transfers {
    pub fn new() -> Self {
        Transfers {
            items: Mutex::new(Inner::default()),
            wake: Condvar::new(),
            paused: AtomicBool::new(false),
            up: Limiter::new(),
            down: Limiter::new(),
            parallel: AtomicU64::new(3),
            dirty: AtomicBool::new(true),
            history: Mutex::new(None),
            history_dirty: AtomicBool::new(false),
            history_saved: Mutex::new(None),
        }
    }

    /// What finished in earlier runs (the panel and the window show «what came and went» since before), and where to
    /// keep it from now on.
    pub fn load_history(&self, path: PathBuf) {
        let past: Vec<View> = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let mut inner = self.items.lock().unwrap();
        for mut v in past.into_iter().take(KEEP_HISTORY) {
            inner.next += 1;
            v.id = inner.next;
            v.speed = 0.0;
            inner.past.push(v);
        }
        drop(inner);
        *self.history.lock().unwrap() = Some(path);
        self.dirty.store(true, Ordering::Relaxed);
    }

    /// Writes the finished ones down, if they changed (from the thread that tells the window: at most every 5 s, or
    /// at once with `now`).
    pub fn save_history(&self, now: bool) {
        if !self.history_dirty.load(Ordering::Relaxed) {
            return;
        }
        {
            let mut saved = self.history_saved.lock().unwrap();
            if !now && saved.is_some_and(|t| t.elapsed() < Duration::from_secs(5)) {
                return;
            }
            *saved = Some(Instant::now());
        }
        self.history_dirty.store(false, Ordering::Relaxed);
        let Some(path) = self.history.lock().unwrap().clone() else { return };
        let snap = self.snapshot();
        let finished: Vec<&View> = snap.items.iter().filter(|v| matches!(v.status, Status::Done | Status::Failed | Status::Cancelled)).take(KEEP_HISTORY).collect();
        if let Ok(bytes) = serde_json::to_vec(&finished) {
            let tmp = path.with_extension("json.tmp");
            if std::fs::write(&tmp, bytes).is_ok() {
                let _ = std::fs::rename(&tmp, &path);
            }
        }
    }

    pub fn set_parallel(&self, n: usize) {
        self.parallel.store(n.clamp(1, WORKERS) as u64, Ordering::Relaxed);
        self.wake.notify_all();
    }

    pub fn add(&self, job: Job) -> u64 {
        let mut inner = self.items.lock().unwrap();
        inner.next += 1;
        let id = inner.next;
        let now = Instant::now();
        inner.order.push_back(id);
        inner.map.insert(id, Item {
            id,
            job,
            status: Status::Queued,
            error: None,
            done: Arc::new(AtomicU64::new(0)),
            stop: Arc::new(AtomicU8::new(GO)),
            tus: None,
            attempts: 0,
            after: None,
            started: None,
            finished_at: None,
            speed: 0.0,
            last: (0, now),
        });
        drop(inner);
        self.dirty.store(true, Ordering::Relaxed);
        self.wake.notify_all();
        id
    }

    /// The next one to start, when one may: waits for it.
    fn next(&self) -> (u64, Job, Option<String>, Arc<AtomicU64>, Arc<AtomicU8>) {
        let mut inner = self.items.lock().unwrap();
        loop {
            let may = !self.paused.load(Ordering::Relaxed) && (inner.running as u64) < self.parallel.load(Ordering::Relaxed);
            if may {
                let now = Instant::now();
                let pick = inner.order.iter().copied().find(|id| {
                    inner.map.get(id).is_some_and(|i| i.status == Status::Queued && i.after.is_none_or(|a| a <= now))
                });
                if let Some(id) = pick {
                    inner.running += 1;
                    let item = inner.map.get_mut(&id).unwrap();
                    item.status = Status::Running;
                    item.stop.store(GO, Ordering::Relaxed);
                    item.started.get_or_insert(now);
                    item.last = (item.done.load(Ordering::Relaxed), now);
                    // the job itself stays here (what the window shows); the worker gets a copy of what it needs
                    let job = Job {
                        kind: item.job.kind,
                        local: item.job.local.clone(),
                        space: item.job.space.clone(),
                        remote: item.job.remote.clone(),
                        size: item.job.size,
                        cond: item.job.cond.clone(),
                        etag: item.job.etag.clone(),
                        mtime: item.job.mtime,
                        expect: item.job.expect.clone(),
                        pair: item.job.pair,
                        reply: None,
                    };
                    let out = (id, job, item.tus.clone(), item.done.clone(), item.stop.clone());
                    self.dirty.store(true, Ordering::Relaxed);
                    return out;
                }
            }
            inner = self.wake.wait_timeout(inner, Duration::from_secs(1)).unwrap().0;
        }
    }

    fn set_tus(&self, id: u64, url: Option<String>) {
        if let Some(i) = self.items.lock().unwrap().map.get_mut(&id) {
            i.tus = url;
        }
    }

    /// The end of a run of one: done, failed (maybe to try again), or stopped (paused or cancelled).
    fn end(&self, id: u64, outcome: Result<Finished, DavError>) {
        let mut inner = self.items.lock().unwrap();
        inner.running = inner.running.saturating_sub(1);
        let Some(item) = inner.map.get_mut(&id) else { return };
        let stop = item.stop.load(Ordering::Relaxed);
        let reply = match outcome {
            Ok(done) => {
                item.status = Status::Done;
                item.error = None;
                item.tus = None;
                item.done.store(item.job.size.max(done.size), Ordering::Relaxed);
                item.finished_at = Some(crate::now());
                Some(Ok(done))
            }
            Err(_) if stop == PAUSE || (stop == GO && self.paused.load(Ordering::Relaxed)) => {
                // paused (this one, or all of them): back to the queue where it stopped
                item.status = if stop == PAUSE { Status::Paused } else { Status::Queued };
                None
            }
            Err(_) if stop == CANCEL => {
                item.status = Status::Cancelled;
                item.finished_at = Some(crate::now());
                Some(Err(DavError::Cancelled))
            }
            Err(e) => {
                item.attempts += 1;
                // by hand: tried again a few times by itself; a synced folder's: it tries again on its next round
                if e.transient() && item.job.reply.is_none() && item.attempts < 4 {
                    item.status = Status::Queued;
                    item.after = Some(Instant::now() + Duration::from_secs(5 * item.attempts as u64 * item.attempts as u64));
                    item.error = Some(e.to_string());
                    None
                } else {
                    item.status = Status::Failed;
                    item.error = Some(e.to_string());
                    item.finished_at = Some(crate::now());
                    Some(Err(e))
                }
            }
        };
        if let Some(result) = reply {
            if let Some(tx) = item.job.reply.take() {
                let _ = tx.send((id, result));
            }
        }
        drop(inner);
        self.prune();
        self.dirty.store(true, Ordering::Relaxed);
        self.history_dirty.store(true, Ordering::Relaxed);
        self.wake.notify_all();
    }

    /// Only the newest finished ones stay in the list.
    fn prune(&self) {
        let mut inner = self.items.lock().unwrap();
        let finished: Vec<u64> = inner.order.iter().copied().filter(|id| inner.map.get(id).is_some_and(|i| matches!(i.status, Status::Done | Status::Cancelled))).collect();
        if finished.len() > KEEP_FINISHED {
            for id in &finished[..finished.len() - KEEP_FINISHED] {
                inner.map.remove(id);
            }
            let Inner { order, map, .. } = &mut *inner;
            order.retain(|id| map.contains_key(id));
        }
    }

    pub fn pause(&self, id: u64) {
        let mut inner = self.items.lock().unwrap();
        if let Some(i) = inner.map.get_mut(&id) {
            match i.status {
                Status::Queued => i.status = Status::Paused,
                Status::Running => i.stop.store(PAUSE, Ordering::Relaxed),
                _ => {}
            }
        }
        self.dirty.store(true, Ordering::Relaxed);
    }

    pub fn resume(&self, id: u64) {
        let mut inner = self.items.lock().unwrap();
        if let Some(i) = inner.map.get_mut(&id) {
            if matches!(i.status, Status::Paused | Status::Failed) {
                i.status = Status::Queued;
                i.after = None;
                i.attempts = 0;
                i.error = None;
                i.finished_at = None;
            }
        }
        drop(inner);
        self.dirty.store(true, Ordering::Relaxed);
        self.wake.notify_all();
    }

    pub fn cancel(&self, id: u64) {
        let mut inner = self.items.lock().unwrap();
        let mut reply = None;
        if let Some(i) = inner.map.get_mut(&id) {
            match i.status {
                Status::Running => i.stop.store(CANCEL, Ordering::Relaxed),
                Status::Queued | Status::Paused | Status::Failed => {
                    i.status = Status::Cancelled;
                    i.finished_at = Some(crate::now());
                    if i.job.kind == Kind::Download {
                        let _ = fs::remove_file(part_of(&i.job.local));
                    }
                    reply = i.job.reply.take();
                }
                _ => {}
            }
        }
        drop(inner);
        if let Some(tx) = reply {
            let _ = tx.send((id, Err(DavError::Cancelled)));
        }
        self.dirty.store(true, Ordering::Relaxed);
    }

    /// Every one not finished (of a synced folder only, with `pair`).
    pub fn cancel_where(&self, pair: Option<u64>) {
        let ids: Vec<u64> = {
            let inner = self.items.lock().unwrap();
            inner.order.iter().copied().filter(|id| {
                inner.map.get(id).is_some_and(|i| !matches!(i.status, Status::Done | Status::Cancelled) && (pair.is_none() || i.job.pair == pair))
            }).collect()
        };
        for id in ids {
            self.cancel(id);
        }
    }

    pub fn cancel_all(&self) {
        self.cancel_where(None);
    }

    pub fn retry_failed(&self) {
        // only the ones asked for by hand: a synced folder's are tried again by its next round, which writes down
        // what was agreed (one tried again here would not be)
        let ids: Vec<u64> = self.items.lock().unwrap().map.values().filter(|i| i.status == Status::Failed && i.job.pair.is_none()).map(|i| i.id).collect();
        for id in ids {
            self.resume(id);
        }
    }

    /// Takes the finished (and failed) ones out of the list.
    pub fn clear(&self) {
        let mut inner = self.items.lock().unwrap();
        inner.map.retain(|_, i| !matches!(i.status, Status::Done | Status::Cancelled | Status::Failed) || i.job.reply.is_some());
        inner.past.clear();
        let Inner { order, map, .. } = &mut *inner;
        order.retain(|id| map.contains_key(id));
        drop(inner);
        self.dirty.store(true, Ordering::Relaxed);
        self.history_dirty.store(true, Ordering::Relaxed);
    }

    pub fn snapshot(&self) -> Snapshot {
        let mut inner = self.items.lock().unwrap();
        let now = Instant::now();
        let mut snap = Snapshot { paused: self.paused.load(Ordering::Relaxed), ..Default::default() };
        let mut active = Vec::new();
        let mut finished = Vec::new();
        let order: Vec<u64> = inner.order.iter().copied().collect();
        for id in order {
            let Some(i) = inner.map.get_mut(&id) else { continue };
            let done = i.done.load(Ordering::Relaxed);
            if i.status == Status::Running {
                let dt = now.duration_since(i.last.1).as_secs_f64();
                if dt >= 0.4 {
                    let now_speed = done.saturating_sub(i.last.0) as f64 / dt;
                    i.speed = if i.speed == 0.0 { now_speed } else { i.speed * 0.6 + now_speed * 0.4 };
                    i.last = (done, now);
                }
                match i.job.kind {
                    Kind::Upload => snap.speed_up += i.speed,
                    Kind::Download => snap.speed_down += i.speed,
                }
                snap.running += 1;
            } else {
                i.speed = 0.0;
            }
            match i.status {
                Status::Queued | Status::Paused => snap.queued += 1,
                Status::Failed => snap.failed += 1,
                _ => {}
            }
            if matches!(i.status, Status::Queued | Status::Running | Status::Paused) {
                let left = i.job.size.saturating_sub(done);
                match i.job.kind {
                    Kind::Upload => snap.left_up += left,
                    Kind::Download => snap.left_down += left,
                }
            }
            if matches!(i.status, Status::Queued | Status::Running) {
                match i.job.kind {
                    Kind::Upload => snap.uploads += 1,
                    Kind::Download => snap.downloads += 1,
                }
            }
            let view = View {
                id,
                kind: i.job.kind,
                name: i.job.local.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| dav::split(&i.job.remote).1),
                local: i.job.local.to_string_lossy().into_owned(),
                space: i.job.space.clone(),
                remote: i.job.remote.clone(),
                size: i.job.size,
                done,
                status: i.status,
                error: i.error.clone(),
                pair: i.job.pair,
                speed: i.speed,
                finished: i.finished_at,
            };
            if matches!(i.status, Status::Done | Status::Cancelled | Status::Failed) { finished.push(view) } else { active.push(view) }
        }
        // the running ones first; a long queue is not sent whole every half second
        active.sort_by_key(|v| match v.status { Status::Running => 0, Status::Queued => 1, _ => 2 });
        active.truncate(200);
        finished.extend(inner.past.iter().cloned());
        finished.sort_by_key(|v| std::cmp::Reverse(v.finished.unwrap_or(0)));
        finished.truncate(150);
        snap.items = active;
        snap.items.extend(finished);
        snap
    }

    pub fn busy(&self) -> bool {
        let inner = self.items.lock().unwrap();
        inner.map.values().any(|i| matches!(i.status, Status::Queued | Status::Running))
    }
}

pub fn part_of(local: &Path) -> PathBuf {
    let mut name = local.file_name().unwrap_or_default().to_os_string();
    name.push(PART);
    local.with_file_name(name)
}

/// The workers, and the window told twice a second while anything moves.
pub fn start(core: Arc<Core>) {
    for _ in 0..WORKERS {
        let core = core.clone();
        std::thread::spawn(move || loop {
            let (id, job, tus, done, stop) = core.transfers.next();
            let outcome = run(&core, id, &job, tus, &done, &stop);
            if let Err(e) = &outcome {
                core.check(e);
            }
            core.transfers.end(id, outcome);
        });
    }
    std::thread::spawn(move || {
        let mut quiet = 0;
        loop {
            std::thread::sleep(Duration::from_millis(500));
            let t = &core.transfers;
            t.save_history(false);
            let moving = t.items.lock().unwrap().running > 0;
            if t.dirty.swap(false, Ordering::Relaxed) || moving {
                quiet = 0;
                core.emit("transfers", t.snapshot());
                crate::status::changed(&core);
            } else if quiet < 2 {
                // one more after the last change, so the speeds fall to zero
                quiet += 1;
                if quiet == 2 {
                    core.emit("transfers", t.snapshot());
                }
            }
        }
    });
}

/// Counts what goes through, keeps to the speed limit and stops when asked.
struct Counted<'a, R> {
    inner: R,
    done: &'a AtomicU64,
    stop: &'a AtomicU8,
    limit: &'a Limiter,
}

impl<R: Read> Read for Counted<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.stop.load(Ordering::Relaxed) != GO {
            return Err(io::Error::new(io::ErrorKind::Interrupted, "parado"));
        }
        let max = buf.len().min(256 << 10);
        let n = self.inner.read(&mut buf[..max])?;
        self.limit.take(n);
        self.done.fetch_add(n as u64, Ordering::Relaxed);
        Ok(n)
    }
}

fn stopped(stop: &AtomicU8, paused_all: &AtomicBool) -> bool {
    stop.load(Ordering::Relaxed) != GO || paused_all.load(Ordering::Relaxed)
}

fn run(core: &Core, id: u64, job: &Job, tus: Option<String>, done: &AtomicU64, stop: &AtomicU8) -> Result<Finished, DavError> {
    let conn = core.conn()?;
    match job.kind {
        Kind::Upload => upload(core, &conn, id, job, tus, done, stop),
        Kind::Download => download(core, &conn, job, done, stop),
    }
}

/// A file of this PC that cannot be opened: in use by another program (later), or gone.
fn open_local(path: &Path) -> Result<File, DavError> {
    File::open(path).map_err(|e| match e.raw_os_error() {
        Some(32) | Some(33) => DavError::Local(format!("{} está abierto en otro programa", path.display())),
        _ => DavError::Local(format!("No se puede leer {}: {e}", path.display())),
    })
}

fn upload(core: &Core, conn: &Conn, id: u64, job: &Job, tus: Option<String>, done: &AtomicU64, stop: &AtomicU8) -> Result<Finished, DavError> {
    let t = &core.transfers;
    let mut file = open_local(&job.local)?;
    let meta = file.metadata().map_err(|e| DavError::Local(e.to_string()))?;
    let size = meta.len();
    let mtime = meta.modified().map(dav::unix).unwrap_or(0);
    let interrupted = |e: DavError| if stopped(stop, &t.paused) { DavError::Cancelled } else { e };
    if size <= dav::single_put_max() {
        done.store(0, Ordering::Relaxed);
        let body = Counted { inner: &mut file, done, stop, limit: &t.up };
        let written = conn.put(&job.space, &job.remote, body, size, mtime, &job.cond).map_err(interrupted)?;
        return Ok(Finished { written, size, mtime_ms: 0 });
    }
    // TUS: the replaced version must be the one expected (TUS has no If-Match): looked at just before
    if let Cond::IfMatch(etag) = &job.cond {
        match conn.stat(&job.space, &job.remote)? {
            Some(e) if &e.etag == etag => {}
            _ => return Err(DavError::Changed),
        }
    } else if job.cond == Cond::IfNone && conn.stat(&job.space, &job.remote)?.is_some() {
        return Err(DavError::Changed);
    }
    let mut offset = 0;
    let mut url = None;
    if let Some(u) = tus {
        match conn.tus_offset(&u) {
            Ok(o) if o <= size => {
                offset = o;
                url = Some(u);
            }
            _ => {}
        }
    }
    let url = match url {
        Some(u) => u,
        None => {
            let (parent, name) = dav::split(&job.remote);
            let u = conn.tus_create(&job.space, &parent, &name, size, mtime)?;
            t.set_tus(id, Some(u.clone()));
            u
        }
    };
    done.store(offset, Ordering::Relaxed);
    let mut written = Written::default();
    let mut cuts = 0;
    while offset < size {
        let len = (size - offset).min(dav::tus_chunk() as u64) as usize;
        file.seek(SeekFrom::Start(offset)).map_err(|e| DavError::Local(e.to_string()))?;
        let body = Counted { inner: (&mut file).take(len as u64), done, stop, limit: &t.up };
        match conn.tus_patch(&url, offset, body, len) {
            Ok((next, w)) => {
                offset = next;
                written = w;
                cuts = 0;
            }
            Err(e) => {
                if stopped(stop, &t.paused) {
                    return Err(DavError::Cancelled);
                }
                // a cut in the middle: ask how far it got and go on from there (a few times)
                cuts += 1;
                if cuts > 4 || !e.transient() {
                    return Err(e);
                }
                std::thread::sleep(Duration::from_secs(2 * cuts));
                offset = conn.tus_offset(&url)?;
            }
        }
        done.store(offset, Ordering::Relaxed);
    }
    t.set_tus(id, None);
    if written.etag.is_empty() || written.fileid.is_empty() {
        if let Some(e) = conn.stat(&job.space, &job.remote)? {
            written = Written { etag: e.etag, fileid: e.fileid };
        }
    }
    Ok(Finished { written, size, mtime_ms: 0 })
}

fn download(core: &Core, conn: &Conn, job: &Job, done: &AtomicU64, stop: &AtomicU8) -> Result<Finished, DavError> {
    let t = &core.transfers;
    let local_err = |e: io::Error| DavError::Local(format!("No se puede escribir en {}: {e}", job.local.display()));
    if let Some(dir) = job.local.parent() {
        fs::create_dir_all(dir).map_err(local_err)?;
    }
    let part = part_of(&job.local);
    let have = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    let from = if have > 0 && have < job.size && job.etag.is_some() { have } else { 0 };
    let res = conn.get(&job.space, &job.remote, from, job.etag.as_deref())?;
    let resumed = from > 0 && res.status() == 206;
    let etag = res.header("OC-ETag").or_else(|| res.header("ETag")).unwrap_or_default().trim_matches('"').to_string();
    let fileid = res.header("OC-FileId").unwrap_or_default().to_string();
    let mtime = res
        .header("Last-Modified")
        .and_then(|d| httpdate::parse_http_date(d).ok())
        .map(dav::unix)
        .filter(|_| job.mtime == 0)
        .unwrap_or(job.mtime);
    let mut out = if resumed {
        OpenOptions::new().append(true).open(&part).map_err(local_err)?
    } else {
        File::create(&part).map_err(local_err)?
    };
    hide(&part);
    done.store(if resumed { from } else { 0 }, Ordering::Relaxed);
    let mut reader = Counted { inner: res.into_reader(), done, stop, limit: &t.down };
    let mut buf = vec![0u8; 256 << 10];
    loop {
        let n = match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(_) if stopped(stop, &t.paused) => {
                // paused: what came stays, to go on from there; cancelled: away
                drop(out);
                if stop.load(Ordering::Relaxed) == CANCEL {
                    let _ = fs::remove_file(&part);
                }
                return Err(DavError::Cancelled);
            }
            Err(e) => return Err(DavError::Net(e.to_string())),
        };
        out.write_all(&buf[..n]).map_err(local_err)?;
    }
    out.flush().map_err(local_err)?;
    drop(out);
    let size = fs::metadata(&part).map(|m| m.len()).map_err(local_err)?;
    if job.size > 0 && size != job.size && etag == job.etag.clone().unwrap_or_default() {
        return Err(DavError::Net(format!("llegaron {size} de {} bytes", job.size)));
    }
    if mtime > 0 {
        let when = std::time::UNIX_EPOCH + Duration::from_secs(mtime as u64);
        if let Ok(f) = OpenOptions::new().write(true).open(&part) {
            let _ = f.set_times(fs::FileTimes::new().set_modified(when));
        }
    }
    // the file takes its place only if it is still what was there when the download was decided
    match (&job.expect, fs::metadata(&job.local)) {
        (Expect::Absent, Ok(_)) => return Err(DavError::Local(format!("{} apareció mientras se bajaba", job.local.display()))),
        (Expect::Same(s, m), Ok(meta)) if meta.len() != *s || crate::mtime_ms(&meta) != *m => {
            return Err(DavError::Local(format!("{} cambió en este PC mientras se bajaba", job.local.display())))
        }
        _ => {}
    }
    unhide(&part);
    fs::rename(&part, &job.local).map_err(|e| match e.raw_os_error() {
        Some(5) | Some(32) | Some(33) => DavError::Local(format!("{} está abierto en otro programa", job.local.display())),
        _ => local_err(e),
    })?;
    let meta = fs::metadata(&job.local).map_err(local_err)?;
    Ok(Finished { written: Written { etag, fileid }, size: meta.len(), mtime_ms: crate::mtime_ms(&meta) })
}

/// A download not finished yet is hidden in Explorer.
fn hide(path: &Path) {
    #[cfg(windows)]
    set_hidden(path, true);
    #[cfg(not(windows))]
    let _ = path;
}

fn unhide(path: &Path) {
    #[cfg(windows)]
    set_hidden(path, false);
    #[cfg(not(windows))]
    let _ = path;
}

#[cfg(windows)]
fn set_hidden(path: &Path, hidden: bool) {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::{GetFileAttributesW, SetFileAttributesW, FILE_ATTRIBUTE_HIDDEN, FILE_FLAGS_AND_ATTRIBUTES};
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    unsafe {
        let attrs = GetFileAttributesW(PCWSTR(wide.as_ptr()));
        if attrs == u32::MAX {
            return;
        }
        let attrs = if hidden { attrs | FILE_ATTRIBUTE_HIDDEN.0 } else { attrs & !FILE_ATTRIBUTE_HIDDEN.0 };
        let _ = SetFileAttributesW(PCWSTR(wide.as_ptr()), FILE_FLAGS_AND_ATTRIBUTES(attrs));
    }
}

/// A name free in that folder: "a.txt", or else "a (1).txt", "a (2).txt"…
pub fn free_local(path: PathBuf) -> PathBuf {
    if !path.exists() && !part_of(&path).exists() {
        return path;
    }
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let ext = path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    (1..)
        .map(|n| path.with_file_name(format!("{stem} ({n}){ext}")))
        .find(|p| !p.exists() && !part_of(p).exists())
        .unwrap()
}

// ---- the window's commands ----

#[tauri::command]
pub fn transfers_get(core: TauriState<'_, Arc<Core>>) -> Snapshot {
    core.transfers.snapshot()
}

#[tauri::command]
pub fn transfer_pause(core: TauriState<'_, Arc<Core>>, id: u64) {
    core.transfers.pause(id);
}

#[tauri::command]
pub fn transfer_resume(core: TauriState<'_, Arc<Core>>, id: u64) {
    core.transfers.resume(id);
}

#[tauri::command]
pub fn transfer_cancel(core: TauriState<'_, Arc<Core>>, id: u64) {
    core.transfers.cancel(id);
}

#[tauri::command]
pub fn transfers_pause_all(core: TauriState<'_, Arc<Core>>, paused: bool) {
    crate::set_paused(&core, paused);
}

#[tauri::command]
pub fn transfers_clear(core: TauriState<'_, Arc<Core>>) {
    core.transfers.clear();
}

#[tauri::command]
pub fn transfers_retry(core: TauriState<'_, Arc<Core>>) {
    core.transfers.retry_failed();
}

#[tauri::command]
pub fn transfers_cancel_all(core: TauriState<'_, Arc<Core>>) {
    core.transfers.cancel_where(None);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_comes_back_and_goes_with_clear() {
        let dir = std::env::temp_dir().join(format!("archivador-history-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("history.json");
        fs::write(&path, r#"[{"id":7,"kind":"download","name":"canción.mp3","local":"C:\\x\\canción.mp3","space":"s","remote":"/canción.mp3",
            "size":10,"done":10,"status":"done","error":null,"pair":null,"speed":3.0,"finished":1700000000}]"#).unwrap();
        let t = Transfers::new();
        t.load_history(path.clone());
        let snap = t.snapshot();
        assert_eq!(snap.items.len(), 1);
        assert_eq!(snap.items[0].name, "canción.mp3");
        assert_eq!(snap.items[0].speed, 0.0);
        // written again as it is, and gone with «clear»
        t.history_dirty.store(true, Ordering::Relaxed);
        t.save_history(true);
        let again: Vec<View> = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(again.len(), 1);
        t.clear();
        t.save_history(true);
        assert!(t.snapshot().items.is_empty());
        assert_eq!(fs::read_to_string(&path).unwrap(), "[]");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn free_names() {
        let dir = std::env::temp_dir().join(format!("archivador-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let a = dir.join("a.txt");
        assert_eq!(free_local(a.clone()), a);
        fs::write(&a, "x").unwrap();
        assert_eq!(free_local(a.clone()), dir.join("a (1).txt"));
        fs::write(dir.join("a (1).txt"), "x").unwrap();
        assert_eq!(free_local(a.clone()), dir.join("a (2).txt"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_limiter_waits() {
        let l = Limiter::new();
        l.set(1 << 20);
        let t = Instant::now();
        l.take(512 << 10);
        assert!(t.elapsed() >= Duration::from_millis(400));
    }
}
