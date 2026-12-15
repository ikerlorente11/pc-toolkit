//! Against a real, throwaway OpenCloud (the same version as the drive) with its demo users: two folders of this
//! PC synced with the same folder of the cloud, as two devices would be.
//!
//!     docker run -d --name arch-oc -m 700m --network host \
//!       -e OC_URL=https://localhost:9300 -e PROXY_HTTP_ADDR=127.0.0.1:9300 -e OC_INSECURE=true \
//!       -e PROXY_ENABLE_BASIC_AUTH=true -e OC_ADD_RUN_SERVICES=auth-app -e PROXY_ENABLE_APP_AUTH=true \
//!       -e IDM_CREATE_DEMO_USERS=true --entrypoint sh opencloudeu/opencloud:9.1.1 \
//!       -c "opencloud init --insecure true --admin-password admin >/dev/null; exec opencloud server"
//!     ARCHIVADOR_TEST_URL=https://localhost:9300 ARCHIVADOR_INSECURE=1 cargo test --lib e2e -- --nocapture
//!
//! (From another machine, `ssh -L 9300:localhost:9300 <host>` first.) Without ARCHIVADOR_TEST_URL it is skipped.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use super::engine::{self, Outcome, Stop};
use crate::config::{Mode, Pair};
use crate::dav::{self, Conn};
use crate::Core;

