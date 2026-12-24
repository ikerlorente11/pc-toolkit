//! The window's view of the cloud: the spaces, what is in a folder, and what can be done there (a new folder,
//! renaming, deleting, a public link), and uploads and downloads by hand: files or whole folders, queued as
//! transfers.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tauri::State;

use crate::dav::{self, Conn, DavError, Entry, Space};
use crate::transfers::{self, Job};
use crate::Core;

fn conn(core: &Core) -> Result<Conn, String> {
    core.conn().map_err(|e| {
        core.check(&e);
        e.to_string()
    })
}

/// Runs it away from the window's thread; an error of the cloud comes back as text (a refused password, also
/// to the rest of the app).
async fn blocking<T: Send + 'static>(core: &Arc<Core>, work: impl FnOnce(&Conn) -> Result<T, DavError> + Send + 'static) -> Result<T, String> {
    let core = core.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let conn = conn(&core)?;
        work(&conn).map_err(|e| {
            core.check(&e);
            e.to_string()
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn cloud_spaces(core: State<'_, Arc<Core>>) -> Result<Vec<Space>, String> {
    blocking(&core, |c| c.spaces()).await
}

#[derive(Serialize)]
pub struct Listing {
    folder: Entry,
    entries: Vec<Entry>,
}

#[tauri::command]
pub async fn cloud_list(core: State<'_, Arc<Core>>, space: String, path: String) -> Result<Listing, String> {
    blocking(&core, move |c| {
        let path = dav::clean(&path);
        let mut all = c.propfind(&space, &path, 1)?;
        let at = all.iter().position(|e| e.path == path).ok_or(DavError::NotFound)?;
        let folder = all.remove(at);
        let mut entries = all;
        entries.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| natural(&a.name, &b.name)));
        Ok(Listing { folder, entries })
    })
    .await
}

/// "Tema 2" before "Tema 10", ignoring case.
pub fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    fn parts(s: &str) -> Vec<(u8, String, u64)> {
        let mut out = Vec::new();
        let mut cur = String::new();
        let mut digits = false;
        for ch in s.chars() {
            if ch.is_ascii_digit() != digits && !cur.is_empty() {
                out.push(if digits { (0, String::new(), cur.parse().unwrap_or(u64::MAX)) } else { (1, cur.to_lowercase(), 0) });
                cur.clear();
            }
            digits = ch.is_ascii_digit();
            cur.push(ch);
        }
        if !cur.is_empty() {
            out.push(if digits { (0, String::new(), cur.parse().unwrap_or(u64::MAX)) } else { (1, cur.to_lowercase(), 0) });
        }
        out
    }
    parts(a).cmp(&parts(b))
}

#[tauri::command]
pub async fn cloud_mkdir(core: State<'_, Arc<Core>>, space: String, path: String) -> Result<(), String> {
    blocking(&core, move |c| {
        if c.stat(&space, &path)?.is_some() {
            return Err(DavError::Status(405, "ya hay algo con ese nombre".into()));
        }
        c.mkcol(&space, &path)
    })
    .await
}

#[tauri::command]
pub async fn cloud_rename(core: State<'_, Arc<Core>>, space: String, from: String, to: String) -> Result<(), String> {
    blocking(&core, move |c| {
        if c.stat(&space, &to)?.is_some() {
            return Err(DavError::Status(412, "ya hay algo con ese nombre".into()));
        }
        c.mv(&space, &from, &to, false)
    })
    .await
}

/// A folder's icon, kept on the folder in the cloud: the web, the phone and other PCs show it too.
#[tauri::command]
pub async fn cloud_set_icon(core: State<'_, Arc<Core>>, space: String, path: String, icon: String) -> Result<(), String> {
    blocking(&core, move |c| c.set_icon(&space, &path, &icon)).await
}

