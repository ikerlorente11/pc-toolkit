#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Linux: the work without a window (the systemd service), and leaving the system (src/linux.rs)
    #[cfg(target_os = "linux")]
    match std::env::args().nth(1).as_deref() {
        Some("--service") => return partidas_lib::service(),
        Some("--install") => return partidas_lib::install(),
        Some("--uninstall") => return partidas_lib::uninstall(),
        _ => {}
    }
    partidas_lib::run()
}
