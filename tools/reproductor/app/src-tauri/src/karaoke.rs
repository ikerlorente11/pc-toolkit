//! The karaoke's heavy work: each song of the karaoke's queue is separated (the instrumental and the voice) and its
//! melody measured before it is sung, by the karaoke pack (karaoke/paquete of the reproductor repo, frozen for
//! Windows). Like the download engine it is not in the installer: the first time the karaoke is opened it is downloaded
//! from the releases `karaoke-v*` of ikerlorente11/reproductor into `<app data>/karaoke/<tag>/`.
//!
//! The page says which songs, in the order they will be sung (`karaoke_cola`, again at each change); one thread takes
//! them in that order, one at a time: gets the song from the same URL it plays from (a file of this PC, the cloud,
//! YouTube, a music server…), runs the pack on it (`karaoke.exe procesar`, which tells how it goes line by line) and
//! keeps what it leaves in the cache (`<app data>/karaoke/canciones/<id>/`), served to the page by the `media`
//! protocol (`k/<id>/instrumental.opus`…). How each song goes reaches the page as `karaoke-trabajo` events.
//!
//! The cache has a limit (5 GB by default, never more than a tenth of the disk's free space); past it, the songs sung
//! longest ago go first, never one of the queue.
//!
//! The same pack also writes the lyrics of a song no source has lyrics for (`karaoke_letra`, from the lyrics panel):
//! the song is separated first if it is not in the cache, then `karaoke.exe letra` runs Whisper on its voice and leaves
//! `letra.json` beside it. Those go before the karaoke's queue (somebody is waiting with the panel open). Whisper's
//! model (1.6 GB) is not in the pack either: it is downloaded the first time from Hugging Face, the revision the pack
//! names, into `<app data>/karaoke/whisper/<revision>/`. How it goes reaches the page as `karaoke-letra` events.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};
use tauri::http::Request;
use tauri::{AppHandle, Emitter, Manager, Runtime, State};

use crate::engine;

const EXE: &str = "karaoke.exe";
const LIMITE: u64 = 5_000_000_000;
/// the files of a song that the page may ask for
const FICHEROS: [&str; 4] = ["instrumental.opus", "voz.opus", "melodia.json", "meta.json"];

/// A song the karaoke will sing: its key (the song's, as the pages know it), the URL it plays from and its name (for
/// the errors and the log).
#[derive(Clone, Deserialize)]
pub struct Pedido {
    clave: String,
    url: String,
    #[serde(default)]
    titulo: String,
    /// the song as the pages show it (title, artist, cover…): kept with it, for the list of songs prepared
    #[serde(default)]
    cancion: Option<serde_json::Value>,
}

/// How a song goes: `pendiente`, `obteniendo` (the song is fetched), `leyendo`, `separando`, `melodia`, `guardando`,
/// `lista` or `error`; `progreso` 0–1 within the step.
#[derive(Clone, Serialize)]
pub struct Trabajo {
    clave: String,
    estado: String,
    progreso: f32,
    error: Option<String>,
    /// where it was separated: dml (the GPU) or cpu
    dispositivo: Option<String>,
}

impl Trabajo {
    fn nuevo(clave: &str, estado: &str) -> Self {
        Trabajo { clave: clave.into(), estado: estado.into(), progreso: 0.0, error: None, dispositivo: None }
    }
}

/// A song whose lyrics are to be written: like a Pedido, and the language if it was chosen (none: Whisper tells).
#[derive(Clone, Deserialize)]
pub struct PedidoLetra {
    clave: String,
    url: String,
    #[serde(default)]
    titulo: String,
    #[serde(default)]
    idioma: Option<String>,
}

impl PedidoLetra {
    fn pedido(&self) -> Pedido {
        Pedido { clave: self.clave.clone(), url: self.url.clone(), titulo: self.titulo.clone(), cancion: None }
    }
}

#[derive(Default)]
struct Interior {
    cola: Vec<Pedido>,
    trabajos: HashMap<String, Trabajo>,
    /// the songs whose lyrics are to be written, in the order they were asked for, and how each goes
    letras: Vec<PedidoLetra>,
    trabajos_letra: HashMap<String, Trabajo>,
    /// the song being processed and the pack working on it (killed if the song leaves the queue)
    actual: Option<(String, Arc<Mutex<Child>>)>,
    /// somebody is singing: what is prepared meanwhile takes what is left of the computer (`frenar`)
    cantando: bool,
    hilo: bool,
}

#[derive(Default)]
pub struct Karaoke {
    interior: Mutex<Interior>,
    despertar: Condvar,
    instalando: Mutex<()>,
}

#[derive(Default, Serialize, Deserialize, Clone)]
struct Config {
    /// the release installed (karaoke-v…)
    tag: Option<String>,
    /// the cache's limit in bytes; none: 5 GB
    limite: Option<u64>,
    /// how long processing takes against the song's length (the mean of the last ones): the page's estimates
    velocidad: Option<f64>,
}

fn dir<R: Runtime>(app: &AppHandle<R>) -> Result<PathBuf, String> {
    Ok(app.path().app_local_data_dir().map_err(|e| e.to_string())?.join("karaoke"))
}

