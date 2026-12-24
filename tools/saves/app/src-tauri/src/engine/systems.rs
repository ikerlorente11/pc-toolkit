//! What there is on this system (Linux; first of all, a Steam Deck with EmuDeck): stores of games, with their folders for
//! Ludusavi, which already knows where each PC game saves (inside Proton's too), and emulators, of which it knows
//! nothing: here each game's saves are taken as a game of their own.
//!
//! Everything hangs from the user's folder, so that the tests can bring a made-up one. Folders with a link in their path
//! (EmuDeck puts many) are followed to the real one: the same saves never show up twice.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use super::store::{Game, Store, System};
use super::Names;
use crate::covers::{normal, parse_shortcuts};

pub struct Systems {
    pub home: PathBuf,
}

pub struct Launcher {
    pub system: System,
    /// as Ludusavi calls the store, and where
    pub roots: Vec<(&'static str, String)>,
    /// installed games: title and Steam's id
    pub titles: Vec<(String, u64)>,
}

pub struct Emulator {
    pub system: System,
    pub games: Vec<Save>,
}

#[derive(Default, Debug)]
pub struct Save {
    pub id: String,
    /// `<emulator> - <id>`: the game, for the history
    pub key: String,
    pub name: String,
    pub files: Vec<PathBuf>,
}

#[derive(Default)]
pub struct Found {
    pub stores: Vec<Launcher>,
    pub emulators: Vec<Emulator>,
}

impl Found {
    /// The store of a PC game, by where its saves are or because it is installed. "pc": not known.
    pub fn store_of(&self, title: &str, files: &[&str]) -> String {
        let has = |t: &str| files.iter().any(|f| f.replace('\\', "/").contains(t));
        if has("/heroic/") || has("/Games/Heroic/") {
            return "heroic".into();
        }
        // (a folder named as a Steam account)
        let account = |f: &&str| f.split(['/', '\\']).any(|p| p.len() == 17 && p.starts_with("7656119") && p.bytes().all(|b| b.is_ascii_digit()));
        if has("/steamapps/") || has("/Steam/userdata/") || files.iter().any(account) {
            return "steam".into();
        }
        let n = normal(title);
        self.stores.iter().find(|s| s.titles.iter().any(|(t, _)| normal(t) == n)).map(|s| s.system.id.clone()).unwrap_or_else(|| "pc".into())
    }
}

// ---- folders ----

fn dirs(path: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(path).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    v.sort();
    v
}

fn plain_files(path: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(path).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file()).collect();
    v.sort();
    v
}

/// Every file inside (not through links: they could go round in circles).
fn all_files(path: &Path) -> Vec<PathBuf> {
    let mut out = plain_files(path);
    for d in dirs(path) {
        if !d.is_symlink() {
            out.extend(all_files(&d));
        }
    }
    out
}

fn has_files(path: &Path) -> bool {
    !plain_files(path).is_empty() || dirs(path).iter().any(|d| !d.is_symlink() && has_files(d))
}

fn name_of(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

fn real(path: PathBuf) -> PathBuf {
    let r = fs::canonicalize(&path).unwrap_or(path);
    PathBuf::from(r.to_string_lossy().trim_start_matches(r"\\?\"))
}

fn text(path: &Path) -> String {
    fs::read(path).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
}

/// A value of an .ini (`section`: only inside it). Without its quotes.
fn ini(content: &str, section: &str, name: &str) -> Option<String> {
    let mut here = section.is_empty();
    for line in content.lines().map(str::trim) {
        if let Some(s) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            here = section.is_empty() || s.eq_ignore_ascii_case(section);
        } else if here {
            if let Some((k, v)) = line.split_once('=') {
                if k.trim().eq_ignore_ascii_case(name) {
                    return Some(v.trim().trim_matches('"').to_string()).filter(|v| !v.is_empty());
                }
            }
        }
    }
    None
}

/// Between two texts.
fn between<'a>(s: &'a str, from: &str, to: &str) -> Option<&'a str> {
    let rest = &s[s.find(from)? + from.len()..];
    Some(&rest[..rest.find(to)?])
}

