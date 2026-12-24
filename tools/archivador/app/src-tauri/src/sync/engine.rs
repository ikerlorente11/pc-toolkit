//! One round of a synced folder: look at both sides, decide (reconcile.rs) and do it, writing down in the journal
//! each thing as it is done (a round cut in the middle loses nothing: the next one goes on from there).
//!
//! Order: folders made; renames and moves; what is already the same written down; conflicts set aside; uploads
//! and downloads (through the transfers' queue, waited for); deletions last (to the recycle bin here, to the
//! cloud's trash there); and the folders' etags of the cloud, only of those where everything was agreed.
//!
//! Never decided from a missing folder (a disk not plugged in): the round stops. Many deletions at once wait for
//! the user (Borrar / Restaurar).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::SystemTime;

use super::journal::Journal;
use super::reconcile::{self, within, Action, Local, Record, Remote};
use super::scan::{self, Rules};
use crate::config::Pair;
use crate::dav::{self, Conn, DavError};
use crate::transfers::Job;
use crate::Core;

/// Files written in the last seconds are not uploaded yet (they may still be being written).
const SETTLE_MS: i64 = 3000;

#[derive(Debug, Default)]
pub struct Outcome {
    pub uploaded: usize,
    pub downloaded: usize,
    pub deleted: usize,
    pub moved: usize,
    pub conflicts: Vec<String>,
    pub failures: Vec<(String, String)>,
    pub skipped: Vec<(String, String)>,
    /// files being written: another round soon
    pub settling: bool,
    /// deletions held back until the user says
    pub held: Option<(Vec<String>, Vec<String>)>,
    /// this PC's copies of conflicts present in the folder
    pub conflict_copies: Vec<String>,
    pub files: usize,
    pub bytes: u64,
    /// nothing to do on either side (at most something written down in the journal)
    pub quiet: bool,
}

#[derive(Debug)]
pub enum Stop {
    /// this PC's folder is not there
    NoLocal(String),
    /// the cloud's folder is not there
    NoRemote,
    Cloud(DavError),
}

pub fn local_path(root: &Path, rel: &str) -> PathBuf {
    if rel.is_empty() { root.to_path_buf() } else { root.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR)) }
}

fn remote_path(pair: &Pair, rel: &str) -> String {
    if rel.is_empty() { dav::clean(&pair.remote) } else { dav::join(&dav::clean(&pair.remote), rel) }
}

/// "informe.docx" → "informe (conflicto PC-IKER 2026-12-15 10.30).docx"
pub fn conflict_name(name: &str, computer: &str, when: &str) -> String {
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    format!("{stem} (conflicto {computer} {when}){ext}")
}

