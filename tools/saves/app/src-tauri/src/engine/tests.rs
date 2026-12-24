//! With Ludusavi's real program (LUDUSAVI: its file; without it, these are skipped) and made-up games only.

use super::*;

struct World {
    e: Engine,
    dir: PathBuf,
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("partidas-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("home")).unwrap();
    // (/tmp may be a link)
    PathBuf::from(fs::canonicalize(dir).unwrap().to_string_lossy().trim_start_matches(r"\\?\"))
}

fn put(path: PathBuf, text: impl AsRef<[u8]>) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn world(tag: &str) -> Option<World> {
    let program = std::env::var("LUDUSAVI").ok()?;
    let dir = folder(tag);
    let data = dir.join("data");
    fs::create_dir_all(data.join("bin")).unwrap();
    fs::copy(program, data.join("bin").join(PROGRAM)).unwrap();
    put(data.join("bin/version.txt"), VERSION);
    let e = Engine::new(data, dir.join("home"));
    let w = World { e, dir };
    w.e.store.change_config(|c| c.folder = w.dir.join("copias").display().to_string()).unwrap();
    Some(w)
}

impl World {
    fn save(&self, text: &str) {
        std::thread::sleep(Duration::from_millis(1050));
        put(self.dir.join("juego/Slot/a.sav"), text);
    }
    fn now(&self) -> String {
        fs::read_to_string(self.dir.join("juego/Slot/a.sav")).unwrap()
    }
    fn hist(&self) -> History {
        self.e.history("juego").unwrap().unwrap()
    }
    fn ask(&self, r: Value) {
        self.e.request(&r).unwrap();
    }
    fn copy(&self) {
        self.e.backup(&["juego".into()]).unwrap();
    }
}

#[test]
fn branches_of_a_real_folder() {
    let Some(w) = world("ramas") else { return };
    w.save("v1");
    w.ask(json!({ "Action": "custom", "On": true, "Path": w.dir.join("juego").display().to_string() }));
    w.ask(json!({ "Action": "set", "Name": "Versions", "Value": 10 }));
    w.ask(json!({ "Action": "backup", "Key": "juego", "Name": "Inicio", "Tags": ["Principio"] }));
    w.save("v2");
    w.copy();
    w.save("v3");
    w.copy();
    let h = w.hist();
    let (v1, v2, v3) = (h.versions[2].copy.id.clone(), h.versions[1].copy.id.clone(), h.versions[0].copy.id.clone());
    assert_eq!((h.versions[0].mark.parent.as_ref(), h.versions[1].mark.parent.as_ref()), (Some(&v2), Some(&v1)));
    assert!(h.versions[2].mark.name == "Inicio" && h.versions[2].copy.locked && !h.versions[1].copy.locked);

    // back to v1: another branch; a file made later goes away
    put(w.dir.join("juego/Slot/nuevo.sav"), "x");
    w.ask(json!({ "Action": "restore", "Key": "juego", "Version": v1, "Branch": "Final malo" }));
    let h = w.hist();
    assert_eq!((w.now().as_str(), h.branches.len(), h.at.as_ref(), h.active.as_str()), ("v1", 2, Some(&v1), "b1"));
    assert!(!w.dir.join("juego/Slot/nuevo.sav").exists());
    let count = h.versions.len();
    assert_eq!(count, 4); // with the new file, copied before going back
    // nothing played: nothing new, neither one by one nor looking at everything
    w.copy();
    w.e.scan().unwrap();
    assert_eq!(w.hist().versions.len(), count);

    w.save("m1");
    w.copy();
    let h = w.hist();
    let m1 = h.versions[0].copy.id.clone();
    assert_eq!((h.versions[0].mark.parent.as_ref(), h.versions[0].mark.branch.as_str()), (Some(&v1), "b1"));

    // to the end of the main one, with something not saved: it stays in its branch
    let end = h.versions.iter().find(|v| v.mark.branch == "main").unwrap().copy.id.clone();
    w.save("m2 sin guardar");
    w.ask(json!({ "Action": "restore", "Key": "juego", "Version": end }));
    let h = w.hist();
    assert_eq!((w.now().as_str(), h.active.as_str(), h.versions[0].mark.branch.as_str(), h.branches.len()), ("v3", "main", "b1", 2));

    // a branch from where it is, left with nothing in it
    let at = h.at.clone().unwrap();
    w.ask(json!({ "Action": "restore", "Key": "juego", "Version": at, "Branch": "Otra", "Fork": true }));
    assert_eq!((w.hist().active.as_str(), w.hist().branches.len()), ("b2", 3));
    w.ask(json!({ "Action": "restore", "Key": "juego", "Version": at }));
    assert_eq!((w.hist().active.as_str(), w.hist().branches.len()), ("main", 2));

    w.ask(json!({ "Action": "edit", "Key": "juego", "Version": v2, "Tags": ["100 %", "Terminado"], "Note": "ñ" }));
    assert_eq!(w.e.store.state().games[0].tags.len(), 3);

    // the oldest ones go, never the ones needed
    for i in 0..24 {
        put(w.dir.join("juego/Slot/a.sav"), format!("vuelta {i}"));
        std::thread::sleep(Duration::from_millis(400));
        w.copy();
    }
    let h = w.hist();
    let ids: Vec<&String> = h.versions.iter().map(|v| &v.copy.id).collect();
    assert!([&v1, &v2, &end].iter().all(|v| ids.contains(v)), "{ids:?} {v1} {v2} {v3} {m1}");
    assert!(h.versions.iter().any(|v| v.mark.branch == "b1"));
    assert!(h.versions.iter().filter_map(|v| v.mark.parent.as_ref()).all(|p| ids.contains(&p)));
    let old = h.versions.iter().find(|v| v.mark.branch == "b1").unwrap().copy.id.clone();
    w.ask(json!({ "Action": "restore", "Key": "juego", "Version": old }));
    assert_eq!((w.now().as_str(), w.hist().active.as_str()), ("m2 sin guardar", "b1"));
}

#[test]
fn settings_and_the_folder() {
    let Some(w) = world("ajustes") else { return };
    w.save("uno");
    let path = w.dir.join("juego").display().to_string();
    w.ask(json!({ "Action": "custom", "On": true, "Path": path }));
    assert!(w.e.request(&json!({ "Action": "custom", "On": true, "Path": path })).is_err());
    assert!(fs::read_to_string(w.dir.join("data/error.txt")).unwrap().contains("ya está añadida"));
    assert!(w.e.request(&json!({ "Action": "custom", "On": true, "Path": w.dir.join("home").display().to_string() })).is_err());
    w.ask(json!({ "Action": "scan" }));
    assert!(!w.dir.join("data/error.txt").exists() && !w.dir.join("data/busy.json").exists());
    w.ask(json!({ "Action": "rename", "Key": "juego", "Name": " Mi juego " }));
    w.ask(json!({ "Action": "scan" }));
    let g = &w.e.store.state().games[0];
    assert_eq!((g.name.as_str(), g.system.as_str(), g.count), ("Mi juego", "custom", 1));

    // ignored: no more copies, and the ones there are stay
    w.ask(json!({ "Action": "ignore", "Key": "juego", "On": true }));
    w.save("dos");
    w.ask(json!({ "Action": "scan" }));
    assert_eq!(w.hist().versions.len(), 1);
    w.ask(json!({ "Action": "ignore", "Key": "juego", "On": false }));
    w.ask(json!({ "Action": "scan" }));
    assert_eq!(w.hist().versions.len(), 2);

    // the copies, in another folder: with their history, and the old ones not deleted
    let inside = w.dir.join("copias/dentro");
    assert!(w.e.request(&json!({ "Action": "folder", "Folder": inside.display().to_string() })).is_err());
    assert!(!inside.exists());
    put(w.dir.join("otra/cosa.txt"), "mía");
    w.ask(json!({ "Action": "folder", "Folder": w.dir.join("otra").display().to_string() }));
    assert_eq!(w.e.store.config().unwrap().folder, w.dir.join("otra").join("Partidas guardadas").display().to_string());
    assert_eq!(w.hist().versions.len(), 2);
    assert!(w.dir.join("copias/.partidas").is_dir());
    let v = w.hist().versions[1].copy.id.clone();
    w.ask(json!({ "Action": "restore", "Key": "juego", "Version": v }));
    assert_eq!(w.now(), "uno");
}

#[test]
fn a_folder_shared_with_a_pc() {
    let Some(w) = world("compartida") else { return };
    // the PC's, as Ludusavi leaves it: a whole copy and a partial one, with Windows paths
    let pc = w.dir.join("nube");
    let (dir, saves) = (pc.join("juego"), "C:/Users/otro/AppData/LocalLow/Equipo/Slot");
    let pack = |name: &str, files: &[(&str, &str)]| {
        fs::create_dir_all(&dir).unwrap();
        let mut z = zip::ZipWriter::new(fs::File::create(dir.join(name)).unwrap());
        for (f, text) in files {
            z.start_file(format!("drive-C{}/{f}", &saves[2..]), zip::write::SimpleFileOptions::default()).unwrap();
            std::io::Write::write_all(&mut z, text.as_bytes()).unwrap();
        }
        z.finish().unwrap();
    };
    pack("backup-1.zip", &[("a.sav", "pc uno"), ("viejo.sav", "x")]);
    pack("backup-1-diff.zip", &[("a.sav", "pc dos"), ("mods/b.json", "mod")]);
    let line = |f: &str| format!("\"{saves}/{f}\": {{ hash: a, size: 1 }}");
    put(dir.join("mapping.yaml"), format!(
        "---\nname: juego\ndrives:\n  drive-C: \"C:\"\nbackups:\n  - name: backup-1.zip\n    when: \"2026-12-22T10:00:00Z\"\n    os: other\n    files:\n      {}\n      {}\n    children:\n      - name: backup-1-diff.zip\n        when: \"2026-12-23T10:00:00Z\"\n        os: other\n        files:\n          {}\n          {}\n          \"{saves}/viejo.sav\": ~\n",
        line("a.sav"), line("viejo.sav"), line("a.sav"), line("mods/b.json")));
    let before = fs::read(dir.join("mapping.yaml")).unwrap();

    w.save("aqui");
    w.ask(json!({ "Action": "custom", "On": true, "Path": w.dir.join("juego").display().to_string() }));
    w.copy();
    w.ask(json!({ "Action": "folder", "Folder": pc.display().to_string() }));
    // each one with its own: nothing of the PC's has changed
    let own = PathBuf::from(w.e.store.config().unwrap().folder);
    assert_eq!(own, pc.join("Equipos").join(device_name()));
    assert_eq!((w.hist().versions.len(), w.now().as_str()), (1, "aqui"));
    assert!(before == fs::read(dir.join("mapping.yaml")).unwrap() && !pc.join(".partidas").exists());

    let seen = || follow::whole(&w.e.store, "juego", serde_json::to_value(w.hist()).unwrap());
    let all = seen();
    assert_eq!((all["Versions"].as_array().unwrap().len(), all["Versions"][1]["Version"].as_str(), all["Versions"][1]["Device"].as_str()), (3, Some("backup-1-diff.zip"), Some("PC")));
    w.save("sin guardar");
    let store = pc.display().to_string();
    w.ask(json!({ "Action": "take", "Key": "juego", "Store": store, "Version": "backup-1-diff.zip" }));
    assert_eq!(w.now(), "pc dos");
    assert_eq!(fs::read_to_string(w.dir.join("juego/Slot/mods/b.json")).unwrap(), "mod");
    assert!(!w.dir.join("juego/Slot/viejo.sav").exists());
    let h = w.hist();
    assert_eq!((h.versions.len(), h.at.as_ref()), (3, Some(&h.versions[0].copy.id)));
    // it is there once, as the PC's
    let all = seen();
    let one = all["Versions"].as_array().unwrap().iter().find(|v| v["Id"] == h.versions[0].copy.id.as_str()).unwrap();
    assert_eq!((all["Versions"].as_array().unwrap().len(), one["Device"].as_str(), one["When"].as_str()), (4, Some("PC"), Some("2026-12-23T10:00:00Z")));
    assert!(w.e.request(&json!({ "Action": "take", "Key": "juego", "Store": w.dir.display().to_string(), "Version": "backup-1.zip" })).is_err());

    assert!(h.versions[0].copy.id != h.versions[1].copy.id);
    // deleting: neither the one it is at nor the whole one the rest hang from; the one in between, yes
    let ids: Vec<String> = h.versions.iter().map(|v| v.copy.id.clone()).collect();
    for id in [&ids[0], &ids[2]] {
        assert!(w.e.request(&json!({ "Action": "delete", "Key": "juego", "Version": id })).is_err());
    }
    w.ask(json!({ "Action": "delete", "Key": "juego", "Version": ids[1] }));
    let h = w.hist();
    assert_eq!((h.versions.len(), h.versions[0].mark.parent.as_ref(), w.e.store.state().games[0].count), (2, Some(&ids[2]), 2));
    w.ask(json!({ "Action": "restore", "Key": "juego", "Version": ids[2] }));
    assert_eq!(w.now(), "aqui");
    // and back to the first folder, where it finds what it left
    w.ask(json!({ "Action": "folder", "Folder": w.dir.join("copias").display().to_string() }));
    assert_eq!(w.hist().versions.len(), 1);
}

/// Two devices with the same folder: each one goes on with what was played in the other.
#[test]
fn two_devices_go_on() {
    let (Some(a), Some(b)) = (world("uno"), world("otro")) else { return };
    let root = a.dir.join("nube");
    let homes = [(&a, root.clone(), "A"), (&b, root.join("Equipos/B"), "B")];
    for (w, folder, name) in &homes {
        put(folder.join(".partidas/equipo.txt"), name);
        w.e.store.change_config(|c| c.folder = folder.display().to_string()).unwrap();
        w.save("inicio");
        // what each one has of its own, before they meet
        put(w.dir.join("juego/Slot/settings"), name);
        put(w.dir.join(format!("juego/Slot/a.sav.bak{name}")), name);
        put(w.dir.join("juego/Unity/x/Analytics/values"), name);
        w.ask(json!({ "Action": "custom", "On": true, "Path": w.dir.join("juego").display().to_string() }));
        w.copy();
    }
    let count = |w: &World| w.hist().versions.len();
    let turn = || {
        for w in [&a, &b, &a, &b] {
            w.e.follow().unwrap();
        }
    };
    let apart = |w: &World| follow::aparts(&w.e.store).contains_key("juego");
    // the same in both: nothing to do
    turn();
    assert!(!apart(&a) && !apart(&b) && count(&a) == 1 && count(&b) == 1);
    // played in one, then in the other; with something of the device alone in between
    a.save("a1");
    put(a.dir.join("juego/Slot/pantalla.ini"), "4k");
    a.copy();
    turn();
    assert_eq!((b.now().as_str(), a.now().as_str()), ("a1", "a1"));
    assert!(!b.dir.join("juego/Slot/pantalla.ini").exists());
    put(b.dir.join("juego/Slot/pantalla.ini"), "800p");
    b.copy();
    a.save("a2");
    a.copy();
    turn();
    assert_eq!(b.now(), "a2");
    b.save("b1");
    b.copy();
    turn();
    assert_eq!((a.now().as_str(), fs::read_to_string(a.dir.join("juego/Slot/pantalla.ini")).unwrap().as_str()), ("b1", "4k"));
    let (x, y) = (count(&a), count(&b));
    turn();
    assert_eq!((count(&a), count(&b)), (x, y));
    // going back in one goes back in the other
    let first = a.hist().versions.last().unwrap().copy.id.clone();
    a.ask(json!({ "Action": "restore", "Key": "juego", "Version": first }));
    turn();
    assert_eq!((a.now().as_str(), b.now().as_str()), ("inicio", "inicio"));
    // both change, but one only has a file more: nothing to choose
    put(a.dir.join("juego/Slot/b.sav"), "otra ranura");
    a.copy();
    put(b.dir.join("juego/Slot/c.sav"), "tercera");
    b.copy();
    turn();
    assert!(!apart(&a) && !apart(&b));
    assert_eq!(fs::read_to_string(b.dir.join("juego/Slot/b.sav")).unwrap(), "otra ranura");
    assert_eq!(fs::read_to_string(a.dir.join("juego/Slot/c.sav")).unwrap(), "tercera");
    // in both at once: nothing is touched until it is chosen
    a.save("a3");
    a.copy();
    b.save("b3");
    b.copy();
    turn();
    assert!(apart(&a) && apart(&b));
    assert_eq!((a.now().as_str(), b.now().as_str()), ("a3", "b3"));
    b.ask(json!({ "Action": "keep", "Key": "juego" }));
    turn();
    assert_eq!((a.now().as_str(), b.now().as_str()), ("b3", "b3"));
    assert!(!apart(&a) && !apart(&b));
    // (and what was not chosen is in the history)
    let all = follow::whole(&b.e.store, "juego", serde_json::to_value(b.hist()).unwrap());
    let ids: Vec<&str> = all["Versions"].as_array().unwrap().iter().map(|v| v["Id"].as_str().unwrap()).collect();
    assert!(ids.iter().any(|i| i.starts_with("A|")), "{ids:?}");
    // the other way round: taking the other's
    a.save("a4");
    a.copy();
    b.save("b4");
    b.copy();
    turn();
    let p = follow::aparts(&b.e.store)["juego"].clone();
    b.ask(json!({ "Action": "take", "Key": "juego", "Store": p.path, "Version": p.version }));
    turn();
    assert_eq!((a.now().as_str(), b.now().as_str(), apart(&a), apart(&b)), ("a4", "a4", false, false));
}

#[test]
fn where_things_go() {
    let item = |p: &str| p.to_string();
    let live = ["/home/deck/.config/unity3d/Team Cherry/Hollow Knight/user1.dat", "/c/367520/pfx/drive_c/users/steamuser/AppData/LocalLow/Team Cherry/Hollow Knight/user1.dat"].map(item);
    let items = others::fake(&["C:/Users/i/AppData/LocalLow/Team Cherry/Hollow Knight/user1.dat", "C:/Users/i/AppData/LocalLow/Team Cherry/Hollow Knight/user3.modded.json.bak"]);
    let to = others::place(&items, &live, None);
    // both files, to the folder of its Linux version and to Proton's
    assert_eq!(to.len(), 4, "{to:?}");
    // no saves yet: Proton's folder
    let to = others::place(&items[..1], &[], Some(Path::new("/p/drive_c")));
    assert_eq!(to[0].1, Path::new("/p/drive_c/users/steamuser/AppData/LocalLow/Team Cherry/Hollow Knight/user1.dat"));
    assert!(others::place(&items, &[], None).is_empty());
    // a memory card, in folders with nothing in common
    let to = others::place(&others::fake(&["G:/Emuladores/PS2/PCSX2/memcards/Mcd001.ps2"]), &["/home/deck/Emulation/saves/pcsx2/saves/Mcd001.ps2".into()], None);
    assert_eq!(to, [(0, PathBuf::from("/home/deck/Emulation/saves/pcsx2/saves/Mcd001.ps2"))]);
}

/// A PARAM.SFO with those texts.
fn sfo_file(items: &[(&str, &str)]) -> Vec<u8> {
    let (mut keys, mut data, mut index) = (vec![], vec![], vec![]);
    for (k, v) in items {
        index.extend((keys.len() as u16).to_le_bytes());
        index.extend([4, 2]);
        for n in [v.len() + 1, v.len() + 1, data.len()] {
            index.extend((n as u32).to_le_bytes());
        }
        keys.extend(k.bytes().chain([0]));
        data.extend(v.bytes().chain([0]));
    }
    let start = 20 + index.len();
    let mut out = b"\0PSF\x01\x01\0\0".to_vec();
    for n in [start, start + keys.len(), items.len()] {
        out.extend((n as u32).to_le_bytes());
    }
    [out, index, keys, data].concat()
}

#[test]
fn a_steam_deck() {
    let dir = folder("deck");
    let home = dir.join("home");
    let at = |p: &str| home.join(p);
    let emu = at("Emulation");
    // Steam with a library on the microSD, and Heroic's Flatpak
    put(at(".local/share/Steam/steamapps/libraryfolders.vdf"), format!("\"libraryfolders\"\n{{\n \"0\"\n {{\n  \"path\"\t\t\"{}\"\n }}\n}}", dir.join("sd").display().to_string().replace('\\', "\\\\")));
    put(dir.join("sd/steamapps/appmanifest_367520.acf"), "\"AppState\"\n{\n\t\"appid\"\t\t\"367520\"\n\t\"name\"\t\t\"Hollow Knight\"\n}");
    fs::create_dir_all(at(".var/app/com.heroicgameslauncher.hgl/config/heroic")).unwrap();
    // emulators
    put(at(".config/PCSX2/inis/PCSX2.ini"), format!("[UI]\nMemoryCards = no\n[Folders]\nMemoryCards = {}\n", emu.join("saves/pcsx2/saves").display()));
    put(emu.join("saves/pcsx2/saves/Mcd001.ps2"), "x");
    put(emu.join("saves/pcsx2/.stfolder/x"), "");
    put(at(".config/rpcs3/vfs.yml"), format!("$(EmulatorDir): \"\"\n/dev_hdd0/: {}/\n", emu.join("storage/rpcs3/dev_hdd0").display()));
    put(emu.join("storage/rpcs3/dev_hdd0/home/00000001/savedata/BLES01234-AUTO/PARAM.SFO"), sfo_file(&[("SUB_TITLE", "a"), ("TITLE", "Demon's Souls")]));
    put(at(".local/share/eden/nand/user/save/0000000000000000/ABCD/0100f2c0115b6000/save.bin"), "x");
    put(at(".local/share/eden/nand/system/save/8000000000000010/0"), "x");
    put(at(".local/share/eden/log/eden_log.txt"), "[0.1] Booting game: 0100F2C0115B6000 | Tears of the Kingdom (64-bit) | 1.2.1\n");
    put(at(".var/app/org.DolphinEmu.dolphin-emu/data/dolphin-emu/Wii/title/00010000/52534245/data/save.bin"), "x");
    put(at(".var/app/org.libretro.RetroArch/config/retroarch/retroarch.cfg"), format!("savefile_directory = \"{}\"\n", emu.join("saves/retroarch/saves").display()));
    put(emu.join("saves/retroarch/saves/snes9x/Chrono Trigger.srm"), "x");
    put(at(".var/app/org.ppsspp.PPSSPP/config/ppsspp/PSP/SAVEDATA/ULES00123DATA/PARAM.SFO"), sfo_file(&[("TITLE", "Patapon")]));
    // only the settings, and the rest where they say
    put(at(".config/Cemu/settings.xml"), format!("<content><mlc_path>{}</mlc_path></content>", emu.join("roms/wiiu/mlc01").display()));
    put(emu.join("roms/wiiu/mlc01/usr/save/00050000/101c9400/user/80000001/s"), "x");
    put(emu.join("roms/wiiu/mlc01/usr/save/00050000/101c9400/meta/meta.xml"), "<menu><longname_en type=\"string\">Breath of\nthe Wild</longname_en></menu>");
    put(at(".config/Vita3K/config.yml"), format!("---\npref-path: {}/\n", emu.join("storage/Vita3K").display()));
    put(emu.join("storage/Vita3K/ux0/user/00/savedata/PCSB00245/sce_sys/param.sfo"), sfo_file(&[("TITLE", "Persona 4 Golden")]));
    put(at(".var/app/net.kuribo64.melonDS/config/melonDS/melonDS.ini"), format!("SaveFilePath={}\n", emu.join("saves/melonds/saves").display()));
    put(emu.join("saves/melonds/saves/Pokemon.sav"), "x");

    let e = Engine::new(dir.join("data"), home.clone());
    let found = e.systems.find(&e.store, &[]);
    assert_eq!(found.stores.iter().map(|s| s.system.id.as_str()).collect::<Vec<_>>(), ["steam", "heroic"]);
    assert_eq!((found.stores[0].roots.len(), found.stores[0].titles.clone()), (2, vec![("Hollow Knight".to_string(), 367520)]));
    assert_eq!(found.store_of("Hollow Knight", &["/home/deck/.config/x"]), "steam");
    assert_eq!(found.store_of("X", &["/home/deck/Games/Heroic/Prefixes/X/a"]), "heroic");
    assert_eq!(found.store_of("X", &["/home/deck/.config/x/76561198000000000/a"]), "steam");
    let games: Vec<(String, String)> = found.emulators.iter().flat_map(|e| &e.games).map(|g| (g.key.clone(), g.name.clone())).collect();
    let want = [
        ("PCSX2 - Mcd001", "Tarjeta de memoria Mcd001"),
        ("RPCS3 - BLES01234", "Demon's Souls"),
        ("Eden - 0100F2C0115B6000", "Tears of the Kingdom"),
        ("Eden - perfiles", "Perfiles de usuario"),
        ("Dolphin - 52534245", "Wii RSBE"),
        ("Cemu - 101c9400", "Breath of the Wild"),
        ("PPSSPP - ULES00123", "Patapon"),
        ("Vita3K - PCSB00245", "Persona 4 Golden"),
        ("melonDS - Pokemon", "Pokemon"),
        ("RetroArch - Chrono Trigger", "Chrono Trigger"),
    ];
    assert_eq!(games, want.map(|(a, b)| (a.to_string(), b.to_string())));
    // the names stay known once their log is gone
    fs::remove_dir_all(at(".local/share/eden/log")).unwrap();
    let again = e.systems.find(&e.store, &[]);
    assert_eq!(again.emulators.iter().flat_map(|e| &e.games).find(|g| g.key == "Eden - 0100F2C0115B6000").unwrap().name, "Tears of the Kingdom");
    let _ = fs::remove_dir_all(dir);
}

/// What Ludusavi reads as text is written by the engine in PowerShell too: its files, as they are.
#[test]
fn files_of_the_other_engine() {
    let t: Timeline = serde_json::from_str(r#"{"Key":"J","At":"a","Active":"main","Branches":[{"Id":"main","Name":"Principal","From":null}],"Versions":{"a":{"Parent":null,"Branch":"main","Name":"","Tags":null,"Note":"","Protected":false}}}"#).unwrap();
    assert_eq!(t.versions["a"].branch, "main");
    let c: Config = serde_json::from_str(r#"{"Folder":"E:\\x","Versions":50,"Interval":30,"Off":[],"Ignored":["a"],"EmuFolders":[],"Names":null,"Custom":[{"Name":"n","Path":"p"}]}"#).unwrap();
    assert_eq!((c.ignored.len(), c.custom.len()), (1, 1));
    assert_eq!(history_name("Hollow Knight").len(), 25);
}
