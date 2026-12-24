//! The little panel of the tray, as MEGA's: a click on the icon opens it in the corner by the clock (how the sync is
//! going, what came and went, the storage), a click outside closes it; a double click opens the whole window.
//!
//! It is a second window of the same page (`src/main.ts` mounts `Panel.vue` when the window is "panel"), made hidden
//! at start so that it shows at once.

#![cfg_attr(target_os = "linux", allow(dead_code))] // (Linux: a menu instead, see lib.rs)

use std::sync::Mutex;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder};

pub const LABEL: &str = "panel";
const WIDTH: f64 = 380.0;
const HEIGHT: f64 = 580.0;
/// From the edges of the screen and the taskbar, in logical pixels
const GAP: f64 = 12.0;

/// When the panel last hid (a click on the tray icon while it is open first takes the focus from it, which hides it:
/// that click must not open it again) and when the icon was last double-clicked (Windows sends a click after it).
#[derive(Default)]
pub struct Times {
    hidden: Mutex<Option<Instant>>,
    double: Mutex<Option<Instant>>,
}

fn recent(at: &Mutex<Option<Instant>>, within: Duration) -> bool {
    at.lock().unwrap().is_some_and(|t| t.elapsed() < within)
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html".into()))
        .title("El Archivador")
        .inner_size(WIDTH, HEIGHT)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .decorations(false)
        .shadow(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(false)
        .focused(false)
        .build()?;
    Ok(())
}

/// A click on the tray icon: open it by the icon, or close it.
pub fn toggle(app: &AppHandle, click: PhysicalPosition<f64>) {
    let times = app.state::<Times>();
    if recent(&times.double, Duration::from_millis(600)) {
        return;
    }
    let Some(w) = app.get_webview_window(LABEL) else { return };
    if w.is_visible().unwrap_or(false) {
        hide(app);
        return;
    }
    if recent(&times.hidden, Duration::from_millis(300)) {
        return;
    }
    place(&w, click);
    let _ = w.show();
    let _ = w.set_focus();
    let _ = app.emit_to(LABEL, "panel-shown", ());
}

/// The panel in the corner of the main screen, as a click on an icon there would: `el-archivador.exe --panel` (a
/// second launch, see lib.rs) and, in development, `ARCHIVADOR_PANEL=1` a few seconds after starting.
pub fn open_in_corner(app: &AppHandle) {
    let Ok(Some(m)) = app.primary_monitor() else { return };
    let at = PhysicalPosition::new((m.position().x + m.size().width as i32 - 40) as f64, (m.position().y + m.size().height as i32 - 20) as f64);
    if !app.get_webview_window(LABEL).is_some_and(|w| w.is_visible().unwrap_or(false)) {
        toggle(app, at);
    }
}

/// Started with `--panel` (or, in development, `ARCHIVADOR_PANEL=1`): the panel once its page is there.
pub fn open_at_start(app: &AppHandle) {
    let asked = std::env::args().any(|a| a == "--panel")
        || (cfg!(debug_assertions) && std::env::var("ARCHIVADOR_PANEL").as_deref() == Ok("1"));
    if !asked {
        return;
    }
    let app = app.clone();
    // (sooner, the start of the app takes the focus from it, and it closes again)
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(4));
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || open_in_corner(&handle));
    });
}

/// Development only, with `ARCHIVADOR_PANEL=1`: the panel stays when something else takes the focus (to look at it
/// while using the PC).
pub fn pinned() -> bool {
    cfg!(debug_assertions) && std::env::var("ARCHIVADOR_PANEL").as_deref() == Ok("1")
}

/// A double click on the tray icon: the whole window (and no panel).
pub fn double_click(app: &AppHandle) {
    *app.state::<Times>().double.lock().unwrap() = Some(Instant::now());
    hide(app);
    crate::show(app);
}

pub fn hide(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(LABEL) {
        if w.is_visible().unwrap_or(false) {
            let _ = w.hide();
            *app.state::<Times>().hidden.lock().unwrap() = Some(Instant::now());
        }
    }
}

/// In the corner of the screen by the taskbar (bottom right, with the taskbar at the bottom), on the screen of the
/// icon: what Windows' own flyouts do.
fn place(w: &tauri::WebviewWindow, click: PhysicalPosition<f64>) {
    let monitor = match w.monitor_from_point(click.x, click.y) {
        Ok(Some(m)) => m,
        _ => match w.primary_monitor() {
            Ok(Some(m)) => m,
            _ => return,
        },
    };
    let s = monitor.scale_factor();
    let area = monitor.work_area();
    let (left, top) = (area.position.x as f64, area.position.y as f64);
    let (right, bottom) = (left + area.size.width as f64, top + area.size.height as f64);
    let screen_left = monitor.position().x as f64;
    let screen_top = monitor.position().y as f64;
    let gap = GAP * s;
    let width = WIDTH * s;
    let height = (HEIGHT * s).min(area.size.height as f64 - 2.0 * gap);
    // where the taskbar is: the side where the work area is short of the screen
    let x = if left > screen_left { left + gap } else { right - width - gap };
    let y = if top > screen_top { top + gap } else { bottom - height - gap };
    let _ = w.set_size(PhysicalSize::new(width.round() as u32, height.round() as u32));
    let _ = w.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32));
}

/// From the panel: the whole window, on one of its views (cloud, transfers, sync, settings).
#[tauri::command]
pub fn panel_open(app: AppHandle, view: Option<String>) {
    hide(&app);
    crate::show(&app);
    if let Some(view) = view {
        let _ = app.emit_to("main", "goto", view);
    }
}

#[tauri::command]
pub fn panel_hide(app: AppHandle) {
    hide(&app);
}

#[tauri::command]
pub fn app_quit(app: AppHandle) {
    app.exit(0);
}
