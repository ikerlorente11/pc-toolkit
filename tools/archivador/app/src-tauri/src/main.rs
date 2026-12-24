// Prevents an extra console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Linux: the work without a window (the systemd service), and leaving the system (src/linux.rs)
    #[cfg(target_os = "linux")]
    match std::env::args().nth(1).as_deref() {
        Some("--service") => return el_archivador_lib::service(),
        Some("--install") => return el_archivador_lib::install(),
        Some("--uninstall") => return el_archivador_lib::uninstall(),
        _ => {}
    }
    el_archivador_lib::run()
}
