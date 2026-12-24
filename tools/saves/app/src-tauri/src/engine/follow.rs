//! One history among all the devices: what is played in one goes on in the others. Each device keeps writing only in its
//! own folder (others.rs); this says when what another one has goes here.
//!
//! Beside its copies each device leaves, per game, which version of every other one it already has (`Record`). With it:
//! - what the other has is the same as here, or this device already has it: nothing.
//! - only the other has gone on: its version is brought, after copying what there is.
//! - both have gone on: nothing is touched; it is left in `apart.json`, and the window asks which one to go on with.
//!
//! The same for both systems. What only the engine can do (copying, which files a game has now) goes through `Host`: the
//! one in Rust on Linux, the one in PowerShell on Windows (lib.rs).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::others::{self, Other};
use super::store::{self, history_name, nil, Store};
use super::timeline::Timeline;

type Res<T> = Result<T, String>;

/// A game just copied: whether it is open (then nothing has been done), and its files.
pub struct Ready {
    pub open: Option<String>,
    pub live: Vec<String>,
    pub prefix: Option<PathBuf>,
}

pub trait Host {
    fn store(&self) -> &Store;
    /// Copies what the game has now (unless it is open).
    fn ready(&self, key: &str) -> Res<Ready>;
    fn copy(&self, key: &str) -> Res<()>;
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase", default)]
struct Met {
    /// the other's version this device already has, and the one it was here then
    theirs: String,
    mine: String,
    /// both were looked at and have the same (and not that one was added to the other)
    #[serde(deserialize_with = "nil")]
    equal: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct Record {
    #[serde(deserialize_with = "nil")]
    devices: BTreeMap<String, Met>,
    /// versions of this device that are one of another: id -> (device, id)
    #[serde(deserialize_with = "nil")]
    same: BTreeMap<String, (String, String)>,
}

/// Both have gone on. (`Kind` `none`: the game keeps nothing here that corresponds; it is not asked.)
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct Apart {
    pub device: String,
    pub path: String,
    pub version: String,
    pub when: String,
    pub mine: String,
    pub kind: String,
}

const APART: &str = "apart.json";
const EXTRA: &str = "extra.json";

fn record_path(folder: &Path, key: &str) -> PathBuf {
    folder.join(".partidas").join("equipos").join(history_name(key))
}
fn record(folder: &Path, key: &str) -> Record {
    store::read(&record_path(folder, key)).ok().flatten().unwrap_or_default()
}
fn save_record(folder: &Path, key: &str, r: &Record) -> Res<()> {
    store::write(&record_path(folder, key), &serde_json::to_string(r).map_err(|e| e.to_string())?)
}
fn timeline(folder: &Path, key: &str) -> Option<Timeline> {
    store::read(&folder.join(".partidas").join(history_name(key))).ok().flatten()
}
fn at(folder: &Path, key: &str) -> Option<String> {
    timeline(folder, key)?.at
}

pub fn aparts(s: &Store) -> BTreeMap<String, Apart> {
    s.read(APART).ok().flatten().unwrap_or_default()
}
fn set_apart(s: &Store, key: &str, a: Option<Apart>) -> Res<()> {
    let mut all = aparts(s);
    if a.is_none() && !all.contains_key(key) {
        return Ok(());
    }
    match a {
        Some(a) => all.insert(key.into(), a),
        None => all.remove(key),
    };
    s.write(APART, &all)
}

/// More files to copy of each game than the ones Ludusavi knows of here: what its other version keeps (Hollow Knight's
/// mods, which its list only has for Windows).
pub fn extra(s: &Store) -> BTreeMap<String, BTreeSet<String>> {
    let mut all: BTreeMap<String, BTreeSet<String>> = s.read(EXTRA).ok().flatten().unwrap_or_default();
    // Its mods' data, which its list does not have (engine.ps1 has it too)
    if cfg!(target_os = "linux") {
        let dir = super::literal(&s.home.join(".config/unity3d/Team Cherry/Hollow Knight").to_string_lossy());
        all.entry("Hollow Knight".into()).or_default().extend([format!("{dir}/*.json"), format!("{dir}/*.json.bak")]);
    }
    all
}

/// The other device with something this one has not seen.
fn news(s: &Store, key: &str) -> Res<Option<(PathBuf, Other, String)>> {
    let own = PathBuf::from(s.config()?.folder);
    let Some(mine) = at(&own, key) else { return Ok(None) };
    let known = record(&own, key);
    let apart = aparts(s).remove(key);
    for o in others::stores(&own) {
        let Some(theirs) = at(&o.path, key) else { continue };
        if known.devices.get(&o.id).is_some_and(|m| m.theirs == theirs) {
            continue;
        }
        if apart.as_ref().is_some_and(|a| a.device == o.id && a.version == theirs && a.mine == mine)
            // (unless there it has been chosen to go on with that one)
            && record(&o.path, key).devices.get(&others::id(&own)).is_none_or(|m| m.theirs != mine)
        {
            continue;
        }
        // (still arriving: its list, or its files)
        if others::arrived(&o.path, key, &theirs) {
            return Ok(Some((own, o, theirs)));
        }
    }
    Ok(None)
}

/// Whether there is something to look at. Cheap: only small files are read.
pub fn pending(s: &Store, key: &str) -> bool {
    matches!(news(s, key), Ok(Some(_)))
}

/// Looks at what another device has of a game, and brings it if only that one has gone on.
pub fn follow(h: &dyn Host, key: &str) -> Res<()> {
    let s = h.store();
    let Some((own, other, theirs)) = news(s, key)? else { return Ok(()) };
    let ready = h.ready(key)?;
    if ready.open.is_some() {
        return Ok(()); // (at the next look)
    }
    let Some(mine) = at(&own, key) else { return Ok(()) };
    let items = others::files(&own, &other.path, key, &theirs)?;
    let places = others::settle(&items, others::place(&items, &ready.live, ready.prefix.as_deref()))?;
    let when = others::when(&other.path, key, &theirs);
    let apart = |kind: &str| Apart { device: other.id.clone(), path: other.path.display().to_string(), version: theirs.clone(), when: when.clone(), mine: mine.clone(), kind: kind.into() };
    if places.is_empty() {
        return set_apart(s, key, Some(apart("none")));
    }
    let known = record(&own, key);
    let there = record(&other.path, key);
    // (the other one has already seen that they are the same)
    if there.devices.get(&others::id(&own)).is_some_and(|m| m.equal && m.theirs == mine && m.mine == theirs) {
        return meet(s, &own, key, &other.id, &theirs, &theirs, true);
    }
    let (mine_of, theirs_of) = (known.devices.get(&other.id), there.devices.get(&others::id(&own)));
    if others::same(&items, &places, mine_of.is_none() && theirs_of.is_none())? {
        let here: Vec<_> = places.into_iter().filter(|(_, to)| to.exists()).collect();
        if learn(s, key, &ready.live, &here)? {
            std::thread::sleep(Duration::from_millis(1100));
            h.copy(key)?;
        }
        return meet(s, &own, key, &other.id, &theirs, &theirs, true);
    }
    // (it only has more files: they are added, there is nothing to choose)
    let more = others::same(&items, &places, true)?;
    let still = |then: &str| others::equal(&own, key, then, &mine);
    let only_theirs = more || mine_of.is_some_and(|m| still(&m.mine)) || theirs_of.is_some_and(|m| still(&m.theirs));
    if !only_theirs {
        s.log(&format!("{key}: se ha jugado aquí y en {} por separado; falta elegir", other.id));
        return set_apart(s, key, Some(apart("both")));
    }
    learn(s, key, &ready.live, &places)?;
    put(h, &own, key, &other.id, &theirs, &theirs, &items, &places)
}

/// The version of another device chosen in the window.
pub fn take(h: &dyn Host, key: &str, path: &Path, version: &str) -> Res<()> {
    let s = h.store();
    let own = PathBuf::from(s.config()?.folder);
    let items = others::files(&own, path, key, version)?;
    let ready = h.ready(key)?;
    if let Some(open) = ready.open {
        return Err(format!("{open} está abierto. Ciérralo y vuelve a intentarlo."));
    }
    let places = others::settle(&items, others::place(&items, &ready.live, ready.prefix.as_deref()))?;
    if places.is_empty() {
        return Err("Todavía no se sabe dónde guarda este juego en este equipo. Ábrelo una vez, crea una partida y vuelve a intentarlo.".into());
    }
    learn(s, key, &ready.live, &places)?;
    let last = at(path, key).unwrap_or_else(|| version.into());
    put(h, &own, key, &others::id(path), version, &last, &items, &places)
}

/// To go on with what there is here: the other device will bring it.
pub fn keep(s: &Store, key: &str) -> Res<()> {
    let own = PathBuf::from(s.config()?.folder);
    if let (Some(a), Some(mine)) = (aparts(s).remove(key), at(&own, key)) {
        let mut r = record(&own, key);
        r.devices.insert(a.device, Met { theirs: a.version, mine, equal: false });
        save_record(&own, key, &r)?;
    }
    set_apart(s, key, None)
}

#[allow(clippy::too_many_arguments)]
fn put(h: &dyn Host, own: &Path, key: &str, device: &str, version: &str, last: &str, items: &[others::Item], places: &[(usize, PathBuf)]) -> Res<()> {
    others::write(items, places)?;
    // Ludusavi names its copies by the second: in the same one, this would overwrite the one just made
    std::thread::sleep(Duration::from_millis(1100));
    h.copy(key)?;
    h.store().log(&format!("{key}: al día con {device} (versión {version})"));
    meet(h.store(), own, key, device, version, last, false)
}

/// What there is here is that version of the other device. `last`: the one it is at.
fn meet(s: &Store, own: &Path, key: &str, device: &str, version: &str, last: &str, equal: bool) -> Res<()> {
    let Some(t) = timeline(own, key) else { return Ok(()) };
    let Some(mine) = t.at.clone() else { return Ok(()) };
    let mut r = record(own, key);
    r.devices.insert(device.into(), Met { theirs: last.into(), mine: mine.clone(), equal });
    r.same.retain(|id, _| t.versions.contains_key(id));
    // (the copy the other one made of this one's is this one's)
    let back = others::stores(own).into_iter().find(|o| o.id == device).is_some_and(|o| record(&o.path, key).same.contains_key(version));
    if !back {
        r.same.entry(mine).or_insert((device.into(), version.into()));
    }
    save_record(own, key, &r)?;
    set_apart(s, key, None)
}

/// Files that go to a folder of the game and Ludusavi does not see here: from now on, the ones like them are copied.
fn learn(s: &Store, key: &str, live: &[String], places: &[(usize, PathBuf)]) -> Res<bool> {
    let norm = |p: &str| if cfg!(windows) { p.replace('\\', "/").to_lowercase() } else { p.to_string() };
    let seen: BTreeSet<String> = live.iter().map(|f| norm(f)).collect();
    let mut all = extra(s);
    let mine = all.entry(key.into()).or_default();
    let before = mine.len();
    for (_, to) in places {
        let path = to.to_string_lossy().replace('\\', "/");
        if seen.contains(&norm(&path)) {
            continue;
        }
        if let (Some((dir, _)), Some(ext)) = (path.rsplit_once('/'), to.extension()) {
            mine.insert(format!("{}/*.{}", super::literal(dir), super::literal(&ext.to_string_lossy())));
        } else {
            mine.insert(super::literal(&path));
        }
    }
    let more = mine.len() > before;
    if more {
        s.write(EXTRA, &all)?;
    }
    Ok(more)
}

/// The history for the window with the other devices' versions in it, each with its device. A version that is in both is
/// there once: this device's, with the date and the device it was played in.
pub fn whole(s: &Store, key: &str, mut h: Value) -> Value {
    let Ok(c) = s.config() else { return h };
    let own = PathBuf::from(c.folder);
    let all = others::stores(&own);
    if all.is_empty() {
        return h;
    }
    let me = others::id(&own);
    let r = record(&own, key);
    let as_list = |v: &Value| match v {
        Value::Array(a) => a.clone(),
        Value::Null => vec![],
        one => vec![one.clone()],
    };
    let mut versions = as_list(&h["Versions"]);
    let mut branches = as_list(&h["Branches"]);
    let mine: BTreeSet<String> = versions.iter().filter_map(|v| v["Id"].as_str().map(String::from)).collect();
    let mut known: BTreeMap<(String, String), usize> = BTreeMap::new();
    for (i, v) in versions.iter_mut().enumerate() {
        let from = v["Id"].as_str().and_then(|id| r.same.get(id)).cloned();
        v["Device"] = json!(from.as_ref().map_or(&me, |f| &f.0));
        if let Some(f) = from {
            known.insert(f, i);
        }
    }
    for o in all {
        let (Some(list), t) = (others::versions(&o.path, key), timeline(&o.path, key)) else { continue };
        let there = record(&o.path, key);
        for b in t.iter().flat_map(|t| &t.branches).filter(|b| b.id != "main") {
            branches.push(json!({ "Id": format!("{}|{}", o.id, b.id), "Name": format!("{} ({})", b.name, o.id), "From": b.from.as_ref().map(|f| format!("{}|{f}", o.id)) }));
        }
        for v in list {
            if let Some(i) = known.get(&(o.id.clone(), v.id.clone())) {
                versions[*i]["When"] = json!(v.when);
                continue;
            }
            if there.same.get(&v.id).is_some_and(|(d, id)| *d == me && mine.contains(id)) {
                continue;
            }
            let m = t.as_ref().and_then(|t| t.versions.get(&v.id)).cloned().unwrap_or_default();
            let branch = if m.branch.is_empty() || m.branch == "main" { "main".into() } else { format!("{}|{}", o.id, m.branch) };
            versions.push(json!({ "Id": format!("{}|{}", o.id, v.id), "When": v.when, "Bytes": v.bytes, "Locked": v.locked, "Parent": m.parent.map(|p| format!("{}|{p}", o.id)), "Branch": branch,
                "Name": m.name, "Tags": m.tags, "Note": m.note, "Protected": m.protected, "Device": o.id, "Store": o.path, "Version": v.id }));
        }
    }
    versions.sort_by_key(|v| std::cmp::Reverse(super::when(v["When"].as_str().unwrap_or_default())));
    h["Versions"] = json!(versions);
    h["Branches"] = json!(branches);
    h
}
