//! What Linux needs and Windows gets from its installer (Steam Deck first, any distribution with systemd):
//!
//! - The app is an AppImage: opened once, it puts itself in the menu (`integrate`), pointing at wherever its file is.
//! - It has to go on working where there is no tray nor desktop session (the Steam Deck's Game Mode): the same file,
//!   with `--service`, does the work without a window, as a systemd service of the user.
//! - The service and the window never work at once: whoever holds the lock works (`Turn`). The window takes it from the
//!   service (which starts again and waits), and the service gets it back when the window's process ends, however it ends.
//!
//! The same file in El Archivador and Partidas; only the constants change.

use std::fs::{self, File};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// the name of its files (menu entry, icon, service) and of its window for the desktop
const ID: &str = "el-archivador";
const NAME: &str = "El Archivador";
const COMMENT: &str = "Sincroniza carpetas de este equipo con tu Archivador";
const CATEGORIES: &str = "Network;FileTransfer;Utility;";
const IDENTIFIER: &str = "com.ikerlorente11.archivador";

fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_else(|| "/".into()))
}

fn xdg(var: &str, fallback: &str) -> PathBuf {
    std::env::var_os(var).map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home().join(fallback))
}

/// The same folders Tauri gives the window.
#[allow(dead_code)]
pub fn config_dir() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config").join(IDENTIFIER)
}

pub fn data_dir() -> PathBuf {
    xdg("XDG_DATA_HOME", ".local/share").join(IDENTIFIER)
}

/// The AppImage's file (none in a development build).
pub fn appimage() -> Option<PathBuf> {
    std::env::var_os("APPIMAGE").map(PathBuf::from).filter(|p| p.is_file())
}

/// Opened from Steam (Game Mode has nothing else): there is no tray to go to, and Steam believes the game is still
/// running until the process ends.
pub fn from_steam() -> bool {
    game_mode() || std::env::var_os("SteamGameId").is_some()
}

pub fn game_mode() -> bool {
    std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.eq_ignore_ascii_case("gamescope")) || std::env::var_os("SteamGamepadUI").is_some()
}

/// A program of the system, without the libraries the AppImage brings for itself.
pub fn system(program: &str) -> Command {
    let mut c = Command::new(program);
    for var in ["LD_LIBRARY_PATH", "LD_PRELOAD", "GTK_PATH", "GTK_EXE_PREFIX", "GTK_DATA_PREFIX", "GDK_PIXBUF_MODULE_FILE", "GIO_EXTRA_MODULES", "GSETTINGS_SCHEMA_DIR", "PYTHONHOME", "PYTHONPATH"] {
        c.env_remove(var);
    }
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    c
}

// ---- whose turn it is ----

/// Held while this process does the work; let go when it ends, however it ends.
pub struct Turn(#[allow(dead_code)] File);

fn try_turn(dir: &Path) -> Option<Turn> {
    let _ = fs::create_dir_all(dir);
    let file = File::options().read(true).write(true).create(true).truncate(false).open(dir.join("turn.lock")).ok()?;
    file.try_lock().ok()?;
    let _ = fs::remove_file(wanted(dir));
    Some(Turn(file))
}

/// Left by the window while it waits for its turn.
fn wanted(dir: &Path) -> PathBuf {
    dir.join("turn.wanted")
}

/// The service: waits for as long as it takes.
pub fn wait_turn(dir: &Path) -> Turn {
    loop {
        if let Some(turn) = try_turn(dir) {
            return turn;
        }
        std::thread::sleep(Duration::from_secs(3));
    }
}

/// Whether the window waits: the service ends as soon as what it is doing allows (systemd starts it again, and then it
/// is the one that waits).
pub fn asked(dir: &Path) -> bool {
    wanted(dir).exists()
}

/// The window: asks the service to leave, and waits (none: it did not in that time).
pub fn take_turn(dir: &Path, limit: Duration) -> Option<Turn> {
    let start = Instant::now();
    loop {
        if let Some(turn) = try_turn(dir) {
            return Some(turn);
        }
        if start.elapsed() > limit {
            let _ = fs::remove_file(wanted(dir));
            return None;
        }
        let _ = fs::write(wanted(dir), "");
        std::thread::sleep(Duration::from_millis(100));
    }
}

// ---- in the system ----

fn unit_file() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config").join(format!("systemd/user/{ID}.service"))
}