fn config<R: Runtime>(app: &AppHandle<R>) -> Config {
    dir(app).ok().and_then(|d| fs::read(d.join("karaoke.json")).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn guardar_config<R: Runtime>(app: &AppHandle<R>, c: &Config) -> Result<(), String> {
    let d = dir(app)?;
    fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    fs::write(d.join("karaoke.json"), serde_json::to_vec_pretty(c).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

fn exe<R: Runtime>(app: &AppHandle<R>, c: &Config) -> Option<PathBuf> {
    let exe = dir(app).ok()?.join(c.tag.as_deref()?).join(EXE);
    exe.is_file().then_some(exe)
}

fn canciones<R: Runtime>(app: &AppHandle<R>) -> Result<PathBuf, String> {
    Ok(dir(app)?.join("canciones"))
}

/// A song's folder in the cache: FNV-1a of its key (the same key, the same folder, on every start).
fn id(clave: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in clave.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

fn lista<R: Runtime>(app: &AppHandle<R>, clave: &str) -> bool {
    canciones(app).map(|c| c.join(id(clave)).join("meta.json").is_file()).unwrap_or(false)
}

fn emitir<R: Runtime>(app: &AppHandle<R>, t: &Trabajo) {
    let _ = app.emit("karaoke-trabajo", t);
}

/// Somebody still wants this song: it is in the karaoke's queue or its lyrics are to be written.
fn quiere(i: &Interior, clave: &str) -> bool {
    i.cola.iter().any(|p| p.clave == clave) || i.letras.iter().any(|p| p.clave == clave)
}

/// A song's state now: its job if it has one, ready if it is in the cache, waiting if not.
fn estado_de<R: Runtime>(app: &AppHandle<R>, i: &Interior, clave: &str) -> Trabajo {
    if let Some(t) = i.trabajos.get(clave) {
        return t.clone();
    }
    Trabajo::nuevo(clave, if lista(app, clave) { "lista" } else { "pendiente" })
}

// ---- the pack: what is installed, the newest, installing it ----

#[derive(Serialize)]
pub struct Cache {
    bytes: u64,
    canciones: usize,
    /// the limit now (the chosen one, or less if the disk is short of space)
    limite: u64,
    /// the one chosen
    elegido: u64,
}

#[derive(Serialize)]
pub struct Status {
    installed: Option<String>,
    /// what the installed pack carries (its karaoke.json: version, model, onnxruntime, built)
    info: Option<serde_json::Value>,
    cache: Cache,
    velocidad: Option<f64>,
    /// the song being processed now
    procesando: Option<String>,
}

#[tauri::command]
pub fn karaoke_status<R: Runtime>(app: AppHandle<R>, k: State<'_, Karaoke>) -> Status {
    let c = config(&app);
    let e = exe(&app, &c);
    let info = e
        .as_ref()
        .and_then(|e| fs::read(e.with_file_name("_internal").join("karaoke.json")).ok())
        .and_then(|b| serde_json::from_slice(b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&b)).ok());
    let (bytes, n) = cache_ocupada(&app);
    Status {
        installed: e.and(c.tag.clone()),
        info,
        cache: Cache { bytes, canciones: n, limite: limite(&app, &c, bytes), elegido: c.limite.unwrap_or(LIMITE) },
        velocidad: c.velocidad,
        procesando: k.interior.lock().unwrap().actual.as_ref().map(|(c, _)| c.clone()),
    }
}

/// The newest pack published (the first release `karaoke-v*` with its zip).
#[tauri::command]
pub async fn karaoke_latest() -> Result<engine::Latest, String> {
    tauri::async_runtime::spawn_blocking(|| engine::latest_release("karaoke-v")?.ok_or_else(|| "todavía no hay ningún paquete karaoke publicado".to_string()))
        .await
        .map_err(|e| e.to_string())?
}

/// Installs the newest pack (or updates it): download, unpack beside the old one, switch, remove the old.
#[tauri::command]
pub async fn karaoke_install<R: Runtime>(app: AppHandle<R>) -> Result<String, String> {
    let latest = karaoke_latest().await?;
    tauri::async_runtime::spawn_blocking(move || {
        let k = app.state::<Karaoke>();
        let _una = k.instalando.try_lock().map_err(|_| "ya se está instalando".to_string())?;
        let mut c = config(&app);
        if c.tag.as_deref() == Some(latest.tag.as_str()) && exe(&app, &c).is_some() {
            return Ok(latest.tag);
        }
        let d = dir(&app)?;
        fs::create_dir_all(&d).map_err(|e| e.to_string())?;
        let zip = d.join(format!("{}.zip", latest.tag));
        engine::download(&app, &latest.url, &zip, "karaoke-progress")?;
        let nuevo = d.join(&latest.tag);
        let _ = fs::remove_dir_all(&nuevo);
        let unpacked = engine::unzip(&zip, &nuevo);
        let _ = fs::remove_file(&zip);
        unpacked?;
        if !nuevo.join(EXE).is_file() {
            return Err("el paquete descargado no trae su ejecutable".into());
        }
        let viejo = c.tag.replace(latest.tag.clone());
        guardar_config(&app, &c)?;
        if let Some(viejo) = viejo.filter(|v| v != &latest.tag) {
            let _ = fs::remove_dir_all(d.join(viejo));
        }
        k.despertar.notify_all();
        Ok(latest.tag)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Somebody starts (or stops) singing: the stage's sound and drawing go first. What is being prepared keeps going on
/// half of the processor and only when nothing else wants it.
#[tauri::command]
pub fn karaoke_cantando(k: State<'_, Karaoke>, si: bool) {
    let mut i = k.interior.lock().unwrap();
    i.cantando = si;
    if let Some((_, hijo)) = &i.actual {
        frenar(&hijo.lock().unwrap(), si);
    }
}

#[cfg(windows)]
fn frenar(hijo: &Child, si: bool) {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::Threading::{GetProcessAffinityMask, SetPriorityClass, SetProcessAffinityMask, BELOW_NORMAL_PRIORITY_CLASS, IDLE_PRIORITY_CLASS};
    let h = HANDLE(hijo.as_raw_handle());
    unsafe {
        let _ = SetPriorityClass(h, if si { IDLE_PRIORITY_CLASS } else { BELOW_NORMAL_PRIORITY_CLASS });
        let (mut suya, mut todos) = (0usize, 0usize);
        if GetProcessAffinityMask(h, &mut suya, &mut todos).is_ok() && todos != 0 {
            // the first half of the processors there are
            let mut mitad = 0usize;
            for b in (0..usize::BITS).map(|b| 1usize << b).filter(|b| todos & b != 0).take((todos.count_ones() as usize / 2).max(1)) {
                mitad |= b;
            }
            let _ = SetProcessAffinityMask(h, if si { mitad } else { todos });
        }
    }
}
#[cfg(not(windows))]
fn frenar(_: &Child, _: bool) {}

/// A graphics card slower than this (seconds of work per second of song) is the computer's own: separating a song on it
/// while another is sung would leave the stage without frames.
const GPU_PROPIA: f64 = 0.25;

// ---- the queue ----

/// The songs the karaoke will sing, in order (all of them, at each change): the thread takes the first one not
/// ready. A song that leaves the queue while it is processed stops. Answers how each one goes.
#[tauri::command]
pub fn karaoke_cola<R: Runtime>(app: AppHandle<R>, k: State<'_, Karaoke>, pedidos: Vec<Pedido>) -> Vec<Trabajo> {
    let mut i = k.interior.lock().unwrap();
    let claves: HashSet<&str> = pedidos.iter().map(|p| p.clave.as_str()).collect();
    // what left the queue is forgotten (its errors too); the one being processed, stopped
    i.trabajos.retain(|c, _| claves.contains(c.as_str()));
    if let Some((actual, hijo)) = &i.actual {
        if !claves.contains(actual.as_str()) && !i.letras.iter().any(|l| &l.clave == actual) {
            let _ = hijo.lock().unwrap().kill();
        }
    }
    let estados = pedidos.iter().map(|p| estado_de(&app, &i, &p.clave)).collect();
    // the songs prepared before their names were kept: kept now
    for p in &pedidos {
        if let (Some(c), true) = (&p.cancion, lista(&app, &p.clave)) {
            if let Ok(base) = canciones(&app) {
                let f = base.join(id(&p.clave)).join("cancion.json");
                if !f.is_file() {
                    let _ = fs::write(f, serde_json::to_vec(c).unwrap_or_default());
                }
            }
        }
    }
    i.cola = pedidos;
    if !i.hilo {
        i.hilo = true;
        let app = app.clone();
        std::thread::Builder::new().name("karaoke".into()).spawn(move || trabajar(app)).ok();
    }
    k.despertar.notify_all();
    estados
}

/// How these songs go (ready in the cache, waiting, being processed…).
#[tauri::command]
pub fn karaoke_estados<R: Runtime>(app: AppHandle<R>, k: State<'_, Karaoke>, claves: Vec<String>) -> Vec<Trabajo> {
    let i = k.interior.lock().unwrap();
    claves.iter().map(|c| estado_de(&app, &i, c)).collect()
}

/// A song that failed, tried again.
#[tauri::command]
pub fn karaoke_reintentar(k: State<'_, Karaoke>, clave: String) {
    k.interior.lock().unwrap().trabajos.remove(&clave);
    k.despertar.notify_all();
}

#[derive(Serialize)]
pub struct Cancion {
    /// where its files are, for the media protocol: `k/<id>` (+ `/instrumental.opus`, `/voz.opus`, `/melodia.json`)
    ruta: String,
    meta: serde_json::Value,
}

/// A song ready to sing (none if it is not): where its files are and its meta.json. It counts as sung now (the cache
/// keeps the songs sung last).
#[tauri::command]
pub fn karaoke_cancion<R: Runtime>(app: AppHandle<R>, clave: String) -> Option<Cancion> {
    let carpeta = canciones(&app).ok()?.join(id(&clave));
    let meta = serde_json::from_slice(&fs::read(carpeta.join("meta.json")).ok()?).ok()?;
    let _ = fs::write(carpeta.join("usado"), b"");
    Some(Cancion { ruta: format!("k/{}", id(&clave)), meta })
}

/// A song prepared, in the cache: its key, the song as the pages gave it (none if it was prepared before it was kept),
/// when it was last sung (or prepared; ms since 1970) and how much it takes.
#[derive(Serialize)]
pub struct Preparada {
    clave: String,
    cancion: Option<serde_json::Value>,
    usado: u64,
    bytes: u64,
}

/// A song of the catalogue (`yt:<Deezer's id>`) as the pages know it, from Deezer: for the songs prepared before their
/// names were kept with them (and those prepared to write their lyrics).
fn del_catalogo(clave: &str) -> Option<serde_json::Value> {
    let id: u64 = clave.strip_prefix("yt:")?.parse().ok()?;
    let agente = ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(5)).timeout_read(Duration::from_secs(10)).build();
    let t: serde_json::Value = agente.get(&format!("https://api.deezer.com/track/{id}")).call().ok()?.into_json().ok()?;
    let titulo = t["title"].as_str()?;
    let artista = t["artist"]["name"].as_str().unwrap_or_default();
    let duracion = t["duration"].as_u64().unwrap_or(0);
    Some(serde_json::json!({
        "key": clave, "path": "", "title": titulo, "artist": artista, "album": t["album"]["title"].as_str().unwrap_or_default(),
        "cover": t["album"]["cover_big"].as_str().or(t["album"]["cover_medium"].as_str()), "duration": duracion,
        "trackId": id, "artistId": t["artist"]["id"].as_u64(), "albumId": t["album"]["id"].as_u64(),
        "stream": { "artist": artista, "title": titulo, "duration": duracion, "isrc": t["isrc"].as_str() }
    }))
}

/// The songs prepared, the last sung first: they can be sung again at once. Those of the catalogue whose names were not
/// kept are looked up (once: then kept).
#[tauri::command]
pub async fn karaoke_preparadas<R: Runtime>(app: AppHandle<R>) -> Vec<Preparada> {
    tauri::async_runtime::spawn_blocking(move || preparadas(&app)).await.unwrap_or_default()
}

fn preparadas<R: Runtime>(app: &AppHandle<R>) -> Vec<Preparada> {
    let mut out: Vec<Preparada> = en_cache(app)
        .into_iter()
        .filter_map(|(p, bytes, usado)| {
            let clave = fs::read_to_string(p.join("clave")).ok()?;
            let mut cancion: Option<serde_json::Value> = fs::read(p.join("cancion.json")).ok().and_then(|b| serde_json::from_slice(&b).ok());
            if cancion.is_none() {
                cancion = del_catalogo(&clave);
                if let Some(c) = &cancion {
                    let _ = fs::write(p.join("cancion.json"), serde_json::to_vec(c).unwrap_or_default());
                }
            }
            let usado = usado.duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
            Some(Preparada { clave, cancion, usado, bytes })
        })
        .collect();
    out.sort_by(|a, b| b.usado.cmp(&a.usado));
    out
}

/// A song taken out of the cache (it is prepared again if it comes back to the queue).
#[tauri::command]
pub fn karaoke_preparada_borrar<R: Runtime>(app: AppHandle<R>, k: State<'_, Karaoke>, clave: String) {
    if k.interior.lock().unwrap().cola.iter().any(|p| p.clave == clave) {
        return;
    }
    if let Ok(base) = canciones(&app) {
        let _ = fs::remove_dir_all(base.join(id(&clave)));
    }
}

/// A file of a song of the cache, for the media protocol (`<id>/<file>`): only the song's own files.
pub fn fichero<R: Runtime>(app: &AppHandle<R>, ruta: &str) -> Option<PathBuf> {
    let (id, nombre) = ruta.split_once('/')?;
    if id.len() != 16 || !id.bytes().all(|b| b.is_ascii_hexdigit()) || !FICHEROS.contains(&nombre) {
        return None;
    }
    Some(canciones(app).ok()?.join(id).join(nombre)).filter(|p| p.is_file())
}

// ---- the cache ----

fn tam(p: &Path) -> u64 {
    fs::read_dir(p).map(|rd| rd.flatten().filter_map(|e| e.metadata().ok()).map(|m| m.len()).sum()).unwrap_or(0)
}

/// The finished songs of the cache: (folder, bytes, when last sung).
fn en_cache<R: Runtime>(app: &AppHandle<R>) -> Vec<(PathBuf, u64, SystemTime)> {
    let Ok(c) = canciones(app) else { return vec![] };
    let Ok(rd) = fs::read_dir(&c) else { return vec![] };
    rd.flatten()
        .map(|e| e.path())
        .filter(|p| p.join("meta.json").is_file())
        .map(|p| {
            let usado = fs::metadata(p.join("usado")).or_else(|_| fs::metadata(p.join("meta.json"))).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
            let b = tam(&p);
            (p, b, usado)
        })
        .collect()
}

fn cache_ocupada<R: Runtime>(app: &AppHandle<R>) -> (u64, usize) {
    let todas = en_cache(app);
    (todas.iter().map(|(_, b, _)| b).sum(), todas.len())
}

/// The free space of the disk the cache is on.
#[cfg(windows)]
fn libre(p: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let mut existe = p.to_path_buf();
    while !existe.exists() {
        existe = existe.parent()?.to_path_buf();
    }
    let ancho: Vec<u16> = existe.as_os_str().encode_wide().chain([0]).collect();
    let mut libre = 0u64;
    unsafe { GetDiskFreeSpaceExW(PCWSTR(ancho.as_ptr()), Some(&mut libre), None, None) }.ok()?;
    Some(libre)
}

#[cfg(not(windows))]
fn libre(_: &Path) -> Option<u64> {
    None
}

/// The cache's limit now: the chosen one (5 GB), and never more than a tenth of the disk's free space (counting what
/// the cache already takes as free: it is what it could give back).
fn limite<R: Runtime>(app: &AppHandle<R>, c: &Config, ocupada: u64) -> u64 {
    let elegido = c.limite.unwrap_or(LIMITE);
    match canciones(app).ok().and_then(|d| libre(&d)) {
        Some(l) => elegido.min((l + ocupada) / 10),
        None => elegido,
    }
}

/// Past the limit, the songs sung longest ago go, never one of the queue.
fn recortar<R: Runtime>(app: &AppHandle<R>, guardar: &HashSet<String>) {
    let mut todas = en_cache(app);
    let mut total: u64 = todas.iter().map(|(_, b, _)| b).sum();
    let tope = limite(app, &config(app), total);
    todas.sort_by_key(|(_, _, usado)| *usado);
    for (p, b, _) in todas {
        if total <= tope {
            break;
        }
        let nombre = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if guardar.contains(&nombre) {
            continue;
        }
        if fs::remove_dir_all(&p).is_ok() {
            total -= b;
        }
    }
}

#[tauri::command]
pub fn karaoke_cache_limite<R: Runtime>(app: AppHandle<R>, k: State<'_, Karaoke>, bytes: Option<u64>) -> Result<(), String> {
    let mut c = config(&app);
    c.limite = bytes;
    guardar_config(&app, &c)?;
    let guardar = k.interior.lock().unwrap().cola.iter().map(|p| id(&p.clave)).collect();
    recortar(&app, &guardar);
    Ok(())
}

/// Empties the cache (the songs of the queue are processed again).
#[tauri::command]
pub fn karaoke_cache_vaciar<R: Runtime>(app: AppHandle<R>, k: State<'_, Karaoke>) {
    for (p, _, _) in en_cache(&app) {
        let _ = fs::remove_dir_all(p);
    }
    let mut i = k.interior.lock().unwrap();
    i.trabajos.retain(|_, t| t.estado != "lista");
    k.despertar.notify_all();
}

// ---- the work ----

enum Tarea {
    Cancion(Pedido),
    Letra(PedidoLetra),
}

/// The thread that processes the queue: the lyrics asked for first (somebody waits with the panel open), then the
/// first song of the karaoke's queue not ready nor failed; one at a time, for as long as the app runs.
fn trabajar<R: Runtime>(app: AppHandle<R>) {
    let k = app.state::<Karaoke>();
    loop {
        let tarea = {
            let mut i = k.interior.lock().unwrap();
            loop {
                let instalado = exe(&app, &config(&app)).is_some();
                let letra = i.letras.first().cloned();
                let siguiente = i.cola.iter().find(|p| !lista(&app, &p.clave) && !matches!(i.trabajos.get(&p.clave), Some(t) if t.estado == "error")).cloned();
                match (letra, siguiente) {
                    (Some(l), _) if instalado => break Tarea::Letra(l),
                    (_, Some(p)) if instalado => break Tarea::Cancion(p),
                    _ => i = k.despertar.wait_timeout(i, Duration::from_secs(30)).unwrap().0,
                }
            }
        };
        match tarea {
            Tarea::Cancion(p) => cancion_hecha(&app, &k, &p, procesar(&app, &k, &p)),
            Tarea::Letra(l) => letra_hecha(&app, &k, &l),
        }
    }
}

/// A song of the queue processed (or failed): into the jobs, told to the page, the cache trimmed.
fn cancion_hecha<R: Runtime>(app: &AppHandle<R>, k: &Karaoke, pedido: &Pedido, resultado: Result<String, String>) {
    let mut i = k.interior.lock().unwrap();
    let sigue = quiere(&i, &pedido.clave);
    i.actual = None;
    let t = match resultado {
        Ok(dispositivo) => {
            let mut t = Trabajo::nuevo(&pedido.clave, "lista");
            t.progreso = 1.0;
            t.dispositivo = Some(dispositivo);
            t
        }
        // it left the queue while it was processed: nothing to say
        Err(_) if !sigue => {
            i.trabajos.remove(&pedido.clave);
            return;
        }
        Err(e) => {
            log(app, &format!("{} ({}): {e}", pedido.titulo, pedido.clave));
            let mut t = Trabajo::nuevo(&pedido.clave, "error");
            t.error = Some(e);
            t
        }
    };
    i.trabajos.insert(pedido.clave.clone(), t.clone());
    let guardar: HashSet<String> = i.cola.iter().map(|p| id(&p.clave)).chain(i.letras.iter().map(|p| id(&p.clave))).collect();
    drop(i);
    emitir(app, &t);
    recortar(app, &guardar);
}

/// A song's lyrics: separated first if it is not in the cache, Whisper's model downloaded if it is not yet, then
/// written by the pack. Whatever happens, it leaves the lyrics' list.
fn letra_hecha<R: Runtime>(app: &AppHandle<R>, k: &Karaoke, l: &PedidoLetra) {
    let mut resultado = Ok(());
    if !lista(app, &l.clave) {
        let p = l.pedido();
        let r = procesar(app, k, &p);
        resultado = r.as_ref().map(|_| ()).map_err(|e| e.clone());
        cancion_hecha(app, k, &p, r);
    }
    let resultado = resultado.and_then(|_| escribir_letra(app, k, l));
    let mut i = k.interior.lock().unwrap();
    i.actual = None;
    let sigue = i.letras.iter().any(|p| p.clave == l.clave);
    i.letras.retain(|p| p.clave != l.clave);
    let t = match resultado {
        Ok(()) => {
            let mut t = Trabajo::nuevo(&l.clave, "lista");
            t.progreso = 1.0;
            t
        }
        Err(_) if !sigue => {
            i.trabajos_letra.remove(&l.clave);
            return;
        }
        Err(e) => {
            log(app, &format!("letra de {} ({}): {e}", l.titulo, l.clave));
            let mut t = Trabajo::nuevo(&l.clave, "error");
            t.error = Some(e);
            t
        }
    };
    drop(i);
    poner_letra(app, k, t);
}

fn log<R: Runtime>(app: &AppHandle<R>, linea: &str) {
    if let Ok(d) = dir(app) {
        if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(d.join("karaoke.log")) {
            let _ = writeln!(f, "{linea}");
        }
    }
}

fn poner<R: Runtime>(app: &AppHandle<R>, k: &Karaoke, t: Trabajo) {
    let mut i = k.interior.lock().unwrap();
    i.trabajos.insert(t.clave.clone(), t.clone());
    // a song separated for its lyrics: the lyrics panel follows it too
    let letra = i.letras.iter().any(|l| l.clave == t.clave);
    drop(i);
    emitir(app, &t);
    if letra {
        poner_letra(app, k, t);
    }
}

fn poner_letra<R: Runtime>(app: &AppHandle<R>, k: &Karaoke, t: Trabajo) {
    k.interior.lock().unwrap().trabajos_letra.insert(t.clave.clone(), t.clone());
    let _ = app.emit("karaoke-letra", &t);
}

/// One song: fetched, through the pack, into the cache. Ok: where it was separated (dml or cpu).
fn procesar<R: Runtime>(app: &AppHandle<R>, k: &Karaoke, p: &Pedido) -> Result<String, String> {
    let exe = exe(app, &config(app)).ok_or("el paquete karaoke no está instalado")?;
    let base = canciones(app)?;
    fs::create_dir_all(&base).map_err(|e| e.to_string())?;
    let id = id(&p.clave);
    poner(app, k, Trabajo::nuevo(&p.clave, "obteniendo"));
    let (entrada, temporal) = obtener(app, &p.url, &base.join(format!("{id}.audio")))?;
    let parte = base.join(format!("{id}.part"));
    let _ = fs::remove_dir_all(&parte);
    let errores = fs::File::create(dir(app)?.join("ultimo.log")).map_err(|e| e.to_string())?;
    let mut cmd = comando(&exe, errores);
    cmd.arg("procesar").arg(&entrada).arg(&parte);
    if k.interior.lock().unwrap().cantando && config(app).velocidad.is_some_and(|v| v > GPU_PROPIA) {
        cmd.arg("--dispositivo").arg("cpu");
    }
    let mut hijo = cmd.spawn().map_err(|e| format!("no se pudo arrancar el paquete karaoke ({e})"))?;
    let salida = hijo.stdout.take().ok_or("sin salida")?;
    let hijo = Arc::new(Mutex::new(hijo));
    {
        let mut i = k.interior.lock().unwrap();
        // it may have left the queue while it was fetched
        if !quiere(&i, &p.clave) {
            let _ = hijo.lock().unwrap().kill();
        }
        frenar(&hijo.lock().unwrap(), i.cantando);
        i.actual = Some((p.clave.clone(), hijo.clone()));
    }
    let mut fallo = None;
    let mut dispositivo = String::new();
    for linea in BufReader::new(salida).lines().map_while(Result::ok) {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&linea) else { continue };
        if let Some(e) = v["error"].as_str() {
            fallo = Some(e.to_string());
            continue;
        }
        if let Some(d) = v["dispositivo"].as_str() {
            dispositivo = d.to_string();
        }
        let fase = v["fase"].as_str().unwrap_or_default();
        if fase.is_empty() || fase == "lista" {
            continue;
        }
        let mut t = Trabajo::nuevo(&p.clave, fase);
        t.progreso = v["progreso"].as_f64().unwrap_or(0.0) as f32;
        t.dispositivo = (!dispositivo.is_empty()).then(|| dispositivo.clone());
        poner(app, k, t);
    }
    let estado = hijo.lock().unwrap().wait().map_err(|e| e.to_string())?;
    if temporal {
        let _ = fs::remove_file(&entrada);
    }
    if !estado.success() || !parte.join("meta.json").is_file() {
        let _ = fs::remove_dir_all(&parte);
        return Err(fallo.unwrap_or_else(|| format!("el paquete karaoke se cerró ({estado})")));
    }
    let destino = base.join(&id);
    let _ = fs::remove_dir_all(&destino);
    fs::rename(&parte, &destino).map_err(|e| e.to_string())?;
    let _ = fs::write(destino.join("clave"), p.clave.as_bytes());
    if let Some(c) = &p.cancion {
        let _ = fs::write(destino.join("cancion.json"), serde_json::to_vec(c).unwrap_or_default());
    }
    aprender_velocidad(app, &destino);
    Ok(dispositivo)
}

/// The pack, run hidden, tied to the app, its lines on stdout, its errors into `errores`.
fn comando(exe: &Path, errores: fs::File) -> Command {
    let mut cmd = Command::new(exe);
    cmd.env("KARAOKE_PARENT_PID", std::process::id().to_string())
        .env("PYTHONIOENCODING", "utf-8")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(errores);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd
}

// ---- the lyrics ----

/// The Whisper model the installed pack works with (its karaoke.json: repo, revision, files), if it writes lyrics.
fn whisper<R: Runtime>(app: &AppHandle<R>) -> Option<(String, String, Vec<String>)> {
    let e = exe(app, &config(app))?;
    let b = fs::read(e.with_file_name("_internal").join("karaoke.json")).ok()?;
    let v: serde_json::Value = serde_json::from_slice(b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&b)).ok()?;
    let w = &v["whisper"];
    let ficheros = w["ficheros"].as_array()?.iter().filter_map(|f| f.as_str().map(String::from)).collect();
    Some((w["repo"].as_str()?.to_string(), w["revision"].as_str()?.to_string(), ficheros))
}

fn whisper_dir<R: Runtime>(app: &AppHandle<R>, revision: &str) -> Result<PathBuf, String> {
    Ok(dir(app)?.join("whisper").join(revision))
}

fn whisper_listo<R: Runtime>(app: &AppHandle<R>) -> bool {
    whisper(app).is_some_and(|(_, rev, ficheros)| whisper_dir(app, &rev).is_ok_and(|d| ficheros.iter().all(|f| d.join(f).is_file())))
}

/// Whisper's model, downloaded the first time (each file into `.part`, renamed when whole; the other revisions go).
/// The big one goes in pieces at once: Hugging Face gives ~1.5 MB/s to each connection, 8 of them ~10 times that.
fn bajar_whisper<R: Runtime>(app: &AppHandle<R>, k: &Karaoke, clave: &str) -> Result<PathBuf, String> {
    let (repo, rev, ficheros) = whisper(app).ok_or("el paquete karaoke instalado no escribe letras: hay que actualizarlo")?;
    let d = whisper_dir(app, &rev)?;
    if ficheros.iter().all(|f| d.join(f).is_file()) {
        return Ok(d);
    }
    let _una = k.instalando.lock().unwrap();
    fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let agente = ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(15)).timeout_read(Duration::from_secs(60)).build();
    let sigue = || k.interior.lock().unwrap().letras.iter().any(|l| l.clave == clave);
    for f in &ficheros {
        let destino = d.join(f);
        if destino.is_file() {
            continue;
        }
        let url = format!("https://huggingface.co/{repo}/resolve/{rev}/{f}");
        let total: u64 = agente.head(&url).set("User-Agent", "El-Reproductor").call()
            .map_err(|e| format!("no se pudo descargar el modelo de las letras ({e})"))?
            .header("Content-Length").and_then(|v| v.parse().ok()).unwrap_or(0);
        let parte = d.join(format!("{f}.part"));
        let hecho = std::sync::atomic::AtomicU64::new(0);
        let parar = std::sync::atomic::AtomicBool::new(false);
        let hilos: u64 = if total > 50_000_000 { 8 } else { 1 };
        fs::File::create(&parte).and_then(|x| x.set_len(total)).map_err(|e| e.to_string())?;
        let fallo: Mutex<Option<String>> = Mutex::new(None);
        std::thread::scope(|sc| {
            let trozo = total.div_ceil(hilos).max(1);
            let mut trabajos = vec![];
            for n in 0..hilos {
                let (desde, hasta) = (n * trozo, ((n + 1) * trozo).min(total));
                if desde >= hasta && total > 0 {
                    continue;
                }
                let (agente, url, parte, hecho, parar, fallo) = (&agente, &url, &parte, &hecho, &parar, &fallo);
                trabajos.push(sc.spawn(move || {
                    if let Err(e) = bajar_trozo(agente, url, parte, desde, hasta, total, hecho, parar) {
                        parar.store(true, std::sync::atomic::Ordering::Relaxed);
                        fallo.lock().unwrap().get_or_insert(e);
                    }
                }));
            }
            // how it goes, and whether it is still wanted, while the pieces come
            while !trabajos.iter().all(|t| t.is_finished()) {
                std::thread::sleep(Duration::from_millis(300));
                if total > 10_000_000 {
                    let mut t = Trabajo::nuevo(clave, "modelo");
                    t.progreso = hecho.load(std::sync::atomic::Ordering::Relaxed) as f32 / total as f32;
                    poner_letra(app, k, t);
                }
                if !sigue() {
                    parar.store(true, std::sync::atomic::Ordering::Relaxed);
                    fallo.lock().unwrap().get_or_insert("cancelada".into());
                }
            }
        });
        if let Some(e) = fallo.into_inner().unwrap() {
            let _ = fs::remove_file(&parte);
            return Err(e);
        }
        if total > 0 && hecho.into_inner() != total {
            let _ = fs::remove_file(&parte);
            return Err("la descarga del modelo llegó incompleta".into());
        }
        fs::rename(&parte, &destino).map_err(|e| e.to_string())?;
    }
    if let Ok(rd) = fs::read_dir(d.parent().unwrap_or(&d)) {
        for e in rd.flatten().filter(|e| e.file_name() != rev.as_str()) {
            let _ = fs::remove_dir_all(e.path());
        }
    }
    Ok(d)
}

/// One piece of a file (`desde`..`hasta`; all of it when the size is not known), into its place of `parte`; a cut
/// connection goes on from where it stopped (3 times).
#[allow(clippy::too_many_arguments)]
fn bajar_trozo(agente: &ureq::Agent, url: &str, parte: &Path, desde: u64, hasta: u64, total: u64,
               hecho: &std::sync::atomic::AtomicU64, parar: &std::sync::atomic::AtomicBool) -> Result<(), String> {
    use std::io::{Read, Seek, SeekFrom};
    use std::sync::atomic::Ordering;
    let mut f = fs::OpenOptions::new().write(true).open(parte).map_err(|e| e.to_string())?;
    let mut pos = desde;
    let mut intentos = 0;
    let mut buf = vec![0u8; 1 << 16];
    while total == 0 || pos < hasta {
        let mut req = agente.get(url).set("User-Agent", "El-Reproductor");
        if total > 0 {
            req = req.set("Range", &format!("bytes={pos}-{}", hasta - 1));
        }
        let res = match req.call() {
            Ok(r) if total == 0 || r.status() == 206 || (pos == 0 && hasta == total) => r,
            Ok(r) => return Err(format!("el servidor del modelo no admite trozos ({})", r.status())),
            Err(e) => {
                intentos += 1;
                if intentos > 3 {
                    return Err(format!("no se pudo descargar el modelo de las letras ({e})"));
                }
                std::thread::sleep(Duration::from_secs(2));
                continue;
            }
        };
        f.seek(SeekFrom::Start(pos)).map_err(|e| e.to_string())?;
        let mut cuerpo = res.into_reader();
        loop {
            if parar.load(Ordering::Relaxed) {
                return Ok(());
            }
            match cuerpo.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    let n = if total > 0 { n.min((hasta - pos) as usize) } else { n };
                    f.write_all(&buf[..n]).map_err(|e| e.to_string())?;
                    pos += n as u64;
                    hecho.fetch_add(n as u64, Ordering::Relaxed);
                    if total > 0 && pos >= hasta {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
        if total == 0 {
            return Ok(());
        }
        if pos < hasta {
            intentos += 1;
            if intentos > 3 {
                return Err("la descarga del modelo se cortó".into());
            }
        }
    }
    Ok(())
}

/// The pack writes the lyrics of a song of the cache (its voice) into its folder (letra.json).
fn escribir_letra<R: Runtime>(app: &AppHandle<R>, k: &Karaoke, l: &PedidoLetra) -> Result<(), String> {
    let modelo = bajar_whisper(app, k, &l.clave)?;
    let exe = exe(app, &config(app)).ok_or("el paquete karaoke no está instalado")?;
    let carpeta = canciones(app)?.join(id(&l.clave));
    let _ = fs::remove_file(carpeta.join("letra.json"));
    poner_letra(app, k, Trabajo::nuevo(&l.clave, "transcribiendo"));
    let errores = fs::File::create(dir(app)?.join("ultimo.log")).map_err(|e| e.to_string())?;
    let mut cmd = comando(&exe, errores);
    cmd.arg("letra").arg(&carpeta).arg("--modelo").arg(&modelo);
    if let Some(idioma) = l.idioma.as_deref().filter(|i| i.len() <= 5 && i.chars().all(|c| c.is_ascii_alphabetic())) {
        cmd.arg("--idioma").arg(idioma);
    }
    let mut hijo = cmd.spawn().map_err(|e| format!("no se pudo arrancar el paquete karaoke ({e})"))?;
    let salida = hijo.stdout.take().ok_or("sin salida")?;
    let hijo = Arc::new(Mutex::new(hijo));
    {
        let mut i = k.interior.lock().unwrap();
        if !i.letras.iter().any(|p| p.clave == l.clave) {
            let _ = hijo.lock().unwrap().kill();
        }
        frenar(&hijo.lock().unwrap(), i.cantando);
        i.actual = Some((l.clave.clone(), hijo.clone()));
    }
    let mut fallo = None;
    for linea in BufReader::new(salida).lines().map_while(Result::ok) {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&linea) else { continue };
        if let Some(e) = v["error"].as_str() {
            fallo = Some(e.to_string());
            continue;
        }
        if v["fase"].as_str() == Some("transcribiendo") {
            let mut t = Trabajo::nuevo(&l.clave, "transcribiendo");
            t.progreso = v["progreso"].as_f64().unwrap_or(0.0) as f32;
            poner_letra(app, k, t);
        }
    }
    let estado = hijo.lock().unwrap().wait().map_err(|e| e.to_string())?;
    if !estado.success() || !carpeta.join("letra.json").is_file() {
        return Err(fallo.unwrap_or_else(|| format!("el paquete karaoke se cerró ({estado})")));
    }
    Ok(())
}

#[derive(Serialize)]
pub struct EstadoLetras {
    /// the pack installed writes lyrics (0.2.0 on)
    puede: bool,
    /// Whisper's model is already downloaded (if not, the first lyrics download it first: ~1.6 GB)
    modelo: bool,
}

#[tauri::command]
pub fn karaoke_letras_estado<R: Runtime>(app: AppHandle<R>) -> EstadoLetras {
    EstadoLetras { puede: whisper(&app).is_some(), modelo: whisper_listo(&app) }
}

/// Write the lyrics of this song (the language, if chosen). Answers how it goes; then `karaoke-letra` events.
#[tauri::command]
pub fn karaoke_letra<R: Runtime>(app: AppHandle<R>, k: State<'_, Karaoke>, pedido: PedidoLetra) -> Trabajo {
    let mut i = k.interior.lock().unwrap();
    let clave = pedido.clave.clone();
    if !i.letras.iter().any(|p| p.clave == clave) {
        i.letras.push(pedido);
    }
    let t = match i.trabajos_letra.get(&clave) {
        Some(t) if t.estado != "lista" && t.estado != "error" => t.clone(),
        _ => Trabajo::nuevo(&clave, "pendiente"),
    };
    i.trabajos_letra.insert(clave, t.clone());
    if !i.hilo {
        i.hilo = true;
        let app = app.clone();
        std::thread::Builder::new().name("karaoke".into()).spawn(move || trabajar(app)).ok();
    }
    k.despertar.notify_all();
    t
}

/// How the lyrics of this song go (none if they were never asked for since the app started).
#[tauri::command]
pub fn karaoke_letra_estado(k: State<'_, Karaoke>, clave: String) -> Option<Trabajo> {
    k.interior.lock().unwrap().trabajos_letra.get(&clave).cloned()
}

/// Stop writing these lyrics (the separation, if it is what runs, also stops unless the karaoke's queue wants it).
#[tauri::command]
pub fn karaoke_letra_cancelar(k: State<'_, Karaoke>, clave: String) {
    let mut i = k.interior.lock().unwrap();
    i.letras.retain(|p| p.clave != clave);
    i.trabajos_letra.remove(&clave);
    let en_cola = i.cola.iter().any(|p| p.clave == clave);
    if let Some((actual, hijo)) = &i.actual {
        if actual == &clave && !en_cola {
            let _ = hijo.lock().unwrap().kill();
        }
    }
}

/// The lyrics the pack wrote for this song (its letra.json), if they are there.
#[tauri::command]
pub fn karaoke_letra_resultado<R: Runtime>(app: AppHandle<R>, clave: String) -> Option<serde_json::Value> {
    let f = canciones(&app).ok()?.join(id(&clave)).join("letra.json");
    serde_json::from_slice(&fs::read(f).ok()?).ok()
}

/// How long it took against the song's length, into the running mean the page estimates waits with.
fn aprender_velocidad<R: Runtime>(app: &AppHandle<R>, carpeta: &Path) {
    let Some(meta) = fs::read(carpeta.join("meta.json")).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()) else { return };
    let dur = meta["duracion"].as_f64().unwrap_or(0.0);
    let total: f64 = meta["tiempos"].as_object().map(|o| o.values().filter_map(|v| v.as_f64()).sum()).unwrap_or(0.0);
    if dur < 10.0 || total <= 0.0 {
        return;
    }
    let mut c = config(app);
    let v = total / dur;
    c.velocidad = Some(match c.velocidad { Some(antes) => antes * 0.7 + v * 0.3, None => v });
    let _ = guardar_config(app, &c);
}

/// The song as a file the pack can read: a song of this PC is its own file; any other (the cloud, YouTube, a music
/// server…) is fetched into `tmp` from the URL it plays from. (file, whether it is temporary)
fn obtener<R: Runtime>(app: &AppHandle<R>, url: &str, tmp: &Path) -> Result<(PathBuf, bool), String> {
    let media = ["http://media.localhost/", "media://localhost/"].iter().find_map(|b| url.strip_prefix(b));
    if let Some(ruta) = media {
        let ruta = ruta.split(['?', '#']).next().unwrap_or_default();
        let propio = match ruta.split_once('/') {
            Some(("f", id)) => crate::library::path_of(app, id),
            Some(("m", resto)) => engine::music_path(app, &crate::library::percent_decode(resto)).filter(|p| p.is_file()),
            _ => None,
        };
        if let Some(f) = propio {
            return Ok((f, false));
        }
        // with its query: YouTube's songs say there which one they are (`y/q?artist=…&title=…&d=…`)
        let pedida = media.unwrap_or_default().split('#').next().unwrap_or_default();
        por_media(app, pedida, tmp)?;
        return Ok((tmp.to_path_buf(), true));
    }
    if url.starts_with("http://") || url.starts_with("https://") {
        let res = ureq::get(url).set("User-Agent", "El-Reproductor").timeout(Duration::from_secs(300)).call()
            .map_err(|e| format!("no se pudo traer la canción ({e})"))?;
        let mut f = fs::File::create(tmp).map_err(|e| e.to_string())?;
        std::io::copy(&mut res.into_reader(), &mut f).map_err(|e| format!("la canción se cortó al traerla ({e})"))?;
        return Ok((tmp.to_path_buf(), true));
    }
    Err(format!("no sé traer esta canción ({url})"))
}

/// A song the media protocol serves by pieces (the cloud, YouTube), asked for piece after piece into `tmp`.
fn por_media<R: Runtime>(app: &AppHandle<R>, ruta: &str, tmp: &Path) -> Result<(), String> {
    let mut f = fs::File::create(tmp).map_err(|e| e.to_string())?;
    let mut hecho: u64 = 0;
    loop {
        let req = Request::builder()
            .uri(format!("http://media.localhost/{ruta}"))
            .header("range", format!("bytes={hecho}-"))
            .body(Vec::new())
            .map_err(|e| e.to_string())?;
        let res = crate::library::answer(&req, app);
        match res.status().as_u16() {
            200 => {
                f.write_all(res.body()).map_err(|e| e.to_string())?;
                return Ok(());
            }
            206 => {
                f.write_all(res.body()).map_err(|e| e.to_string())?;
                // "bytes a-b/total"
                let rango = res.headers().get("content-range").and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
                let (fin, total) = rango
                    .rsplit_once(' ')
                    .and_then(|(_, r)| r.split_once('/'))
                    .and_then(|(ab, t)| Some((ab.split_once('-')?.1.parse::<u64>().ok()?, t.parse::<u64>().ok()?)))
                    .ok_or("la canción llegó sin su tamaño")?;
                hecho = fin + 1;
                if hecho >= total || res.body().is_empty() {
                    return Ok(());
                }
            }
            416 if hecho > 0 => return Ok(()),
            code => return Err(format!("no se pudo traer la canción ({code}: {})", String::from_utf8_lossy(res.body()).chars().take(200).collect::<String>())),
        }
    }
}
