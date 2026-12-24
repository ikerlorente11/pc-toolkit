//! How everything is going, in a word: the tray's icon (a dot of colour) and its tooltip, and `status.json` in the
//! app's data folder, which PC Toolkit's manager shows on the tool's card.

use std::sync::Mutex;

use serde::Serialize;
use tauri::image::Image;
use tauri::Manager;

use crate::sync::Phase;
use crate::Core;

#[derive(Serialize, Clone, PartialEq, Default)]
pub struct Overall {
    /// ok | syncing | paused | confirm | error | offline | waiting | none
    pub state: &'static str,
    pub text: String,
    pub pairs: usize,
    pub conflicts: usize,
    pub uploading: usize,
    pub downloading: usize,
    pub speed_up: u64,
    pub speed_down: u64,
}

pub fn speed(bytes_per_s: f64) -> String {
    let mb = bytes_per_s / 1_048_576.0;
    if mb >= 10.0 { format!("{mb:.0} MB/s") } else if mb >= 0.1 { format!("{mb:.1} MB/s").replace('.', ",") } else { format!("{:.0} KB/s", bytes_per_s / 1024.0) }
}

pub fn overall(core: &Core) -> Overall {
    let t = core.transfers.snapshot();
    let statuses = core.sync.statuses();
    let config = core.store.get();
    let (uploading, downloading) = (t.uploads, t.downloads);
    let mut o = Overall {
        pairs: config.pairs.len(),
        conflicts: statuses.values().map(|s| s.conflicts.len()).sum(),
        uploading,
        downloading,
        speed_up: t.speed_up as u64,
        speed_down: t.speed_down as u64,
        ..Default::default()
    };
    let phase = |p: Phase| statuses.values().find(|s| s.phase == p);
    (o.state, o.text) = if config.account.is_none() {
        ("none", "Sin cuenta conectada".into())
    } else if core.account.lock().unwrap().refused {
        ("waiting", "Hay que volver a conectar la cuenta".into())
    } else if t.paused {
        ("paused", "En pausa".into())
    } else if phase(Phase::Confirm).is_some() {
        ("confirm", "Hay borrados por confirmar".into())
    } else if let Some(s) = phase(Phase::Error) {
        ("error", s.message.clone().unwrap_or_else(|| "Algo no se sincroniza".into()))
    } else if uploading + downloading > 0 || phase(Phase::Syncing).is_some() {
        let mut parts = Vec::new();
        if uploading > 0 {
            parts.push(format!("Subiendo {uploading}{}", if t.speed_up > 1.0 { format!(" · {}", speed(t.speed_up)) } else { String::new() }));
        }
        if downloading > 0 {
            parts.push(format!("Bajando {downloading}{}", if t.speed_down > 1.0 { format!(" · {}", speed(t.speed_down)) } else { String::new() }));
        }
        ("syncing", if parts.is_empty() { "Sincronizando…".into() } else { parts.join(" · ") })
    } else if phase(Phase::Offline).is_some() {
        ("offline", "Sin conexión con El Archivador".into())
    } else if t.failed > 0 {
        ("ok", format!("Al día · {} transferencias fallidas", t.failed))
    } else if o.conflicts > 0 {
        ("ok", format!("Al día · {} conflictos", o.conflicts))
    } else {
        ("ok", "Al día".into())
    };
    o
}

/// Linux: the tray's menu, whose first line says how everything is going.
#[cfg(target_os = "linux")]
pub struct TrayMenu {
    pub state: tauri::menu::MenuItem<tauri::Wry>,
    pub pause: tauri::menu::MenuItem<tauri::Wry>,
}

static LAST: Mutex<Option<Overall>> = Mutex::new(None);

/// Something changed: the tray and `status.json`, if what they say is different.
pub fn changed(core: &Core) {
    let o = overall(core);
    let mut last = LAST.lock().unwrap();
    if last.as_ref() == Some(&o) {
        return;
    }
    let state_changed = last.as_ref().map(|l| l.state) != Some(o.state);
    *last = Some(o.clone());
    drop(last);
    let Some(app) = &core.app else { return };
    if let Ok(dir) = app.path().app_local_data_dir() {
        let _ = std::fs::create_dir_all(&dir);
        let mut v = serde_json::to_value(&o).unwrap_or_default();
        v["updated"] = serde_json::json!(crate::now());
        let _ = std::fs::write(dir.join("status.json"), serde_json::to_vec_pretty(&v).unwrap_or_default());
    }
    #[cfg(target_os = "linux")]
    if let Some(menu) = app.try_state::<TrayMenu>() {
        let _ = menu.state.set_text(&o.text);
        let _ = menu.pause.set_text(if o.state == "paused" { "Reanudar" } else { "Pausar" });
    }
    if let Some(tray) = app.tray_by_id("tray") {
        let _ = tray.set_tooltip(Some(format!("El Archivador · {}", o.text)));
        if state_changed {
            if let Some(icon) = icon_for(core, o.state) {
                let _ = tray.set_icon(Some(icon));
            }
        }
    }
}

/// The app's icon with a dot of the state's colour in its corner (none when all is well).
fn icon_for(core: &Core, state: &str) -> Option<Image<'static>> {
    let base = core.app.as_ref()?.default_window_icon()?;
    let (w, h) = (base.width(), base.height());
    let mut rgba = base.rgba().to_vec();
    let color: Option<[u8; 3]> = match state {
        "syncing" => Some([0x18, 0x83, 0x7b]),
        "paused" | "none" => Some([0x90, 0x97, 0xa3]),
        "error" => Some([0xd9, 0x36, 0x36]),
        "confirm" | "waiting" | "offline" => Some([0xe0, 0xa4, 0x3c]),
        _ => None,
    };
    if let Some([r, g, b]) = color {
        let radius = w as f32 * 0.26;
        let (cx, cy) = (w as f32 - radius - 0.5, h as f32 - radius - 0.5);
        for y in 0..h {
            for x in 0..w {
                let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
                let i = ((y * w + x) * 4) as usize;
                if d <= radius - 1.0 {
                    rgba[i..i + 4].copy_from_slice(&[r, g, b, 255]);
                } else if d <= radius + 1.5 {
                    // a white ring around it, so it shows on any taskbar
                    rgba[i..i + 4].copy_from_slice(&[255, 255, 255, 255]);
                }
            }
        }
    }
    Some(Image::new_owned(rgba, w, h))
}
