//! Partidas for Windows and Linux: finds the games' saves, keeps a history of them and shows it. It lives in the tray.
//!
//! - engine/: the scripts (PowerShell) that find the games and copy and restore their saves. `watch.ps1` runs while the
//!   app does; every change the window asks for goes through `action.ps1`. They leave what the window shows in the data
//!   folder (state.json, history/, busy.json, error.txt), which this side only reads. Windows only: Linux has it in Rust
//!   (src/engine), with the same files.
//! - linux.rs: what is different there (the AppImage in the menu, the service that works without a window).
//! - covers.rs: the covers, from Steam (also the ones Steam ROM Manager put for the emulators) or a chosen image.
//! - updater.rs: new versions. PC Toolkit is not needed; with it, its task starts the app instead of the app itself.

mod covers;
mod engine;
#[cfg(target_os = "linux")]
mod linux;
mod updater;

use std::fs;
use std::path::{Path, PathBuf};
#[cfg(not(target_os = "linux"))]
use std::process::Command;
#[cfg(not(target_os = "linux"))]
use std::{sync::Mutex, time::UNIX_EPOCH};
use std::sync::OnceLock;
use std::time::{Duration, SystemTime};

use serde_json::{json, Value};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

/// The data folder: the app's, or another for testing.
pub fn data() -> PathBuf {
    #[cfg(target_os = "linux")]
    let own = || linux::data_dir().join("data");
    #[cfg(not(target_os = "linux"))]
    let own = || PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default()).join("com.ikerlorente11.partidas").join("data");
    std::env::var("PARTIDAS_DATA").map(PathBuf::from).unwrap_or_else(|_| own())
}
/// Started by a test: no window, and nothing left in Windows.
fn testing() -> bool {
    std::env::var_os("PARTIDAS_HIDDEN").is_some()
}
#[cfg(not(target_os = "linux"))]
static ENGINE: OnceLock<PathBuf> = OnceLock::new();
/// (there once this process has the turn: until then, the service is working)
#[cfg(target_os = "linux")]
static ENGINE: OnceLock<engine::Engine> = OnceLock::new();
/// One of the engine's scripts, ready to run without a window.
#[cfg(not(target_os = "linux"))]
fn script(name: &str) -> Command {
    let mut c = hidden("powershell.exe");
    c.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]).arg(ENGINE.get().expect("the engine's folder").join(name)).env("PARTIDAS_DATA", data());
    c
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

#[cfg(not(target_os = "linux"))]
fn hidden(program: &str) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c
}

/// The data folder, as the engine in Rust reads it.
fn files() -> engine::store::Store {
    engine::store::Store { data: data(), home: PathBuf::from(std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_default()) }
}

#[tauri::command(async)]
fn library() -> Value {
    let d = data();
    let state = read_json(&d.join("state.json")).unwrap_or(json!({}));
    let config = read_json(&d.join("config.json")).unwrap_or(json!({}));
    json!({
        "games": state["Games"],
        "lastScan": state["LastScan"],
        "ignored": config["Ignored"],
        "off": config["Off"],
        "apart": engine::follow::aparts(&files()).into_iter().filter(|(_, a)| a.kind == "both").collect::<std::collections::BTreeMap<_, _>>(),
        "error": fs::read_to_string(data().join("error.txt")).ok().map(|t| t.trim_start_matches('\u{feff}').trim().to_string()).filter(|t| !t.is_empty()),
    })
}

/// What can be chosen, with the engine's defaults (engine/common.ps1, Get-SavesConfig).
#[tauri::command(async)]
fn settings(app: AppHandle) -> Value {
    let config = read_json(&data().join("config.json")).unwrap_or(json!({}));
    let state = read_json(&data().join("state.json")).unwrap_or(json!({}));
    let folder = config["Folder"].as_str().filter(|f| !f.is_empty()).map(String::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_default()).join("Partidas guardadas").display().to_string());
    #[cfg(target_os = "linux")]
    let autostart = linux::service_on();
    #[cfg(not(target_os = "linux"))]
    let autostart = app.autolaunch().is_enabled().unwrap_or(false);
    json!({
        "folder": folder,
        "versions": config["Versions"].as_i64().filter(|n| *n > 0).unwrap_or(50),
        "interval": config["Interval"].as_i64().filter(|n| *n > 0).unwrap_or(30),
        "emuFolders": config["EmuFolders"],
        "custom": config["Custom"],
        "systems": state["Systems"],
        "autostart": autostart,
        "managed": updater::managed(),
        "version": app.package_info().version.to_string(),
    })
}