/// A text of a PlayStation PARAM.SFO: the first of those keys it has.
pub fn sfo(b: &[u8], names: &[&str]) -> Option<String> {
    let int = |at: usize| b.get(at..at + 4).map(|v| u32::from_le_bytes([v[0], v[1], v[2], v[3]]) as usize);
    if !b.starts_with(b"\0PSF") {
        return None;
    }
    let (keys, data, n) = (int(8)?, int(12)?, int(16)?);
    let mut found = BTreeMap::new();
    for i in 0..n.min(1000) {
        let e = 20 + i * 16;
        // texts only
        if *b.get(e + 3)? != 2 {
            continue;
        }
        let k = keys + (int(e)? & 0xFFFF);
        let key: Vec<u8> = b.get(k..)?.iter().copied().take_while(|c| *c != 0).collect();
        let (len, at) = (int(e + 4)?, data + int(e + 12)?);
        let value = String::from_utf8_lossy(b.get(at..at.checked_add(len)?)?).trim_end_matches('\0').replace('\n', " ").trim().to_string();
        found.insert(String::from_utf8_lossy(&key).into_owned(), value);
    }
    names.iter().find_map(|k| found.get(*k).filter(|v| !v.is_empty()).cloned())
}

/// Saves of PlayStation in folders, together by game (the first 9 letters are its code).
fn sfo_saves(dir: &Path) -> Vec<Save> {
    let mut by: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
    for d in dirs(dir).into_iter().filter(|d| has_files(d)) {
        by.entry(name_of(&d).chars().take(9).collect()).or_default().push(d);
    }
    by.into_iter()
        .map(|(id, files)| {
            let name = files.iter().flat_map(|d| all_files(d)).filter(|f| name_of(f).eq_ignore_ascii_case("param.sfo")).find_map(|f| sfo(&fs::read(f).ok()?, &["MAINTITLE", "TITLE"]));
            Save { id, name: name.unwrap_or_default(), files, ..Default::default() }
        })
        .collect()
}

/// Memory cards of PS1 and PS2: each one is a file (or folder) with the saves of several games.
fn memory_cards(dir: &Path, ext: &str) -> Vec<Save> {
    plain_files(dir)
        .into_iter()
        .chain(dirs(dir))
        .filter(|f| f.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext)))
        .map(|f| {
            let id = f.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            Save { name: format!("Tarjeta de memoria {id}"), id, files: vec![f], ..Default::default() }
        })
        .collect()
}

/// The files that share their name (whatever comes behind the dot), as a game.
fn by_name(dir: &Path) -> Vec<Save> {
    let mut by: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
    for f in all_files(dir) {
        by.entry(f.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()).or_default().push(f);
    }
    by.into_iter().map(|(id, files)| Save { name: id.clone(), id, files, ..Default::default() }).collect()
}

fn all_together(files: Vec<PathBuf>) -> Vec<Save> {
    vec![Save { id: "todas".into(), name: "Todas las partidas".into(), files: files.into_iter().filter(|f| f.exists()).collect(), ..Default::default() }]
}

// ---- the emulators ----

/// How an emulator keeps its saves.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Pcsx2,
    DuckStation,
    Rpcs3,
    ShadPs4,
    /// yuzu and its family
    Yuzu,
    Ryujinx,
    Dolphin,
    Cemu,
    /// Citra and its family
    Citra,
    Ppsspp,
    Vita3k,
    RetroArch,
    /// a folder of files by game, said in that .ini by that key
    Chosen(&'static str, &'static str),
}

struct Type {
    name: &'static str,
    console: &'static str,
    kind: Kind,
    /// its data folder: `data:x` and `config:x`, in ~/.local/share and ~/.config or in its Flatpak's
    data: &'static str,
    flatpak: &'static str,
    /// what its program's name starts with
    exe: &'static str,
}

