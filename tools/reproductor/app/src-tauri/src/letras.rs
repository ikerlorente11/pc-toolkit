//! The lyrics written on this PC (by the karaoke pack, then corrected by hand), kept apart from the karaoke's cache so
//! they never go when it is trimmed: one JSON per song in `<app data>/letras/`, named by its key (the page's: artist
//! and title, plain). The page keeps in each one whether the server already has that version.

use std::fs;
use std::path::PathBuf;

use tauri::{AppHandle, Manager, Runtime};

fn dir<R: Runtime>(app: &AppHandle<R>) -> Result<PathBuf, String> {
    Ok(app.path().app_local_data_dir().map_err(|e| e.to_string())?.join("letras"))
}

/// FNV-1a of the key: the same song, the same file.
fn fichero<R: Runtime>(app: &AppHandle<R>, clave: &str) -> Result<PathBuf, String> {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in clave.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    Ok(dir(app)?.join(format!("{h:016x}.json")))
}

#[tauri::command]
pub fn letras_leer<R: Runtime>(app: AppHandle<R>, clave: String) -> Option<serde_json::Value> {
    serde_json::from_slice(&fs::read(fichero(&app, &clave).ok()?).ok()?).ok()
}

#[tauri::command]
pub fn letras_guardar<R: Runtime>(app: AppHandle<R>, clave: String, letra: serde_json::Value) -> Result<(), String> {
    let f = fichero(&app, &clave)?;
    fs::create_dir_all(dir(&app)?).map_err(|e| e.to_string())?;
    let tmp = f.with_extension("part");
    fs::write(&tmp, serde_json::to_vec(&letra).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    fs::rename(&tmp, &f).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn letras_borrar<R: Runtime>(app: AppHandle<R>, clave: String) {
    if let Ok(f) = fichero(&app, &clave) {
        let _ = fs::remove_file(f);
    }
}

/// All of them (to send the server the ones it does not have yet).
#[tauri::command]
pub fn letras_todas<R: Runtime>(app: AppHandle<R>) -> Vec<serde_json::Value> {
    let Ok(rd) = dir(&app).and_then(|d| fs::read_dir(d).map_err(|e| e.to_string())) else { return vec![] };
    rd.flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| serde_json::from_slice(&fs::read(e.path()).ok()?).ok())
        .collect()
}
