//! What to do to make a folder of this PC and one of the cloud the same again: a pure function of three views of
//! every path (as it is here, as it is on the cloud, and as both were agreed the last time, in the journal).
//!
//! - Changed on one side only: the change goes to the other one (a new file, an edit, a deletion, a rename).
//! - Changed on both sides: both are kept (a conflict: this PC's copy is renamed and the cloud's comes down),
//!   unless both are the same file after all (same size and SHA1).
//! - Deleted on one side and edited on the other: the edit wins (it is copied back).
//! - Renames and moves are seen as such (by `oc:fileid` on the cloud and by NTFS's file id here), so a moved
//!   folder is moved on the other side, not deleted and copied again.
//!
//! Paths are relative to the pair's folders, with `/`, without a leading one; "" is the pair's folder itself.

use std::collections::{BTreeMap, HashMap};

use crate::config::Mode;
use crate::dav::Cond;
use crate::transfers::Expect;

/// A file or folder of this PC.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Local {
    pub is_dir: bool,
    pub size: u64,
    pub mtime_ms: i64,
    /// NTFS's file id (only for what may have been moved: what is new since the last time)
    pub id: Option<String>,
}

/// A file or folder of the cloud.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Remote {
    pub is_dir: bool,
    pub size: u64,
    /// seconds
    pub mtime: i64,
    pub etag: String,
    pub fileid: String,
    pub sha1: Option<String>,
}

/// What both sides were when last agreed.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Record {
    pub is_dir: bool,
    /// this PC's side
    pub size: u64,
    pub mtime_ms: i64,
    pub local_id: Option<String>,
    /// the cloud's side; a folder's etag is empty when not everything inside it was agreed (it is listed again)
    pub etag: String,
    pub fileid: String,
    pub sha1: Option<String>,
    pub rmtime: i64,
}

impl Record {
    pub fn of(local: &Local, remote: &Remote) -> Self {
        Record {
            is_dir: local.is_dir,
            size: local.size,
            mtime_ms: local.mtime_ms,
            local_id: local.id.clone(),
            etag: remote.etag.clone(),
            fileid: remote.fileid.clone(),
            sha1: remote.sha1.clone(),
            rmtime: remote.mtime,
        }
    }

