//! Several devices with their copies in the same folder (synced by El Archivador, Syncthing…). Each one writes only in its
//! own history: Ludusavi keeps a list per folder, and with two writing it one would lose what the other did; and a
//! Windows path means nothing on Linux. The first to come has the folder itself; the rest, `Equipos/<device>` inside it.
//!
//! What another one has can be put here (`place`, `write`): its files, in the folders this device's game uses. When, in
//! follow.rs.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_yaml_ng::Value as Yaml;

use super::store::nil;
use super::timeline::Copy;

pub const DEVICES: &str = "Equipos";

#[derive(Deserialize, Default)]
pub struct Mapping {
    pub name: String,
    /// `drive-C` -> `C:`; `drive-0` -> nothing
    #[serde(default, deserialize_with = "nil")]
    drives: BTreeMap<String, String>,
    #[serde(default, deserialize_with = "nil")]
    backups: Vec<Entry>,
}

#[derive(Deserialize, Default)]
struct Data {
    #[serde(default, deserialize_with = "nil")]
    hash: String,
}

#[derive(Deserialize, Default)]
struct Entry {
    name: String,
    #[serde(default, deserialize_with = "nil")]
    when: String,
    #[serde(default)]
    os: Option<String>,
    #[serde(default)]
    locked: bool,
    /// (in a partial copy, a file without data is one no longer there)
    #[serde(default, deserialize_with = "nil")]
    files: BTreeMap<String, Option<Data>>,
    #[serde(default, deserialize_with = "nil")]
    children: Vec<Entry>,
}

fn dirs(path: &Path) -> Vec<PathBuf> {
    fs::read_dir(path).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()
}

fn mapping(dir: &Path) -> Option<Mapping> {
    serde_yaml_ng::from_str(&fs::read_to_string(dir.join("mapping.yaml")).ok()?).ok()
}

fn owner(folder: &Path) -> PathBuf {
    folder.join(".partidas").join("equipo.txt")
}

/// Leaves in the folder whose it is.
pub fn claim(folder: &Path, device: &str) -> Result<(), String> {
    if owner(folder).exists() {
        return Ok(());
    }
    super::store::write(&owner(folder), device)
}

/// Whether what is in that folder of copies was made by another device. The ones from before there was an owner: another
/// system, or files that are nowhere here.
pub fn foreign(folder: &Path, device: &str) -> bool {
    if let Ok(name) = fs::read_to_string(owner(folder)) {
        return name.trim() != device;
    }
    let (mut any, mut mine) = (false, false);
    for m in dirs(folder).iter().filter_map(|d| mapping(d)) {
        for b in &m.backups {
            any = true;
            let here = b.os.as_deref().is_none_or(|os| os == std::env::consts::OS);
            mine |= here && b.files.keys().any(|f| Path::new(f).exists());
        }
    }
    any && !mine
}

pub struct Other {
    pub id: String,
    pub path: PathBuf,
}

/// The name of the device a folder of copies is of.
pub fn id(folder: &Path) -> String {
    let named = fs::read_to_string(owner(folder)).map(|n| n.trim().to_string()).unwrap_or_default();
    if !named.is_empty() {
        return named;
    }
    match folder.parent() {
        Some(up) if up.file_name().is_some_and(|n| n == DEVICES) => folder.file_name().unwrap_or_default().to_string_lossy().into_owned(),
        _ => "PC".into(),
    }
}

/// The folders of the other devices, from this one's.
pub fn stores(own: &Path) -> Vec<Other> {
    let root = match own.parent() {
        Some(up) if up.file_name().is_some_and(|n| n == DEVICES) => up.parent().unwrap_or(up),
        _ => own,
    };
    let mut out = vec![];
    if root != own {
        out.push(root.to_path_buf());
    }
    out.extend(dirs(&root.join(DEVICES)).into_iter().filter(|d| d != own));
    out.into_iter().map(|path| Other { id: id(&path), path }).collect()
}

fn find(store: &Path, key: &str) -> Option<(PathBuf, Mapping)> {
    dirs(store).into_iter().find_map(|d| mapping(&d).filter(|m| m.name == key).map(|m| (d, m)))
}

