//! The covers. In order: the one the user chose, the one already found, the one Steam has for a shortcut with that name
//! (Steam ROM Manager puts there the emulators' games), and for PC games, Steam's: from its cache or its web.
//! They are kept in the tool's covers/ folder, by the game's id.

use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use serde_json::Value;
use unicode_normalization::UnicodeNormalization;

use crate::{data, id_of};

/// A title without accents, signs or case, to compare.
pub fn normal(title: &str) -> String {
    title.nfd().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

fn steam() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let p = windows_registry::CURRENT_USER.open("Software\\Valve\\Steam").and_then(|k| k.get_string("SteamPath")).ok()?;
        Some(PathBuf::from(p))
    }
    #[cfg(not(windows))]
    crate::engine::steam()
}

/// Steam's shortcuts to other programs (binary VDF): appid and name.
pub fn parse_shortcuts(b: &[u8]) -> Vec<(u32, String)> {
    let mut out = vec![];
    let mut appid = None;
    let mut i = 0;
    let text = |from: usize| b[from..].iter().position(|&c| c == 0).map(|n| (String::from_utf8_lossy(&b[from..from + n]).to_string(), from + n + 1));
    while i < b.len() {
        let kind = b[i];
        if kind == 8 {
            i += 1;
            continue;
        }
        let Some((key, next)) = text(i + 1) else { break };
        i = next;
        match kind {
            0 => {}
            1 => {
                let Some((value, next)) = text(i) else { break };
                i = next;
                if key.eq_ignore_ascii_case("appname") {
                    if let Some(id) = appid.take() {
                        out.push((id, value));
                    }
                }
            }
            2 => {
                let Some(v) = b.get(i..i + 4) else { break };
                if key.eq_ignore_ascii_case("appid") {
                    appid = Some(u32::from_le_bytes([v[0], v[1], v[2], v[3]]));
                }
                i += 4;
            }
            _ => break,
        }
    }
    out
}

/// name -> cover file, and the names as they are
fn shortcuts() -> Vec<(String, PathBuf)> {
    let Some(users) = steam().and_then(|s| fs::read_dir(s.join("userdata")).ok()) else { return vec![] };
    users
        .flatten()
        .flat_map(|u| {
            let config = u.path().join("config");
            let list = fs::read(config.join("shortcuts.vdf")).map(|b| parse_shortcuts(&b)).unwrap_or_default();
            list.into_iter().map(move |(id, name)| {
                let file = ["png", "jpg", "jpeg", "webp"].iter().map(|e| config.join("grid").join(format!("{id}p.{e}"))).find(|p| p.exists());
                (name, file.unwrap_or_default())
            })
        })
        .collect()
}

/// Titles to suggest when naming a game known only by its code.
#[tauri::command(async)]
pub fn known_titles() -> Vec<String> {
    let mut t: Vec<String> = shortcuts().into_iter().map(|(n, _)| n).collect();
    t.sort();
    t.dedup();
    t
}

/// Steam ids by title, from Ludusavi's list (YAML of 17 MB: read by lines, only what is needed).
pub fn parse_ids(text: &str) -> HashMap<String, u32> {
    let mut ids = HashMap::new();
    let mut title = "";
    let mut in_steam = false;
    for line in text.lines() {
        if !line.starts_with(' ') {
            title = line.trim_end_matches(':');
            in_steam = false;
        } else if line.starts_with("  ") && !line.starts_with("   ") {
            in_steam = line == "  steam:";
        } else if in_steam {
            if let Some(id) = line.trim().strip_prefix("id: ").and_then(|v| v.parse().ok()) {
                ids.insert(normal(title), id);
            }
        }
    }
    ids
}
fn steam_id(title: &str) -> Option<u32> {
    static IDS: OnceLock<HashMap<String, u32>> = OnceLock::new();
    IDS.get_or_init(|| fs::read_to_string(data().join("engine").join("manifest.yaml")).map(|t| parse_ids(&t)).unwrap_or_default()).get(&normal(title)).copied()
}

