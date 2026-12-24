//! Both sides of a synced folder as they are now.
//!
//! - This PC: walked whole every round (Windows gives sizes and dates with the folder's listing: cheap).
//! - The cloud: only the folders whose etag changed since the last time are listed; the others are as the
//!   journal says.
//!
//! What is left out on both sides: Windows' and Office's own files, downloads not finished, the pair's own
//! patterns, and, from the cloud, names Windows cannot have.

use std::collections::{BTreeMap, HashSet};
use std::io::Read;
use std::path::Path;

use super::reconcile::{within, Local, Record, Remote};
use crate::dav::{self, Conn, DavError};

/// Names never synced: Windows' and Office's own files and what is being downloaded or written.
pub fn ignored_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    matches!(lower.as_str(), "desktop.ini" | ".directory" | "thumbs.db" | "ehthumbs.db" | ".ds_store" | "$recycle.bin" | "system volume information")
        // the bin of a disk of its own, on Linux
        || lower.starts_with(".trash-")
        || lower.starts_with("~$")
        || lower.starts_with(".~lock.")
        || lower.ends_with(crate::transfers::PART)
        || lower.ends_with(".tmp")
        || lower.ends_with(".crdownload")
        || lower.ends_with(".partial")
}

/// `*` and `?`, ignoring case.
pub fn glob(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.to_lowercase().chars().collect();
    let t: Vec<char> = text.to_lowercase().chars().collect();
    let (mut pi, mut ti, mut star, mut mark) = (0, 0, None, 0);
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            mark = ti;
            pi += 1;
        } else if let Some(s) = star {
            pi = s + 1;
            mark += 1;
            ti = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

/// What a pair leaves out: the usual names and its own patterns (a name, `*.bak`, or a path, `build/*`). A pattern
/// that starts with `/` is one folder or file from the pair's root (`/Lectura`, `/Salud/Pruebas`): it and all it
/// holds. The app's folder tree writes those; a bare name (`Lectura`) is left out at any depth.
pub struct Rules {
    patterns: Vec<String>,
    anchored: Vec<String>,
}

impl Rules {
    pub fn new(patterns: &[String]) -> Self {
        let mut rules = Rules { patterns: Vec::new(), anchored: Vec::new() };
        for p in patterns {
            let p = p.trim().replace('\\', "/");
            let clean = p.trim_matches('/').to_string();
            if clean.is_empty() {
                continue;
            }
            if p.starts_with('/') {
                rules.anchored.push(clean);
            } else {
                rules.patterns.push(clean);
            }
        }
        rules
    }

    pub fn ignored(&self, rel: &str) -> bool {
        let name = rel.rsplit('/').next().unwrap_or(rel);
        ignored_name(name) || self.anchored.iter().any(|a| under(a, rel)) || self.patterns.iter().any(|p| if p.contains('/') { glob(p, rel) } else { glob(p, name) })
    }
}

/// `rel` is the path `anchor` or something inside it (ignoring case, as Windows does).
fn under(anchor: &str, rel: &str) -> bool {
    let (a, r) = (anchor.to_lowercase(), rel.to_lowercase());
    r == a || r.starts_with(&format!("{a}/"))
}

/// The path inside a folder as the journal and the cloud write it. (On Linux a `\` is a letter like any other: those
/// names are left out, see `bad_here`.)
pub fn slashes(rel: &Path) -> String {
    let rel = rel.to_string_lossy();
    if cfg!(windows) { rel.replace('\\', "/") } else { rel.into_owned() }
}

/// A name that cannot be on this system, or cannot go to the cloud and back the same: left out **on both sides**. (Left
/// out on one only, it would look deleted there, and be deleted on the other.) On Linux almost any name goes: Windows'
/// PCs leave on the cloud the ones they cannot have.
pub fn bad_here(name: &str) -> bool {
    if cfg!(windows) { bad_for_windows(name) } else { name.is_empty() || name.chars().any(|c| c == '\\' || c == '\u{FFFD}' || (c as u32) < 32) }
}

/// A name a Windows folder cannot have (it stays on the cloud only).
pub fn bad_for_windows(name: &str) -> bool {
    const RESERVED: [&str; 22] = [
        "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8", "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
    ];
    let stem = name.split('.').next().unwrap_or("").to_lowercase();
    name.is_empty()
        || name.chars().any(|c| matches!(c, '<' | '>' | ':' | '"' | '\\' | '|' | '?' | '*') || (c as u32) < 32)
        || name.ends_with('.')
        || name.ends_with(' ')
        || RESERVED.contains(&stem.as_str())
}

pub fn mtime_ms(meta: &std::fs::Metadata) -> i64 {
    crate::mtime_ms(meta)
}

/// This PC's folder (`skipped`: what it has that cannot be synced). `None`: the folder is not there (a disk not plugged in): nothing may be decided from that.
pub fn local(root: &Path, rules: &Rules, skipped: &mut Vec<(String, String)>) -> Option<BTreeMap<String, Local>> {
    if !root.is_dir() {
        return None;
    }
    let mut out = BTreeMap::new();
    out.insert(String::new(), Local { is_dir: true, ..Default::default() });
    let walker = walkdir::WalkDir::new(root).min_depth(1).follow_links(false).into_iter().filter_entry(|e| {
        let rel = e.path().strip_prefix(root).map(slashes).unwrap_or_default();
        if rules.ignored(&rel) {
            return false;
        }
        // (Windows cannot have them here)
        if !cfg!(windows) && bad_here(&e.file_name().to_string_lossy()) {
            skipped.push((rel, "su nombre no se puede sincronizar".into()));
            return false;
        }
        true
    });
    for entry in walker {
        let Ok(entry) = entry else { continue };
        let ft = entry.file_type();
        // links and junctions are not followed nor synced
        if ft.is_symlink() || !(ft.is_dir() || ft.is_file()) {
            continue;
        }
        let Ok(meta) = entry.metadata() else { continue };
        let rel = entry.path().strip_prefix(root).map(slashes).unwrap_or_default();
        out.insert(rel, Local { is_dir: ft.is_dir(), size: if ft.is_dir() { 0 } else { meta.len() }, mtime_ms: mtime_ms(&meta), id: None });
    }
    Some(out)
}

/// NTFS's id of a file or folder (it stays through renames and moves within the disk).
#[cfg(windows)]
pub fn file_id(path: &Path) -> Option<String> {
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Storage::FileSystem::{GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION, FILE_FLAG_BACKUP_SEMANTICS};
    let file = std::fs::OpenOptions::new().access_mode(0).custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0).open(path).ok()?;
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    unsafe { GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut info) }.ok()?;
    Some(format!("{:x}-{:x}{:08x}", info.dwVolumeSerialNumber, info.nFileIndexHigh, info.nFileIndexLow))
}

