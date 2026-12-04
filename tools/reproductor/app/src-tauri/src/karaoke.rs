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

#[derive(Default)]
struct Interior {
    cola: Vec<Pedido>,
    trabajos: HashMap<String, Trabajo>,
    /// the song being processed and the pack working on it (killed if the song leaves the queue)
    actual: Option<(String, Arc<Mutex<Child>>)>,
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
        if !claves.contains(actual.as_str()) {
            let _ = hijo.lock().unwrap().kill();
        }
    }
    let estados = pedidos.iter().map(|p| estado_de(&app, &i, &p.clave)).collect();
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

/// The thread that processes the queue: the first song not ready nor failed, one at a time, for as long as the app runs.
fn trabajar<R: Runtime>(app: AppHandle<R>) {
    let k = app.state::<Karaoke>();
    loop {
        let pedido = {
            let mut i = k.interior.lock().unwrap();
            loop {
                let instalado = exe(&app, &config(&app)).is_some();
                let siguiente = i.cola.iter().find(|p| !lista(&app, &p.clave) && !matches!(i.trabajos.get(&p.clave), Some(t) if t.estado == "error")).cloned();
                match siguiente {
                    Some(p) if instalado => break p,
                    _ => i = k.despertar.wait_timeout(i, Duration::from_secs(30)).unwrap().0,
                }
            }
        };
        let resultado = procesar(&app, &k, &pedido);
        let mut i = k.interior.lock().unwrap();
        let sigue = i.cola.iter().any(|p| p.clave == pedido.clave);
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
                continue;
            }
            Err(e) => {
                log(&app, &format!("{} ({}): {e}", pedido.titulo, pedido.clave));
                let mut t = Trabajo::nuevo(&pedido.clave, "error");
                t.error = Some(e);
                t
            }
        };
        i.trabajos.insert(pedido.clave.clone(), t.clone());
        let guardar: HashSet<String> = i.cola.iter().map(|p| id(&p.clave)).collect();
        drop(i);
        emitir(&app, &t);
        recortar(&app, &guardar);
    }
}

fn log<R: Runtime>(app: &AppHandle<R>, linea: &str) {
    if let Ok(d) = dir(app) {
        if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(d.join("karaoke.log")) {
            let _ = writeln!(f, "{linea}");
        }
    }
}

fn poner<R: Runtime>(app: &AppHandle<R>, k: &Karaoke, t: Trabajo) {
    k.interior.lock().unwrap().trabajos.insert(t.clave.clone(), t.clone());
    emitir(app, &t);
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
    let mut cmd = Command::new(&exe);
    cmd.arg("procesar").arg(&entrada).arg(&parte)
        .env("KARAOKE_PARENT_PID", std::process::id().to_string())
        .env("PYTHONIOENCODING", "utf-8")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(errores);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut hijo = cmd.spawn().map_err(|e| format!("no se pudo arrancar el paquete karaoke ({e})"))?;
    let salida = hijo.stdout.take().ok_or("sin salida")?;
    let hijo = Arc::new(Mutex::new(hijo));
    {
        let mut i = k.interior.lock().unwrap();
        // it may have left the queue while it was fetched
        if !i.cola.iter().any(|q| q.clave == p.clave) {
            let _ = hijo.lock().unwrap().kill();
        }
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
    aprender_velocidad(app, &destino);
    Ok(dispositivo)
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
        por_media(app, ruta, tmp)?;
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
