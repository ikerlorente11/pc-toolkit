//! What the app remembers (`archivador.json` in its config folder): the account (never its password: the app
//! password is in the credential store), the synced folders and the settings.

use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Account {
    /// the public address, as https://elarchivador.pistation.dev
    pub url: String,
    pub user: String,
    /// as the cloud calls the user
    pub name: String,
    /// the address at home (http://192.168.1.202:8040), used instead when it answers: about twice as fast
    pub lan_url: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// changes go both ways
    #[default]
    Both,
    /// this PC's changes go up; the cloud's are not brought down
    Up,
    /// the cloud's changes come down; this PC's are not sent up
    Down,
}

/// A folder of this PC kept the same as one of the cloud.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Pair {
    pub id: u64,
    pub local: String,
    pub space: String,
    pub space_name: String,
    /// the folder inside its space, from "/"
    pub remote: String,
    pub mode: Mode,
    /// patterns of names (`*.bak`) or paths (`build/*`) left out, besides the usual ones
    pub excludes: Vec<String>,
    pub paused: bool,
    pub created: i64,
}

impl Default for Pair {
    fn default() -> Self {
        Pair { id: 0, local: String::new(), space: String::new(), space_name: String::new(), remote: "/".into(), mode: Mode::Both, excludes: vec![], paused: false, created: 0 }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// transfers at the same time
    pub parallel: usize,
    /// KB/s; 0 is no limit
    pub limit_up: u64,
    pub limit_down: u64,
    /// Windows notifications (transfers done, conflicts, deletions to confirm)
    pub notify: bool,
    /// «El Archivador» in Explorer's «Send to» menu
    pub send_to: bool,
    /// the app's own «start with Windows» set on the first run
    pub autostart_set: bool,
    /// where downloads go when not asked
    pub download_dir: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { parallel: 3, limit_up: 0, limit_down: 0, notify: true, send_to: true, autostart_set: false, download_dir: None }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Config {
    pub account: Option<Account>,
    pub pairs: Vec<Pair>,
    pub settings: Settings,
    pub next_id: u64,
}

pub struct Store {
    path: PathBuf,
    pub config: Mutex<Config>,
}

impl Store {
    pub fn load(path: PathBuf) -> Self {
        let config = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        Store { path, config: Mutex::new(config) }
    }

    pub fn get(&self) -> Config {
        self.config.lock().unwrap().clone()
    }

    /// Changes it and writes it (to a new file first: a cut never leaves it half written).
    pub fn update<T>(&self, change: impl FnOnce(&mut Config) -> T) -> T {
        let mut config = self.config.lock().unwrap();
        let out = change(&mut config);
        if let Some(dir) = self.path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let tmp = self.path.with_extension("json.tmp");
        if std::fs::write(&tmp, serde_json::to_vec_pretty(&*config).unwrap_or_default()).is_ok() {
            let _ = std::fs::rename(&tmp, &self.path);
        }
        out
    }

    pub fn new_id(&self) -> u64 {
        self.update(|c| {
            c.next_id += 1;
            c.next_id
        })
    }
}