pub fn is_conflict_copy(name: &str) -> bool {
    name.contains(" (conflicto ")
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// The local file is still as the scan saw it.
fn unchanged(path: &Path, local: &Local) -> bool {
    std::fs::metadata(path).is_ok_and(|m| local.is_dir || (m.len() == local.size && crate::mtime_ms(&m) == local.mtime_ms))
}

/// Whether to look at the cloud at all: its folder's etag is the one written down after the last full round.
pub fn remote_unchanged(conn: &Conn, pair: &Pair, journal: &Journal) -> Result<bool, Stop> {
    let etag = conn.etag(&pair.space, &pair.remote).map_err(|e| if e == DavError::NotFound { Stop::NoRemote } else { Stop::Cloud(e) })?;
    let j = journal.load(pair.id);
    Ok(j.get("").is_some_and(|r| !r.etag.is_empty() && r.etag == etag))
}

pub fn round(core: &Core, pair: &Pair, journal: &Journal, confirmed: bool, progress: &dyn Fn(usize, usize)) -> Result<Outcome, Stop> {
    let root = PathBuf::from(&pair.local);
    let rules = Rules::new(&pair.excludes);
    let conn = core.conn().map_err(Stop::Cloud)?;
    let mut out = Outcome::default();

    let mut left_here = Vec::new();
    let Some(mut l) = scan::local(&root, &rules, &mut left_here) else {
        return Err(Stop::NoLocal(pair.local.clone()));
    };
    let j = journal.load(pair.id);
    let remote = match scan::remote(&conn, &pair.space, &pair.remote, &j, &rules) {
        Ok(r) => r,
        Err(DavError::NotFound) => return Err(Stop::NoRemote),
        Err(e) => return Err(Stop::Cloud(e)),
    };
    if !j.contains_key("") {
        let root_remote = remote.entries.get("").cloned().unwrap_or_default();
        journal.put(pair.id, "", &Record { is_dir: true, etag: String::new(), fileid: root_remote.fileid, ..Default::default() });
    }
    out.skipped = remote.skipped.clone();
    out.skipped.extend(left_here);
    out.files = l.values().filter(|x| !x.is_dir).count();
    out.bytes = l.values().map(|x| x.size).sum();
    out.conflict_copies = l.keys().filter(|p| is_conflict_copy(p.rsplit('/').next().unwrap_or(p))).cloned().collect();

    // the disk's file ids only where a move may have happened: what is new here, when something agreed is gone from here
    if j.keys().any(|p| !p.is_empty() && !l.contains_key(p)) {
        let fresh: Vec<String> = l.keys().filter(|p| !p.is_empty() && !j.contains_key(*p)).cloned().collect();
        for p in fresh {
            let id = scan::file_id(&local_path(&root, &p));
            if let Some(x) = l.get_mut(&p) {
                x.id = id;
            }
        }
    }

    // the same file on both sides: same size and SHA1 (or, when the cloud has no SHA1, the same date)
    let mut hashes: HashMap<String, Option<String>> = HashMap::new();
    let mut same = |path: &str, lo: &Local, re: &Remote| -> bool {
        if lo.size != re.size {
            return false;
        }
        match &re.sha1 {
            Some(sha1) => {
                let h = hashes.entry(path.to_string()).or_insert_with(|| scan::sha1_file(&local_path(&root, path)));
                h.as_deref() == Some(sha1.as_str())
            }
            None => (lo.mtime_ms / 1000 - re.mtime).abs() <= 2,
        }
    };
    let mut plan = reconcile::reconcile(l.clone(), remote.entries.clone(), j.clone(), pair.mode, &mut same);
    // only things written down in the journal: nothing to do on either side
    out.quiet = plan.iter().all(|a| matches!(a, Action::Record { .. } | Action::Forget { .. }));

    // files still being written wait for the next round
    let fresh_ms = now_ms() - SETTLE_MS;
    let before = plan.len();
    plan.retain(|a| !matches!(a, Action::Upload { local, .. } if local.mtime_ms > fresh_ms));
    if plan.len() != before {
        out.settling = true;
    }

    // many deletions on the cloud at once (a folder of this PC emptied, a disk that answers empty, something moved
    // out by mistake): the user says. Deletions here are not held: they go to the recycle bin, and they come from
    // deletions on the cloud someone already made (in the web, or confirmed on another PC).
    let (_, there) = reconcile::deletions(&plan, &j);
    let total = there.len();
    let known = j.values().filter(|r| !r.is_dir).count().max(1);
    if !confirmed && (total > 50 || (total >= 10 && total * 5 >= known)) {
        plan.retain(|a| !matches!(a, Action::DeleteRemote { .. }));
        out.held = Some((Vec::new(), there));
    }

    let mut failures: Vec<(String, String)> = Vec::new();
    let work = plan.iter().filter(|a| !matches!(a, Action::Record { .. } | Action::Forget { .. })).count();
    let mut done = 0;
    progress(done, work);
    let mut step = || {
        done += 1;
        progress(done, work);
    };

    // 1. folders, parents first (the plan is in path order)
    for a in &plan {
        match a {
            Action::MkdirLocal { path } => {
                let p = local_path(&root, path);
                match std::fs::create_dir_all(&p) {
                    Ok(_) => {
                        let re = remote.entries.get(path).cloned().unwrap_or_default();
                        journal.put(pair.id, path, &Record { is_dir: true, local_id: scan::file_id(&p), etag: String::new(), fileid: re.fileid, ..Default::default() });
                    }
                    Err(e) => failures.push((path.clone(), format!("No se pudo crear la carpeta: {e}"))),
                }
                step();
            }
            Action::MkdirRemote { path } => {
                match conn.mkcol(&pair.space, &remote_path(pair, path)) {
                    Ok(_) => journal.put(pair.id, path, &Record { is_dir: true, local_id: scan::file_id(&local_path(&root, path)), ..Default::default() }),
                    Err(e) => {
                        core.check(&e);
                        failures.push((path.clone(), e.to_string()))
                    }
                }
                step();
            }
            _ => {}
        }
    }

    // 2. renames and moves
    for a in &plan {
        match a {
            Action::MoveLocal { from, to } => {
                let (src, dst) = (local_path(&root, from), local_path(&root, to));
                if let Some(dir) = dst.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                match std::fs::rename(&src, &dst) {
                    Ok(_) => {
                        journal.rename(pair.id, from, to);
                        out.moved += 1;
                    }
                    Err(e) => failures.push((to.clone(), format!("No se pudo mover {from}: {e}"))),
                }
                step();
            }
            Action::MoveRemote { from, to } => {
                let target = remote_path(pair, to);
                let _ = conn.mkcol_all(&pair.space, &dav::split(&target).0);
                match conn.mv(&pair.space, &remote_path(pair, from), &target, false) {
                    Ok(_) => {
                        journal.rename(pair.id, from, to);
                        out.moved += 1;
                    }
                    Err(e) => {
                        core.check(&e);
                        failures.push((to.clone(), e.to_string()))
                    }
                }
                step();
            }
            _ => {}
        }
    }

    // 3. what is already the same (with its NTFS id, to see it if it is moved), and what is gone from both
    let records: Vec<(&String, Record)> = plan
        .iter()
        .filter_map(|a| match a {
            Action::Record { path, record } => {
                let mut r = record.clone();
                if r.local_id.is_none() {
                    r.local_id = scan::file_id(&local_path(&root, path));
                }
                Some((path, r))
            }
            _ => None,
        })
        .collect();
    journal.batch(|b| {
        for (path, record) in &records {
            b.put(pair.id, path, record);
        }
    });
    for a in &plan {
        if let Action::Forget { path } = a {
            journal.forget(pair.id, path);
        }
    }

    // 4. conflicts set aside (this PC's copy renamed), then the transfers
    let computer = crate::account::computer();
    let when = chrono::Local::now().format("%Y-%m-%d %H.%M").to_string();
    let (tx, rx) = mpsc::channel();
    let mut waiting: HashMap<u64, &Action> = HashMap::new();
    for a in &plan {
        let job = match a {
            Action::Upload { path, cond, local } => {
                let mut job = Job::upload(local_path(&root, path), &pair.space, &remote_path(pair, path), local.size);
                job.cond = cond.clone();
                job
            }
            Action::Download { path, remote, expect } => {
                let mut job = Job::download(local_path(&root, path), &pair.space, &remote_path(pair, path), remote.size, remote.mtime, Some(remote.etag.clone()));
                job.expect = expect.clone();
                job
            }
            Action::Conflict { path, remote, local } => {
                let here = local_path(&root, path);
                let name = here.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let aside = here.with_file_name(conflict_name(&name, &computer, &when));
                if !unchanged(&here, local) || std::fs::rename(&here, &aside).is_err() {
                    failures.push((path.clone(), "No se pudo apartar la copia de este PC (¿abierta en otro programa?)".into()));
                    step();
                    continue;
                }
                out.conflicts.push(path.clone());
                Job::download(here, &pair.space, &remote_path(pair, path), remote.size, remote.mtime, Some(remote.etag.clone()))
            }
            _ => continue,
        };
        let mut job = job;
        job.pair = Some(pair.id);
        job.reply = Some(tx.clone());
        let id = core.transfers.add(job);
        waiting.insert(id, a);
    }
    drop(tx);
    while !waiting.is_empty() {
        let Ok((id, result)) = rx.recv() else { break };
        let Some(a) = waiting.remove(&id) else { continue };
        let path = a.path().to_string();
        match (a, result) {
            (Action::Upload { local, .. }, Ok(f)) => {
                let mut w = f.written;
                if w.etag.is_empty() || w.fileid.is_empty() {
                    if let Ok(Some(e)) = conn.stat(&pair.space, &remote_path(pair, &path)) {
                        w = dav::Written { etag: e.etag, fileid: e.fileid };
                    }
                }
                journal.put(pair.id, &path, &Record {
                    is_dir: false,
                    size: local.size,
                    mtime_ms: local.mtime_ms,
                    local_id: scan::file_id(&local_path(&root, &path)),
                    etag: w.etag,
                    fileid: w.fileid,
                    sha1: None,
                    rmtime: local.mtime_ms / 1000,
                });
                out.uploaded += 1;
            }
            (Action::Download { remote, .. } | Action::Conflict { remote, .. }, Ok(f)) => {
                let fresh = !f.written.etag.is_empty() && f.written.etag != remote.etag;
                journal.put(pair.id, &path, &Record {
                    is_dir: false,
                    size: f.size,
                    mtime_ms: f.mtime_ms,
                    local_id: scan::file_id(&local_path(&root, &path)),
                    etag: if f.written.etag.is_empty() { remote.etag.clone() } else { f.written.etag },
                    fileid: if f.written.fileid.is_empty() { remote.fileid.clone() } else { f.written.fileid },
                    sha1: if fresh { None } else { remote.sha1.clone() },
                    rmtime: remote.mtime,
                });
                out.downloaded += 1;
            }
            (_, Err(e)) => {
                core.check(&e);
                if e != DavError::Cancelled {
                    failures.push((path, e.to_string()));
                } else {
                    failures.push((path, "Cancelada".into()));
                }
            }
            _ => {}
        }
        step();
    }

    // 5. deletions: here to the recycle bin, there to the cloud's trash
    for a in &plan {
        match a {
            Action::DeleteLocal { path, local, .. } => {
                let p = local_path(&root, path);
                if !p.exists() {
                    journal.forget(pair.id, path);
                } else if !unchanged(&p, local) {
                    failures.push((path.clone(), "Cambió en este PC; no se borra".into()));
                } else {
                    match to_recycle_bin(&p) {
                        Ok(_) => {
                            journal.forget(pair.id, path);
                            out.deleted += 1;
                        }
                        Err(e) => failures.push((path.clone(), format!("No se pudo mandar a la Papelera: {e}"))),
                    }
                }
                step();
            }
            Action::DeleteRemote { path, .. } => {
                match conn.delete(&pair.space, &remote_path(pair, path)) {
                    Ok(_) => {
                        journal.forget(pair.id, path);
                        out.deleted += 1;
                    }
                    Err(e) => {
                        core.check(&e);
                        failures.push((path.clone(), e.to_string()))
                    }
                }
                step();
            }
            _ => {}
        }
    }

    // 6. the cloud's folders listed this time: their etag written down where everything inside was agreed (a
    // folder with something pending is listed again next time)
    let pending: Vec<&str> = failures
        .iter()
        .map(|(p, _)| p.as_str())
        .chain(out.held.iter().flat_map(|(a, b)| a.iter().chain(b.iter()).map(|s| s.as_str())))
        .collect();
    let settling: Vec<String> = if out.settling { l.iter().filter(|(_, x)| x.mtime_ms > fresh_ms).map(|(p, _)| p.clone()).collect() } else { vec![] };
    journal.batch(|b| {
        for (dir, etag) in &remote.listed {
            let clean = !pending.iter().any(|p| within(p, dir)) && !settling.iter().any(|p| within(p, dir));
            b.set_etag(pair.id, dir, if clean { etag } else { "" });
        }
    });
    l.clear();
    out.failures = failures;
    Ok(out)
}

/// Deleted here: to the recycle bin (the tests delete for real, so as not to fill the user's bin).
fn to_recycle_bin(path: &Path) -> Result<(), String> {
    if cfg!(test) {
        let r = if path.is_dir() { std::fs::remove_dir_all(path) } else { std::fs::remove_file(path) };
        return r.map_err(|e| e.to_string());
    }
    trash::delete(path).map_err(|e| e.to_string())
}

/// What the cloud's folder (and so the pair) is called: its name, or the space's for its root.
pub fn label(pair: &Pair) -> String {
    let name = dav::split(&pair.remote).1;
    if name.is_empty() { pair.space_name.clone() } else { name }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conflict_names() {
        assert_eq!(conflict_name("informe.docx", "PC", "2026-12-15 10.30"), "informe (conflicto PC 2026-12-15 10.30).docx");
        assert_eq!(conflict_name("LEEME", "PC", "x"), "LEEME (conflicto PC x)");
        assert_eq!(conflict_name(".env", "PC", "x"), ".env (conflicto PC x)");
        assert!(is_conflict_copy("informe (conflicto PC 2026-12-15 10.30).docx"));
    }
}
