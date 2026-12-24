//! The icon of El Archivador on the folders of this PC that are synced, as OneDrive and MEGA do: a `desktop.ini` in the
//! pair's folder (hidden and system) that points at the app's icon, and the folder marked read-only, which is what tells
//! Explorer to read it (read-only on a folder does not stop writing in it). The sync never takes `desktop.ini` up.
//!
//! Only a `desktop.ini` of ours is written over or removed: one that was already there (a folder with its own icon or
//! name) is left as it is.
//!
//! The folder is also put in Explorer's navigation pane with that icon, the way MEGA and Dropbox do (a CLSID of this user
//! with `System.IsPinnedToNameSpaceTree` and the folder's `TargetFolderPath`, listed under `Desktop\NameSpace`). Other
//! file managers read the same keys: rustyfiles and Files show it among the cloud folders, with its picture, while the
//! folders pinned in their own sidebar are drawn with their own folder icon whatever the folder says.
//!
//! On Linux, Dolphin's own file for that (`.directory`), with the same rule.

use std::path::Path;

#[cfg(target_os = "linux")]
const DIRECTORY: &str = "[Desktop Entry]\nIcon=el-archivador\nX-ElArchivador=1\n";

#[cfg(windows)]
const MARK: &str = "[ElArchivador]";

#[cfg(windows)]
fn ini_of(folder: &Path) -> std::path::PathBuf {
    folder.join("desktop.ini")
}

#[cfg(windows)]
/// The text of the file: UTF-16 with its BOM, which is what Explorer reads for any path.
fn content(exe: &Path) -> String {
    format!(
        "[.ShellClassInfo]\r\nIconResource={},0\r\nInfoTip=Sincronizada con El Archivador\r\n\r\n{MARK}\r\nVersion=1\r\n",
        exe.display()
    )
}

#[cfg(windows)]
fn read(ini: &Path) -> Option<String> {
    let bytes = std::fs::read(ini).ok()?;
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let wide: Vec<u16> = bytes[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        Some(String::from_utf16_lossy(&wide))
    } else {
        Some(String::from_utf8_lossy(&bytes).into_owned())
    }
}

#[cfg(windows)]
fn ours(text: &str) -> bool {
    text.contains(MARK)
}

#[cfg(windows)]
/// A drive's root (`E:\`) takes its icon from elsewhere: nothing is written there.
fn is_drive_root(folder: &Path) -> bool {
    folder.parent().is_none()
}

/// Puts the icon on a synced folder (or brings it up to date when the app moved), and the folder in the navigation pane.
pub fn set(folder: &Path, pair: u64) {
    if !folder.is_dir() {
        return;
    }
    #[cfg(target_os = "linux")]
    {
        let _ = pair;
        let file = folder.join(".directory");
        if !file.exists() {
            let _ = std::fs::write(file, DIRECTORY);
        }
    }
    #[cfg(windows)]
    {
        let Ok(exe) = std::env::current_exe() else { return };
        nav_pane::set(folder, pair, &exe);
        if !is_drive_root(folder) {
            set_ini(folder, &exe);
        }
    }
}

#[cfg(windows)]
fn set_ini(folder: &Path, exe: &Path) {
    let ini = ini_of(folder);
    let want = content(exe);
    match read(&ini) {
        Some(text) if !ours(&text) => return,
        Some(text) if text == want => {
            mark_folder(folder, true);
            return;
        }
        _ => {}
    }
    attributes(&ini, false);
    let mut bytes = vec![0xFF, 0xFE];
    bytes.extend(want.encode_utf16().flat_map(|u| u.to_le_bytes()));
    if std::fs::write(&ini, bytes).is_err() {
        return;
    }
    attributes(&ini, true);
    mark_folder(folder, true);
    refresh(folder);
}

/// Takes the icon off a folder that is no longer synced, and the folder out of the navigation pane.
pub fn clear(folder: &Path, pair: u64) {
    #[cfg(target_os = "linux")]
    {
        let _ = pair;
        let file = folder.join(".directory");
        if std::fs::read_to_string(&file).is_ok_and(|t| t == DIRECTORY) {
            let _ = std::fs::remove_file(file);
        }
    }
    #[cfg(windows)]
    {
        nav_pane::clear(pair);
        clear_ini(folder);
    }
}

#[cfg(windows)]
fn clear_ini(folder: &Path) {
    let ini = ini_of(folder);
    if !read(&ini).is_some_and(|t| ours(&t)) {
        return;
    }
    attributes(&ini, false);
    let _ = std::fs::remove_file(&ini);
    mark_folder(folder, false);
    refresh(folder);
}

#[cfg(windows)]
fn set_attr(path: &Path, bits: u32, on: bool) {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::{GetFileAttributesW, SetFileAttributesW, FILE_FLAGS_AND_ATTRIBUTES};
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    unsafe {
        let attrs = GetFileAttributesW(PCWSTR(wide.as_ptr()));
        if attrs == u32::MAX {
            return;
        }
        let next = if on { attrs | bits } else { attrs & !bits };
        if next != attrs {
            let _ = SetFileAttributesW(PCWSTR(wide.as_ptr()), FILE_FLAGS_AND_ATTRIBUTES(next));
        }
    }
}

#[cfg(windows)]
/// `desktop.ini` hidden and system (as Windows leaves its own)
fn attributes(ini: &Path, on: bool) {
    #[cfg(windows)]
    {
        use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_SYSTEM};
        set_attr(ini, FILE_ATTRIBUTE_HIDDEN.0 | FILE_ATTRIBUTE_SYSTEM.0, on);
    }
    #[cfg(not(windows))]
    let _ = (ini, on);
}

