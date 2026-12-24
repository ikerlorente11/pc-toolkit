//! The timeline of each game: which version each one comes from, its branch, and its name, tags and note. Ludusavi only
//! keeps a list; this goes beside the copies (`<folder>/.partidas/`), so that it travels with them. The same files as
//! engine/timeline.ps1.
//!
//! Ludusavi deletes the oldest ones knowing nothing of branches: the ones needed are locked (`locks`).

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::store::nil;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase", default)]
pub struct Mark {
    pub parent: Option<String>,
    #[serde(deserialize_with = "nil")]
    pub branch: String,
    #[serde(deserialize_with = "nil")]
    pub name: String,
    #[serde(deserialize_with = "nil")]
    pub tags: Vec<String>,
    #[serde(deserialize_with = "nil")]
    pub note: String,
    #[serde(deserialize_with = "nil")]
    pub protected: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase", default)]
pub struct Branch {
    pub id: String,
    pub name: String,
    /// the version it comes from (none: the main one)
    pub from: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Timeline {
    pub key: String,
    /// the version what the game has now comes from: the next copy hangs from it
    #[serde(default)]
    pub at: Option<String>,
    /// the branch being played
    pub active: String,
    pub branches: Vec<Branch>,
    #[serde(default, deserialize_with = "nil")]
    pub versions: BTreeMap<String, Mark>,
    #[serde(skip)]
    pub new: bool,
}

/// A copy, as Ludusavi lists it. Always from the newest to the oldest.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct Copy {
    pub id: String,
    pub when: String,
    pub bytes: u64,
    pub locked: bool,
}

impl Timeline {
    pub fn fresh(key: &str) -> Self {
        Timeline { key: key.into(), at: None, active: "main".into(), branches: vec![Branch { id: "main".into(), name: "Principal".into(), from: None }], versions: BTreeMap::new(), new: true }
    }

    /// The last version of a branch.
    pub fn head<'a>(&self, list: &'a [Copy], branch: &str) -> Option<&'a str> {
        list.iter().find(|v| self.versions.get(&v.id).is_some_and(|m| m.branch == branch)).map(|v| v.id.as_str())
    }

    /// Up to date with the versions there are: the new ones hang from `at`, in the active branch; the ones Ludusavi has
    /// deleted go, and their children pass to their parent.
    pub fn sync(&mut self, list: &[Copy]) {
        for v in list.iter().rev() {
            if self.versions.contains_key(&v.id) {
                continue;
            }
            let mark = Mark { parent: self.at.take(), branch: self.active.clone(), protected: self.new && v.locked, ..Default::default() };
            self.versions.insert(v.id.clone(), mark);
            self.at = Some(v.id.clone());
        }
        let ids: HashSet<&str> = list.iter().map(|v| v.id.as_str()).collect();
        let gone: Vec<String> = self.versions.keys().filter(|k| !ids.contains(k.as_str())).cloned().collect();
        for id in gone {
            let Some(parent) = self.versions.remove(&id).map(|m| m.parent) else { continue };
            let is = |x: &Option<String>| x.as_deref() == Some(id.as_str());
            for m in self.versions.values_mut().filter(|m| is(&m.parent)) {
                m.parent = parent.clone();
            }
            for b in self.branches.iter_mut().filter(|b| is(&b.from)) {
                b.from = parent.clone();
            }
            if is(&self.at) {
                self.at = parent;
            }
        }
        if let (None, Some(first)) = (&self.at, list.first()) {
            self.at = Some(first.id.clone());
            self.active = self.versions[&first.id].branch.clone();
        }
    }

    /// The versions that cannot be deleted: protected, with a name, tags or a note, the end of every branch, where they
    /// come from and the one the game is at. `hold`: the one being restored.
    pub fn locks(&self, list: &[Copy], hold: Option<&str>) -> HashSet<String> {
        let mut keep: HashSet<String> =
            self.versions.iter().filter(|(_, m)| m.protected || !m.name.is_empty() || !m.note.is_empty() || !m.tags.is_empty()).map(|(id, _)| id.clone()).collect();
        if self.branches.len() > 1 {
            for b in &self.branches {
                keep.extend(self.head(list, &b.id).map(String::from));
                keep.extend(b.from.clone());
            }
        }
        if let (Some(at), Some(first)) = (&self.at, list.first()) {
            if *at != first.id {
                keep.insert(at.clone());
            }
        }
        keep.extend(hold.map(String::from));
        keep
    }

    /// The game is now at a version already restored. If it is not the end of its branch (or a new one is asked for),
    /// what is played from there goes to another branch: what came after is not lost.
    pub fn go(&mut self, list: &[Copy], version: &str, name: &str, fork: bool) {
        let from = self.versions.get(version).map(|m| m.branch.clone()).unwrap_or_else(|| "main".into());
        // the active branch with nothing saved is not needed once left
        if self.head(list, &self.active).is_none() {
            let active = self.active.clone();
            self.branches.retain(|b| b.id != active || b.id == "main");
        }
        if fork || self.head(list, &from) != Some(version) {
            let n = (1..).find(|n| !self.branches.iter().any(|b| b.id == format!("b{n}"))).unwrap();
            let name = if name.is_empty() { format!("Rama {}", n + 1) } else { name.into() };
            self.branches.push(Branch { id: format!("b{n}"), name, from: Some(version.into()) });
            self.active = format!("b{n}");
        } else {
            self.active = from;
        }
        self.at = Some(version.into());
    }

    /// Name, note, tags and protection of a version: only what the request brings.
    pub fn describe(&mut self, version: &str, info: &Value) -> Result<(), String> {
        let m = self.versions.get_mut(version).ok_or("Esa versión ya no existe.")?;
        if let Some(name) = info["Name"].as_str() {
            m.name = name.trim().into();
        }
        if let Some(note) = info["Note"].as_str() {
            m.note = note.trim().into();
        }
        if let Some(tags) = info["Tags"].as_array() {
            m.tags.clear();
            for t in tags.iter().filter_map(|t| t.as_str()).map(str::trim).filter(|t| !t.is_empty()) {
                if !m.tags.iter().any(|x| x == t) {
                    m.tags.push(t.into());
                }
            }
        }
        if let Some(on) = info["Protected"].as_bool() {
            m.protected = on;
        }
        Ok(())
    }
}