const fn t(name: &'static str, console: &'static str, kind: Kind, data: &'static str, flatpak: &'static str, exe: &'static str) -> Type {
    Type { name, console, kind, data, flatpak, exe }
}

const TYPES: &[Type] = &[
    t("PCSX2", "PS2", Kind::Pcsx2, "config:PCSX2", "net.pcsx2.PCSX2", "pcsx2"),
    t("DuckStation", "PS1", Kind::DuckStation, "data:duckstation", "org.duckstation.DuckStation", "duckstation"),
    t("RPCS3", "PS3", Kind::Rpcs3, "config:rpcs3", "net.rpcs3.RPCS3", "rpcs3"),
    t("shadPS4", "PS4", Kind::ShadPs4, "data:shadPS4", "net.shadps4.shadPS4", "shadps4"),
    t("Eden", "Switch", Kind::Yuzu, "data:eden", "dev.eden_emu.eden", "eden"),
    t("Citron", "Switch", Kind::Yuzu, "data:citron", "org.citron_emu.citron", "citron"),
    t("Sudachi", "Switch", Kind::Yuzu, "data:sudachi", "org.sudachi_emu.sudachi", "sudachi"),
    t("Suyu", "Switch", Kind::Yuzu, "data:suyu", "dev.suyu_emu.suyu", "suyu"),
    t("Yuzu", "Switch", Kind::Yuzu, "data:yuzu", "org.yuzu_emu.yuzu", "yuzu"),
    t("Ryujinx", "Switch", Kind::Ryujinx, "config:Ryujinx", "org.ryujinx.Ryujinx", "ryujinx"),
    t("Dolphin", "GameCube y Wii", Kind::Dolphin, "data:dolphin-emu", "org.DolphinEmu.dolphin-emu", "dolphin-emu"),
    t("Cemu", "Wii U", Kind::Cemu, "data:Cemu", "info.cemu.Cemu", "cemu"),
    t("Azahar", "3DS", Kind::Citra, "data:azahar-emu", "org.azahar_emu.Azahar", "azahar"),
    t("Citra", "3DS", Kind::Citra, "data:citra-emu", "org.citra_emu.citra", "citra"),
    t("Lime3DS", "3DS", Kind::Citra, "data:lime3ds-emu", "io.github.lime3ds.Lime3DS", "lime3ds"),
    t("PPSSPP", "PSP", Kind::Ppsspp, "config:ppsspp", "org.ppsspp.PPSSPP", "ppsspp"),
    t("Vita3K", "PS Vita", Kind::Vita3k, "data:Vita3K/Vita3K", "", "vita3k"),
    t("Vita3K", "PS Vita", Kind::Vita3k, "config:Vita3K", "", "vita3k"),
    t("melonDS", "DS", Kind::Chosen("melonDS.ini", "SaveFilePath"), "config:melonDS", "net.kuribo64.melonDS", "melonds"),
    t("ScummVM", "ScummVM", Kind::Chosen("scummvm.ini", "savepath"), "config:scummvm", "org.scummvm.ScummVM", "scummvm"),
    t("PrimeHack", "GameCube y Wii", Kind::Dolphin, "data:dolphin-emu", "io.github.shiiion.primehack", "primehack"),
    t("RetroArch", "Varias consolas", Kind::RetroArch, "config:retroarch", "org.libretro.RetroArch", "retroarch"),
];

/// Where an emulator has its data and its settings (yuzu's and Citra's are in ~/.config, apart).
struct Place {
    data: PathBuf,
    config: PathBuf,
    home: PathBuf,
}

impl Place {
    /// A folder chosen in its settings: `~` and the ones that are inside its data folder.
    fn folder(&self, value: Option<String>, default: &str) -> PathBuf {
        let v = value.unwrap_or_else(|| default.into());
        match v.strip_prefix("~/") {
            Some(rest) => self.home.join(rest),
            None => self.data.join(v),
        }
    }