struct World {
    core: Arc<Core>,
    conn: Conn,
    space: String,
    remote: String,
    dir: PathBuf,
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = self.conn.delete(&self.space, &self.remote);
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn world(tag: &str) -> Option<World> {
    let url = std::env::var("ARCHIVADOR_TEST_URL").ok()?;
    let token = dav::app_password(&url, "alan", "demo", "archivador-e2e").expect("an app password for alan");
    let conn = Conn::new(&url, "alan", &token);
    assert_eq!(conn.me().unwrap().login, "alan");
    let space = conn.spaces().unwrap().into_iter().find(|s| s.kind == "personal").unwrap().id;
    let stamp = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_millis();
    let remote = format!("/Prueba sincronizada {tag} {stamp}");
    conn.mkcol(&space, &remote).unwrap();
    // TUS from 256 KB on, in 100 KB pieces: the big files of the test go through it
    dav::set_limits(256 << 10, 100 << 10);
    let dir = std::env::temp_dir().join(format!("archivador-e2e-{tag}-{stamp}"));
    fs::create_dir_all(dir.join("A")).unwrap();
    fs::create_dir_all(dir.join("B")).unwrap();
    let core = Core::for_test(&url, "alan", &token, &dir);
    crate::transfers::start(core.clone());
    Some(World { core, conn, space, remote, dir })
}

impl World {
    fn pair(&self, id: u64, side: &str, mode: Mode) -> Pair {
        Pair { id, local: self.dir.join(side).display().to_string(), space: self.space.clone(), space_name: "Personal".into(), remote: self.remote.clone(), mode, ..Default::default() }
    }
    fn round(&self, pair: &Pair) -> Outcome {
        self.try_round(pair, false).unwrap_or_else(|e| panic!("round of {}: {e:?}", pair.local))
    }
    fn try_round(&self, pair: &Pair, confirmed: bool) -> Result<Outcome, Stop> {
        let out = engine::round(&self.core, pair, self.core.sync.journal.as_ref().unwrap(), confirmed, &|_, _| {})?;
        println!("{}: ↑{} ↓{} ⇄{} ✕{} conflicts {:?} failures {:?} held {:?}", pair.local, out.uploaded, out.downloaded, out.moved, out.deleted, out.conflicts, out.failures, out.held.as_ref().map(|(a, b)| (a.len(), b.len())));
        Ok(out)
    }
    fn path(&self, side: &str, rel: &str) -> PathBuf {
        self.dir.join(side).join(rel.replace('/', "\\"))
    }
}

/// Writes a file dated ten seconds ago (a file written in the last seconds waits for the next round).
fn write(path: &Path, content: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
    let when = SystemTime::now() - Duration::from_secs(10);
    fs::File::options().write(true).open(path).unwrap().set_times(fs::FileTimes::new().set_modified(when)).unwrap();
}

fn read(path: &Path) -> Vec<u8> {
    fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn big(n: usize, seed: u8) -> Vec<u8> {
    (0..n).map(|i| (i as u8).wrapping_mul(31).wrapping_add(seed)).collect()
}

#[test]
fn two_devices() {
    let Some(w) = world("dos") else {
        eprintln!("ARCHIVADOR_TEST_URL no está: se salta");
        return;
    };
    let a = w.pair(1, "A", Mode::Both);
    let b = w.pair(2, "B", Mode::Both);

    // 1. what A has goes up, and comes down to B (a big file through TUS, names with accents and spaces)
    write(&w.path("A", "a.txt"), b"hola desde A");
    write(&w.path("A", "Música y más/canción.txt"), b"la la la");
    write(&w.path("A", "Música y más/grande.bin"), &big(700_000, 1));
    write(&w.path("A", "Thumbs.db"), b"de Windows");
    let out = w.round(&a);
    assert_eq!(out.uploaded, 3);
    assert!(out.failures.is_empty());
    let out = w.round(&b);
    assert_eq!(out.downloaded, 3);
    assert_eq!(read(&w.path("B", "a.txt")), b"hola desde A");
    assert_eq!(read(&w.path("B", "Música y más/grande.bin")), big(700_000, 1));
    assert!(!w.path("B", "Thumbs.db").exists());
    // the cloud's date travels
    let ma = fs::metadata(w.path("A", "a.txt")).unwrap().modified().unwrap();
    let mb = fs::metadata(w.path("B", "a.txt")).unwrap().modified().unwrap();
    assert!(ma.duration_since(mb).unwrap_or_else(|e| e.duration()) < Duration::from_secs(2));
    // nothing more to do on either side
    assert!(w.round(&a).quiet);
    assert!(w.round(&b).quiet);

    // 2. an edit in B reaches A
    write(&w.path("B", "a.txt"), b"editado en B, mas largo");
    assert_eq!(w.round(&b).uploaded, 1);
    assert_eq!(w.round(&a).downloaded, 1);
    assert_eq!(read(&w.path("A", "a.txt")), b"editado en B, mas largo");

    // 3. a folder renamed in A is renamed in B (nothing transferred)
    fs::rename(w.path("A", "Música y más"), w.path("A", "Audio")).unwrap();
    let out = w.round(&a);
    assert_eq!((out.moved, out.uploaded), (1, 0));
    let out = w.round(&b);
    assert_eq!((out.moved, out.downloaded, out.deleted), (1, 0, 0));
    assert_eq!(read(&w.path("B", "Audio/grande.bin")), big(700_000, 1));
    assert!(!w.path("B", "Música y más").exists());

    // 4. edited on both sides: both kept
    write(&w.path("A", "a.txt"), b"version de A");
    write(&w.path("B", "a.txt"), b"version de B!!");
    assert_eq!(w.round(&a).uploaded, 1);
    let out = w.round(&b);
    assert_eq!(out.conflicts, vec!["a.txt".to_string()]);
    assert_eq!(read(&w.path("B", "a.txt")), b"version de A");
    let copy = fs::read_dir(w.dir.join("B")).unwrap().flatten().find(|e| engine::is_conflict_copy(&e.file_name().to_string_lossy())).expect("the conflict copy");
    assert_eq!(read(&copy.path()), b"version de B!!");
    // the copy goes up too, so it is seen from A
    assert_eq!(w.round(&b).uploaded, 1);
    assert_eq!(w.round(&a).downloaded, 1);

    // 5. a deletion in B is a deletion in A
    fs::remove_file(w.path("B", "Audio/canción.txt")).unwrap();
    assert_eq!(w.round(&b).deleted, 1);
    assert_eq!(w.round(&a).deleted, 1);
    assert!(!w.path("A", "Audio/canción.txt").exists());

    // 6. a big file edited goes up again (TUS replacing the old one)
    write(&w.path("A", "Audio/grande.bin"), &big(650_000, 9));
    assert_eq!(w.round(&a).uploaded, 1);
    assert_eq!(w.round(&b).downloaded, 1);
    assert_eq!(read(&w.path("B", "Audio/grande.bin")), big(650_000, 9));

    // 7. A's folder gone (a disk not plugged in): the round stops and nothing is deleted on the cloud
    fs::rename(w.dir.join("A"), w.dir.join("A-fuera")).unwrap();
    assert!(matches!(w.try_round(&a, false), Err(Stop::NoLocal(_))));
    assert!(w.conn.stat(&w.space, &dav::join(&w.remote, "a.txt")).unwrap().is_some());
    fs::rename(w.dir.join("A-fuera"), w.dir.join("A")).unwrap();

    // 8. many deletions at once wait for the user; «Borrar» lets them go
    for i in 0..12 {
        write(&w.path("A", &format!("lote/{i}.txt")), format!("{i}").as_bytes());
    }
    assert_eq!(w.round(&a).uploaded, 12);
    assert_eq!(w.round(&b).downloaded, 12);
    fs::remove_dir_all(w.path("B", "lote")).unwrap();
    let out = w.round(&b);
    assert_eq!(out.deleted, 0);
    let (_, there) = out.held.expect("held back");
    assert_eq!(there.len(), 12);
    assert!(w.conn.stat(&w.space, &dav::join(&w.remote, "lote/3.txt")).unwrap().is_some());
    let out = w.try_round(&b, true).unwrap();
    assert_eq!(out.deleted, 1); // the folder, in one go
    assert_eq!(w.round(&a).deleted, 1);
    assert!(!w.path("A", "lote").exists());

    // 9. a file renamed in B is moved on the cloud (not uploaded again)
    fs::rename(w.path("B", "Audio/grande.bin"), w.path("B", "grande renombrado.bin")).unwrap();
    let out = w.round(&b);
    assert_eq!((out.moved, out.uploaded), (1, 0));
    let out = w.round(&a);
    assert_eq!((out.moved, out.downloaded), (1, 0));
    assert_eq!(read(&w.path("A", "grande renombrado.bin")), big(650_000, 9));

    // in the end both are the same
    let names = |side: &str| -> Vec<String> {
        let root = w.dir.join(side);
        let mut v: Vec<String> = walkdir::WalkDir::new(&root).min_depth(1).into_iter().flatten().map(|e| e.path().strip_prefix(&root).unwrap().display().to_string()).filter(|p| p != "Thumbs.db").collect();
        v.sort();
        v
    };
    assert_eq!(names("A"), names("B"));
}

#[test]
fn one_way_backup() {
    let Some(w) = world("copia") else { return };
    let up = w.pair(11, "A", Mode::Up);
    let down = w.pair(12, "B", Mode::Down);
    write(&w.path("A", "copia.txt"), b"solo sube");
    assert_eq!(w.round(&up).uploaded, 1);
    assert_eq!(w.round(&down).downloaded, 1);
    // what B (down only) writes stays in B
    write(&w.path("B", "local.txt"), b"de B");
    assert_eq!(w.round(&down).uploaded, 0);
    assert!(w.conn.stat(&w.space, &dav::join(&w.remote, "local.txt")).unwrap().is_none());
    // deleted in B (down only): it comes down again
    fs::remove_file(w.path("B", "copia.txt")).unwrap();
    assert_eq!(w.round(&down).downloaded, 1);
    assert_eq!(read(&w.path("B", "copia.txt")), b"solo sube");
}
