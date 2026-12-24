//! El Archivador for Windows and Linux: uploads and downloads with the user's El Archivador (OpenCloud) and keeps folders of
//! this PC the same as folders of the cloud, like MEGA's app. It lives in the tray.
//!
//! - dav.rs speaks to the cloud; account.rs connects (an app password of this PC, in the credential store).
//! - transfers.rs: the queue of uploads and downloads (TUS for big files, resumable downloads, speed limits).
//! - cloud.rs: the window's view of the cloud and uploads/downloads by hand.
//! - sync/: the synced folders (a journal of what was agreed, both sides looked at, reconciled, done).
//! - linux.rs: what is different there (the AppImage in the menu, the service that works without a window).
//! - shell.rs: «Send to» in Explorer; status.rs: the tray's icon and the state PC Toolkit shows; updater.rs.

mod account;
mod cloud;
mod config;
mod dav;
mod folder_icon;
#[cfg(target_os = "linux")]
mod linux;
mod local;
mod panel;
mod shell;
mod status;
mod sync;
mod transfers;
mod updater;

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tauri::tray::TrayIconBuilder;
#[cfg(not(target_os = "linux"))]
use tauri::tray::{MouseButton, MouseButtonState, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_notification::NotificationExt;

/// Everything the app's threads share.
pub struct Core {
    /// the app (none in the tests against a cloud, which run without a window)
    pub app: Option<AppHandle>,
    pub store: config::Store,
    pub account: Mutex<account::Cache>,
    pub transfers: transfers::Transfers,
    pub sync: sync::Manager,
}

impl Core {
    /// Tells the window.
    pub fn emit<S: Serialize + Clone>(&self, event: &str, payload: S) {
        if let Some(app) = &self.app {
            let _ = app.emit(event, payload);
        }
    }
}

/// A core without a window, against a cloud, for the tests (its settings and journal in `dir`).
#[cfg(test)]
impl Core {
    pub fn for_test(url: &str, user: &str, secret: &str, dir: &std::path::Path) -> Arc<Core> {
        let store = config::Store::load(dir.join("archivador.json"));
        store.update(|c| c.account = Some(config::Account { url: url.into(), user: user.into(), name: user.into(), lan_url: None }));
        Arc::new(Core {
            app: None,
            store,
            account: Mutex::new(account::Cache::with_secret(secret)),
            transfers: transfers::Transfers::new(),
            sync: sync::Manager::new(&dir.join("sync.db")),
        })
    }
}

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// A file's date in milliseconds (what is compared to know whether it changed).
pub fn mtime_ms(meta: &std::fs::Metadata) -> i64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// A Windows notification, if they are on.
pub fn notify(core: &Core, title: &str, body: &str) {
    if core.store.get().settings.notify {
        if let Some(app) = &core.app {
            let _ = app.notification().builder().title(title).body(body).show();
        }
    }
}

pub fn emit_account(core: &Core) {
    core.emit("account", account::view(core));
    status::changed(core);
}

/// Everything paused (or going again): transfers stop where they are; the synced folders wait for them.
pub fn set_paused(core: &Core, paused: bool) {
    core.transfers.paused.store(paused, Ordering::Relaxed);
    if !paused {
        core.sync.wake_all();
    }
    // the running ones stop now (they go back to the queue where they were)
    let snap = core.transfers.snapshot();
    core.emit("transfers", snap);
    status::changed(core);
    core.emit("paused", paused);
}

#[derive(Serialize)]
struct Settings {
    #[serde(flatten)]
    settings: config::Settings,
    autostart: bool,
    /// PC Toolkit starts it (its tool's task): then the app's own «start with Windows» is not offered
    managed: bool,
    version: &'static str,
    computer: String,
}

#[tauri::command]
fn settings_get(core: State<'_, Arc<Core>>) -> Settings {
    Settings {
        settings: core.store.get().settings,
        autostart: core.app.as_ref().is_some_and(|a| a.autolaunch().is_enabled().unwrap_or(false)),
        managed: updater::managed(),
        version: env!("CARGO_PKG_VERSION"),
        computer: account::computer(),
    }
}

#[tauri::command]
fn settings_set(core: State<'_, Arc<Core>>, parallel: usize, limit_up: u64, limit_down: u64, notify: bool, download_dir: Option<String>) {
    let s = core.store.update(|c| {
        c.settings.parallel = parallel.clamp(1, 8);
        c.settings.limit_up = limit_up;
        c.settings.limit_down = limit_down;
        c.settings.notify = notify;
        c.settings.download_dir = download_dir.filter(|d| !d.trim().is_empty());
        c.settings.clone()
    });
    apply(&core, &s);
}

fn apply(core: &Core, s: &config::Settings) {
    core.transfers.set_parallel(s.parallel);
    core.transfers.up.set(s.limit_up * 1024);
    core.transfers.down.set(s.limit_down * 1024);
}

#[tauri::command]
fn set_autostart(on: bool, app: AppHandle) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    linux::set_service(on);
    let launcher = app.autolaunch();
    if on { launcher.enable() } else { launcher.disable() }.map_err(|e| e.to_string())
}