#[tauri::command(async)]
fn set_autostart(app: AppHandle, on: bool) -> Result<(), String> {
    // (the service does it all: the window has no need to be open)
    #[cfg(target_os = "linux")]
    if true {
        linux::set_service(on);
        return if linux::service_on() == on { Ok(()) } else { Err("No se ha podido cambiar.".into()) };
    }
    let a = app.autolaunch();
    if on { a.enable() } else { a.disable() }.map_err(|e| e.to_string())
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
    #[cfg(target_os = "linux")]
    let there = Path::new("/proc").join(pid.to_string()).exists();
    #[cfg(not(target_os = "linux"))]
    let out = hidden("tasklist").args(["/NH", "/FO", "CSV", "/FI", &format!("PID eq {pid}")]).output().ok()?;
    #[cfg(not(target_os = "linux"))]
    let there = String::from_utf8_lossy(&out.stdout).contains(&format!("\"{pid}\""));
    there.then(|| b["Text"].as_str().unwrap_or_default().to_string())
}

/// `file` comes from the page: only the tool's names (20 hexadecimal digits), never a path.
pub fn id_of(file: &str) -> Result<&str, String> {
    let id = file.trim_end_matches(".json");
    if id.len() == 20 && id.bytes().all(|b| b.is_ascii_hexdigit()) { Ok(id) } else { Err("Juego desconocido.".into()) }
}

#[tauri::command(async)]
fn history(file: String) -> Result<Value, String> {
    let id = id_of(&file)?;
    let h = read_json(&data().join("history").join(format!("{id}.json"))).unwrap_or(json!({ "Versions": [], "Branches": [] }));
    let key = h["Key"].as_str().unwrap_or_default().to_string();
    Ok(if key.is_empty() { h } else { engine::follow::whole(&files(), &key, h) })
}

/// Asks the engine for a change and waits for it. The error is the engine's own text.
#[cfg(target_os = "linux")]
#[tauri::command(async)]
fn request(request: Value) -> Result<(), String> {
    ENGINE.wait().request(&request)
}

/// One change at a time. The settings apart: they do not have to wait for a scan to finish.
#[cfg(not(target_os = "linux"))]
static ACTIONS: Mutex<()> = Mutex::new(());
#[cfg(not(target_os = "linux"))]
static SETTINGS: Mutex<()> = Mutex::new(());

/// Asks the engine for a change and waits for it. The error is the engine's own text.
#[cfg(not(target_os = "linux"))]
#[tauri::command(async)]
fn request(request: Value) -> Result<(), String> {
    let which = match request["Action"].as_str() {
        Some("set" | "list" | "custom" | "ignore" | "rename" | "folder") => &SETTINGS,
        _ => &ACTIONS,
    };
    let _one = which.lock().unwrap_or_else(|e| e.into_inner());
    let text = |name: &str| request[name].as_str().unwrap_or_default().to_string();
    match text("Action").as_str() {
        "take" => return engine::follow::take(&Scripts(files()), &text("Key"), Path::new(&text("Store")), &text("Version")),
        "keep" => return engine::follow::keep(&files(), &text("Key")),
        _ => run_action(&request),
    }
}

#[cfg(not(target_os = "linux"))]
fn run_action(request: &Value) -> Result<(), String> {
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let name = format!("request-app-{stamp}.json");
    fs::write(data().join(&name), request.to_string()).map_err(|e| e.to_string())?;
    let out = script("action.ps1").args(["-Request", &name]).output().map_err(|e| e.to_string())?;
    let _ = fs::remove_file(data().join(&name));
    if out.status.success() {
        return Ok(());
    }
    let text = fs::read_to_string(data().join("error.txt")).unwrap_or_default();
    Err(if text.trim().is_empty() { "No se ha podido hacer el cambio.".into() } else { text.trim_start_matches('\u{feff}').trim().to_string() })
}