/// Steam's own copy, for installed games.
fn cached(appid: u32) -> Option<PathBuf> {
    let dir = steam()?.join("appcache").join("librarycache").join(appid.to_string());
    let names = ["library_600x900.jpg", "library_capsule.jpg"];
    let direct = names.iter().map(|n| dir.join(n)).find(|p| p.exists());
    direct.or_else(|| fs::read_dir(&dir).ok()?.flatten().flat_map(|d| names.map(|n| d.path().join(n))).find(|p| p.exists()))
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout(Duration::from_secs(12)).build()
}
fn download(url: &str) -> Option<Vec<u8>> {
    let r = agent().get(url).call().ok()?;
    if !r.content_type().starts_with("image/") {
        return None;
    }
    let mut b = vec![];
    r.into_reader().take(8 << 20).read_to_end(&mut b).ok()?;
    (b.len() > 500).then_some(b)
}
fn from_web(appid: u32) -> Option<Vec<u8>> {
    let cdn = "https://shared.steamstatic.com/store_item_assets/";
    if let Some(b) = download(&format!("{cdn}steam/apps/{appid}/library_600x900.jpg")) {
        return Some(b);
    }
    // The newest games have their images in folders whose name has to be asked for
    let ask = format!(r#"{{"ids":[{{"appid":{appid}}}],"context":{{"country_code":"ES"}},"data_request":{{"include_assets":true}}}}"#);
    let v: Value = agent().get("https://api.steampowered.com/IStoreBrowseService/GetItems/v1").query("input_json", &ask).call().ok()?.into_json().ok()?;
    let a = &v["response"]["store_items"][0]["assets"];
    let path = a["asset_url_format"].as_str()?.replace("${FILENAME}", a["library_capsule"].as_str()?);
    download(&format!("{cdn}{path}"))
}
/// Looks the title up in Steam's shop; only the same title counts.
fn search(title: &str) -> Option<u32> {
    let v: Value = agent().get("https://store.steampowered.com/api/storesearch/").query("term", title).query("l", "english").query("cc", "ES").call().ok()?.into_json().ok()?;
    let want = normal(title);
    v["items"].as_array()?.iter().find(|i| normal(i["name"].as_str().unwrap_or_default()) == want)?["id"].as_u64().map(|id| id as u32)
}

fn existing(id: &str, custom: bool) -> Option<PathBuf> {
    let prefix = if custom { format!("{id}-custom.") } else { format!("{id}.") };
    fs::read_dir(data().join("covers")).ok()?.flatten().map(|f| f.path()).find(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(&prefix)))
}
/// The kind of image, by its first bytes.
pub fn kind(b: &[u8]) -> Option<&'static str> {
    match b {
        [0x89, b'P', b'N', b'G', ..] => Some("png"),
        [0xff, 0xd8, ..] => Some("jpg"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("webp"),
        _ => None,
    }
}
fn keep(name: &str, bytes: &[u8]) -> Option<PathBuf> {
    let path = data().join("covers").join(format!("{name}.{}", kind(bytes)?));
    fs::write(&path, bytes).ok()?;
    Some(path)
}
/// The path with its date, so that the page does not keep an old one.
fn answer(p: PathBuf) -> String {
    let t = fs::metadata(&p).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis()).unwrap_or(0);
    format!("{}?{t}", p.display())
}

/// Not found in this session: not asked again until the app is opened again or the name changes.
static MISSING: Mutex<Vec<String>> = Mutex::new(vec![]);

#[tauri::command(async)]
pub fn cover(file: String, key: String, name: String, pc: bool) -> Result<Option<String>, String> {
    let id = id_of(&file)?;
    if let Some(p) = existing(id, true).or_else(|| existing(id, false)) {
        return Ok(Some(answer(p)));
    }
    let tried = format!("{id}{name}");
    if MISSING.lock().unwrap().contains(&tried) {
        return Ok(None);
    }
    let want = normal(&name);
    let read = |p: &Path| fs::read(p).ok();
    let bytes = shortcuts().iter().find(|(n, f)| normal(n) == want && !f.as_os_str().is_empty()).and_then(|(_, f)| read(f)).or_else(|| {
        if !pc {
            return None;
        }
        let known = steam_id(&key);
        known.and_then(|a| cached(a).and_then(|p| read(&p)).or_else(|| from_web(a))).or_else(|| search(&name).filter(|a| Some(*a) != known).and_then(from_web))
    });
    let found = bytes.and_then(|b| keep(id, &b));
    if found.is_none() {
        MISSING.lock().unwrap().push(tried);
    }
    Ok(found.map(answer))
}

/// The user's own image, or none to go back to the one found.
#[tauri::command(async)]
pub fn set_cover(file: String, path: Option<String>) -> Result<(), String> {
    let id = id_of(&file)?;
    let bytes = match &path {
        Some(p) => {
            let b = fs::read(p).map_err(|e| e.to_string())?;
            kind(&b).ok_or("Esa imagen no vale: tiene que ser PNG, JPG o WebP.")?;
            Some(b)
        }
        None => None,
    };
    while let Some(old) = existing(id, true) {
        fs::remove_file(old).map_err(|e| e.to_string())?;
    }
    if let Some(b) = bytes {
        keep(&format!("{id}-custom"), &b).ok_or("No se ha podido guardar la imagen.")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles() {
        assert_eq!(normal("God of War® III Remastered"), normal("GOD OF WAR III Remastered"));
        assert_eq!(normal("God of War Ragnarök"), "godofwarragnarok");
    }
    #[test]
    fn shortcuts_file() {
        let b = b"\x00shortcuts\x00\x000\x00\x02appid\x00\x01\x02\x00\x00\x01AppName\x00Astro Bot\x00\x01exe\x00x\x00\x00tags\x00\x08\x08\x001\x00\x02appid\x00\x05\x00\x00\x00\x01appname\x00Otro\x00\x08\x08\x08";
        assert_eq!(parse_shortcuts(b), vec![(513, "Astro Bot".into()), (5, "Otro".into())]);
    }
    #[test]
    fn ids() {
        let ids = parse_ids("Balatro:\n  files:\n    x:\n      id: 3\n  steam:\n    id: 2379780\n\"Marvel's Spider-Man 2\":\n  steam:\n    id: 7\n");
        assert_eq!(ids.get("balatro"), Some(&2379780));
        assert_eq!(ids.get("marvelsspiderman2"), Some(&7));
    }
    #[test]
    fn only_its_files() {
        assert!(id_of("0123456789abcdef0123.json").is_ok());
        assert!(id_of("../../secret.json").is_err());
    }
    /// The covers of this PC's games: `cargo test real -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn real() {
        let state = crate::read_json(&data().join("state.json")).unwrap();
        fs::create_dir_all(data().join("covers")).unwrap();
        for g in state["Games"].as_array().unwrap() {
            let t = |k: &str| g[k].as_str().unwrap_or_default().to_string();
            let c = cover(t("History"), t("Key"), t("Name"), !t("System").contains('|')).unwrap();
            println!("{} | {} | {}", t("Platform"), t("Name"), c.map(|p| fs::metadata(p.split('?').next().unwrap()).unwrap().len().to_string()).unwrap_or("-".into()));
        }
    }
}
