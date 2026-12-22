//! Partidas for Windows: the window over what PC Toolkit's «Partidas» tool keeps (tools/saves). The tool finds the
//! games, watches their saves and copies them; this app shows them and asks for changes.
//!
//! - It reads the tool's files (state.json, history/, busy.json, error.txt) and never writes them.
//! - Every change goes through the tool's Action.ps1, one at a time, so that there is a single writer.
//! - covers.rs: the covers, from Steam (also the ones Steam ROM Manager put for the emulators) or a chosen image.

mod covers;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager};

fn local() -> PathBuf {
    PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default()).join("PcToolkit")
}
/// The tool's data (the same variable as its scripts, for testing against another folder).
pub fn data() -> PathBuf {
    std::env::var("PCTOOLKIT_SAVES_DATA").map(PathBuf::from).unwrap_or_else(|_| local().join("data").join("saves"))
}
/// The tool's scripts.
fn tool() -> PathBuf {
    std::env::var("PARTIDAS_TOOL_DIR").map(PathBuf::from).unwrap_or_else(|_| local().join("app").join("tools").join("saves"))
}

pub fn read_json(path: &Path) -> Option<Value> {
    // The tool replaces its files at once, but one may be missing for an instant
    for _ in 0..3 {
        if let Ok(text) = fs::read_to_string(path) {
            if let Ok(v) = serde_json::from_str(text.trim_start_matches('\u{feff}')) {
                return Some(v);
            }
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    None
}

fn hidden(program: &str) -> Command {
    let mut c = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c
}

#[tauri::command(async)]
fn library() -> Value {
    let d = data();
    let state = read_json(&d.join("state.json")).unwrap_or(json!({}));
    let config = read_json(&d.join("config.json")).unwrap_or(json!({}));
    json!({
        "installed": tool().join("Action.ps1").exists(),
        "games": state["Games"],
        "lastScan": state["LastScan"],
        "ignored": config["Ignored"],
        "off": config["Off"],
    })
}

/// What the tool is doing now (a scan, a copy), if its process is still there.
#[tauri::command(async)]
fn busy() -> Option<String> {
    let path = data().join("busy.json");
    if !path.exists() {
        return None;
    }
    let b = read_json(&path)?;
    let pid = b["Pid"].as_u64()?;
    let out = hidden("tasklist").args(["/NH", "/FO", "CSV", "/FI", &format!("PID eq {pid}")]).output().ok()?;
    String::from_utf8_lossy(&out.stdout).contains(&format!("\"{pid}\"")).then(|| b["Text"].as_str().unwrap_or_default().to_string())
}

/// `file` comes from the page: only the tool's names (20 hexadecimal digits), never a path.
pub fn id_of(file: &str) -> Result<&str, String> {
    let id = file.trim_end_matches(".json");
    if id.len() == 20 && id.bytes().all(|b| b.is_ascii_hexdigit()) { Ok(id) } else { Err("Juego desconocido.".into()) }
}

#[tauri::command(async)]
fn history(file: String) -> Result<Value, String> {
    let id = id_of(&file)?;
    Ok(read_json(&data().join("history").join(format!("{id}.json"))).unwrap_or(json!({ "Versions": [], "Branches": [] })))
}

static ACTIONS: Mutex<()> = Mutex::new(());

/// Asks the tool for a change and waits for it. The error is the tool's own text.
#[tauri::command(async)]
fn request(request: Value) -> Result<(), String> {
    let _one = ACTIONS.lock().unwrap_or_else(|e| e.into_inner());
    let script = tool().join("Action.ps1");
    if !script.exists() {
        return Err("Falta la herramienta Partidas de PC Toolkit. Instálala desde su panel.".into());
    }
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let name = format!("request-app-{stamp}.json");
    fs::write(data().join(&name), request.to_string()).map_err(|e| e.to_string())?;
    let out = hidden("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&script)
        .args(["-Request", &name])
        .output()
        .map_err(|e| e.to_string())?;
    let _ = fs::remove_file(data().join(&name));
    if out.status.success() {
        return Ok(());
    }
    let text = fs::read_to_string(data().join("error.txt")).unwrap_or_default();
    Err(if text.trim().is_empty() { "No se ha podido hacer el cambio.".into() } else { text.trim_start_matches('\u{feff}').trim().to_string() })
}

#[tauri::command(async)]
fn open_dir(path: String) -> Result<(), String> {
    let p = PathBuf::from(path.replace('/', "\\"));
    if !p.is_dir() {
        return Err("Esa carpeta ya no existe.".into());
    }
    Command::new("explorer.exe").arg(p).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// PC Toolkit's panel, where the tool is configured.
#[tauri::command(async)]
fn open_toolkit() -> Result<(), String> {
    let app = local().join("app");
    let manager = app.join("manager").join("PcToolkit.ps1");
    if !manager.exists() {
        return Err("PC Toolkit no está instalado.".into());
    }
    Command::new("wscript.exe").arg(app.join("core").join("run-hidden.vbs")).arg(manager).arg("-Show").spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// Tells the page when the tool has changed something.
fn watch(app: AppHandle) {
    let stamp = || -> Vec<Option<SystemTime>> {
        ["state.json", "busy.json", "config.json"].iter().map(|f| fs::metadata(data().join(f)).and_then(|m| m.modified()).ok()).collect()
    };
    let mut last = stamp();
    loop {
        std::thread::sleep(Duration::from_millis(500));
        let now = stamp();
        if now != last {
            last = now;
            let _ = app.emit("changed", ());
        }
    }
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let dir = data().join("covers");
            let _ = fs::create_dir_all(&dir);
            app.asset_protocol_scope().allow_directory(&dir, false)?;
            // The window starts hidden (tauri.conf.json); the tests leave it so, to work without getting in the way
            if std::env::var_os("PARTIDAS_HIDDEN").is_none() {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.show();
                    let _ = w.set_focus();
                }
            }
            let handle = app.handle().clone();
            std::thread::spawn(move || watch(handle));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![library, busy, history, request, open_dir, open_toolkit, covers::cover, covers::set_cover, covers::known_titles])
        .run(tauri::generate_context!())
        .expect("error while running Partidas");
}
