//! The journal: for every synced folder, what each file and folder was on both sides the last time they were
//! agreed (SQLite, `sync.db` in the app's data folder). Without it a deletion could not be told from something
//! new on the other side.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;

use rusqlite::{params, Connection};

use super::reconcile::Record;

pub struct Journal(Mutex<Connection>);

impl Journal {
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let db = Connection::open(path)?;
        db.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             CREATE TABLE IF NOT EXISTS entries (
                pair INTEGER NOT NULL,
                path TEXT NOT NULL,
                is_dir INTEGER NOT NULL,
                size INTEGER NOT NULL,
                mtime_ms INTEGER NOT NULL,
                local_id TEXT,
                etag TEXT NOT NULL,
                fileid TEXT NOT NULL,
                sha1 TEXT,
                rmtime INTEGER NOT NULL,
                PRIMARY KEY (pair, path)
             );",
        )?;
        Ok(Journal(Mutex::new(db)))
    }

    #[cfg(test)]
    pub fn memory() -> Self {
        let j = Journal(Mutex::new(Connection::open_in_memory().unwrap()));
        j.0.lock().unwrap()
            .execute_batch("CREATE TABLE entries (pair INTEGER NOT NULL, path TEXT NOT NULL, is_dir INTEGER NOT NULL, size INTEGER NOT NULL, mtime_ms INTEGER NOT NULL, local_id TEXT, etag TEXT NOT NULL, fileid TEXT NOT NULL, sha1 TEXT, rmtime INTEGER NOT NULL, PRIMARY KEY (pair, path));")
            .unwrap();
        j
    }

    pub fn load(&self, pair: u64) -> BTreeMap<String, Record> {
        let db = self.0.lock().unwrap();
        let mut out = BTreeMap::new();
        let Ok(mut stmt) = db.prepare("SELECT path, is_dir, size, mtime_ms, local_id, etag, fileid, sha1, rmtime FROM entries WHERE pair = ?1") else { return out };
        let rows = stmt.query_map(params![pair as i64], |row| {
            Ok((
                row.get::<_, String>(0)?,
                Record {
                    is_dir: row.get::<_, i64>(1)? != 0,
                    size: row.get::<_, i64>(2)? as u64,
                    mtime_ms: row.get(3)?,
                    local_id: row.get(4)?,
                    etag: row.get(5)?,
                    fileid: row.get(6)?,
                    sha1: row.get(7)?,
                    rmtime: row.get(8)?,
                },
            ))
        });
        if let Ok(rows) = rows {
            for (path, rec) in rows.flatten() {
                out.insert(path, rec);
            }
        }
        out
    }

    pub fn put(&self, pair: u64, path: &str, r: &Record) {
        let db = self.0.lock().unwrap();
        let _ = db.execute(
            "INSERT OR REPLACE INTO entries (pair, path, is_dir, size, mtime_ms, local_id, etag, fileid, sha1, rmtime) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![pair as i64, path, r.is_dir as i64, r.size as i64, r.mtime_ms, r.local_id, r.etag, r.fileid, r.sha1, r.rmtime],
        );
    }

    /// A folder's etag (empty: list it again next time).
    pub fn set_etag(&self, pair: u64, path: &str, etag: &str) {
        let db = self.0.lock().unwrap();
        let _ = db.execute("UPDATE entries SET etag = ?3 WHERE pair = ?1 AND path = ?2", params![pair as i64, path, etag]);
    }

    /// The path and everything inside it.
    pub fn forget(&self, pair: u64, path: &str) {
        let db = self.0.lock().unwrap();
        let prefix = format!("{path}/");
        let _ = db.execute(
            "DELETE FROM entries WHERE pair = ?1 AND (path = ?2 OR substr(path, 1, ?3) = ?4)",
            params![pair as i64, path, prefix.chars().count() as i64, prefix],
        );
    }

    /// A rename or move: the path and everything inside it, under the new one.
    pub fn rename(&self, pair: u64, from: &str, to: &str) {
        let mut db = self.0.lock().unwrap();
        let Ok(tx) = db.transaction() else { return };
        let to_prefix = format!("{to}/");
        let from_prefix = format!("{from}/");
        let _ = tx.execute(
            "DELETE FROM entries WHERE pair = ?1 AND (path = ?2 OR substr(path, 1, ?3) = ?4)",
            params![pair as i64, to, to_prefix.chars().count() as i64, to_prefix],
        );
        let _ = tx.execute(
            "UPDATE entries SET path = ?3 || substr(path, ?4) WHERE pair = ?1 AND (path = ?2 OR substr(path, 1, ?5) = ?6)",
            params![pair as i64, from, to, from.chars().count() as i64 + 1, from_prefix.chars().count() as i64, from_prefix],
        );
        let _ = tx.commit();
    }

    pub fn clear(&self, pair: u64) {
        let db = self.0.lock().unwrap();
        let _ = db.execute("DELETE FROM entries WHERE pair = ?1", params![pair as i64]);
    }

    /// Many writes at once (the end of a round): one transaction.
    pub fn batch(&self, work: impl FnOnce(&Batch)) {
        let mut db = self.0.lock().unwrap();
        let Ok(tx) = db.transaction() else { return };
        work(&Batch(&tx));
        let _ = tx.commit();
    }
}

pub struct Batch<'a>(&'a rusqlite::Transaction<'a>);

impl Batch<'_> {
    pub fn set_etag(&self, pair: u64, path: &str, etag: &str) {
        let _ = self.0.execute("UPDATE entries SET etag = ?3 WHERE pair = ?1 AND path = ?2", params![pair as i64, path, etag]);
    }
    pub fn put(&self, pair: u64, path: &str, r: &Record) {
        let _ = self.0.execute(
            "INSERT OR REPLACE INTO entries (pair, path, is_dir, size, mtime_ms, local_id, etag, fileid, sha1, rmtime) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![pair as i64, path, r.is_dir as i64, r.size as i64, r.mtime_ms, r.local_id, r.etag, r.fileid, r.sha1, r.rmtime],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(etag: &str) -> Record {
        Record { etag: etag.into(), fileid: "f".into(), ..Default::default() }
    }

    #[test]
    fn renames_and_forgets_whole_folders() {
        let j = Journal::memory();
        for p in ["a", "a/x", "a/y/z", "ab", "b"] {
            j.put(1, p, &rec(p));
        }
        j.put(2, "a/x", &rec("otro"));
        j.rename(1, "a", "c/a");
        let keys: Vec<String> = j.load(1).into_keys().collect();
        assert_eq!(keys, vec!["ab", "b", "c/a", "c/a/x", "c/a/y/z"]);
        assert_eq!(j.load(1)["c/a/y/z"].etag, "a/y/z");
        j.forget(1, "c/a");
        let keys: Vec<String> = j.load(1).into_keys().collect();
        assert_eq!(keys, vec!["ab", "b"]);
        // the other pair is untouched
        assert_eq!(j.load(2).len(), 1);
        j.set_etag(1, "b", "nuevo");
        assert_eq!(j.load(1)["b"].etag, "nuevo");
        j.clear(1);
        assert!(j.load(1).is_empty());
    }

    #[test]
    fn non_ascii_prefixes() {
        let j = Journal::memory();
        j.put(1, "Música", &rec("m"));
        j.put(1, "Música/canción.mp3", &rec("c"));
        j.put(1, "Músicas", &rec("s"));
        j.rename(1, "Música", "Audio");
        let keys: Vec<String> = j.load(1).into_keys().collect();
        assert_eq!(keys, vec!["Audio", "Audio/canción.mp3", "Músicas"]);
    }
}