/// To the space's trash (it can be restored from the web).
#[tauri::command]
pub async fn cloud_delete(core: State<'_, Arc<Core>>, space: String, paths: Vec<String>) -> Result<(), String> {
    blocking(&core, move |c| {
        for p in paths {
            c.delete(&space, &p)?;
        }
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn cloud_link(core: State<'_, Arc<Core>>, space: String, item: String) -> Result<Link, String> {
    let password = link_password();
    let pw = password.clone();
    let url = blocking(&core, move |c| c.create_link(&space, &item, &pw)).await?;
    Ok(Link { url, password })
}

#[derive(serde::Serialize)]
pub struct Link {
    url: String,
    password: String,
}

/// A password easy to read aloud and to type, that the cloud's rules accept (upper and lower case, a digit and a
/// sign): «Kq7m-hx4t-rw9p», without letters that look alike.
pub fn link_password() -> String {
    const LOWER: &[u8] = b"abcdefghjkmnpqrstuvwxyz";
    const DIGITS: &[u8] = b"23456789";
    let mut bytes = [0u8; 12];
    getrandom::getrandom(&mut bytes).expect("random");
    let mut out = String::new();
    for (i, b) in bytes.iter().enumerate() {
        if i > 0 && i % 4 == 0 {
            out.push('-');
        }
        let c = if i % 4 == 2 { DIGITS[*b as usize % DIGITS.len()] } else { LOWER[*b as usize % LOWER.len()] };
        out.push(if i == 0 { c.to_ascii_uppercase() } else { c } as char);
    }
    out
}

#[cfg(test)]
mod link_tests {
    #[test]
    fn link_password_has_what_the_cloud_asks() {
        for _ in 0..50 {
            let p = super::link_password();
            assert_eq!(p.len(), 14);
            assert!(p.chars().any(|c| c.is_ascii_uppercase()));
            assert!(p.chars().any(|c| c.is_ascii_lowercase()));
            assert!(p.chars().any(|c| c.is_ascii_digit()));
            assert!(p.contains('-'));
        }
    }
}

/// The page of the file or folder in the web.
#[tauri::command]
pub fn cloud_web_url(core: State<'_, Arc<Core>>, item: String) -> Option<String> {
    core.store.get().account.map(|a| format!("{}/f/{}", a.url, item))
}

/// Everything below a folder of the cloud, a level at a time (the cloud refuses `Depth: infinity`).
pub fn walk(c: &Conn, space: &str, root: &str) -> Result<Vec<Entry>, DavError> {
    let mut out = Vec::new();
    let mut pending = vec![dav::clean(root)];
    while let Some(dir) = pending.pop() {
        for e in c.list(space, &dir)? {
            if e.is_dir {
                pending.push(e.path.clone());
            }
            out.push(e);
        }
    }
    Ok(out)
}

/// Something wrong with an upload or download by hand that is not one file's: said in the window.
fn notice(core: &Core, text: String) {
    core.emit("notice", text);
}

/// Uploads files and folders of this PC into a folder of the cloud (what is there with the same name is replaced:
/// the cloud keeps the old version). A folder goes whole, with its folders made first.
#[tauri::command]
pub fn cloud_upload(core: State<'_, Arc<Core>>, paths: Vec<String>, space: String, dest: String) {
    let core = core.inner().clone();
    std::thread::spawn(move || {
        let conn = match core.conn() {
            Ok(c) => c,
            Err(e) => return notice(&core, e.to_string()),
        };
        for p in paths {
            let path = PathBuf::from(&p);
            let Some(name) = path.file_name().map(|n| n.to_string_lossy().into_owned()) else { continue };
            let target = dav::join(&dest, &name);
            if path.is_dir() {
                if let Err(e) = upload_folder(&core, &conn, &path, &space, &target) {
                    core.check(&e);
                    notice(&core, format!("No se pudo subir la carpeta {name}: {e}"));
                }
            } else if let Ok(meta) = path.metadata() {
                core.transfers.add(Job::upload(path, &space, &target, meta.len()));
            }
        }
    });
}

fn upload_folder(core: &Core, conn: &Conn, dir: &Path, space: &str, target: &str) -> Result<(), DavError> {
    conn.mkcol_all(space, target)?;
    let mut files = Vec::new();
    for entry in walkdir::WalkDir::new(dir).min_depth(1).sort_by_file_name().into_iter().filter_map(Result::ok) {
        let Ok(rel) = entry.path().strip_prefix(dir) else { continue };
        let rel = crate::sync::slashes(rel);
        let remote = dav::join(target, &rel);
        if entry.file_type().is_dir() {
            conn.mkcol(space, &remote)?;
        } else if entry.file_type().is_file() && !crate::sync::ignored_name(&entry.file_name().to_string_lossy()) {
            let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
            files.push(Job::upload(entry.path().to_path_buf(), space, &remote, size));
        }
    }
    for job in files {
        core.transfers.add(job);
    }
    Ok(())
}

#[derive(Deserialize)]
pub struct Pick {
    path: String,
    is_dir: bool,
    size: u64,
    mtime: i64,
    etag: String,
}

/// Downloads files and folders of the cloud into a folder of this PC. Nothing there is replaced: a name already
/// taken gets " (1)".
#[tauri::command]
pub fn cloud_download(core: State<'_, Arc<Core>>, items: Vec<Pick>, space: String, dest: String) {
    let core = core.inner().clone();
    std::thread::spawn(move || {
        let conn = match core.conn() {
            Ok(c) => c,
            Err(e) => return notice(&core, e.to_string()),
        };
        let dest = PathBuf::from(dest);
        for item in items {
            let name = dav::split(&item.path).1;
            if !item.is_dir {
                let local = transfers::free_local(dest.join(&name));
                core.transfers.add(Job::download(local, &space, &item.path, item.size, item.mtime, Some(item.etag)));
                continue;
            }
            let root = transfers::free_local(dest.join(&name));
            let result = walk(&conn, &space, &item.path).and_then(|all| {
                std::fs::create_dir_all(&root).map_err(|e| DavError::Local(e.to_string()))?;
                let base = dav::clean(&item.path);
                for e in all {
                    let rel = e.path.strip_prefix(&base).unwrap_or(&e.path).trim_start_matches('/');
                    let local = crate::sync::local_path(&root, rel);
                    if e.is_dir {
                        std::fs::create_dir_all(&local).map_err(|err| DavError::Local(err.to_string()))?;
                    } else {
                        core.transfers.add(Job::download(local, &space, &e.path, e.size, e.mtime, Some(e.etag)));
                    }
                }
                Ok(())
            });
            if let Err(e) = result {
                core.check(&e);
                notice(&core, format!("No se pudo bajar la carpeta {name}: {e}"));
            }
        }
    });
}

/// Where downloads go when not asked: the one chosen in the settings, or Downloads.
#[tauri::command]
pub fn downloads_dir(core: State<'_, Arc<Core>>) -> String {
    core.store
        .get()
        .settings
        .download_dir
        .filter(|d| Path::new(d).is_dir())
        .or_else(|| {
            use tauri::Manager;
            core.app.as_ref().and_then(|a| a.path().download_dir().ok()).map(|d| d.display().to_string())
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::natural;
    use std::cmp::Ordering::*;

    #[test]
    fn natural_order() {
        assert_eq!(natural("Tema 2", "Tema 10"), Less);
        assert_eq!(natural("b", "A"), Greater);
        assert_eq!(natural("a1b", "a1b"), Equal);
    }
}
