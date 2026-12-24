//! The app updates itself, with PC Toolkit or without it: it looks at the newest release of its own (tag
//! `<TAG>v<version>` of the pc-toolkit repo), downloads its installer in the background and runs it silently, for the
//! current user — on asking («Reiniciar ahora», then the app opens again) or when the app closes. PC Toolkit (its tool
//! installed: its scheduled task exists) updates it too, but never while it is open: whichever comes first, the other
//! then finds it up to date. (Before, with PC Toolkit the app waited for it: a new version took up to six hours.)
//!
//! On Linux the release's AppImage takes the place of the one running, and the service (which has no window to ask) looks
//! for new versions by itself (`watch`).
//!
//! The same file in La Estantería, El Reproductor and El Archivador; only the constants change (Linux: in El Archivador and Partidas).

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime, State};

const RELEASES: &str = "https://api.github.com/repos/ikerlorente11/pc-toolkit/releases?per_page=100";
/// the app's release tags: `<TAG>v<version>`
const TAG: &str = "archivador-";
/// what its installer's name ends with
const ASSET: &str = if cfg!(windows) { "setup.exe" } else { ".AppImage" };
/// PC Toolkit's scheduled task for this app's tool (it exists while the tool is installed)
#[cfg(windows)]
const TASK: &str = "PcToolkitArchivador";

#[derive(Default)]
pub struct Updater {
    /// the installer downloaded and the version it brings
    ready: Mutex<Option<(PathBuf, String)>>,
}

#[derive(Serialize, Clone, Default)]
pub struct UpdateStatus {
    current: String,
    /// PC Toolkit updates this app: the app does not
    managed: bool,
    /// a newer version published, if any
    latest: Option<String>,
    /// downloaded and ready to install
    ready: Option<String>,
}

/// "0.10.2" > "0.9.9": numbers compared one by one.
fn newer(a: &str, b: &str) -> bool {
    let parts = |v: &str| v.split('.').map(|p| p.trim().parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
    parts(a) > parts(b)
}

/// PC Toolkit manages the app when its tool's scheduled task exists.
pub fn managed() -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        return std::process::Command::new("schtasks")
            .args(["/Query", "/TN", TASK])
            .creation_flags(0x0800_0000)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
    }
    #[allow(unreachable_code)]
    false
}

/// The newest release of the app: its version and its installer's address.
fn latest() -> Result<Option<(String, String)>, String> {
    let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(30)).build();
    let releases: serde_json::Value = agent
        .get(RELEASES)
        .set("User-Agent", "pc-toolkit-app-updater")
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| e.to_string())?
        .into_json()
        .map_err(|e| e.to_string())?;
    for r in releases.as_array().into_iter().flatten() {
        let tag = r["tag_name"].as_str().unwrap_or_default();
        if r["draft"].as_bool() == Some(true) || r["prerelease"].as_bool() == Some(true) {
            continue;
        }
        let Some(version) = tag.strip_prefix(TAG).and_then(|t| t.strip_prefix('v')) else { continue };
        if let Some(a) = r["assets"].as_array().into_iter().flatten().find(|a| a["name"].as_str().is_some_and(|n| n.ends_with(ASSET))) {
            return Ok(Some((version.to_string(), a["browser_download_url"].as_str().unwrap_or_default().to_string())));
        }
    }
    Ok(None)
}

/// A version newer than this one, if there is any: downloaded, and which it is.
fn fetch(current: &str) -> Result<Option<(PathBuf, String)>, String> {
    // Linux: beside the AppImage it replaces (none in a development build: nothing to replace)
    #[cfg(target_os = "linux")]
    let Some(folder) = crate::linux::appimage().and_then(|a| a.parent().map(PathBuf::from)) else { return Ok(None) };
    #[cfg(not(target_os = "linux"))]
    let folder = std::env::temp_dir();
    let Some((version, url)) = latest()? else { return Ok(None) };
    if !newer(&version, current) {
        return Ok(None);
    }
    let name = url.rsplit('/').next().unwrap_or("setup.exe");
    let file = folder.join(if cfg!(windows) { name.to_string() } else { format!(".{name}.new") });
    let res = ureq::AgentBuilder::new().timeout_read(Duration::from_secs(120)).build().get(&url)
        .set("User-Agent", "pc-toolkit-app-updater").call().map_err(|e| e.to_string())?;
    let size = res.header("Content-Length").and_then(|n| n.parse::<u64>().ok());
    let part = file.with_extension("part");
    let mut out = std::fs::File::create(&part).map_err(|e| e.to_string())?;
    let got = std::io::copy(&mut res.into_reader(), &mut out).map_err(|e| e.to_string())?;
    drop(out);
    if size.is_some_and(|s| s != got) {
        let _ = std::fs::remove_file(&part);
        return Err("la descarga de la versión nueva se cortó".into());
    }
    std::fs::rename(&part, &file).map_err(|e| e.to_string())?;
    Ok(Some((file, version)))
}