/// The inode and when it was made: a number freed by a deleted file goes to the next one, but not its date. Without
/// that date (some disks) there is no id: a move is a deletion and a new file.
#[cfg(not(windows))]
pub fn file_id(path: &Path) -> Option<String> {
    use std::os::unix::fs::MetadataExt;
    let meta = std::fs::symlink_metadata(path).ok()?;
    let born = meta.created().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos();
    (born > 0).then(|| format!("{:x}-{born:x}", meta.ino()))
}

/// The SHA1 of a file of this PC (lowercase hex).
pub fn sha1_file(path: &Path) -> Option<String> {
    use sha1::{Digest, Sha1};
    let mut file = std::fs::File::open(path).ok()?;
    let mut hasher = Sha1::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = file.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Some(hex::encode(hasher.finalize()))
}

/// What the cloud has, and what was left out of it (names Windows cannot have, names that differ only in
/// capitals, a file against a folder), to say so.
pub struct RemoteScan {
    pub entries: BTreeMap<String, Remote>,
    /// the folders listed this time, with their etag (written down at the end of the round)
    pub listed: Vec<(String, String)>,
    pub skipped: Vec<(String, String)>,
}

/// The cloud's folder `root` of `space`, listing only the folders whose etag is not the journal's.
pub fn remote(conn: &Conn, space: &str, root: &str, journal: &BTreeMap<String, Record>, rules: &Rules) -> Result<RemoteScan, DavError> {
    let mut scan = RemoteScan { entries: BTreeMap::new(), listed: Vec::new(), skipped: Vec::new() };
    let root = dav::clean(root);
    let mut pending = vec![String::new()];
    while let Some(dir) = pending.pop() {
        let at = if dir.is_empty() { root.clone() } else { dav::join(&root, &dir) };
        let all = conn.propfind(space, &at, 1)?;
        let mut seen: HashSet<String> = HashSet::new();
        for e in all {
            let rel = relative(&root, &e.path);
            if rel == dir {
                scan.listed.push((dir.clone(), e.etag.clone()));
                scan.entries.insert(rel, to_remote(&e));
                continue;
            }
            if rules.ignored(&rel) {
                continue;
            }
            if bad_here(&e.name) {
                scan.skipped.push((rel, if cfg!(windows) { "su nombre no vale en Windows" } else { "su nombre no se puede sincronizar" }.into()));
                continue;
            }
            if cfg!(windows) && !seen.insert(e.name.to_lowercase()) {
                scan.skipped.push((rel, "hay otro con el mismo nombre en otras mayúsculas".into()));
                continue;
            }
            if e.is_dir {
                match journal.get(&rel) {
                    // unchanged inside: as the journal says
                    Some(rec) if rec.is_dir && !rec.etag.is_empty() && rec.etag == e.etag => {
                        for (p, r) in journal.range(format!("{rel}/")..).take_while(|(p, _)| within(p, &rel)) {
                            scan.entries.insert(p.clone(), r.remote());
                        }
                    }
                    _ => pending.push(rel.clone()),
                }
            }
            scan.entries.insert(rel, to_remote(&e));
        }
    }
    Ok(scan)
}

