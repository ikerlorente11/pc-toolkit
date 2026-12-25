//! El Reproductor for the desktop: a Tauri shell around the shared app (reproductor-player). The Rust side
//! keeps the index of this computer's music and serves its songs and covers (see library.rs), and keeps the
//! user's app password in the operating system's credential store, and runs the download engine (soundlift, see
//! engine.rs); everything else happens in the web view.

mod cloud;
mod engine;
mod karaoke;
mod letras;
mod library;
mod updater;
mod window;
mod yt;

use std::path::Path;

use tauri::{AppHandle, Emitter, Manager, Runtime, State};

/// The secrets' service in the credential store; the account is the server's user (its app password) or
/// `player:<key>` for the page's own secrets.
const SERVICE: &str = "El Reproductor";

#[tauri::command]
fn secret_get(account: String) -> Result<Option<String>, String> {
    let entry = keyring::Entry::new(SERVICE, &account).map_err(|e| e.to_string())?;
    match entry.get_password() {
        Ok(secret) => Ok(Some(secret)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

#[tauri::command]
fn secret_set(account: String, secret: String) -> Result<(), String> {
    keyring::Entry::new(SERVICE, &account).and_then(|e| e.set_password(&secret)).map_err(|e| e.to_string())
}

#[tauri::command]
fn secret_delete(account: String) -> Result<(), String> {
    match keyring::Entry::new(SERVICE, &account).and_then(|e| e.delete_credential()) {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

/// The song the app was opened with (a double click in the Explorer), until the web view asks for it.
#[derive(Default)]
struct Launch(std::sync::Mutex<Option<String>>);

/// The first argument that is a song (Windows passes «%1» on a double click).
fn file_argument<I: IntoIterator<Item = String>>(args: I) -> Option<String> {
    args.into_iter().skip(1).find(|a| !a.starts_with('-') && Path::new(a).is_file())
}

#[tauri::command]
fn launch_path(launch: State<'_, Launch>) -> Option<String> {
    launch.0.lock().unwrap().take()
}

/// Brings the window to the front (a second launch of the app, with a song to play; also from the tray).
fn focus<R: Runtime>(app: &AppHandle<R>) {
    window::show(app);
}

/// This computer's name (what the other devices of the user see it as).
#[tauri::command]
fn device_name() -> String {
    std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")).unwrap_or_default()
}

/// Keeps a picture the page made (the year's summary: «Guardar imagen…») where the user chooses, with the system's
/// «Guardar como…» (in Pictures, named as the page says: the `name` header); its bytes are the request's body.
/// Ok(false): the user cancelled.
#[tauri::command]
async fn save_picture<R: Runtime>(app: AppHandle<R>, request: tauri::ipc::Request<'_>) -> Result<bool, String> {
    use tauri_plugin_dialog::DialogExt;
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err("No llegó la imagen".into());
    };
    let name = request.headers().get("name").and_then(|v| v.to_str().ok()).filter(|n| !n.is_empty()).unwrap_or("imagen.png");
    let mut dialog = app.dialog().file().set_title("Guardar imagen").set_file_name(name).add_filter("Imagen PNG", &["png"]);
    if let Ok(dir) = app.path().picture_dir() {
        dialog = dialog.set_directory(dir);
    }
    let Some(path) = dialog.blocking_save_file() else {
        return Ok(false);
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    std::fs::write(&path, bytes).map_err(|e| format!("No se pudo guardar: {e}"))?;
    Ok(true)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            if let Some(path) = file_argument(argv) {
                let _ = app.emit("open-file", path);
            }
            focus(app);
        }))
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_http::init())
        .manage(library::Library::default())
        .manage(engine::Engine::default())
        .manage(karaoke::Karaoke::default())
        .manage(cloud::Cloud::default())
        .manage(cloud::Offline::default())
        .manage(updater::Updater::default())
        .manage(window::Media::default())
        .manage(yt::Yt::default())
        .on_window_event(window::on_event)
        // the page asks the microphone only so the system names its outputs (Ajustes › Sonido › Salida): it is let go
        // at once and nothing is recorded; without it, the output cannot be chosen
        .on_permission_request(|_, kind| match kind {
            tauri::webview::PermissionKind::Microphone => tauri::webview::PermissionResponse::Allow,
            _ => tauri::webview::PermissionResponse::Default,
        })
        .setup(|app| {
            window::install(app.handle());
            Ok(())
        })
        .manage(Launch(std::sync::Mutex::new(file_argument(std::env::args()))))
        .register_asynchronous_uri_scheme_protocol("media", library::serve)
        .invoke_handler(tauri::generate_handler![
            secret_get, secret_set, secret_delete, launch_path, device_name, save_picture,
            library::library_get, library::library_scan, library::library_add_root, library::library_remove_root,
            library::library_open_file, library::library_reveal,
            engine::motor_status, engine::motor_latest, engine::motor_install, engine::motor_update_ytdlp, engine::motor_set_music_dir,
            engine::motor_start, engine::motor_stop, engine::motor_open_music_dir, engine::music_list, engine::music_remove,
            cloud::cloud_set, cloud::cloud_list, cloud::cloud_remove, cloud::offline_have, cloud::offline_get, cloud::offline_remove, cloud::offline_cancel,
            updater::update_check, updater::update_install,
            window::set_background, window::media_state, yt::yt_prepare,
            karaoke::karaoke_status, karaoke::karaoke_latest, karaoke::karaoke_install, karaoke::karaoke_cola, karaoke::karaoke_estados, karaoke::karaoke_preparadas, karaoke::karaoke_preparada_borrar,
            karaoke::karaoke_cantando, karaoke::karaoke_reintentar, karaoke::karaoke_cancion, karaoke::karaoke_cache_limite, karaoke::karaoke_cache_vaciar,
            karaoke::karaoke_letras_estado, karaoke::karaoke_letra, karaoke::karaoke_letra_estado, karaoke::karaoke_letra_cancelar,
            karaoke::karaoke_letra_resultado, letras::letras_leer, letras::letras_guardar, letras::letras_borrar, letras::letras_todas
        ])
        .build(tauri::generate_context!())
        .expect("error while running El Reproductor")
        .run(|app, event| {
            // the download engine ends with the app (it would anyway: it watches the app's process)
            if let tauri::RunEvent::Exit = event {
                engine::stop(&app.state::<engine::Engine>());
                // a new version downloaded and not installed yet installs now
                updater::on_exit(app);
            }
        });
}