fn menu_file() -> PathBuf {
    xdg("XDG_DATA_HOME", ".local/share").join(format!("applications/{ID}.desktop"))
}

fn icon_file() -> PathBuf {
    xdg("XDG_DATA_HOME", ".local/share").join(format!("icons/hicolor/512x512/apps/{ID}.png"))
}

/// Written only if it says something else (true: it did).
pub fn write_if_new(path: &Path, content: &[u8], executable: bool) -> bool {
    if fs::read(path).is_ok_and(|old| old == content) {
        return false;
    }
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let ok = fs::write(path, content).is_ok();
    if executable {
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o755));
    }
    ok
}

/// A path inside an `Exec=` (menu entries and systemd units share these rules).
pub fn quoted(path: &Path) -> String {
    let mut out = String::from("\"");
    for c in path.to_string_lossy().chars() {
        match c {
            '\\' | '"' => out.extend(['\\', c]),
            '%' => out.push_str("%%"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// In the menu, with its icon, pointing at where the file is now; and the service, if it was on, too.
pub fn integrate() {
    let Some(exe) = appimage() else { return };
    write_if_new(&icon_file(), include_bytes!("../icons/icon.png"), false);
    let menu = format!("[Desktop Entry]\nType=Application\nName={NAME}\nComment={COMMENT}\nExec={} %F\nIcon={ID}\nCategories={CATEGORIES}\nStartupWMClass={ID}\nTerminal=false\n", quoted(&exe));
    // (executable: Steam's «Add to Steam» and some desktops ask for it)
    write_if_new(&menu_file(), menu.as_bytes(), true);
    if service_on() {
        set_service(true);
    }
}

pub fn service_on() -> bool {
    unit_file().is_file()
}

/// Working from the start of the system, with or without a desktop.
pub fn set_service(on: bool) {
    let unit = unit_file();
    if !on {
        let _ = system("systemctl").args(["--user", "disable", "--now", &format!("{ID}.service")]).status();
        let _ = fs::remove_file(&unit);
        let _ = system("systemctl").args(["--user", "daemon-reload"]).status();
        return;
    }
    let Some(exe) = appimage() else { return };
    let text = format!(
        "[Unit]\nDescription={NAME} (en segundo plano)\nStartLimitIntervalSec=0\n\n[Service]\nExecStart={} --service\nRestart=always\nRestartSec=5\nNice=10\n\n[Install]\nWantedBy=default.target\n",
        quoted(&exe).replace('$', "$$")
    );
    if write_if_new(&unit, text.as_bytes(), false) {
        let _ = system("systemctl").args(["--user", "daemon-reload"]).status();
        let _ = system("systemctl").args(["--user", "enable", &format!("{ID}.service")]).status();
        let _ = system("systemctl").args(["--user", "restart", "--no-block", &format!("{ID}.service")]).status();
    }
}

/// `--uninstall`: everything it put in the system. What it keeps (settings, account, history) stays.
pub fn remove() {
    set_service(false);
    for f in [menu_file(), icon_file(), xdg("XDG_CONFIG_HOME", ".config").join(format!("autostart/{NAME}.desktop"))] {
        let _ = fs::remove_file(f);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_at_a_time() {
        let dir = std::env::temp_dir().join(format!("{ID}-turn-{}", std::process::id()));
        let service = wait_turn(&dir);
        assert!(!asked(&dir));
        // it does not leave: the window gives up, and nothing stays asked
        assert!(take_turn(&dir, Duration::from_millis(250)).is_none());
        assert!(!asked(&dir));
        // it does
        let at = dir.clone();
        let window = std::thread::spawn(move || take_turn(&at, Duration::from_secs(5)));
        while !asked(&dir) {
            std::thread::sleep(Duration::from_millis(10));
        }
        drop(service);
        let window = window.join().unwrap().unwrap();
        assert!(!asked(&dir) && try_turn(&dir).is_none());
        drop(window);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn paths_in_exec() {
        assert_eq!(quoted(Path::new("/home/deck/Mis apps/100%.AppImage")), "\"/home/deck/Mis apps/100%%.AppImage\"");
    }
}
