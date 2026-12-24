//! Several devices with their copies in the same folder (synced by El Archivador, Syncthing…). Each one writes only in its
//! own history: Ludusavi keeps a list per folder, and with two writing it one would lose what the other did; and a
//! Windows path means nothing on Linux. The first to come has the folder itself; the rest, `Equipos/<device>` inside it.
//!
//! From the others a version can be brought (`plan`): its files, in the folders this device's game uses.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::{json, Value};
use serde_yaml_ng::Value as Yaml;

use super::store::{history_name, nil, read};
use super::timeline::Timeline;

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
struct Entry {
    name: String,
    #[serde(default, deserialize_with = "nil")]
    when: String,
    #[serde(default)]
    os: Option<String>,
    /// (in a partial copy, a file without data is one no longer there)
    #[serde(default, deserialize_with = "nil")]
    files: BTreeMap<String, Option<serde::de::IgnoredAny>>,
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

/// The folders of the other devices, with their names, from this one's.
fn stores(own: &Path) -> Vec<(String, PathBuf)> {
    let root = match own.parent() {
        Some(up) if up.file_name().is_some_and(|n| n == DEVICES) => up.parent().unwrap_or(up),
        _ => own,
    };
    let mut out = vec![];
    if root != own {
        out.push((String::new(), root.to_path_buf()));
    }
    for d in dirs(&root.join(DEVICES)).into_iter().filter(|d| d != own) {
        out.push((d.file_name().unwrap_or_default().to_string_lossy().into_owned(), d));
    }
    out
}

fn find(store: &Path, key: &str) -> Option<(PathBuf, Mapping)> {
    dirs(store).into_iter().find_map(|d| mapping(&d).filter(|m| m.name == key).map(|m| (d, m)))
}

/// The versions of a game in the other devices, from the newest: for the window.
pub fn list(own: &Path, key: &str) -> Value {
    let mut out = vec![];
    for (name, store) in stores(own) {
        let Some((_, m)) = find(&store, key) else { continue };
        let t: Option<Timeline> = read(&store.join(".partidas").join(history_name(key))).ok().flatten();
        let mut versions: Vec<(String, Value)> = vec![];
        let mut windows = false;
        for b in m.backups.iter().flat_map(|b| b.children.iter().chain([b])) {
            windows |= b.os.as_deref() == Some("windows");
            let mark = t.as_ref().and_then(|t| t.versions.get(&b.name)).cloned().unwrap_or_default();
            versions.push((b.when.clone(), json!({ "Id": b.name, "When": b.when, "Name": mark.name, "Tags": mark.tags })));
        }
        versions.sort_by(|a, b| b.0.cmp(&a.0));
        let device = if !name.is_empty() { name } else if windows { "PC".into() } else { "Otro equipo".into() };
        out.push(json!({ "Device": device, "Path": store, "Versions": versions.into_iter().map(|v| v.1).collect::<Vec<_>>() }));
    }
    Value::Array(out)
}

/// A file of a copy: its path in the device it comes from, and where it is.
pub struct Item {
    pub path: String,
    zip: PathBuf,
    entry: String,
}

/// The files of a version, whole: a partial copy over the full one it hangs from.
pub fn files(own: &Path, store: &Path, key: &str, version: &str) -> Result<Vec<Item>, String> {
    // (`store` comes from the page)
    if !stores(own).iter().any(|(_, s)| s == store) {
        return Err("Ese equipo ya no está.".into());
    }
    let (dir, m) = find(store, key).ok_or("Ese equipo ya no tiene copias de este juego.")?;
    let full = m.backups.iter().find(|b| b.name == version || b.children.iter().any(|c| c.name == version)).ok_or("Esa versión ya no existe.")?;
    let mut found: BTreeMap<&str, &str> = full.files.keys().map(|f| (f.as_str(), full.name.as_str())).collect();
    if let Some(part) = full.children.iter().find(|c| c.name == version) {
        for (f, data) in &part.files {
            match data {
                Some(_) => found.insert(f, &part.name),
                None => found.remove(f.as_str()),
            };
        }
    }
    let mut out = vec![];
    for (path, zip) in found {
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
    out
}

/// Everything is read before anything is written: a copy half arrived changes nothing.
pub fn write(items: &[Item], places: &[(usize, PathBuf)]) -> Result<(), String> {
    let mut zips: HashMap<&Path, zip::ZipArchive<fs::File>> = HashMap::new();
    let mut data: HashMap<usize, Vec<u8>> = HashMap::new();
    let bad = |e: String| format!("Esa copia no se puede leer (¿se está sincronizando todavía?). No se ha cambiado nada. ({e})");
    for (i, _) in places {
        if data.contains_key(i) {
            continue;
        }
        let item = &items[*i];
        if !zips.contains_key(item.zip.as_path()) {
            let z = zip::ZipArchive::new(fs::File::open(&item.zip).map_err(|e| bad(e.to_string()))?).map_err(|e| bad(e.to_string()))?;
            zips.insert(&item.zip, z);
        }
        let mut bytes = vec![];
        zips.get_mut(item.zip.as_path()).unwrap().by_name(&item.entry).map_err(|e| bad(e.to_string()))?.read_to_end(&mut bytes).map_err(|e| bad(e.to_string()))?;
        data.insert(*i, bytes);
    }
    for (i, to) in places {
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