/// The engine in PowerShell, for engine/follow.rs.
#[cfg(not(target_os = "linux"))]
struct Scripts(engine::store::Store);
#[cfg(not(target_os = "linux"))]
impl engine::follow::Host for Scripts {
    fn store(&self) -> &engine::store::Store {
        &self.0
    }
    fn ready(&self, key: &str) -> Result<engine::follow::Ready, String> {
        run_action(&json!({ "Action": "ready", "Key": key }))?;
        let r = read_json(&data().join("ready.json")).filter(|r| r["Key"] == key).ok_or("El motor no ha respondido.")?;
        let live = match &r["Files"] {
            Value::Array(a) => a.iter().filter_map(|f| f.as_str().map(String::from)).collect(),
            Value::String(f) => vec![f.clone()],
            _ => vec![],
        };
        Ok(engine::follow::Ready { open: r["Open"].as_str().map(String::from), live, prefix: None })
    }
    fn copy(&self, key: &str) -> Result<(), String> {
        run_action(&json!({ "Action": "ready", "Key": key }))
    }
}

/// Goes on with what was played in other devices with the same folder (on Linux, the watcher does it).
#[cfg(not(target_os = "linux"))]
fn follow_others() {
    let s = files();
    loop {
        std::thread::sleep(Duration::from_secs(60));
        let Ok(c) = s.config() else { continue };
        let state = s.state();
        if state.last_scan.is_none() || !Path::new(&c.folder).is_dir() {
            continue;
        }
        let _ = engine::others::claim(Path::new(&c.folder), &engine::device_name());
        for g in state.games {
            if g.dirs.is_empty() || c.ignored.contains(&g.key) || c.off.contains(&g.system) || !engine::follow::pending(&s, &g.key) {
                continue;
            }
            let _one = ACTIONS.lock().unwrap_or_else(|e| e.into_inner());
            if let Err(e) = engine::follow::follow(&Scripts(files()), &g.key) {
                s.error(&e);
            }
        }
    }
}

#[tauri::command(async)]
fn open_dir(path: String) -> Result<(), String> {
    let p = PathBuf::from(if cfg!(windows) { path.replace('/', "\\") } else { path });
    if !p.is_dir() {
        return Err("Esa carpeta ya no existe.".into());
    }
    open(&p, "explorer.exe")
}

#[tauri::command(async)]
fn open_log() -> Result<(), String> {
    open(&data().join("Saves.log"), "notepad.exe")
}

/// With that program; on Linux, with the one the system has for it.
fn open(path: &Path, program: &str) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    let mut c = {
        let _ = program;
        linux::system("xdg-open")
    };
    #[cfg(not(target_os = "linux"))]
    let mut c = Command::new(program);
    c.arg(path).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// Keeps the watcher running. It closes by itself when this process ends, once it has finished what it was doing (so
/// it is never cut in the middle of a copy).
#[cfg(not(target_os = "linux"))]
fn keep_watcher() {
    loop {
        let _ = script("watch.ps1").args(["-Parent", &std::process::id().to_string()]).status();
        std::thread::sleep(Duration::from_secs(10));
    }
}

/// Takes the turn from the service (once it has finished what it was doing) and works until the process ends.
#[cfg(target_os = "linux")]
fn keep_watcher() {
    let dir = data();
    let _turn = loop {
        if let Some(turn) = linux::take_turn(&dir, Duration::from_secs(3600)) {
            break turn;
        }
    };
    engine::watch::run(ENGINE.get_or_init(new_engine), || false);
}

#[cfg(target_os = "linux")]
fn new_engine() -> engine::Engine {
    engine::Engine::new(data(), PathBuf::from(std::env::var_os("HOME").unwrap_or_default()))
}

/// The work without a window (`--service`, see linux.rs), whenever the window is not doing it.
#[cfg(target_os = "linux")]
pub fn service() {
    let dir = data();
    let _turn = linux::wait_turn(&dir);
    let over = std::sync::atomic::AtomicBool::new(false);
    let leave = || linux::asked(&dir) || over.load(std::sync::atomic::Ordering::Relaxed);
    std::thread::scope(|s| {
        // a new version in the place of this one: systemd starts that one
        s.spawn(|| {
            updater::watch(env!("CARGO_PKG_VERSION"), leave);
            over.store(true, std::sync::atomic::Ordering::Relaxed);
        });
        engine::watch::run(&new_engine(), leave);
    });
}

/// In the menu and working from the start of the system, without opening the window (`--install`).
#[cfg(target_os = "linux")]
pub fn install() {
    linux::integrate();
    linux::set_service(true);
}

/// Out of the menu and the start of the system (`--uninstall`). The copies stay.
#[cfg(target_os = "linux")]
pub fn uninstall() {
    linux::remove();
}