/// The service: a new version is looked for a few minutes after starting and every six hours. It comes back when one has
/// taken the place of this one, or when it has to `leave`.
#[cfg(target_os = "linux")]
pub fn watch(current: &str, leave: impl Fn() -> bool) {
    let mut next = std::time::Instant::now() + Duration::from_secs(300);
    while !leave() {
        if std::time::Instant::now() >= next {
            next += Duration::from_secs(6 * 3600);
            if fetch(current).ok().flatten().is_some_and(|(file, _)| replace(&file)) {
                return;
            }
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

/// The new AppImage in the place of this one (the one running goes on with its own until it ends).
#[cfg(target_os = "linux")]
fn replace(new: &std::path::Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    let Some(old) = crate::linux::appimage() else { return false };
    std::fs::set_permissions(new, std::fs::Permissions::from_mode(0o755)).is_ok() && std::fs::rename(new, old).is_ok()
}

/// Looks for a newer version and downloads it (to install on asking or on closing), with PC Toolkit or without it.
#[tauri::command]
pub async fn update_check<R: Runtime>(app: AppHandle<R>) -> Result<UpdateStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let current = app.package_info().version.to_string();
        let mut status = UpdateStatus { current: current.clone(), managed: managed(), ..Default::default() };
        let updater = app.state::<Updater>();
        if let Some((_, v)) = updater.ready.lock().unwrap().as_ref() {
            status.ready = Some(v.clone());
            status.latest = Some(v.clone());
            return Ok(status);
        }
        let Some((file, version)) = fetch(&current)? else { return Ok(status) };
        status.latest = Some(version.clone());
        *updater.ready.lock().unwrap() = Some((file, version.clone()));
        status.ready = Some(version);
        Ok(status)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Runs the installer downloaded, silently, once this app has closed; `reopen`: the app opens again after.
fn launch_installer(setup: &PathBuf, reopen: bool) {
    #[cfg(target_os = "linux")]
    if replace(setup) && reopen {
        if let Some(exe) = crate::linux::appimage() {
            let _ = crate::linux::system("sh").args(["-c", "sleep 2; exec \"$0\""]).arg(exe).spawn();
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let exe = std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        let then = if reopen { format!(" & start \"\" \"{exe}\"") } else { String::new() };
        let line = format!("timeout /t 2 /nobreak >nul & \"{}\" /S /currentuser{then}", setup.display());
        let _ = std::process::Command::new("cmd").raw_arg(format!("/C \"{line}\"")).creation_flags(0x0800_0000 | 0x0000_0008).spawn();
    }
}

/// «Reiniciar ahora»: closes the app, installs the new version and opens it again.
#[tauri::command]
pub fn update_install<R: Runtime>(app: AppHandle<R>, updater: State<'_, Updater>) -> Result<(), String> {
    let (setup, _) = updater.ready.lock().unwrap().take().ok_or("no hay ninguna versión nueva descargada")?;
    launch_installer(&setup, true);
    app.exit(0);
    Ok(())
}

/// On closing: a version downloaded and not installed yet installs now (the app is not opened again).
pub fn on_exit<R: Runtime>(app: &AppHandle<R>) {
    if let Some((setup, _)) = app.state::<Updater>().ready.lock().unwrap().take() {
        launch_installer(&setup, false);
    }
}

#[cfg(test)]
mod tests {
    use super::newer;

    #[test]
    fn versions() {
        assert!(newer("0.2.1", "0.2.0"));
        assert!(newer("0.10.0", "0.9.9"));
        assert!(!newer("0.2.0", "0.2.0"));
        assert!(!newer("0.1.9", "0.2.0"));
    }
}