    fn qt_config(&self) -> String {
        [self.config.join("qt-config.ini"), self.data.join("config/qt-config.ini")].iter().map(|p| text(p)).find(|t| !t.is_empty()).unwrap_or_default()
    }

    fn retroarch_saves(&self) -> PathBuf {
        let v = ini(&text(&self.data.join("retroarch.cfg")), "", "savefile_directory").filter(|v| v != "default").map(|v| v.trim_start_matches(":/").to_string());
        self.folder(v, "saves")
    }

    /// Its saves, and the folders where those of new games show up.
    fn saves(&self, kind: Kind) -> (Vec<Save>, Vec<PathBuf>) {
        let d = &self.data;
        match kind {
            Kind::Pcsx2 => {
                let dir = self.folder(ini(&text(&d.join("inis/PCSX2.ini")), "Folders", "MemoryCards"), "memcards");
                (memory_cards(&dir, "ps2"), vec![dir])
            }
            Kind::DuckStation => {
                let dir = self.folder(ini(&text(&d.join("settings.ini")), "MemoryCards", "Directory"), "memcards");
                (memory_cards(&dir, "mcd"), vec![dir])
            }
            Kind::Rpcs3 => {
                // (EmuDeck moves it to its own folder)
                let vfs = text(&d.join("vfs.yml"));
                let moved = vfs.lines().find_map(|l| l.trim().strip_prefix("/dev_hdd0/:")).map(|v| v.trim().trim_matches('"').replace("$(EmulatorDir)", ""));
                let hdd = self.folder(moved.filter(|v| !v.is_empty()), "dev_hdd0");
                let users: Vec<PathBuf> = dirs(&hdd.join("home")).into_iter().map(|u| u.join("savedata")).collect();
                (users.iter().flat_map(|u| sfo_saves(u)).collect(), users)
            }
            Kind::ShadPs4 => {
                // before, savedata/<user>; now, home/<user>/savedata
                let mut users: Vec<PathBuf> = dirs(&d.join("home")).into_iter().map(|u| u.join("savedata")).collect();
                users.extend(dirs(&d.join("savedata")));
                let mut saves: Vec<Save> = users.iter().flat_map(|u| sfo_saves(u)).collect();
                // The good name is in the installed game; the save's is usually «Saved data»
                let config = text(&d.join("config.json")) + &text(&d.join("config.toml"));
                for part in config.split('"').filter(|p| p.starts_with('/')) {
                    for g in dirs(Path::new(part)) {
                        let Ok(b) = fs::read(g.join("sce_sys/param.sfo")) else { continue };
                        if let (Some(id), Some(title)) = (sfo(&b, &["TITLE_ID"]), sfo(&b, &["TITLE"])) {
                            saves.iter_mut().filter(|s| s.id == id).for_each(|s| s.name = title.clone());
                        }
                    }
                }
                users.push(d.join("savedata"));
                (saves, users)
            }
            Kind::Yuzu => self.yuzu(),
            Kind::Ryujinx => {
                // The folders are numbered and the index is in system/save: they go together
                let user = d.join("bis/user/save");
                let saves = if has_files(&user) { all_together(vec![user.clone(), d.join("bis/user/saveMeta"), d.join("bis/system/save")]) } else { vec![] };
                (saves, vec![user])
            }
            Kind::Dolphin => {
                let (gc, wii) = (d.join("GC"), d.join("Wii/title/00010000"));
                let mut saves = vec![];
                if has_files(&gc) {
                    saves.push(Save { id: "GC".into(), name: "Tarjetas de GameCube".into(), files: vec![gc.clone()], ..Default::default() });
                }
                for g in dirs(&wii).into_iter().filter(|g| has_files(&g.join("data"))) {
                    let id = name_of(&g);
                    let code = u32::from_str_radix(&id, 16).map(|n| n.to_be_bytes().iter().map(|b| *b as char).collect()).unwrap_or_else(|_| id.clone());
                    saves.push(Save { name: format!("Wii {code}"), id, files: vec![g.join("data")], ..Default::default() });
                }
                (saves, vec![gc, wii])
            }
            Kind::Cemu => {
                let mlc = between(&text(&self.config.join("settings.xml")), "<mlc_path>", "</mlc_path>").map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
                let dir = self.folder(mlc, "mlc01").join("usr/save/00050000");
                let saves = dirs(&dir)
                    .into_iter()
                    .filter(|g| has_files(&g.join("user")))
                    .map(|g| {
                        let meta = text(&g.join("meta/meta.xml"));
                        let name = between(&meta, "<longname_en", "</longname_en>").and_then(|t| t.split_once('>')).map(|(_, t)| t.replace("&amp;", "&").replace("&apos;", "'").split_whitespace().collect::<Vec<_>>().join(" "));
                        Save { id: name_of(&g), name: name.unwrap_or_default(), files: vec![g], ..Default::default() }
                    })
                    .collect();
                (saves, vec![dir])
            }
            Kind::Citra => {
                let sd = self.folder(ini(&self.qt_config(), "", "sdmc_directory"), "sdmc").join("Nintendo 3DS");
                let games = dirs(&sd).into_iter().flat_map(|a| dirs(&a)).flat_map(|b| dirs(&b.join("title/00040000"))).filter(|g| has_files(&g.join("data")));
                (games.map(|g| Save { id: name_of(&g), files: vec![g.join("data")], ..Default::default() }).collect(), vec![sd])
            }
            Kind::Ppsspp => {
                let dir = d.join("PSP/SAVEDATA");
                (sfo_saves(&dir), vec![dir])
            }
            Kind::Vita3k => {
                let config = text(&self.config.join("config.yml"));
                let moved = config.lines().find_map(|l| l.strip_prefix("pref-path:")).map(|v| v.trim().trim_matches(['"', '\'']).to_string());
                let users: Vec<PathBuf> = dirs(&self.folder(moved.filter(|v| !v.is_empty()), "").join("ux0/user")).into_iter().map(|u| u.join("savedata")).collect();
                (users.iter().flat_map(|u| sfo_saves(u)).collect(), users)
            }
            Kind::RetroArch => {
                let dir = self.retroarch_saves();
                (by_name(&dir), vec![dir])
            }
            // only with a folder of their own: by default they are among the games
            Kind::Chosen(file, key) => match ini(&text(&self.config.join(file)), "", key) {
                Some(dir) => {
                    let dir = self.folder(Some(dir), "");
                    (by_name(&dir), vec![dir])
                }
                None => (vec![], vec![]),
            },
        }
    }