/// "/Sync/a/b" inside "/Sync" → "a/b"; "/Sync" itself → "".
fn relative(root: &str, path: &str) -> String {
    if root == "/" {
        return path.trim_start_matches('/').to_string();
    }
    path.strip_prefix(root).map(|r| r.trim_start_matches('/').to_string()).unwrap_or_else(|| path.trim_start_matches('/').to_string())
}

fn to_remote(e: &dav::Entry) -> Remote {
    Remote { is_dir: e.is_dir, size: if e.is_dir { 0 } else { e.size }, mtime: e.mtime, etag: e.etag.clone(), fileid: e.fileid.clone(), sha1: e.sha1.clone() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn globs() {
        assert!(glob("*.bak", "a.BAK"));
        assert!(glob("build/*", "build/x/y"));
        assert!(!glob("*.bak", "a.bak2"));
        assert!(glob("a?c", "abc"));
        assert!(glob("*", ""));
        let rules = Rules::new(&["*.bak".into(), "node_modules".into(), "out/*".into()]);
        assert!(rules.ignored("x/y.bak"));
        assert!(rules.ignored("proyecto/node_modules"));
        assert!(rules.ignored("out/a"));
        assert!(!rules.ignored("x/out"));
        assert!(rules.ignored("Thumbs.db"));
        assert!(rules.ignored("doc/~$informe.docx"));
        assert!(rules.ignored("peli.mkv.~archivador"));
        assert!(!rules.ignored("informe.docx"));
    }

    #[test]
    fn anchored_paths() {
        let rules = Rules::new(&["/Lectura".into(), "/Salud/Pruebas/".into(), "Música".into()]);
        assert!(rules.ignored("Lectura"));
        assert!(rules.ignored("lectura/Comics/a.pdf"));
        assert!(!rules.ignored("Otros/Lectura"));
        assert!(!rules.ignored("Lecturas"));
        assert!(rules.ignored("Salud/Pruebas"));
        assert!(rules.ignored("Salud/Pruebas/Rodilla/x.jpg"));
        assert!(!rules.ignored("Salud"));
        assert!(!rules.ignored("Salud/Pruebas2"));
        // a bare name, as before: at any depth
        assert!(rules.ignored("Música"));
        assert!(rules.ignored("Otros/Música"));
    }

    #[test]
    fn relative_paths() {
        assert_eq!(relative("/", "/a/b"), "a/b");
        assert_eq!(relative("/", "/"), "");
        assert_eq!(relative("/Sync", "/Sync"), "");
        assert_eq!(relative("/Sync", "/Sync/a/b"), "a/b");
    }

    #[test]
    fn windows_names() {
        assert!(bad_for_windows("a:b"));
        assert!(bad_for_windows("nul.txt"));
        assert!(bad_for_windows("fin."));
        assert!(bad_for_windows("CON"));
        assert!(!bad_for_windows("console.txt"));
        assert!(!bad_for_windows("Año 2026 (copia).pdf"));
    }

    /// What cannot be synced is left out on this side too (and said), and what only Windows cannot have goes.
    #[cfg(not(windows))]
    #[test]
    fn linux_names() {
        assert!(bad_here("a\\b") && bad_here("a\nb"));
        assert!(!bad_here("a:b") && !bad_here("nul.txt") && !bad_here("fin."));
        let dir = std::env::temp_dir().join(format!("archivador-names-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for n in ["a:b", "a\\b", "Uno.txt", "uno.txt"] {
            std::fs::write(dir.join(n), "x").unwrap();
        }
        let mut skipped = vec![];
        let l = local(&dir, &Rules::new(&[]), &mut skipped).unwrap();
        assert_eq!(l.keys().map(String::as_str).collect::<Vec<_>>(), vec!["", "Uno.txt", "a:b", "uno.txt"]);
        assert_eq!(skipped.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn local_walk_and_ids() {
        let dir = std::env::temp_dir().join(format!("archivador-scan-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("sub/a.txt"), "hola").unwrap();
        std::fs::write(dir.join("Thumbs.db"), "x").unwrap();
        let l = local(&dir, &Rules::new(&[]), &mut vec![]).unwrap();
        let keys: Vec<&String> = l.keys().collect();
        assert_eq!(keys, vec!["", "sub", "sub/a.txt"]);
        assert_eq!(l["sub/a.txt"].size, 4);
        assert!(local(&dir.join("no-existe"), &Rules::new(&[]), &mut vec![]).is_none());
        let before = file_id(&dir.join("sub/a.txt"));
        assert!(before.is_some() || !cfg!(windows));
        let moved = dir.join("b.txt");
        std::fs::rename(dir.join("sub/a.txt"), &moved).unwrap();
        assert_eq!(file_id(&moved), before);
        assert_eq!(sha1_file(&moved).unwrap(), "99800b85d3383e3a2fb45eb7d0066a4879a9dad0");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