/// The versions of a game in the folder of a device.
pub fn versions(store: &Path, key: &str) -> Option<Vec<Copy>> {
    let (dir, m) = find(store, key)?;
    let copy = |b: &Entry| Copy { id: b.name.clone(), when: b.when.clone(), bytes: fs::metadata(dir.join(&b.name)).map(|m| m.len()).unwrap_or(0), locked: b.locked };
    Some(m.backups.iter().flat_map(|b| b.children.iter().chain([b])).map(copy).collect())
}

pub fn when(store: &Path, key: &str, version: &str) -> String {
    versions(store, key).into_iter().flatten().find(|v| v.id == version).map(|v| v.when).unwrap_or_default()
}

/// Whether that version is there whole (it may still be syncing).
pub fn arrived(store: &Path, key: &str, version: &str) -> bool {
    let Some((dir, m)) = find(store, key) else { return false };
    let good = |name: &str| fs::File::open(dir.join(name)).is_ok_and(|f| zip::ZipArchive::new(f).is_ok());
    m.backups.iter().any(|b| (b.name == version || b.children.iter().any(|c| c.name == version)) && good(&b.name) && good(version))
}

/// What a device has of its own, not the game's: its screen, its controls, Unity's statistics. It does not go to another
/// one, nor counts as having played.
fn own_thing(path: &str) -> bool {
    let path = path.to_lowercase();
    let name = split(&path).1;
    let (stem, ext) = name.rsplit_once('.').unwrap_or((name, ""));
    path.contains("/analytics/")
        || ["ini", "cfg", "conf", "reg", "vdf", "log"].contains(&ext)
        || ["settings", "prefs", "preferences", "userpreferences", "options", "config", "log"].contains(&stem)
}

/// The files of a version (whole: a partial copy over the full one it hangs from), and the copy each one is in.
fn content<'a>(m: &'a Mapping, version: &str) -> Option<BTreeMap<&'a str, (&'a str, &'a str)>> {
    let full = m.backups.iter().find(|b| b.name == version || b.children.iter().any(|c| c.name == version))?;
    let part = full.children.iter().find(|c| c.name == version);
    let mut out = BTreeMap::new();
    for b in [Some(full), part].into_iter().flatten() {
        for (f, data) in &b.files {
            match data {
                Some(d) => out.insert(f.as_str(), (b.name.as_str(), d.hash.as_str())),
                None => out.remove(f.as_str()),
            };
        }
    }
    out.retain(|f, _| !own_thing(f));
    Some(out)
}

/// Whether nothing was played between two versions of a device.
pub fn equal(store: &Path, key: &str, a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    let Some((_, m)) = find(store, key) else { return false };
    let files = |v: &str| content(&m, v).map(|c| c.into_iter().map(|(f, (_, hash))| (f, hash)).collect::<Vec<_>>());
    matches!((files(a), files(b)), (Some(a), Some(b)) if a == b)
}

/// A file of a copy: its path in the device it comes from, and where it is.
pub struct Item {
    pub path: String,
    zip: PathBuf,
    entry: String,
}

/// The files of a version of another device.
pub fn files(own: &Path, store: &Path, key: &str, version: &str) -> Result<Vec<Item>, String> {
    // (`store` comes from the page)
    if !stores(own).iter().any(|o| o.path == store) {
        return Err("Ese equipo ya no está.".into());
    }
    let (dir, m) = find(store, key).ok_or("Ese equipo ya no tiene copias de este juego.")?;
    let mut out = vec![];
    for (path, (zip, _)) in content(&m, version).ok_or("Esa versión ya no existe.")? {
        let drive = m.drives.iter().filter(|(_, d)| path.starts_with(d.as_str())).max_by_key(|(_, d)| d.len()).ok_or("No se entiende esa copia.")?;
        out.push(Item { path: path.into(), zip: dir.join(zip), entry: format!("{}{}", drive.0, &path[drive.1.len()..]) });
    }
    Ok(out)
}