/// What the tray's menu and the window need at once.
#[derive(Serialize)]
struct Overview {
    status: status::Overall,
    paused: bool,
}

#[tauri::command]
fn overview(core: State<'_, Arc<Core>>) -> Overview {
    Overview { status: status::overall(&core), paused: core.transfers.paused.load(Ordering::Relaxed) }
}

pub fn show(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Files handed to the app (Send to, dropped on its icon): the window asks where they go.
fn hand_files(app: &AppHandle, files: Vec<String>) {
    if files.is_empty() {
        return;
    }
    show(app);
    let _ = app.emit("send", files);
}

/// Linux' trays tell nothing of clicks: a menu, with how everything is going on top (status.rs keeps it up to date).
#[cfg(target_os = "linux")]
fn tray_menu(app: &tauri::App) -> tauri::Result<()> {
    use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
    let state = MenuItem::with_id(app, "state", "El Archivador", false, None::<&str>)?;
    let open = MenuItem::with_id(app, "open", "Abrir El Archivador", true, None::<&str>)?;
    let pause = MenuItem::with_id(app, "pause", "Pausar", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Cerrar", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&state, &PredefinedMenuItem::separator(app)?, &open, &pause, &PredefinedMenuItem::separator(app)?, &quit])?;
    app.manage(status::TrayMenu { state, pause });
    TrayIconBuilder::with_id("tray")
        .icon(app.default_window_icon().cloned().expect("the app's icon"))
        .menu(&menu)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => show(app),
            "pause" => {
                let core = app.state::<Arc<Core>>();
                set_paused(&core, !core.transfers.paused.load(Ordering::Relaxed));
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .build(app)?;
    Ok(())
}

/// The work without a window (`--service`, see linux.rs), whenever the window is not doing it.
#[cfg(target_os = "linux")]
pub fn service() {
    let data = linux::data_dir();
    let _turn = linux::wait_turn(&data);
    let store = config::Store::load(linux::config_dir().join("archivador.json"));
    let settings = store.get().settings;
    let core = Arc::new(Core {
        app: None,
        store,
        account: Mutex::new(account::Cache::default()),
        transfers: transfers::Transfers::new(),
        sync: sync::Manager::new(&data.join("sync.db")),
    });
    apply(&core, &settings);
    core.transfers.load_history(data.join("history.json"));
    transfers::start(core.clone());
    sync::start(core.clone());
    // until the window asks for its turn or a new version takes the place of this one: systemd starts it again
    updater::watch(env!("CARGO_PKG_VERSION"), || linux::asked(&data));
    core.transfers.save_history(true);
}

/// In the menu and working from the start of the system, without opening the window (`--install`).
#[cfg(target_os = "linux")]
pub fn install() {
    linux::integrate();
    linux::set_service(true);
}

/// Out of the menu, the start of the system and Dolphin (`--uninstall`).
#[cfg(target_os = "linux")]
pub fn uninstall() {
    shell::set_send_to(false);
    linux::remove();
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // (with the panel opened at start, no window to take its focus)
    let hidden = std::env::args().any(|a| a == "--hidden" || a == "--panel")
        || (cfg!(debug_assertions) && std::env::var("ARCHIVADOR_PANEL").as_deref() == Ok("1"));
    let first_files = shell::files_of(std::env::args());
    tauri::Builder::default()
        // a second launch (the Start menu, Send to, PC Toolkit) goes to the one already running
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            let files = shell::files_of(argv.clone());
            if !files.is_empty() {
                hand_files(app, files);
            } else if argv.iter().any(|a| a == "--panel") {
                panel::open_in_corner(app);
            } else if !argv.iter().any(|a| a == "--hidden") {
                show(app);
            }
        }))
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec!["--hidden"])))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .manage(updater::Updater::default())
        .manage(panel::Times::default())
        .manage(shell::Launch(Mutex::new(first_files.clone())))
        .invoke_handler(tauri::generate_handler![
            account::account_get, account::account_connect, account::account_disconnect, account::account_set_lan,
            cloud::cloud_spaces, cloud::cloud_list, cloud::cloud_mkdir, cloud::cloud_rename, cloud::cloud_set_icon, cloud::cloud_delete, cloud::cloud_link,
            cloud::cloud_web_url, cloud::cloud_upload, cloud::cloud_download, cloud::downloads_dir,
            transfers::transfers_get, transfers::transfer_pause, transfers::transfer_resume, transfers::transfer_cancel,
            transfers::transfers_pause_all, transfers::transfers_clear, transfers::transfers_retry, transfers::transfers_cancel_all,
            sync::pairs_get, sync::pair_add, sync::pair_update, sync::pair_remove, sync::pair_sync_now, sync::pair_confirm,
            shell::launch_files, shell::settings_send_to,
            settings_get, settings_set, set_autostart, overview,
            updater::update_check, updater::update_install,
            panel::panel_open, panel::panel_hide, panel::app_quit,
            local::local_places, local::local_list, local::local_mkdir
        ])
        .setup(move |app| {
            let config_dir = app.path().app_config_dir().expect("the app's config folder");
            let data_dir = app.path().app_local_data_dir().expect("the app's data folder");
            // the service, if it is working, leaves the work to the window (kept until the process ends)
            #[cfg(target_os = "linux")]
            {
                let turn = linux::take_turn(&data_dir, std::time::Duration::from_secs(15)).ok_or("El Archivador ya está sincronizando en otro proceso")?;
                app.manage(Mutex::new(turn));
                std::thread::spawn(linux::integrate);
            }
            let store = config::Store::load(config_dir.join("archivador.json"));
            let settings = store.get().settings;
            let core = Arc::new(Core {
                app: Some(app.handle().clone()),
                store,
                account: Mutex::new(account::Cache::default()),
                transfers: transfers::Transfers::new(),
                sync: sync::Manager::new(&data_dir.join("sync.db")),
            });
            apply(&core, &settings);
            core.transfers.load_history(data_dir.join("history.json"));
            app.manage(core.clone());

            // starts with Windows from the first run (not a development build: it would leave itself in the sign-in)
            // (with PC Toolkit, its tool's task starts it instead)
            if !settings.autostart_set && !cfg!(debug_assertions) && !updater::managed() {
                let _ = app.autolaunch().enable();
                #[cfg(target_os = "linux")]
                std::thread::spawn(|| linux::set_service(true));
                core.store.update(|c| c.settings.autostart_set = true);
            }
            let send_to = settings.send_to;
            std::thread::spawn(move || shell::set_send_to(send_to));

            // no Windows menu: either click opens the panel by the clock (its «⋯» has pause, the views and Salir);
            // a double click, the whole window
            #[cfg(target_os = "linux")]
            if !linux::from_steam() {
                tray_menu(app)?;
            }
            #[cfg(not(target_os = "linux"))]
            TrayIconBuilder::with_id("tray")
                .icon(app.default_window_icon().cloned().expect("the app's icon"))
                .tooltip("El Archivador")
                .on_tray_icon_event(|tray, event| match event {
                    TrayIconEvent::Click { button: MouseButton::Left | MouseButton::Right, button_state: MouseButtonState::Up, position, .. } => {
                        panel::toggle(tray.app_handle(), position)
                    }
                    TrayIconEvent::DoubleClick { button: MouseButton::Left, .. } => panel::double_click(tray.app_handle()),
                    _ => {}
                })
                .build(app)?;

            #[cfg(not(target_os = "linux"))]
            {
                panel::create(app.handle())?;
                panel::open_at_start(app.handle());
            }
            transfers::start(core.clone());
            sync::start(core.clone());
            status::changed(&core);

            if !hidden || !first_files.is_empty() {
                show(app.handle());
            }
            Ok(())
        })
        .on_window_event(|window, event| match event {
            // closing the window leaves El Archivador in the tray, still syncing
            WindowEvent::CloseRequested { api, .. } => {
                // from Steam there is no tray to stay in: the process ends, and the service goes on
                #[cfg(target_os = "linux")]
                if linux::from_steam() {
                    window.app_handle().exit(0);
                    return;
                }
                api.prevent_close();
                let _ = window.hide();
            }
            // the panel goes as soon as something else is clicked
            WindowEvent::Focused(false) if window.label() == panel::LABEL && !panel::pinned() => panel::hide(window.app_handle()),
            _ => {}
        })
        .build(tauri::generate_context!())
        .expect("error while running El Archivador")
        .run(|app, event| {
            // a new version downloaded and not installed yet installs on closing (see updater.rs)
            if let tauri::RunEvent::Exit = event {
                if let Some(core) = app.try_state::<Arc<Core>>() {
                    core.transfers.save_history(true);
                }
                updater::on_exit(app);
            }
        });
}