    fn yuzu(&self) -> (Vec<Save>, Vec<PathBuf>) {
        let config = self.qt_config();
        let nand = self.folder(ini(&config, "", "nand_directory"), "nand");
        let user = nand.join("user/save");
        // user/save/0000000000000000/<profile>/<the game's id>
        let mut by: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
        for g in dirs(&user.join("0000000000000000")).iter().flat_map(|p| dirs(p)).filter(|g| has_files(g)) {
            by.entry(name_of(&g).to_uppercase()).or_default().push(g);
        }
        // The name is in its logs ("Booting game: <id> | <name>") or in the game's file: "Name [<id>].nsp"
        let mut names: Names = BTreeMap::new();
        for part in config.lines().filter(|l| l.starts_with("Paths\\gamedirs\\")).filter_map(|l| l.split_once("\\path=")).map(|(_, p)| p.trim_matches('"')).filter(|p| p.starts_with('/')) {
            for rom in plain_files(Path::new(part)).into_iter().chain(dirs(Path::new(part))) {
                let file = name_of(&rom);
                for (at, _) in file.match_indices('[') {
                    if let Some(id) = file.get(at + 1..at + 17).filter(|id| id.bytes().all(|b| b.is_ascii_hexdigit()) && file[at + 17..].starts_with(']')) {
                        names.entry(id.to_uppercase()).or_insert_with(|| file[..at].trim().into());
                    }
                }
            }
        }
        for log in plain_files(&self.data.join("log")) {
            for line in text(&log).lines().take(3000) {
                let Some((id, rest)) = line.split_once("Booting game: ").and_then(|(_, r)| r.split_once(" | ")) else { continue };
                let name = rest.split(" | ").next().unwrap_or_default().trim_end_matches(" (64-bit)").trim_end_matches(" (32-bit)").trim();
                if !name.is_empty() {
                    names.insert(id.into(), name.into());
                }
                break;
            }
        }
        let mut saves: Vec<Save> = by.into_iter().map(|(id, files)| Save { name: names.get(&id).cloned().unwrap_or_default(), id, files, ..Default::default() }).collect();
        // The profiles: without them, the emulator does not know whose each save is
        let profiles = nand.join("system/save/8000000000000010");
        if profiles.is_dir() {
            saves.push(Save { id: "perfiles".into(), name: "Perfiles de usuario".into(), files: vec![profiles], ..Default::default() });
        }
        (saves, vec![user])
    }
}