#[cfg(test)]
pub fn fake(paths: &[&str]) -> Vec<Item> {
    paths.iter().map(|p| Item { path: p.to_string(), zip: PathBuf::new(), entry: String::new() }).collect()
}

fn split(path: &str) -> (&str, &str) {
    path.rsplit_once('/').unwrap_or(("", path))
}

/// How many folders two paths share at their end.
fn tail(a: &str, b: &str) -> usize {
    a.rsplit('/').zip(b.rsplit('/')).take_while(|(a, b)| a.eq_ignore_ascii_case(b)).count()
}

/// Where each file goes here. `live`: the saves the game has now on this device; `prefix`: its `drive_c` (Proton).
///
/// A folder there and one here are the same if they end alike and have files with the same name (all of them: Hollow
/// Knight has its saves twice, for its Linux version and for Proton's); what hangs from it goes with it. Without saves
/// here yet, a Windows path has its place in Proton's.
pub fn place(items: &[Item], live: &[String], prefix: Option<&Path>) -> Vec<(usize, PathBuf)> {
    let mut here: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for f in live {
        let f = f.replace('\\', "/");
        let (dir, name) = split(&f);
        here.entry(dir.into()).or_default().insert(name.to_lowercase());
    }
    let mut there: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for i in items {
        let (dir, name) = split(&i.path);
        there.entry(dir).or_default().push(name);
    }
    let mut same: HashMap<&str, Vec<String>> = HashMap::new();
    for (dir, names) in &there {
        let to: Vec<String> = here.iter().filter(|(d, n)| tail(d, dir) > 0 && names.iter().any(|x| n.contains(&x.to_lowercase()))).map(|(d, _)| d.clone()).collect();
        // (two folders at the end are enough to be the same one; with only one, it may just be called alike: the best)
        let best = to.iter().map(|d| tail(d, dir)).max().unwrap_or(0).min(2);
        same.insert(dir, to.into_iter().filter(|d| tail(d, dir) >= best).collect());
    }
    let mut out = vec![];
    for (i, item) in items.iter().enumerate() {
        let (dir, name) = split(&item.path);
        // its folder, or the closest one above it known here
        let mut up = dir;
        let mut to: Vec<PathBuf> = vec![];
        loop {
            if let Some(found) = same.get(up).filter(|f| !f.is_empty()) {
                to = found.iter().map(|f| Path::new(f).join(dir[up.len()..].trim_start_matches('/')).join(name)).collect();
                break;
            }
            match up.rsplit_once('/') {
                Some((next, _)) => up = next,
                None => break,
            }
        }
        if to.is_empty() {
            let parts: Vec<&str> = item.path.splitn(4, '/').collect();
            if let (Some(prefix), [drive, users, _, rest]) = (prefix, parts.as_slice()) {
                if drive.ends_with(':') && users.eq_ignore_ascii_case("Users") {
                    to.push(prefix.join("users/steamuser").join(rest));
                }
            }
        }
        out.extend(to.into_iter().map(|t| (i, t)));
    }
    // An emulator's, in folders that have nothing in common (a memory card): the file called the same, if there is only one
    if out.is_empty() {
        for (i, item) in items.iter().enumerate() {
            let name = split(&item.path).1;
            let mut found = live.iter().filter(|f| split(&f.replace('\\', "/")).1.eq_ignore_ascii_case(name));
            if let (Some(f), None) = (found.next(), found.next()) {
                out.push((i, PathBuf::from(f)));
            }
        }
    }
    out
}

fn bad(e: impl std::fmt::Display) -> String {
    format!("Esa copia no se puede leer (¿se está sincronizando todavía?). No se ha cambiado nada. ({e})")
}

type Zips = HashMap<PathBuf, zip::ZipArchive<fs::File>>;

fn open<'a>(zips: &'a mut Zips, item: &Item) -> Result<zip::read::ZipFile<'a, fs::File>, String> {
    if !zips.contains_key(&item.zip) {
        let z = zip::ZipArchive::new(fs::File::open(&item.zip).map_err(bad)?).map_err(bad)?;
        zips.insert(item.zip.clone(), z);
    }
    zips.get_mut(&item.zip).unwrap().by_name(&item.entry).map_err(bad)
}