fn show(app: &AppHandle) {
    if testing() {
        return;
    }
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

fn tray(app: &tauri::App) -> tauri::Result<()> {
    let menu = Menu::with_items(app, &[
        &MenuItem::with_id(app, "open", "Abrir Partidas", true, None::<&str>)?,
        &MenuItem::with_id(app, "scan", "Guardar todo ahora", true, None::<&str>)?,
        &PredefinedMenuItem::separator(app)?,
        &MenuItem::with_id(app, "quit", if cfg!(windows) { "Salir (deja de guardar)" } else { "Cerrar" }, true, None::<&str>)?,
    ])?;
    TrayIconBuilder::with_id("tray")
        .icon(app.default_window_icon().cloned().expect("the app's icon"))
        .tooltip("Partidas")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, e| match e.id().as_ref() {
            "open" => show(app),
            "scan" => {
                std::thread::spawn(|| request(json!({ "Action": "scan" })));
            }
            _ => app.exit(0),
        })
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                show(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

/// Tells the page when the engine has changed something.
fn watch(app: AppHandle) {
    let stamp = || -> Vec<Option<SystemTime>> {
        ["state.json", "busy.json", "config.json", "error.txt", "apart.json"].iter().map(|f| fs::metadata(data().join(f)).and_then(|m| m.modified()).ok()).collect()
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
    let start_hidden = std::env::args().any(|a| a == "--hidden");
    let mut builder = tauri::Builder::default();
    if !testing() {
        // a second launch (the Start menu, PC Toolkit) goes to the one already running
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, argv, _| {
            if !argv.iter().any(|a| a == "--hidden") {
                show(app);
            }
        }));
    }
    builder
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec!["--hidden"])))
        .plugin(tauri_plugin_dialog::init())
        .manage(updater::Updater::default())
        .setup(move |app| {
            // (without the \\?\ of long paths, which PowerShell does not take)
            #[cfg(not(target_os = "linux"))]
            let engine = app.path().resource_dir()?.join("engine").to_string_lossy().trim_start_matches(r"\\?\").to_string();
            #[cfg(not(target_os = "linux"))]
            let _ = ENGINE.set(PathBuf::from(engine));
            #[cfg(target_os = "linux")]
            if !testing() {
                std::thread::spawn(linux::integrate);
            }
            let first = !data().exists();
            let dir = data().join("covers");
            fs::create_dir_all(&dir)?;
            app.asset_protocol_scope().allow_directory(&dir, false)?;

            // starts with Windows from the first run (with PC Toolkit, its task starts it instead)
            if first && !testing() && !cfg!(debug_assertions) && !updater::managed() {
                #[cfg(not(target_os = "linux"))]
                let _ = app.autolaunch().enable();
                #[cfg(target_os = "linux")]
                std::thread::spawn(|| linux::set_service(true));
            }
            #[cfg(target_os = "linux")]
            let with_tray = !testing() && !linux::from_steam();
            #[cfg(not(target_os = "linux"))]
            let with_tray = !testing();
            if with_tray {
                tray(app)?;
            }
            if !start_hidden {
                show(app.handle());
            }
            std::thread::spawn(keep_watcher);
            #[cfg(not(target_os = "linux"))]
            std::thread::spawn(follow_others);
            let handle = app.handle().clone();
            std::thread::spawn(move || watch(handle));
            Ok(())
        })
        .on_window_event(|window, event| {
            // closing the window leaves it in the tray, still saving
            if let WindowEvent::CloseRequested { api, .. } = event {
                // Linux: the service goes on. From Steam there is no tray to stay in either
                #[cfg(target_os = "linux")]
                if linux::service_on() || linux::from_steam() {
                    let _ = window.hide();
                    window.app_handle().exit(0);
                    return;
                }
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            library, busy, history, settings, set_autostart, request, open_dir, open_log,
            covers::cover, covers::set_cover, covers::known_titles, updater::update_check, updater::update_install
        ])
        .build(tauri::generate_context!())
        .expect("error while running Partidas")
        .run(|app, event| {
            // a new version downloaded and not installed yet installs on closing
            if let tauri::RunEvent::Exit = event {
                #[cfg(target_os = "linux")]
                if let Some(engine) = ENGINE.get() {
                    engine.finish();
                }
                updater::on_exit(app);
            }
        });
}