// ---- everything ----

/// What goes with a program running: its name, and Steam's id if Steam launched it.
#[cfg(target_os = "linux")]
fn running() -> (HashSet<String>, HashSet<u64>) {
    let (mut names, mut apps) = (HashSet::new(), HashSet::new());
    for p in fs::read_dir("/proc").into_iter().flatten().flatten().filter(|p| p.file_name().to_string_lossy().bytes().all(|b| b.is_ascii_digit())) {
        let args: Vec<String> = text(&p.path().join("cmdline")).split('\0').map(String::from).collect();
        if let Some(name) = args.first().filter(|a| !a.is_empty()) {
            names.insert(name.rsplit('/').next().unwrap_or(name).to_lowercase());
        }
        // Steam launches everything through «reaper SteamLaunch AppId=…», which lives as long as the game
        if args.iter().any(|a| a == "SteamLaunch") {
            apps.extend(args.iter().filter_map(|a| a.strip_prefix("AppId=")?.parse::<u64>().ok()));
        }
    }
    (names, apps)
}

#[cfg(not(target_os = "linux"))]
fn running() -> (HashSet<String>, HashSet<u64>) {
    Default::default()
}

/// Whether Steam has a game open now.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn steam_playing() -> bool {
    !running().1.is_empty()
}

impl Systems {
    /// Steam's folder: the system's, or its Flatpak's.
    pub fn steam(home: &Path) -> Option<PathBuf> {
        [".local/share/Steam", ".steam/steam", ".var/app/com.valvesoftware.Steam/.local/share/Steam", ".var/app/com.valvesoftware.Steam/data/Steam"].iter().map(|p| home.join(p)).find(|p| p.join("steamapps").is_dir()).map(real)
    }

