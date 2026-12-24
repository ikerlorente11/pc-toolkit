//! What is chosen (config.json) and what is found (state.json, history/), in the app's data folder: the same files as
//! engine/common.ps1, which the window reads.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{de::DeserializeOwned, Deserialize, Deserializer, Serialize};
use serde_json::Value;

/// A `null` is the type's empty value.
pub fn nil<'de, D: Deserializer<'de>, T: DeserializeOwned + Default>(d: D) -> Result<T, D::Error> {
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Custom {
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct Config {
    #[serde(deserialize_with = "nil")]
    pub folder: String,
    /// versions of each game
    #[serde(deserialize_with = "nil")]
    pub versions: u32,
    /// minutes between two versions of a game
    #[serde(deserialize_with = "nil")]
    pub interval: u32,
    /// systems turned off (id)
    #[serde(deserialize_with = "nil")]
    pub off: Vec<String>,
    /// games not copied (key)
    #[serde(deserialize_with = "nil")]
    pub ignored: Vec<String>,
    /// more folders to look for emulators
    #[serde(deserialize_with = "nil")]
    pub emu_folders: Vec<String>,
    /// names given by hand: key -> name
    #[serde(deserialize_with = "nil")]
    pub names: BTreeMap<String, String>,
    /// folders of saves added by hand
    #[serde(deserialize_with = "nil")]
    pub custom: Vec<Custom>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct System {
    pub id: String,
    pub name: String,
    /// store | emulator
    pub kind: String,
    pub console: Option<String>,
    #[serde(deserialize_with = "nil")]
    pub detail: String,
    /// its programs, to know whether it is open
    #[serde(deserialize_with = "nil")]
    pub exes: Vec<String>,
    /// where the saves of new games show up
    #[serde(deserialize_with = "nil")]
    pub watch: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct Game {
    pub key: String,
    pub name: String,
    pub system: String,
    pub label: String,
    pub platform: String,
    /// game | system
    pub kind: String,
    pub history: String,
    #[serde(deserialize_with = "nil")]
    pub dirs: Vec<String>,
    #[serde(deserialize_with = "nil")]
    pub count: usize,
    pub last: Option<String>,
    #[serde(deserialize_with = "nil")]
    pub bytes: u64,
    pub path: Option<String>,
    #[serde(deserialize_with = "nil")]
    pub branches: usize,
    #[serde(deserialize_with = "nil")]
    pub moved: bool,
    #[serde(deserialize_with = "nil")]
    pub tags: Vec<String>,
    /// its saves are in a folder synced with another device: what changes here changes there
    #[serde(deserialize_with = "nil")]
    pub synced: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct State {
    pub last_scan: Option<String>,
    #[serde(deserialize_with = "nil")]
    pub systems: Vec<System>,
    #[serde(deserialize_with = "nil")]
    pub games: Vec<Game>,
}

pub struct Store {
    pub data: PathBuf,
    pub home: PathBuf,
}

/// Written whole or not at all: to a new file first.
pub fn write(path: &Path, text: &str) -> Result<(), String> {
    let run = || -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let mut tmp = path.as_os_str().to_owned();
        tmp.push(format!(".{}.tmp", std::process::id()));
        fs::write(&tmp, text)?;
        // (on Windows, someone reading it at that instant makes it fail)
        let mut tries = 0;
        while let Err(e) = fs::rename(&tmp, path) {
            tries += 1;
            if tries > 20 || !cfg!(windows) {
                return Err(e);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        Ok(())
    };
    run().map_err(|e| format!("No se ha podido escribir {}: {e}", path.display()))
}

impl Store {
    /// None: it is not there. Broken (a cut, a full disk): the error, rather than losing what it had.
    pub fn read<T: DeserializeOwned>(&self, name: &str) -> Result<Option<T>, String> {
        read(&self.data.join(name))
    }

    pub fn write<T: Serialize>(&self, name: &str, value: &T) -> Result<(), String> {
        write(&self.data.join(name), &serde_json::to_string(value).map_err(|e| e.to_string())?)
    }

    pub fn config(&self) -> Result<Config, String> {
        let mut c: Config = self.read("config.json")?.unwrap_or_default();
        if c.folder.is_empty() {
            c.folder = self.home.join("Partidas guardadas").display().to_string();
        }
        if c.versions == 0 {
            c.versions = 50;
        }
        if c.interval == 0 {
            c.interval = 30;
        }
        Ok(c)
    }

    pub fn change_config(&self, change: impl FnOnce(&mut Config)) -> Result<(), String> {
        let mut c = self.config()?;
        change(&mut c);
        self.write("config.json", &c)
    }

    pub fn state(&self) -> State {
        // (what is found is looked for again: a broken one is worth nothing)
        self.read("state.json").ok().flatten().unwrap_or_default()
    }

    pub fn log(&self, text: &str) {
        use std::io::Write;
        let path = self.data.join("Saves.log");
        if fs::metadata(&path).is_ok_and(|m| m.len() > 200 << 10) {
            let _ = fs::remove_file(&path);
        }
        if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(f, "{}  {text}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"));
        }
    }

    pub fn error(&self, text: &str) {
        let path = self.data.join("error.txt");
        if text.is_empty() {
            let _ = fs::remove_file(path);
        } else {
            let _ = fs::write(path, text);
            self.log(&format!("ERROR: {text}"));
        }
    }

    pub fn busy(&self, text: Option<&str>) {
        match text {
            Some(text) => {
                let _ = self.write("busy.json", &serde_json::json!({ "Pid": std::process::id(), "Text": text }));
            }
            None => {
                let _ = fs::remove_file(self.data.join("busy.json"));
            }
        }
    }
}

pub fn read<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, String> {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("No se puede leer {}: {e}", path.display())),
    };
    serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}'))
        .and_then(serde_json::from_value)
        .map(Some)
        .map_err(|e| format!("{} está dañado: {e}", path.display()))
}

/// Names the game's files, in the data folder and beside its copies.
pub fn history_name(key: &str) -> String {
    use sha1::{Digest, Sha1};
    let hash = Sha1::digest(key.as_bytes());
    hash.iter().take(10).map(|b| format!("{b:02x}")).collect::<String>() + ".json"
}