/// Two files of there for the same one of here (a game that has its saves twice there): the last one written.
pub fn settle(items: &[Item], places: Vec<(usize, PathBuf)>) -> Result<Vec<(usize, PathBuf)>, String> {
    let mut to: BTreeMap<PathBuf, Vec<usize>> = BTreeMap::new();
    for (i, p) in places {
        to.entry(p).or_default().push(i);
    }
    let mut zips = Zips::new();
    let mut out = vec![];
    for (p, from) in to {
        let mut best = (None, from[0]);
        if from.len() > 1 {
            for i in from {
                let t = open(&mut zips, &items[i])?.last_modified().map(|t| (t.year(), t.month(), t.day(), t.hour(), t.minute(), t.second()));
                best = best.max((t, i));
            }
        }
        out.push((best.1, p));
    }
    Ok(out)
}

fn data(items: &[Item], places: &[(usize, PathBuf)]) -> Result<HashMap<usize, Vec<u8>>, String> {
    let mut zips = Zips::new();
    let mut out: HashMap<usize, Vec<u8>> = HashMap::new();
    for (i, _) in places {
        if !out.contains_key(i) {
            let mut bytes = vec![];
            open(&mut zips, &items[*i])?.read_to_end(&mut bytes).map_err(bad)?;
            out.insert(*i, bytes);
        }
    }
    Ok(out)
}

/// Whether what there is here is already that. `first`: they had not met yet; then a file that is only there (an old
/// backup of the game's own) does not make them different.
pub fn same(items: &[Item], places: &[(usize, PathBuf)], first: bool) -> Result<bool, String> {
    let data = data(items, places)?;
    let here: Vec<_> = places.iter().filter(|(_, to)| to.exists()).collect();
    Ok((first || here.len() == places.len()) && !here.is_empty() && here.iter().all(|(i, to)| fs::read(to).is_ok_and(|b| b == data[i])))
}

/// Everything is read before anything is written: a copy half arrived changes nothing.
pub fn write(items: &[Item], places: &[(usize, PathBuf)]) -> Result<(), String> {
    let data = data(items, places)?;
    for (i, to) in places {
        if fs::read(to).is_ok_and(|b| b == data[i]) {
            continue;
        }
        let run = || -> std::io::Result<()> {
            if let Some(dir) = to.parent() {
                fs::create_dir_all(dir)?;
            }
            fs::write(to, &data[i])
        };
        run().map_err(|e| format!("No se ha podido escribir {}: {e}. Lo de antes está en el historial.", to.display()))?;
    }
    Ok(())
}

/// Takes a version out of Ludusavi's list, and its file. One that others hang from stays.
pub fn delete(dir: &Path, version: &str) -> Result<(), String> {
    let path = dir.join("mapping.yaml");
    let text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let mut y: Yaml = serde_yaml_ng::from_str(&text).map_err(|e| format!("No se entiende el historial: {e}"))?;
    let named = |b: &Yaml| b["name"].as_str() == Some(version);
    let full = y["backups"].as_sequence_mut().ok_or("No se entiende el historial.")?;
    let mut found = false;
    if let Some(i) = full.iter().position(named) {
        if full[i]["children"].as_sequence().is_some_and(|c| !c.is_empty()) {
            return Err("Las copias que vienen después solo guardan lo que cambió desde esta: no se puede borrar mientras estén.".into());
        }
        full.remove(i);
        found = true;
    }
    for b in full.iter_mut() {
        if let Some(c) = b.get_mut("children").and_then(|c| c.as_sequence_mut()) {
            if let Some(i) = c.iter().position(named) {
                c.remove(i);
                found = true;
            }
        }
    }
    if !found {
        return Err("Esa versión ya no existe.".into());
    }
    super::store::write(&path, &serde_yaml_ng::to_string(&y).map_err(|e| e.to_string())?)?;
    // (the name comes from its own list: a file of this folder)
    fs::remove_file(dir.join(Path::new(version).file_name().unwrap_or_default())).map_err(|e| format!("Ya no está en el historial, pero su archivo no se ha podido borrar: {e}"))
}