    fn stores(&self) -> Vec<Launcher> {
        let mut out = vec![];
        let store = |id: &str, name: &str, detail: String| System { id: id.into(), name: name.into(), kind: "store".into(), detail, ..Default::default() };
        if let Some(steam) = Self::steam(&self.home) {
            let mut libs = vec![steam.clone()];
            for line in text(&steam.join("steamapps/libraryfolders.vdf")).lines() {
                let parts: Vec<&str> = line.split('"').collect();
                if parts.len() >= 4 && parts[1] == "path" {
                    let lib = real(PathBuf::from(parts[3].replace("\\\\", "\\")));
                    // (the microSD's, if it is in)
                    if lib.is_dir() && !libs.contains(&lib) {
                        libs.push(lib);
                    }
                }
            }
            let mut titles = vec![];
            for f in libs.iter().flat_map(|l| plain_files(&l.join("steamapps"))) {
                let id = name_of(&f).strip_prefix("appmanifest_").and_then(|n| n.strip_suffix(".acf")).and_then(|n| n.parse().ok());
                let name = text(&f).lines().find_map(|l| l.trim().strip_prefix("\"name\"").map(|v| v.trim().trim_matches('"').to_string()));
                if let (Some(id), Some(name)) = (id, name) {
                    titles.push((name, id));
                }
            }
            let detail = libs.iter().map(|l| l.display().to_string()).collect::<Vec<_>>();
            out.push(Launcher { system: store("steam", "Steam", detail.join("  ·  ")), roots: detail.into_iter().map(|l| ("steam", l)).collect(), titles });
        }
        for (id, name, places) in [
            ("heroic", "Heroic (Epic, GOG y Amazon)", [".config/heroic", ".var/app/com.heroicgameslauncher.hgl/config/heroic"]),
            ("lutris", "Lutris", [".local/share/lutris", ".var/app/net.lutris.Lutris/data/lutris"]),
            ("legendary", "Legendary", [".config/legendary", ".config/legendary"]),
        ] {
            let mut found: Vec<String> = places.iter().map(|p| self.home.join(p)).filter(|p| p.is_dir()).map(|p| real(p).display().to_string()).collect();
            found.dedup();
            if !found.is_empty() {
                out.push(Launcher { system: store(id, name, found.join("  ·  ")), roots: found.into_iter().map(|p| (id, p)).collect(), titles: vec![] });
            }
        }
        out
    }

    /// Where that emulator has its data: in the user's folder, in its Flatpak's, or in a folder chosen by hand.
    fn places(&self, t: &Type, extra: &[String]) -> Vec<Place> {
        let (kind, dir) = t.data.split_once(':').unwrap();
        let place = |data: &Path, config: &Path| Place { data: if kind == "data" { data.join(dir) } else { config.join(dir) }, config: config.join(dir), home: self.home.clone() };
        let mut out = vec![place(&self.home.join(".local/share"), &self.home.join(".config"))];
        if !t.flatpak.is_empty() {
            let app = self.home.join(".var/app").join(t.flatpak);
            out.push(place(&app.join("data"), &app.join("config")));
            // (DuckStation's has it in config)
            out.push(Place { data: app.join("config").join(dir), config: app.join("config").join(dir), home: self.home.clone() });
        }
        // A folder by hand: the one that has the emulator's (or that very one)
        for e in extra.iter().map(PathBuf::from) {
            for d in dirs(&e).into_iter().chain([e.clone()]) {
                if name_of(&d).eq_ignore_ascii_case(name_of(Path::new(dir)).as_str()) || name_of(&d).eq_ignore_ascii_case(t.name) {
                    let data = if d.join("user").is_dir() { d.join("user") } else { d };
                    out.push(Place { config: data.join("config"), data, home: self.home.clone() });
                }
            }
        }
        for p in &mut out {
            // (EmuDeck leaves some with only their settings, which say where the rest is)
            if !p.data.is_dir() {
                p.data = p.config.clone();
            }
        }
        out.retain(|p| p.data.is_dir());
        out
    }

