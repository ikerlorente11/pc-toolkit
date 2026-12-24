//! Copies each game when its saves change: once they have been still for 30 seconds (the game has finished writing) and,
//! at most, a version every so many minutes (the setting). Everything is looked at on starting, every 3 hours, when a
//! Steam game is closed and when something new shows up in an emulator. What is left pending is copied when its time
//! comes, or on the next start.

#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use notify::{RecursiveMode, Watcher};

use super::{systems, Engine};

const QUIET: Duration = Duration::from_secs(30);
/// between two full looks asked by a change
const SCAN_GAP: Duration = Duration::from_secs(600);
const SCAN_EVERY: Duration = Duration::from_secs(3 * 3600);
/// a change in an emulator's folder that belongs to no known game
const NEW: &str = "*";

#[derive(Default)]
struct Seen {
    /// folder -> its games (a memory card's folder has several)
    dirs: HashMap<PathBuf, Vec<String>>,
    changed: HashMap<String, Instant>,
}

impl Seen {
    /// The closest known folder, upwards.
    fn mark(&mut self, path: &Path) {
        if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("log")) {
            return;
        }
        let keys = path.ancestors().skip(1).find_map(|d| self.dirs.get(d)).cloned().unwrap_or_else(|| vec![NEW.into()]);
        self.changed.extend(keys.into_iter().map(|k| (k, Instant::now())));
    }
}

fn watcher(engine: &Engine, seen: &Arc<Mutex<Seen>>) -> Option<notify::RecommendedWatcher> {
    let state = engine.store.state();
    let c = engine.store.config().ok()?;
    let on = |id: &str| !c.off.iter().any(|o| o == id);
    let mut map: HashMap<PathBuf, Vec<String>> = HashMap::new();
    for g in state.games.iter().filter(|g| on(&g.system) && !c.ignored.contains(&g.key)) {
        for d in &g.dirs {
            map.entry(PathBuf::from(d)).or_default().push(g.key.clone());
        }
    }
    let roots: HashSet<PathBuf> = state.systems.iter().filter(|s| on(&s.id)).flat_map(|s| &s.watch).map(PathBuf::from).collect();
    let inside = seen.clone();
    let mut w = notify::recommended_watcher(move |e: notify::Result<notify::Event>| {
        let mut seen = inside.lock().unwrap_or_else(|e| e.into_inner());
        match e {
            Ok(e) if matches!(e.kind, notify::EventKind::Access(_)) => {}
            // too many changes at once: which ones is not known, all of them
            Ok(e) if e.need_rescan() => {
                let all: Vec<String> = seen.dirs.values().flatten().cloned().collect();
                seen.changed.extend(all.into_iter().map(|k| (k, Instant::now())));
            }
            Ok(e) => e.paths.iter().for_each(|p| seen.mark(p)),
            Err(_) => {}
        }
    })
    .ok()?;
    for r in &roots {
        let _ = w.watch(r, RecursiveMode::Recursive);
    }
    for d in map.keys().filter(|d| !d.ancestors().any(|a| roots.contains(a))) {
        let _ = w.watch(d, RecursiveMode::NonRecursive);
    }
    seen.lock().unwrap_or_else(|e| e.into_inner()).dirs = map;
    Some(w)
}

/// Runs until `leave` says so (looked at every second, never in the middle of a copy).
pub fn run(engine: &Engine, leave: impl Fn() -> bool) {
    let seen: Arc<Mutex<Seen>> = Default::default();
    let mut keep = None;
    let mut stamp = None;
    let mut pending: HashMap<String, Instant> = HashMap::new();
    let mut last_run: HashMap<String, Instant> = HashMap::new();
    let mut last_scan: Option<Instant> = None;
    let mut retry: Option<Instant> = None;
    let mut playing = false;
    let mut turn = 0u32;
    engine.store.log("Vigilante iniciado");
    while !leave() {
        // Someone has changed the games or the settings
        let now_stamp: Vec<Option<SystemTime>> = ["state.json", "config.json"].iter().map(|f| std::fs::metadata(engine.store.data.join(f)).and_then(|m| m.modified()).ok()).collect();
        if stamp.as_ref() != Some(&now_stamp) {
            // the new one before letting go of the old one: nothing goes unseen between them
            keep = watcher(engine, &seen).or(keep);
            stamp = Some(now_stamp);
        }
        pending.extend(std::mem::take(&mut seen.lock().unwrap_or_else(|e| e.into_inner()).changed));
        if turn % 5 == 0 {
            let now = systems::steam_playing();
            if playing && !now {
                // it may be a new game, with saves not known yet
                pending.insert(NEW.into(), Instant::now());
            }
            playing = now;
        }
        turn = turn.wrapping_add(1);

        if retry.is_none_or(|t| Instant::now() >= t) {
            if let Err(e) = step(engine, &mut pending, &mut last_run, &mut last_scan) {
                engine.store.error(&e);
                // (the disk of the copies is not plugged in, say)
                retry = Some(Instant::now() + Duration::from_secs(300));
            }
        }
        // what was played in another device (once this one has looked at its own)
        if turn % 60 == 30 && last_scan.is_some() {
            if let Err(e) = engine.follow() {
                engine.store.error(&e);
            }
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    drop(keep);
}

fn step(engine: &Engine, pending: &mut HashMap<String, Instant>, last_run: &mut HashMap<String, Instant>, last_scan: &mut Option<Instant>) -> Result<(), String> {
    let new = pending.get(NEW).is_some_and(|t| t.elapsed() >= QUIET) && last_scan.is_none_or(|t| t.elapsed() >= SCAN_GAP);
    if new || last_scan.is_none_or(|t| t.elapsed() >= SCAN_EVERY) {
        *last_scan = Some(Instant::now());
        pending.remove(NEW);
        engine.scan()?;
        engine.store.error("");
    }
    let gap = Duration::from_secs(engine.store.config()?.interval as u64 * 60);
    let due: Vec<String> = pending.iter().filter(|(k, t)| k.as_str() != NEW && t.elapsed() >= QUIET && last_run.get(*k).is_none_or(|r| r.elapsed() >= gap)).map(|(k, _)| k.clone()).collect();
    if !due.is_empty() {
        let start = Instant::now();
        engine.backup(&due)?;
        for k in due {
            // (what changed while it was being copied stays pending: it is marked again)
            pending.remove(&k);
            last_run.insert(k, start);
        }
    }
    Ok(())
}
