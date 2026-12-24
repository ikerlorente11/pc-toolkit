//! The system's file manager. Windows' Explorer: «Enviar a › El Archivador» (a shortcut in the SendTo folder that opens the app with the files
//! chosen), and files dropped on the app's icon. Either way the window asks which folder of the cloud they go to.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tauri::State;

use crate::Core;

/// The files the app was opened with (the first launch: the window asks for them when it is ready).
#[derive(Default)]
pub struct Launch(pub Mutex<Vec<String>>);

/// The files among a launch's arguments (the program itself and the switches left out).
pub fn files_of(args: impl IntoIterator<Item = String>) -> Vec<String> {
    args.into_iter().skip(1).filter(|a| !a.starts_with("--")).filter(|a| PathBuf::from(a).exists()).collect()
}

#[tauri::command]
pub fn launch_files(launch: State<'_, Launch>) -> Vec<String> {
    std::mem::take(&mut *launch.0.lock().unwrap())
}

#[cfg(windows)]
fn send_to_link() -> Option<PathBuf> {
    std::env::var("APPDATA").ok().map(|a| PathBuf::from(a).join("Microsoft\\Windows\\SendTo\\El Archivador.lnk"))
}

/// Puts or takes away «El Archivador» in the «Send to» menu. Only an installed app (a development build would
/// leave a shortcut to itself).
#[cfg(windows)]
pub fn set_send_to(on: bool) {
    if cfg!(debug_assertions) {
        return;
    }
    let Some(link) = send_to_link() else { return };
    if !on {
        let _ = std::fs::remove_file(&link);
        return;
    }
    let Ok(exe) = std::env::current_exe() else { return };
    let quote = |p: &std::path::Path| p.display().to_string().replace('\'', "''");
    let script = format!(
        "$s = (New-Object -ComObject WScript.Shell).CreateShortcut('{}'); $s.TargetPath = '{}'; $s.Arguments = '--send'; $s.IconLocation = '{},0'; $s.Description = 'Subir a El Archivador'; $s.Save()",
        quote(&link),
        quote(&exe),
        quote(&exe)
    );
    use std::os::windows::process::CommandExt;
    let _ = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .creation_flags(0x0800_0000)
        .status();
}

/// The same in Dolphin (KDE's, the Steam Deck's): an entry in the menu of any file or folder.
#[cfg(target_os = "linux")]
pub fn set_send_to(on: bool) {
    let Some(file) = crate::linux::data_dir().parent().map(|d| d.join("kio/servicemenus/el-archivador.desktop")) else { return };
    if !on {
        let _ = std::fs::remove_file(file);
        return;
    }
    let Some(exe) = crate::linux::appimage() else { return };
    let text = format!(
        "[Desktop Entry]\nType=Service\nMimeType=application/octet-stream;inode/directory;\nX-KDE-ServiceTypes=KonqPopupMenu/Plugin\nX-KDE-Priority=TopLevel\nActions=send;\n\n[Desktop Action send]\nName=Enviar a El Archivador\nIcon=el-archivador\nExec={} --send %F\n",
        crate::linux::quoted(&exe)
    );
    crate::linux::write_if_new(&file, text.as_bytes(), true);
}

#[tauri::command]
pub fn settings_send_to(core: State<'_, Arc<Core>>, on: bool) {
    core.store.update(|c| c.settings.send_to = on);
    std::thread::spawn(move || set_send_to(on));
}

#[cfg(test)]
mod tests {
    use super::files_of;

    #[test]
    fn only_existing_paths() {
        let here = std::env::current_dir().unwrap().display().to_string();
        let args = vec!["app.exe".to_string(), "--send".into(), here.clone(), "C:\\no\\existe.txt".into(), "--hidden".into()];
        assert_eq!(files_of(args), vec![here]);
    }
}
