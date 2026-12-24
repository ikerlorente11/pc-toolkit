//! This PC's folders, for the app's own file and folder picker (`src/components/LocalPicker.vue`): the app does not
//! open Windows' dialogs, which do not go with its look.

use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, Manager};

#[derive(Serialize)]
pub struct Place {
    name: String,
    path: String,
    /// home | desktop | documents | downloads | pictures | music | videos | drive | usb | network
    kind: &'static str,
}

#[derive(Serialize)]
pub struct LocalEntry {
    name: String,
    path: String,
    is_dir: bool,
    size: u64,
    mtime: i64,
}

#[derive(Serialize)]
pub struct LocalListing {
    path: String,
    /// none at a drive's root
    parent: Option<String>,
    entries: Vec<LocalEntry>,
}

/// The user's folders and the drives.
#[tauri::command]
pub fn local_places(app: AppHandle) -> Vec<Place> {
    let p = app.path();
    let mut out = Vec::new();
    let mut add = |name: &str, kind: &'static str, path: tauri::Result<PathBuf>| {
        if let Ok(path) = path {
            if path.is_dir() {
                out.push(Place { name: name.to_string(), path: path.to_string_lossy().into_owned(), kind });
            }
        }
    };
    add("Carpeta personal", "home", p.home_dir());
    add("Escritorio", "desktop", p.desktop_dir());
    add("Documentos", "documents", p.document_dir());
    add("Descargas", "downloads", p.download_dir());
    add("Imágenes", "pictures", p.picture_dir());
    add("Música", "music", p.audio_dir());
    add("Vídeos", "videos", p.video_dir());
    out.extend(drives());
    out
}

#[cfg(windows)]
fn drives() -> Vec<Place> {
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW};
    // GetDriveTypeW: 2 removable, 3 fixed, 4 network, 5 CD
    let mask = unsafe { GetLogicalDrives() };
    let mut out = Vec::new();
    for i in 0..26u32 {
        if mask & (1 << i) == 0 {
            continue;
        }
        let letter = (b'A' + i as u8) as char;
        let root = format!("{letter}:\\");
        let wide: Vec<u16> = root.encode_utf16().chain(Some(0)).collect();
        let kind = unsafe { GetDriveTypeW(PCWSTR(wide.as_ptr())) };
        if kind == 5 {
            continue;
        }
        let mut label = [0u16; 128];
        let has = unsafe { GetVolumeInformationW(PCWSTR(wide.as_ptr()), Some(&mut label), None, None, None, None) }.is_ok();
        if !has && kind != 4 {
            // a card reader with no card, a disconnected disk
            continue;
        }
        let label = String::from_utf16_lossy(&label[..label.iter().position(|&c| c == 0).unwrap_or(0)]);
        let (fallback, kind) = match kind {
            2 => ("Disco extraíble", "usb"),
            4 => ("Unidad de red", "network"),
            _ => ("Disco local", "drive"),
        };
        let name = format!("{} ({letter}:)", if label.is_empty() { fallback } else { &label });
        out.push(Place { name, path: root, kind });
    }
    out
}

#[cfg(not(windows))]
fn drives() -> Vec<Place> {
    // what is plugged in or in the card reader (the Steam Deck's microSD goes to /run/media)
    let mounts = std::fs::read_to_string("/proc/mounts").unwrap_or_default();
    let mut out: Vec<Place> = mounts
        .lines()
        .filter_map(|l| l.split(' ').nth(1))
        .map(|p| p.replace("\\040", " "))
        .filter(|p| ["/run/media/", "/media/", "/mnt/"].iter().any(|d| p.starts_with(d)))
        .map(|p| Place { name: p.rsplit('/').next().unwrap_or(&p).to_string(), path: p, kind: "usb" })
        .collect();
    out.push(Place { name: "Sistema".into(), path: "/".into(), kind: "drive" });
    out
}

fn hidden(meta: &std::fs::Metadata, name: &str) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // hidden or system (desktop.ini, $RECYCLE.BIN, the app's own downloads under way…)
        if meta.file_attributes() & (0x2 | 0x4) != 0 {
            return true;
        }
    }
    let _ = meta;
    name.starts_with('.') || crate::sync::ignored_name(name)
}

fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    crate::cloud::natural(&a.to_lowercase(), &b.to_lowercase())
}

/// A folder of this PC: its folders first, then its files (with `files`), by name as Explorer sorts them.
#[tauri::command]
pub fn local_list(path: String, files: bool) -> Result<LocalListing, String> {
    let dir = PathBuf::from(&path);
    let read = std::fs::read_dir(&dir).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => format!("No existe {path}"),
        std::io::ErrorKind::PermissionDenied => format!("{} no deja entrar en {path}", if cfg!(windows) { "Windows" } else { "El sistema" }),
        _ => format!("No se pudo abrir {path}: {e}"),
    })?;
    let mut entries: Vec<LocalEntry> = read
        .filter_map(Result::ok)
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let meta = e.metadata().ok()?;
            if hidden(&meta, &name) {
                return None;
            }
            let is_dir = meta.is_dir();
            if !is_dir && !files {
                return None;
            }
            Some(LocalEntry {
                path: e.path().to_string_lossy().into_owned(),
                name,
                is_dir,
                size: if is_dir { 0 } else { meta.len() },
                mtime: crate::mtime_ms(&meta) / 1000,
            })
        })
        .collect();
    entries.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| natural(&a.name, &b.name)));
    Ok(LocalListing {
        path: dir.to_string_lossy().into_owned(),
        parent: dir.parent().map(|p| p.to_string_lossy().into_owned()),
        entries,
    })
}

#[tauri::command]
pub fn local_mkdir(path: String) -> Result<(), String> {
    if Path::new(&path).exists() {
        return Err("Ya hay algo con ese nombre".into());
    }
    std::fs::create_dir(&path).map_err(|e| format!("No se pudo crear la carpeta: {e}"))
}