    fn emulators(&self, store: &Store, extra: &[String]) -> Vec<Emulator> {
        // the names already known (the log that said them may have been deleted), and each installation's
        let mut names: Names = store.read("names.json").ok().flatten().unwrap_or_default();
        let mut ids: Names = store.read("emulators.json").ok().flatten().unwrap_or_default();
        let before = (names.clone(), ids.clone());
        let mut out: Vec<Emulator> = vec![];
        let mut seen: HashSet<PathBuf> = HashSet::new();
        for t in TYPES {
            for place in self.places(t, extra) {
                let place = Place { data: real(place.data), ..place };
                let id = format!("{}|{}", t.name, place.data.display()).to_lowercase();
                if out.iter().any(|e| e.system.id == id) {
                    continue;
                }
                let (mut games, watch) = place.saves(t.kind);
                // through links, two of them may have the same saves: the first one's
                for g in &mut games {
                    g.files = std::mem::take(&mut g.files).into_iter().map(real).filter(|f| seen.insert(f.clone())).collect();
                }
                games.retain(|g| !g.files.is_empty());
                if games.is_empty() && watch.iter().all(|w| !w.is_dir()) {
                    continue;
                }
                // Its name goes in its games' keys: the one it had (if it changed, the history would be lost) and, if
                // another one has it, with its folder behind
                if !ids.contains_key(&id) {
                    let folder = if place.data.to_string_lossy().contains("/.var/app/") { "Flatpak".into() } else { name_of(place.data.parent().unwrap_or(&place.data)) };
                    let free = std::iter::once(t.name.to_string()).chain([format!("{} ({folder})", t.name)]).chain((2..).map(|i| format!("{} ({folder} {i})", t.name))).find(|n| !ids.values().any(|v| v == n)).unwrap();
                    ids.insert(id.clone(), free);
                }
                let name = ids[&id].clone();
                for g in &mut games {
                    g.key = format!("{name} - {}", g.id);
                    if !g.name.is_empty() {
                        names.insert(g.key.clone(), g.name.clone());
                    } else {
                        g.name = names.get(&g.key).cloned().unwrap_or_else(|| g.id.clone());
                    }
                }
                let system = System {
                    id,
                    name,
                    kind: "emulator".into(),
                    console: Some(t.console.into()),
                    detail: place.data.display().to_string(),
                    exes: vec![t.exe.into()],
                    watch: watch.into_iter().filter(|w| w.is_dir()).map(|w| real(w).display().to_string()).collect(),
                };
                out.push(Emulator { system, games });
            }
        }
        if names != before.0 {
            let _ = store.write("names.json", &names);
        }
        if ids != before.1 {
            let _ = store.write("emulators.json", &ids);
        }
        out
    }

    pub fn find(&self, store: &Store, extra: &[String]) -> Found {
        Found { stores: self.stores(), emulators: self.emulators(store, extra) }
    }

    /// The `drive_c` Proton gives a game: the one its saves are in, or the one of its Steam id.
    pub fn prefix(&self, key: &str, live: &[String]) -> Option<PathBuf> {
        let of = |f: &String| f.find("/pfx/drive_c/").map(|i| PathBuf::from(&f[..i + "/pfx/drive_c".len()]));
        live.iter().find_map(of).or_else(|| {
            let steam = self.stores().into_iter().find(|s| s.system.id == "steam")?;
            let n = normal(key);
            let id = steam.titles.iter().find(|(t, _)| normal(t) == n)?.1;
            steam.roots.iter().map(|(_, l)| Path::new(l).join(format!("steamapps/compatdata/{id}/pfx/drive_c"))).find(|p| p.is_dir())
        })
    }

    /// If the game is open, its name: with it open, going back is no use (it would save over it again).
    pub fn open(&self, game: &Game, systems: &[System]) -> Option<String> {
        let (names, apps) = running();
        if let Some(s) = systems.iter().find(|s| s.id == game.system) {
            if s.exes.iter().any(|e| names.iter().any(|n| n.starts_with(e.as_str()))) {
                return Some(s.name.clone());
            }
        }
        if apps.is_empty() {
            return None;
        }
        let steam = Self::steam(&self.home)?;
        let mut titles: Vec<(String, u64)> = self.stores().into_iter().flat_map(|s| s.titles).collect();
        // other programs added to Steam
        for user in dirs(&steam.join("userdata")) {
            titles.extend(fs::read(user.join("config/shortcuts.vdf")).map(|b| parse_shortcuts(&b)).unwrap_or_default().into_iter().map(|(id, n)| (n, id as u64)));
        }
        let (key, name) = (normal(&game.key), normal(&game.name));
        titles.into_iter().find(|(t, id)| apps.contains(id) && [&key, &name].contains(&&normal(t))).map(|(t, _)| t)
    }
}