    pub fn remote(&self) -> Remote {
        Remote { is_dir: self.is_dir, size: self.size, mtime: self.rmtime, etag: self.etag.clone(), fileid: self.fileid.clone(), sha1: self.sha1.clone() }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Upload { path: String, cond: Cond, local: Local },
    Download { path: String, remote: Remote, expect: Expect },
    MkdirRemote { path: String },
    MkdirLocal { path: String },
    DeleteLocal { path: String, is_dir: bool, local: Local },
    DeleteRemote { path: String, is_dir: bool },
    MoveLocal { from: String, to: String },
    MoveRemote { from: String, to: String },
    /// both changed: this PC's copy is kept with another name and the cloud's comes here
    Conflict { path: String, remote: Remote, local: Local },
    /// both sides are already the same: written down
    Record { path: String, record: Record },
    /// gone from both: forgotten
    Forget { path: String },
}

impl Action {
    pub fn path(&self) -> &str {
        match self {
            Action::Upload { path, .. }
            | Action::Download { path, .. }
            | Action::MkdirRemote { path }
            | Action::MkdirLocal { path }
            | Action::DeleteLocal { path, .. }
            | Action::DeleteRemote { path, .. }
            | Action::Conflict { path, .. }
            | Action::Record { path, .. }
            | Action::Forget { path } => path,
            Action::MoveLocal { to, .. } | Action::MoveRemote { to, .. } => to,
        }
    }
}

#[cfg(test)]
pub fn parent(path: &str) -> &str {
    path.rfind('/').map(|i| &path[..i]).unwrap_or("")
}

/// `path` is `dir` or inside it.
pub fn within(path: &str, dir: &str) -> bool {
    dir.is_empty() || path == dir || (path.len() > dir.len() && path.starts_with(dir) && path.as_bytes()[dir.len()] == b'/')
}

fn rekey<T: Clone>(map: &mut BTreeMap<String, T>, from: &str, to: &str) {
    let moved: Vec<String> = map.keys().filter(|k| within(k, from)).cloned().collect();
    for k in moved {
        if let Some(v) = map.remove(&k) {
            map.insert(format!("{to}{}", &k[from.len()..]), v);
        }
    }
}

/// The local file changed since it was agreed.
fn local_changed(l: &Local, j: &Record) -> bool {
    !l.is_dir && (l.size != j.size || l.mtime_ms != j.mtime_ms)
}

/// The cloud's file changed since it was agreed (an etag changed with the same SHA1 is not a change: a move).
fn remote_changed(r: &Remote, j: &Record) -> bool {
    !r.is_dir && r.etag != j.etag && !(r.size == j.size && r.sha1.is_some() && r.sha1 == j.sha1)
}

/// Finds renames and moves, does them on the other side, and leaves the three views as if they had been done.
fn moves(l: &mut BTreeMap<String, Local>, r: &mut BTreeMap<String, Remote>, j: &mut BTreeMap<String, Record>, mode: Mode, out: &mut Vec<Action>) {
    // on the cloud: something agreed is gone from where it was and its fileid is somewhere new
    if mode != Mode::Up {
        let gone: HashMap<String, String> = j
            .iter()
            .filter(|(p, rec)| !p.is_empty() && !r.contains_key(*p) && !rec.fileid.is_empty())
            .map(|(p, rec)| (rec.fileid.clone(), p.clone()))
            .collect();
        if !gone.is_empty() {
            let found: Vec<(String, String)> = r
                .iter()
                .filter(|(p, _)| !j.contains_key(*p))
                .filter_map(|(p, rem)| gone.get(&rem.fileid).map(|from| (from.clone(), p.clone())))
                .collect();
            for (from, to) in found {
                // the outermost one only (a moved folder takes what is inside with it), and only what this PC
                // still has as it was agreed, where nothing is in the way
                if !j.contains_key(&from) || r.contains_key(&from) || l.contains_key(&to) {
                    continue;
                }
                let (Some(here), Some(rec)) = (l.get(&from), j.get(&from)) else { continue };
                if here.is_dir != rec.is_dir || local_changed(here, rec) {
                    continue;
                }
                out.push(Action::MoveLocal { from: from.clone(), to: to.clone() });
                rekey(l, &from, &to);
                rekey(j, &from, &to);
            }
        }
    }
    // on this PC: something agreed is gone from where it was and its file id is somewhere new
    if mode != Mode::Down {
        let gone: HashMap<String, String> = j
            .iter()
            .filter(|(p, _)| !p.is_empty() && !l.contains_key(*p))
            .filter_map(|(p, rec)| rec.local_id.clone().map(|id| (id, p.clone())))
            .collect();
        if !gone.is_empty() {
            let found: Vec<(String, String)> = l
                .iter()
                .filter(|(p, _)| !j.contains_key(*p))
                .filter_map(|(p, loc)| loc.id.as_ref().and_then(|id| gone.get(id)).map(|from| (from.clone(), p.clone())))
                .collect();
            for (from, to) in found {
                if !j.contains_key(&from) || l.contains_key(&from) || r.contains_key(&to) {
                    continue;
                }
                let (Some(there), Some(rec)) = (r.get(&from), j.get(&from)) else { continue };
                if there.is_dir != rec.is_dir || remote_changed(there, rec) {
                    continue;
                }
                out.push(Action::MoveRemote { from: from.clone(), to: to.clone() });
                rekey(r, &from, &to);
                rekey(j, &from, &to);
            }
        }
    }
}

/// The plan for one round. `same`: whether this PC's file is the cloud's one (same size and SHA1, worked out
/// only when asked: it reads the file).
pub fn reconcile(
    mut l: BTreeMap<String, Local>,
    mut r: BTreeMap<String, Remote>,
    mut j: BTreeMap<String, Record>,
    mode: Mode,
    same: &mut dyn FnMut(&str, &Local, &Remote) -> bool,
) -> Vec<Action> {
    let mut out = Vec::new();
    // the pair's folders themselves are not compared
    l.remove("");
    r.remove("");
    j.remove("");
    moves(&mut l, &mut r, &mut j, mode, &mut out);

    let mut paths: Vec<String> = l.keys().chain(r.keys()).chain(j.keys()).cloned().collect();
    paths.sort();
    paths.dedup();

    let mut per: BTreeMap<String, Action> = BTreeMap::new();
    for path in &paths {
        let (lo, re, rec) = (l.get(path), r.get(path), j.get(path));
        // a file where there was a folder (or the other way round) on one side: as a deletion and a new one
        let (lo, rec) = match (lo, rec) {
            (Some(a), Some(b)) if a.is_dir != b.is_dir => (Some(a), None),
            x => x,
        };
        let (re, rec) = match (re, rec) {
            (Some(a), Some(b)) if a.is_dir != b.is_dir => (Some(a), None),
            x => x,
        };
        let action = match (lo, re, rec) {
            (None, None, None) => None,
            (None, None, Some(_)) => Some(Action::Forget { path: path.clone() }),
            (Some(lo), Some(re), _) if lo.is_dir != re.is_dir => None, // a file against a folder: left alone, said
            (Some(lo), Some(re), Some(rec)) => both_sides(path, lo, re, rec, mode, same),
            (Some(lo), Some(re), None) => {
                if lo.is_dir || same(path, lo, re) {
                    Some(Action::Record { path: path.clone(), record: Record::of(lo, re) })
                } else {
                    match mode {
                        Mode::Up => Some(Action::Upload { path: path.clone(), cond: Cond::Any, local: lo.clone() }),
                        _ => Some(Action::Conflict { path: path.clone(), remote: re.clone(), local: lo.clone() }),
                    }
                }
            }
            // only here
            (Some(lo), None, rec) => match (rec, mode) {
                (_, Mode::Down) if rec.is_none() => None,
                // deleted on the cloud and not changed here: deleted here too
                (Some(rec), Mode::Both | Mode::Down) if !local_changed(lo, rec) => {
                    Some(Action::DeleteLocal { path: path.clone(), is_dir: lo.is_dir, local: lo.clone() })
                }
                // deleted on the cloud and changed here (Down: kept here, forgotten)
                (Some(_), Mode::Down) => Some(Action::Forget { path: path.clone() }),
                _ if lo.is_dir => Some(Action::MkdirRemote { path: path.clone() }),
                _ => Some(Action::Upload { path: path.clone(), cond: Cond::IfNone, local: lo.clone() }),
            },
            // only on the cloud
            (None, Some(re), rec) => match (rec, mode) {
                (None, Mode::Up) => None,
                (Some(rec), Mode::Both | Mode::Up) if !remote_changed(re, rec) => Some(Action::DeleteRemote { path: path.clone(), is_dir: re.is_dir }),
                (Some(_), Mode::Up) => Some(Action::Forget { path: path.clone() }),
                _ if re.is_dir => Some(Action::MkdirLocal { path: path.clone() }),
                _ => Some(Action::Download { path: path.clone(), remote: re.clone(), expect: Expect::Absent }),
            },
        };
        if let Some(a) = action {
            per.insert(path.clone(), a);
        }
    }
    folders(&mut per, &j);
    out.extend(per.into_values());
    out
}

fn both_sides(path: &str, lo: &Local, re: &Remote, rec: &Record, mode: Mode, same: &mut dyn FnMut(&str, &Local, &Remote) -> bool) -> Option<Action> {
    let path = path.to_string();
    // NTFS's id is only looked at for what is new: the one written down stays
    let keep_id = |mut r: Record| {
        if r.local_id.is_none() {
            r.local_id = rec.local_id.clone();
        }
        r
    };
    if lo.is_dir {
        // a folder on both sides: only its fileid is worth writing down again (its etag is written after the round)
        return (rec.fileid != re.fileid || rec.local_id.is_none() && lo.id.is_some())
            .then(|| Action::Record { path, record: keep_id(Record { etag: rec.etag.clone(), ..Record::of(lo, re) }) });
    }
    let lc = local_changed(lo, rec);
    let mut rc = remote_changed(re, rec);
    // the cloud's etag changed, this PC's file did not, and it is the same file: nothing to bring down
    if rc && !lc && re.size == lo.size && re.sha1.is_some() && same(&path, lo, re) {
        rc = false;
    }
    match (lc, rc, mode) {
        (false, false, _) => (re.etag != rec.etag || rec.local_id.is_none() && lo.id.is_some()).then(|| Action::Record { path, record: keep_id(Record::of(lo, re)) }),
        (true, false, Mode::Both | Mode::Up) => Some(Action::Upload { path, cond: Cond::IfMatch(re.etag.clone()), local: lo.clone() }),
        (true, true, Mode::Up) => Some(Action::Upload { path, cond: Cond::Any, local: lo.clone() }),
        (true, false, Mode::Down) | (false, true, Mode::Up) => None,
        (false, true, Mode::Both | Mode::Down) => Some(Action::Download { path, remote: re.clone(), expect: Expect::Same(lo.size, lo.mtime_ms) }),
        (true, true, Mode::Both | Mode::Down) => {
            if re.size == lo.size && same(&path, lo, re) {
                Some(Action::Record { path, record: keep_id(Record::of(lo, re)) })
            } else {
                Some(Action::Conflict { path, remote: re.clone(), local: lo.clone() })
            }
        }
    }
}

/// A folder deleted on one side is deleted whole on the other (one action), unless something inside it changed
/// there: then it is made again, and what changed goes into it.
fn folders(per: &mut BTreeMap<String, Action>, j: &BTreeMap<String, Record>) {
    let dirs: Vec<(String, bool)> = per
        .iter()
        .filter_map(|(p, a)| match a {
            Action::DeleteLocal { is_dir: true, .. } => Some((p.clone(), true)),
            Action::DeleteRemote { is_dir: true, .. } => Some((p.clone(), false)),
            _ => None,
        })
        .collect();
    for (dir, local_side) in dirs {
        if !per.contains_key(&dir) {
            continue; // inside a folder already handled
        }
        let inside: Vec<&Action> = per.range(format!("{dir}/")..).take_while(|(p, _)| within(p, &dir)).map(|(_, a)| a).collect();
        let keeps = inside.iter().any(|a| {
            if local_side {
                matches!(a, Action::Upload { .. } | Action::MkdirRemote { .. } | Action::Conflict { .. })
            } else {
                matches!(a, Action::Download { .. } | Action::MkdirLocal { .. } | Action::Conflict { .. })
            }
        });
        if keeps {
            // made again on the side it was deleted from; inside, each one as it is
            let again = if local_side { Action::MkdirRemote { path: dir.clone() } } else { Action::MkdirLocal { path: dir.clone() } };
            per.insert(dir.clone(), again);
            // the deletions inside stay (what did not change goes); what changed is copied into the folder again
            let _ = j;
        } else {
            // one deletion of the whole folder; what is inside is only forgotten
            let inner: Vec<String> = per.range(format!("{dir}/")..).take_while(|(p, _)| within(p, &dir)).map(|(p, _)| p.clone()).collect();
            for p in inner {
                per.insert(p.clone(), Action::Forget { path: p });
            }
        }
    }
}

/// How many files a plan deletes, on this PC and on the cloud (a folder counts what was inside it).
pub fn deletions(plan: &[Action], j: &BTreeMap<String, Record>) -> (Vec<String>, Vec<String>) {
    let mut here = Vec::new();
    let mut there = Vec::new();
    let files_in = |dir: &str| -> Vec<String> {
        j.range(format!("{dir}/")..).take_while(|(p, _)| within(p, dir)).filter(|(_, r)| !r.is_dir).map(|(p, _)| p.clone()).collect()
    };
    for a in plan {
        match a {
            Action::DeleteLocal { path, is_dir: false, .. } => here.push(path.clone()),
            Action::DeleteLocal { path, is_dir: true, .. } => here.extend(files_in(path)),
            Action::DeleteRemote { path, is_dir: false } => there.push(path.clone()),
            Action::DeleteRemote { path, is_dir: true } => there.extend(files_in(path)),
            _ => {}
        }
    }
    (here, there)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lf(size: u64, mtime_ms: i64) -> Local {
        Local { is_dir: false, size, mtime_ms, id: None }
    }
    fn ld() -> Local {
        Local { is_dir: true, ..Default::default() }
    }
    fn rf(size: u64, etag: &str, fileid: &str) -> Remote {
        Remote { is_dir: false, size, mtime: 0, etag: etag.into(), fileid: fileid.into(), sha1: None }
    }
    fn rd(fileid: &str) -> Remote {
        Remote { is_dir: true, etag: "d".into(), fileid: fileid.into(), ..Default::default() }
    }
    fn agreed(l: &Local, r: &Remote) -> Record {
        Record::of(l, r)
    }
    fn never(_: &str, _: &Local, _: &Remote) -> bool {
        false
    }
    fn map<T>(items: Vec<(&str, T)>) -> BTreeMap<String, T> {
        items.into_iter().map(|(k, v)| (k.to_string(), v)).collect()
    }
    fn plan(l: Vec<(&str, Local)>, r: Vec<(&str, Remote)>, j: Vec<(&str, Record)>, mode: Mode) -> Vec<Action> {
        reconcile(map(l), map(r), map(j), mode, &mut never)
    }

    #[test]
    fn nothing_changed() {
        let (l, r) = (lf(5, 1000), rf(5, "e1", "f1"));
        assert!(plan(vec![("a.txt", l.clone())], vec![("a.txt", r.clone())], vec![("a.txt", agreed(&l, &r))], Mode::Both).is_empty());
    }

    #[test]
    fn new_on_each_side() {
        let p = plan(vec![("nuevo.txt", lf(3, 1)), ("dir", ld())], vec![("remoto.txt", rf(4, "e", "f")), ("rdir", rd("x"))], vec![], Mode::Both);
        assert!(p.contains(&Action::Upload { path: "nuevo.txt".into(), cond: Cond::IfNone, local: lf(3, 1) }));
        assert!(p.contains(&Action::MkdirRemote { path: "dir".into() }));
        assert!(p.contains(&Action::Download { path: "remoto.txt".into(), remote: rf(4, "e", "f"), expect: Expect::Absent }));
        assert!(p.contains(&Action::MkdirLocal { path: "rdir".into() }));
    }

    #[test]
    fn edited_on_one_side() {
        let (l, r) = (lf(5, 1000), rf(5, "e1", "f1"));
        let j = agreed(&l, &r);
        // here
        let p = plan(vec![("a.txt", lf(6, 2000))], vec![("a.txt", r.clone())], vec![("a.txt", j.clone())], Mode::Both);
        assert_eq!(p, vec![Action::Upload { path: "a.txt".into(), cond: Cond::IfMatch("e1".into()), local: lf(6, 2000) }]);
        // on the cloud
        let p = plan(vec![("a.txt", l.clone())], vec![("a.txt", rf(7, "e2", "f1"))], vec![("a.txt", j.clone())], Mode::Both);
        assert_eq!(p, vec![Action::Download { path: "a.txt".into(), remote: rf(7, "e2", "f1"), expect: Expect::Same(5, 1000) }]);
    }

    #[test]
    fn edited_on_both_sides_is_a_conflict_unless_the_same() {
        let (l, r) = (lf(5, 1000), rf(5, "e1", "f1"));
        let j = agreed(&l, &r);
        let p = plan(vec![("a.txt", lf(6, 2000))], vec![("a.txt", rf(6, "e2", "f1"))], vec![("a.txt", j.clone())], Mode::Both);
        assert!(matches!(&p[..], [Action::Conflict { path, .. }] if path == "a.txt"));
        let mut same = |_: &str, _: &Local, _: &Remote| true;
        let p = reconcile(map(vec![("a.txt", lf(6, 2000))]), map(vec![("a.txt", rf(6, "e2", "f1"))]), map(vec![("a.txt", j)]), Mode::Both, &mut same);
        assert!(matches!(&p[..], [Action::Record { .. }]));
    }

    #[test]
    fn deleted_on_one_side() {
        let (l, r) = (lf(5, 1000), rf(5, "e1", "f1"));
        let j = agreed(&l, &r);
        let p = plan(vec![], vec![("a.txt", r.clone())], vec![("a.txt", j.clone())], Mode::Both);
        assert_eq!(p, vec![Action::DeleteRemote { path: "a.txt".into(), is_dir: false }]);
        let p = plan(vec![("a.txt", l.clone())], vec![], vec![("a.txt", j.clone())], Mode::Both);
        assert_eq!(p, vec![Action::DeleteLocal { path: "a.txt".into(), is_dir: false, local: l.clone() }]);
        // both
        assert_eq!(plan(vec![], vec![], vec![("a.txt", j)], Mode::Both), vec![Action::Forget { path: "a.txt".into() }]);
    }

    #[test]
    fn an_edit_wins_over_a_deletion() {
        let (l, r) = (lf(5, 1000), rf(5, "e1", "f1"));
        let j = agreed(&l, &r);
        let p = plan(vec![("a.txt", lf(9, 3000))], vec![], vec![("a.txt", j.clone())], Mode::Both);
        assert_eq!(p, vec![Action::Upload { path: "a.txt".into(), cond: Cond::IfNone, local: lf(9, 3000) }]);
        let p = plan(vec![], vec![("a.txt", rf(9, "e9", "f1"))], vec![("a.txt", j)], Mode::Both);
        assert!(matches!(&p[..], [Action::Download { expect: Expect::Absent, .. }]));
    }

    #[test]
    fn a_folder_deleted_goes_whole_unless_something_inside_changed() {
        let (dl, dr) = (ld(), rd("D"));
        let (fl, fr) = (lf(1, 1), rf(1, "e", "F"));
        let (gl, gr) = (lf(2, 2), rf(2, "g", "G"));
        let j = vec![("d", agreed(&dl, &dr)), ("d/f", agreed(&fl, &fr)), ("d/g", agreed(&gl, &gr))];
        // deleted on the cloud, nothing changed here
        let p = plan(vec![("d", dl.clone()), ("d/f", fl.clone()), ("d/g", gl.clone())], vec![], j.clone(), Mode::Both);
        assert_eq!(p[0], Action::DeleteLocal { path: "d".into(), is_dir: true, local: dl.clone() });
        assert!(p[1..].iter().all(|a| matches!(a, Action::Forget { .. })));
        // deleted on the cloud, d/g edited here: d is made again there, d/g goes up, d/f is deleted here
        let p = plan(vec![("d", dl.clone()), ("d/f", fl.clone()), ("d/g", lf(3, 3))], vec![], j.clone(), Mode::Both);
        assert!(p.contains(&Action::MkdirRemote { path: "d".into() }));
        assert!(p.contains(&Action::Upload { path: "d/g".into(), cond: Cond::IfNone, local: lf(3, 3) }));
        assert!(p.contains(&Action::DeleteLocal { path: "d/f".into(), is_dir: false, local: fl.clone() }));
        // deleted here: one deletion on the cloud
        let p = plan(vec![], vec![("d", dr.clone()), ("d/f", fr.clone()), ("d/g", gr.clone())], j.clone(), Mode::Both);
        assert_eq!(p[0], Action::DeleteRemote { path: "d".into(), is_dir: true });
        let (here, there) = deletions(&p, &map(j));
        assert!(here.is_empty());
        assert_eq!(there, vec!["d/f".to_string(), "d/g".to_string()]);
    }

    #[test]
    fn a_rename_on_the_cloud_is_a_rename_here() {
        let (dl, dr) = (Local { id: Some("L1".into()), ..ld() }, rd("D"));
        let (fl, fr) = (lf(1, 1), rf(1, "e", "F"));
        let j = vec![("viejo", agreed(&dl, &dr)), ("viejo/f", agreed(&fl, &fr))];
        let p = plan(
            vec![("viejo", dl.clone()), ("viejo/f", fl.clone())],
            vec![("nuevo", rd("D")), ("nuevo/f", fr.clone())],
            j,
            Mode::Both,
        );
        assert_eq!(p, vec![Action::MoveLocal { from: "viejo".into(), to: "nuevo".into() }]);
    }

    #[test]
    fn a_rename_here_is_a_rename_on_the_cloud() {
        let fl = Local { id: Some("ID7".into()), ..lf(10, 5) };
        let fr = rf(10, "e", "F");
        let j = vec![("a.txt", agreed(&fl, &fr))];
        let p = plan(vec![("b.txt", fl.clone())], vec![("a.txt", fr.clone())], j, Mode::Both);
        assert_eq!(p, vec![Action::MoveRemote { from: "a.txt".into(), to: "b.txt".into() }]);
    }

    #[test]
    fn an_etag_changed_with_the_same_sha1_is_not_an_edit() {
        let l = lf(5, 1000);
        let r = Remote { sha1: Some("abc".into()), ..rf(5, "e1", "F") };
        let j = agreed(&l, &r);
        let p = plan(vec![("a", l.clone())], vec![("a", Remote { etag: "e2".into(), ..r.clone() })], vec![("a", j)], Mode::Both);
        // only written down again with the new etag
        assert!(matches!(&p[..], [Action::Record { record, .. }] if record.etag == "e2"));
    }

    #[test]
    fn one_way_modes() {
        let (l, r) = (lf(5, 1000), rf(5, "e1", "f1"));
        let j = agreed(&l, &r);
        // up: the cloud's changes stay there; a deletion there is uploaded again
        assert!(plan(vec![("a", l.clone())], vec![("a", rf(6, "e2", "f1"))], vec![("a", j.clone())], Mode::Up).is_empty());
        assert!(plan(vec![], vec![("n", rf(1, "x", "y"))], vec![], Mode::Up).is_empty());
        assert!(matches!(&plan(vec![("a", l.clone())], vec![], vec![("a", j.clone())], Mode::Up)[..], [Action::Upload { cond: Cond::IfNone, .. }]));
        // down: this PC's changes stay here; a deletion here is brought down again
        assert!(plan(vec![("a", lf(6, 2))], vec![("a", r.clone())], vec![("a", j.clone())], Mode::Down).is_empty());
        assert!(plan(vec![("n", lf(1, 1))], vec![], vec![], Mode::Down).is_empty());
        assert!(matches!(&plan(vec![], vec![("a", r.clone())], vec![("a", j.clone())], Mode::Down)[..], [Action::Download { .. }]));
    }

    #[test]
    fn both_new_and_the_same() {
        let mut same = |_: &str, _: &Local, _: &Remote| true;
        let p = reconcile(map(vec![("a", lf(5, 1))]), map(vec![("a", rf(5, "e", "f"))]), BTreeMap::new(), Mode::Both, &mut same);
        assert!(matches!(&p[..], [Action::Record { .. }]));
        let p = plan(vec![("a", lf(5, 1))], vec![("a", rf(6, "e", "f"))], vec![], Mode::Both);
        assert!(matches!(&p[..], [Action::Conflict { .. }]));
    }

    #[test]
    fn writing_down_again_keeps_the_ntfs_id() {
        let l = lf(5, 1000);
        let r = Remote { sha1: Some("abc".into()), ..rf(5, "e1", "F") };
        let j = Record { local_id: Some("ID".into()), ..agreed(&l, &r) };
        let p = plan(vec![("a", l.clone())], vec![("a", Remote { etag: "e2".into(), ..r.clone() })], vec![("a", j)], Mode::Both);
        assert!(matches!(&p[..], [Action::Record { record, .. }] if record.local_id.as_deref() == Some("ID")));
        let jd = Record { local_id: Some("DIR".into()), fileid: "viejo".into(), ..agreed(&ld(), &rd("viejo")) };
        let p = plan(vec![("d", ld())], vec![("d", rd("nuevo"))], vec![("d", jd)], Mode::Both);
        assert!(matches!(&p[..], [Action::Record { record, .. }] if record.local_id.as_deref() == Some("DIR") && record.fileid == "nuevo"));
    }

    #[test]
    fn within_paths() {
        assert!(within("a/b", "a"));
        assert!(!within("ab", "a"));
        assert!(within("a", "a"));
        assert!(within("x", ""));
        assert_eq!(parent("a/b/c"), "a/b");
        assert_eq!(parent("a"), "");
    }
}