#[cfg(windows)]
/// The read-only mark of the folder, which makes Explorer read its `desktop.ini`
fn mark_folder(folder: &Path, on: bool) {
    #[cfg(windows)]
    {
        use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_READONLY;
        set_attr(folder, FILE_ATTRIBUTE_READONLY.0, on);
    }
    #[cfg(not(windows))]
    let _ = (folder, on);
}

#[cfg(windows)]
/// Explorer redraws the folder now instead of when its cache is next read.
fn refresh(folder: &Path) {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows::Win32::UI::Shell::{SHChangeNotify, SHCNE_UPDATEITEM, SHCNF_PATHW};
        let wide: Vec<u16> = folder.as_os_str().encode_wide().chain(Some(0)).collect();
        unsafe { SHChangeNotify(SHCNE_UPDATEITEM, SHCNF_PATHW, Some(wide.as_ptr() as *const _), None) };
    }
    #[cfg(not(windows))]
    let _ = folder;
}

/// Explorer's navigation pane (see the top of this file). One CLSID per pair, made from its id, so that it is found
/// again to update or remove it.
#[cfg(windows)]
mod nav_pane {
    use std::path::Path;
    use windows_registry::CURRENT_USER;

    const NAMESPACE: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Desktop\NameSpace";
    const HIDE: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel";

    pub fn clsid(pair: u64) -> String {
        format!("{{5E1A7C0D-A2C1-4B8E-9F3A-{:012X}}}", pair & 0xFFFF_FFFF_FFFF)
    }

    /// "El Archivador", or "El Archivador (Fotos)" when the folder has another name
    fn label(folder: &Path) -> String {
        let name = folder.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| folder.display().to_string());
        if name.eq_ignore_ascii_case("El Archivador") { name } else { format!("El Archivador ({name})") }
    }

    pub fn set(folder: &Path, pair: u64, exe: &Path) {
        let id = clsid(pair);
        let path = folder.display().to_string();
        let icon = format!("{},0", exe.display());
        let name = label(folder);
        let class = format!(r"Software\Classes\CLSID\{id}");
        // the same already: nothing to write (this runs each time the app starts)
        if let Ok(k) = CURRENT_USER.open(&class) {
            let same = k.open(r"Instance\InitPropertyBag").and_then(|b| b.get_string("TargetFolderPath")).is_ok_and(|t| t == path)
                && k.open("DefaultIcon").and_then(|d| d.get_string("")).is_ok_and(|i| i == icon)
                && k.get_string("").is_ok_and(|n| n == name)
                && CURRENT_USER.open(format!(r"{NAMESPACE}\{id}")).is_ok();
            if same {
                return;
            }
        }
        let write = || -> windows_registry::Result<()> {
            let k = CURRENT_USER.create(&class)?;
            k.set_string("", &name)?;
            k.set_u32("System.IsPinnedToNameSpaceTree", 1)?;
            k.set_u32("SortOrderIndex", 0x42)?;
            k.create("DefaultIcon")?.set_string("", &icon)?;
            k.create("InProcServer32")?.set_expand_string("", r"%SystemRoot%\system32\shell32.dll")?;
            let inst = k.create("Instance")?;
            inst.set_string("CLSID", "{0E5AAE11-A475-4c5b-AB00-C66DE400274E}")?;
            let bag = inst.create("InitPropertyBag")?;
            bag.set_u32("Attributes", 0x11)?;
            bag.set_string("TargetFolderPath", &path)?;
            let sf = k.create("ShellFolder")?;
            sf.set_u32("FolderValueFlags", 0x28)?;
            sf.set_u32("Attributes", 0xF080_004D)?;
            CURRENT_USER.create(format!(r"{NAMESPACE}\{id}"))?.set_string("", &name)?;
            // not on the desktop as well
            CURRENT_USER.create(HIDE)?.set_u32(&id, 1)?;
            Ok(())
        };
        if write().is_ok() {
            super::refresh_all();
        }
    }

    pub fn clear(pair: u64) {
        let id = clsid(pair);
        let class = format!(r"Software\Classes\CLSID\{id}");
        if CURRENT_USER.open(&class).is_err() {
            return;
        }
        let _ = CURRENT_USER.remove_tree(format!(r"{NAMESPACE}\{id}"));
        let _ = CURRENT_USER.remove_tree(&class);
        if let Ok(k) = CURRENT_USER.options().read().write().open(HIDE) {
            let _ = k.remove_value(&id);
        }
        super::refresh_all();
    }
}

/// Explorer reads its navigation pane again.
#[cfg(windows)]
fn refresh_all() {
    use windows::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn writes_ours_and_leaves_others() {
        let dir = std::env::temp_dir().join(format!("archivador-icon-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (mine, theirs) = (dir.join("mine"), dir.join("theirs"));
        std::fs::create_dir_all(&mine).unwrap();
        std::fs::create_dir_all(&theirs).unwrap();
        std::fs::write(theirs.join("desktop.ini"), "[.ShellClassInfo]\r\nLocalizedResourceName=Docs\r\n").unwrap();

        let exe = std::env::current_exe().unwrap();
        set_ini(&mine, &exe);
        set_ini(&theirs, &exe);
        let text = read(&mine.join("desktop.ini")).unwrap();
        assert!(text.contains("IconResource=") && ours(&text));
        assert!(!ours(&read(&theirs.join("desktop.ini")).unwrap()));
        set_ini(&mine, &exe); // again: nothing changes, no error

        clear_ini(&mine);
        clear_ini(&theirs);
        assert!(!mine.join("desktop.ini").exists());
        assert!(theirs.join("desktop.ini").exists());
        mark_folder(&mine, false);
        mark_folder(&theirs, false);
        attributes(&theirs.join("desktop.ini"), false);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
