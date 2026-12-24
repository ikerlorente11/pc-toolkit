//! The cloud: El Archivador is OpenCloud, spoken to through its spaces WebDAV (`/dav/spaces/<space>/<path>`), TUS
//! for big uploads, Graph for the user and their spaces, and `auth-app` for the app password the app keeps.
//!
//! What this relies on (checked against OpenCloud 9.1.1):
//! - a folder's etag changes when anything inside it changes, up to the space's root: one PROPFIND of the root says
//!   whether anything changed at all, and only the folders whose etag changed need listing again;
//! - `oc:fileid` stays the same through a MOVE (a rename is seen as one, not as a delete and a new file);
//! - files carry their SHA1 in `oc:checksums` (two copies are the same without downloading either);
//! - `If-Match` on a PUT answers 412 if the file changed meanwhile; `X-OC-Mtime` (PUT) and the TUS `mtime` set the
//!   file's date; `Depth: infinity` is refused (400), so trees are walked a level at a time;
//! - a TUS upload can be cut and resumed: HEAD of its address says how far it got.
//!
//! Requests bigger than ~100 MB are cut by Cloudflare in front of the drive (413): single PUTs up to 90 MB, TUS in
//! 10 MB pieces above that.

use std::io::Read;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;
#[cfg(debug_assertions)]
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Serialize;

/// Single PUTs up to this size; TUS above (Cloudflare refuses requests over 100 MB).
static PUT_MAX: AtomicU64 = AtomicU64::new(90 << 20);
/// The size of each TUS piece.
static CHUNK: AtomicU64 = AtomicU64::new(10 << 20);

pub fn single_put_max() -> u64 {
    PUT_MAX.load(Ordering::Relaxed)
}

pub fn tus_chunk() -> usize {
    CHUNK.load(Ordering::Relaxed) as usize
}

/// Smaller sizes, so the tests go through TUS with small files.
#[cfg(test)]
pub fn set_limits(put_max: u64, chunk: u64) {
    PUT_MAX.store(put_max, Ordering::Relaxed);
    CHUNK.store(chunk, Ordering::Relaxed);
}

/// El Archivador's own properties: a folder's icon (`icon`, an id of the page's folderIcons.ts; the same on the web,
/// the desktop and the phone, kept on the folder so every device sees it).
pub const ARCHIVADOR_NS: &str = "http://elarchivador.pistation.dev/ns";
const PROPFIND_BODY: &str = r#"<?xml version="1.0"?><d:propfind xmlns:d="DAV:" xmlns:oc="http://owncloud.org/ns" xmlns:a="http://elarchivador.pistation.dev/ns"><d:prop><d:resourcetype/><d:getcontentlength/><d:getlastmodified/><d:getetag/><oc:fileid/><oc:checksums/><oc:permissions/><oc:size/><a:icon/></d:prop></d:propfind>"#;
const ETAG_BODY: &str = r#"<?xml version="1.0"?><d:propfind xmlns:d="DAV:"><d:prop><d:getetag/></d:prop></d:propfind>"#;

#[derive(Debug, Clone, PartialEq)]
pub enum DavError {
    /// the credential was refused (revoked or expired app password)
    Auth,
    NotFound,
    /// `If-Match`/`If-None-Match` failed: it changed on the cloud meanwhile
    Changed,
    /// the folder it goes into does not exist (409)
    NoParent,
    /// the file is still being processed after its upload (425), or locked (423): later
    Busy,
    /// no permission for that (403)
    Forbidden,
    Status(u16, String),
    /// the network, the server not answering
    Net(String),
    /// this PC's side: a file that cannot be read or written
    Local(String),
    Cancelled,
}

impl DavError {
    /// Worth trying again later by itself (not something the user has to fix).
    pub fn transient(&self) -> bool {
        matches!(self, DavError::Net(_) | DavError::Busy | DavError::Changed | DavError::Local(_))
            || matches!(self, DavError::Status(code, _) if *code >= 500)
    }
}

impl std::fmt::Display for DavError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DavError::Auth => write!(f, "El Archivador no acepta la contraseña de esta app: vuelve a conectar la cuenta"),
            DavError::NotFound => write!(f, "No está en El Archivador"),
            DavError::Changed => write!(f, "Ha cambiado en El Archivador mientras tanto"),
            DavError::NoParent => write!(f, "La carpeta de destino no existe"),
            DavError::Busy => write!(f, "El Archivador aún lo está procesando"),
            DavError::Forbidden => write!(f, "No tienes permiso para eso"),
            DavError::Status(code, text) if text.is_empty() => write!(f, "El Archivador respondió {code}"),
            DavError::Status(code, text) => write!(f, "El Archivador respondió {code}: {text}"),
            DavError::Net(e) => write!(f, "Sin conexión con El Archivador ({e})"),
            DavError::Local(e) => write!(f, "{e}"),
            DavError::Cancelled => write!(f, "Cancelado"),
        }
    }
}

impl From<DavError> for String {
    fn from(e: DavError) -> String {
        e.to_string()
    }
}

pub type DavResult<T> = Result<T, DavError>;

fn from_ureq(err: ureq::Error) -> DavError {
    match err {
        ureq::Error::Status(code, res) => from_status(code, res),
        ureq::Error::Transport(t) => DavError::Net(t.to_string()),
    }
}

fn from_status(code: u16, res: ureq::Response) -> DavError {
    match code {
        401 => DavError::Auth,
        403 => DavError::Forbidden,
        404 => DavError::NotFound,
        409 => DavError::NoParent,
        412 => DavError::Changed,
        423 | 425 => DavError::Busy,
        _ => {
            let text = res.into_string().unwrap_or_default();
            // OpenCloud's WebDAV errors are XML with an <s:message>; Graph's are JSON with error.message
            let message = between(&text, "<s:message>", "</s:message>")
                .or_else(|| serde_json::from_str::<serde_json::Value>(&text).ok().and_then(|v| v["error"]["message"].as_str().map(str::to_string)))
                .unwrap_or_default();
            DavError::Status(code, message)
        }
    }
}

fn between(text: &str, open: &str, close: &str) -> Option<String> {
    let start = text.find(open)? + open.len();
    let end = text[start..].find(close)? + start;
    Some(text[start..end].to_string())
}

/// Answers from a test server with a certificate of its own (a throwaway OpenCloud): only in development builds and
/// only with `ARCHIVADOR_INSECURE=1`.
#[cfg(debug_assertions)]
#[allow(deprecated)]
mod insecure {
    use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
    use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
    use rustls::{DigitallySignedStruct, SignatureScheme};

    #[derive(Debug)]
    pub struct AnyCert;

    impl ServerCertVerifier for AnyCert {
        fn verify_server_cert(&self, _: &CertificateDer<'_>, _: &[CertificateDer<'_>], _: &ServerName<'_>, _: &[u8], _: UnixTime) -> Result<ServerCertVerified, rustls::Error> {
            Ok(ServerCertVerified::assertion())
        }
        fn verify_tls12_signature(&self, _: &[u8], _: &CertificateDer<'_>, _: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> {
            Ok(HandshakeSignatureValid::assertion())
        }
        fn verify_tls13_signature(&self, _: &[u8], _: &CertificateDer<'_>, _: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> {
            Ok(HandshakeSignatureValid::assertion())
        }
        fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
            rustls::crypto::ring::default_provider().signature_verification_algorithms.supported_schemes()
        }
    }
}

/// One agent for every request: connections to the cloud stay open between requests (a new TLS connection each
/// time costs most of a second through the tunnel).
pub fn agent() -> ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT
        .get_or_init(|| {
            #[cfg_attr(not(debug_assertions), allow(unused_mut))]
            let mut builder = ureq::AgentBuilder::new()
                .timeout_connect(Duration::from_secs(15))
                .timeout_read(Duration::from_secs(120))
                .timeout_write(Duration::from_secs(120))
                .max_idle_connections_per_host(12)
                .user_agent(if cfg!(windows) { concat!("ElArchivador/", env!("CARGO_PKG_VERSION"), " (Windows)") } else { concat!("ElArchivador/", env!("CARGO_PKG_VERSION"), " (Linux)") });
            #[cfg(debug_assertions)]
            #[allow(deprecated)]
            if std::env::var("ARCHIVADOR_INSECURE").as_deref() == Ok("1") {
                let config = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
                    .with_safe_default_protocol_versions()
                    .expect("TLS versions")
                    .dangerous()
                    .with_custom_certificate_verifier(Arc::new(insecure::AnyCert))
                    .with_no_client_auth();
                builder = builder.tls_config(Arc::new(config));
            }
            builder.build()
        })
        .clone()
}

pub fn basic(user: &str, password: &str) -> String {
    use base64::Engine;
    format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(format!("{user}:{password}")))
}

/// A path inside a space ("/a/b c") as a URL path: every segment percent-encoded.
pub fn encode_path(path: &str) -> String {
    path.split('/')
        .map(|seg| {
            seg.bytes()
                .map(|b| match b {
                    b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
                    _ => format!("%{b:02X}"),
                })
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("/")
}

pub fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(b) = u8::from_str_radix(&text[i + 1..i + 3], 16) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// "/a/b/" or "a/b" → "/a/b"; "" or "/" → "/".
pub fn clean(path: &str) -> String {
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
    format!("/{}", parts.join("/"))
}

/// "/a/b" + "c" → "/a/b/c".
pub fn join(dir: &str, name: &str) -> String {
    if dir == "/" || dir.is_empty() { format!("/{name}") } else { format!("{}/{name}", dir.trim_end_matches('/')) }
}

/// "/a/b/c" → ("/a/b", "c").
pub fn split(path: &str) -> (String, String) {
    let path = clean(path);
    match path.rfind('/') {
        Some(0) => ("/".to_string(), path[1..].to_string()),
        Some(i) => (path[..i].to_string(), path[i + 1..].to_string()),
        None => ("/".to_string(), path),
    }
}

/// A file or folder of the cloud.
#[derive(Debug, Clone, Serialize, PartialEq, Default)]
pub struct Entry {
    /// inside its space, from "/" ("/" itself is the space's root)
    pub path: String,
    pub name: String,
    pub is_dir: bool,
    /// a folder's is all that is inside it
    pub size: u64,
    /// seconds since 1970
    pub mtime: i64,
    /// without quotes
    pub etag: String,
    pub fileid: String,
    /// lowercase hex, when the cloud has it
    pub sha1: Option<String>,
    /// OpenCloud's letters: R share, D delete, N rename, V move, W write, C/K create inside…
    pub permissions: String,
    /// a folder's icon (El Archivador's property, see ARCHIVADOR_NS), "" for the plain one
    pub icon: String,
}

/// The entries of a PROPFIND answer of the spaces WebDAV, the one asked for first.
pub fn parse_propfind(xml: &str) -> Vec<Entry> {
    use quick_xml::events::Event;
    let mut reader = quick_xml::Reader::from_str(xml);
    let mut out = Vec::new();
    let mut current: Option<Entry> = None;
    let mut field = String::new();
    let mut text = String::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let name = String::from_utf8_lossy(e.local_name().as_ref()).into_owned();
                match name.as_str() {
                    "response" => current = Some(Entry::default()),
                    "collection" => {
                        if let Some(c) = current.as_mut() { c.is_dir = true }
                    }
                    _ => {}
                }
                field = name;
                text.clear();
            }
            Ok(Event::Empty(e)) => {
                if e.local_name().as_ref() == b"collection" {
                    if let Some(c) = current.as_mut() { c.is_dir = true }
                }
            }
            Ok(Event::Text(t)) => text.push_str(&t.unescape().map(|s| s.into_owned()).unwrap_or_default()),
            Ok(Event::CData(t)) => text.push_str(&String::from_utf8_lossy(&t)),
            Ok(Event::End(e)) => {
                let name = String::from_utf8_lossy(e.local_name().as_ref()).into_owned();
                if let Some(c) = current.as_mut() {
                    let value = text.trim();
                    if name == field && !value.is_empty() {
                        match name.as_str() {
                            "href" => c.path = href_path(value),
                            "getcontentlength" => c.size = value.parse().unwrap_or(c.size),
                            // a folder's size (getcontentlength is a file's)
                            "size" => {
                                if c.is_dir || c.size == 0 { c.size = value.parse().unwrap_or(c.size) }
                            }
                            "getlastmodified" => {
                                c.mtime = httpdate::parse_http_date(value)
                                    .ok()
                                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                                    .map(|d| d.as_secs() as i64)
                                    .unwrap_or(0)
                            }
                            "getetag" => c.etag = value.trim_matches('"').to_string(),
                            "fileid" => c.fileid = value.to_string(),
                            "checksum" => c.sha1 = sha1_of(value),
                            "permissions" => c.permissions = value.to_string(),
                            // only ours is asked for (PROPFIND_BODY)
                            "icon" => c.icon = value.to_string(),
                            _ => {}
                        }
                    }
                }
                if name == "response" {
                    if let Some(mut c) = current.take() {
                        c.name = split(&c.path).1;
                        out.push(c);
                    }
                }
                text.clear();
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    out
}

/// "SHA1:abc MD5:def ADLER32:01" → "abc".
fn sha1_of(checksums: &str) -> Option<String> {
    checksums
        .split_whitespace()
        .find_map(|c| c.strip_prefix("SHA1:").or_else(|| c.strip_prefix("sha1:")))
        .map(|s| s.to_ascii_lowercase())
}

/// The href of a spaces WebDAV answer ("/dav/spaces/<space id>/a%20b/") as a path inside its space ("/a b").
fn href_path(href: &str) -> String {
    let href = decode(href);
    let href = match href.find("://") {
        Some(i) => href[i + 3..].find('/').map(|j| href[i + 3 + j..].to_string()).unwrap_or_default(),
        None => href,
    };
    match href.find("/dav/spaces/") {
        Some(i) => {
            let rest = &href[i + "/dav/spaces/".len()..];
            clean(rest.find('/').map(|j| &rest[j..]).unwrap_or(""))
        }
        None => clean(&href),
    }
}

/// A space of the account: the personal one, a project, a share.
#[derive(Debug, Clone, Serialize)]
pub struct Space {
    pub id: String,
    pub name: String,
    /// personal | project | mountpoint
    pub kind: String,
    pub etag: String,
    pub used: u64,
    pub total: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Me {
    pub id: String,
    pub name: String,
    pub login: String,
}

/// How a PUT may replace what is there.
#[derive(Debug, Clone, PartialEq)]
pub enum Cond {
    /// whatever is there
    Any,
    /// only if the cloud's file is still this version
    IfMatch(String),
    /// only if there is nothing there yet
    IfNone,
}

/// What the cloud says of a file just written.
#[derive(Debug, Clone, Default)]
pub struct Written {
    pub etag: String,
    pub fileid: String,
}

/// The connection to the account: where (the address in use: at home, or the public one) and who.
#[derive(Clone)]
pub struct Conn {
    pub base: String,
    auth: String,
}

impl Conn {
    pub fn new(base: &str, user: &str, secret: &str) -> Self {
        Conn { base: base.trim_end_matches('/').to_string(), auth: basic(user, secret) }
    }

    fn req(&self, method: &str, url: &str) -> ureq::Request {
        agent().request(method, url).set("Authorization", &self.auth)
    }

    pub fn space_url(&self, space: &str, path: &str) -> String {
        format!("{}/dav/spaces/{}{}", self.base, space, encode_path(&clean(path)))
    }

    /// TUS answers with the cloud's public address: keep talking to the one in use (the one at home).
    pub fn local_url(&self, location: &str) -> String {
        let tail = match location.find("://") {
            Some(i) => location[i + 3..].find('/').map(|j| &location[i + 3 + j..]).unwrap_or("/"),
            None => location,
        };
        format!("{}/{}", self.base, tail.trim_start_matches('/'))
    }

    pub fn me(&self) -> DavResult<Me> {
        let v: serde_json::Value = self.req("GET", &format!("{}/graph/v1.0/me", self.base)).call().map_err(from_ureq)?.into_json().map_err(|e| DavError::Net(e.to_string()))?;
        Ok(Me {
            id: v["id"].as_str().unwrap_or_default().to_string(),
            name: v["displayName"].as_str().unwrap_or_default().to_string(),
            login: v["onPremisesSamAccountName"].as_str().unwrap_or_default().to_string(),
        })
    }

    pub fn spaces(&self) -> DavResult<Vec<Space>> {
        let v: serde_json::Value = self.req("GET", &format!("{}/graph/v1.0/me/drives", self.base)).call().map_err(from_ureq)?.into_json().map_err(|e| DavError::Net(e.to_string()))?;
        let mut out: Vec<Space> = v["value"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|d| matches!(d["driveType"].as_str(), Some("personal" | "project" | "mountpoint")))
            .filter(|d| d["root"]["deleted"].is_null())
            .map(|d| Space {
                id: d["id"].as_str().unwrap_or_default().to_string(),
                name: if d["driveType"] == "personal" { "Personal".to_string() } else { d["name"].as_str().unwrap_or_default().to_string() },
                kind: d["driveType"].as_str().unwrap_or_default().to_string(),
                etag: d["root"]["eTag"].as_str().unwrap_or_default().trim_matches('"').to_string(),
                used: d["quota"]["used"].as_u64().unwrap_or(0),
                total: d["quota"]["total"].as_u64().unwrap_or(0),
            })
            .collect();
        let rank = |k: &str| match k { "personal" => 0, "project" => 1, _ => 2 };
        out.sort_by(|a, b| rank(&a.kind).cmp(&rank(&b.kind)).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
        Ok(out)
    }

    /// The folder (depth 1: it and what it holds, it first) or the file (depth 0).
    pub fn propfind(&self, space: &str, path: &str, depth: u8) -> DavResult<Vec<Entry>> {
        let res = self
            .req("PROPFIND", &self.space_url(space, path))
            .set("Depth", if depth == 0 { "0" } else { "1" })
            .set("Content-Type", "application/xml; charset=utf-8")
            .send_string(PROPFIND_BODY)
            .map_err(from_ureq)?;
        let text = res.into_string().map_err(|e| DavError::Net(e.to_string()))?;
        Ok(parse_propfind(&text))
    }

    /// What is in a folder (without the folder itself).
    pub fn list(&self, space: &str, path: &str) -> DavResult<Vec<Entry>> {
        let me = clean(path);
        Ok(self.propfind(space, &me, 1)?.into_iter().filter(|e| e.path != me).collect())
    }

    pub fn stat(&self, space: &str, path: &str) -> DavResult<Option<Entry>> {
        match self.propfind(space, path, 0) {
            Ok(mut v) => Ok(v.pop()),
            Err(DavError::NotFound) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Only the etag of a folder: the cheapest way to know whether anything inside changed.
    pub fn etag(&self, space: &str, path: &str) -> DavResult<String> {
        let res = self
            .req("PROPFIND", &self.space_url(space, path))
            .set("Depth", "0")
            .set("Content-Type", "application/xml; charset=utf-8")
            .send_string(ETAG_BODY)
            .map_err(from_ureq)?;
        let text = res.into_string().map_err(|e| DavError::Net(e.to_string()))?;
        Ok(between(&text, "getetag>", "</").map(|e| e.trim_matches('"').to_string()).unwrap_or_default())
    }

    /// Makes a folder; one that already exists is fine.
    pub fn mkcol(&self, space: &str, path: &str) -> DavResult<()> {
        match self.req("MKCOL", &self.space_url(space, path)).call() {
            Ok(_) => Ok(()),
            Err(ureq::Error::Status(405, _)) => Ok(()),
            Err(e) => Err(from_ureq(e)),
        }
    }

    /// Makes a folder and those above it that are missing.
    pub fn mkcol_all(&self, space: &str, path: &str) -> DavResult<()> {
        // the space's root is always there (the cloud refuses to make it: «name must not be empty»)
        if clean(path) == "/" {
            return Ok(());
        }
        match self.mkcol(space, path) {
            Err(DavError::NoParent) => {
                let (parent, _) = split(path);
                if parent != "/" { self.mkcol_all(space, &parent)?; }
                self.mkcol(space, path)
            }
            other => other,
        }
    }

    pub fn mv(&self, space: &str, from: &str, to: &str, overwrite: bool) -> DavResult<()> {
        self.req("MOVE", &self.space_url(space, from))
            .set("Destination", &self.space_url(space, to))
            .set("Overwrite", if overwrite { "T" } else { "F" })
            .call()
            .map(|_| ())
            .map_err(from_ureq)
    }

    /// A folder's icon (an id of folderIcons.ts), kept on the folder in the cloud; "" takes it away.
    pub fn set_icon(&self, space: &str, path: &str, icon: &str) -> DavResult<()> {
        if icon.len() > 32 || !icon.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
            return Err(DavError::Status(400, "ese icono no existe".into()));
        }
        let prop = if icon.is_empty() {
            "<d:remove><d:prop><a:icon/></d:prop></d:remove>".to_string()
        } else {
            format!("<d:set><d:prop><a:icon>{icon}</a:icon></d:prop></d:set>")
        };
        let body = format!(r#"<?xml version="1.0"?><d:propertyupdate xmlns:d="DAV:" xmlns:a="{ARCHIVADOR_NS}">{prop}</d:propertyupdate>"#);
        let res = self
            .req("PROPPATCH", &self.space_url(space, path))
            .set("Content-Type", "application/xml; charset=utf-8")
            .send_string(&body)
            .map_err(from_ureq)?;
        let text = res.into_string().map_err(|e| DavError::Net(e.to_string()))?;
        // a PROPPATCH answers 207 even when the property was refused: its status is inside (a set 200, a remove 204)
        let ok = |s: &str| s.split(' ').nth(1).is_some_and(|code| code.starts_with('2'));
        match text.split("<d:status>").nth(1).and_then(|t| t.split("</d:status>").next()) {
            Some(status) if !ok(status) => Err(DavError::Status(403, format!("la nube no guardó el icono ({status})"))),
            _ => Ok(()),
        }
    }

    /// To the space's trash (it can be restored from the web).
    pub fn delete(&self, space: &str, path: &str) -> DavResult<()> {
        match self.req("DELETE", &self.space_url(space, path)).call() {
            Ok(_) | Err(ureq::Error::Status(404, _)) => Ok(()),
            Err(e) => Err(from_ureq(e)),
        }
    }

    /// The file from byte `from` on; with `if_range`, a file changed meanwhile comes whole (200 instead of 206).
    pub fn get(&self, space: &str, path: &str, from: u64, if_range: Option<&str>) -> DavResult<ureq::Response> {
        let mut req = self.req("GET", &self.space_url(space, path));
        if from > 0 {
            req = req.set("Range", &format!("bytes={from}-"));
            if let Some(etag) = if_range {
                req = req.set("If-Range", &format!("\"{etag}\""));
            }
        }
        req.call().map_err(from_ureq)
    }

    /// Writes the file in one request (up to `single_put_max()`). OpenCloud keeps the version it replaces.
    pub fn put(&self, space: &str, path: &str, body: impl Read, len: u64, mtime: i64, cond: &Cond) -> DavResult<Written> {
        let mut req = self
            .req("PUT", &self.space_url(space, path))
            .set("Content-Length", &len.to_string())
            .set("Content-Type", "application/octet-stream")
            .set("X-OC-Mtime", &mtime.to_string());
        match cond {
            Cond::Any => {}
            Cond::IfMatch(etag) => req = req.set("If-Match", &format!("\"{etag}\"")),
            Cond::IfNone => req = req.set("If-None-Match", "*"),
        }
        let res = req.send(body).map_err(from_ureq)?;
        Ok(written(&res))
    }

    /// Starts a TUS upload of `name` into the folder `parent`: its address (to send the pieces to, and to resume).
    pub fn tus_create(&self, space: &str, parent: &str, name: &str, len: u64, mtime: i64) -> DavResult<String> {
        use base64::Engine;
        let b64 = |s: &str| base64::engine::general_purpose::STANDARD.encode(s);
        let meta = format!("filename {},mtime {}", b64(name), b64(&mtime.to_string()));
        let url = format!("{}/", self.space_url(space, parent).trim_end_matches('/'));
        let res = self
            .req("POST", &url)
            .set("Tus-Resumable", "1.0.0")
            .set("Upload-Length", &len.to_string())
            .set("Upload-Metadata", &meta)
            .call()
            .map_err(from_ureq)?;
        let location = res.header("Location").ok_or_else(|| DavError::Status(res.status(), "la subida no devolvió dirección".into()))?;
        Ok(self.local_url(location))
    }

    /// How far a TUS upload got (after a cut). `NotFound`: it expired, start again.
    pub fn tus_offset(&self, url: &str) -> DavResult<u64> {
        let res = self.req("HEAD", url).set("Tus-Resumable", "1.0.0").call().map_err(from_ureq)?;
        res.header("Upload-Offset").and_then(|o| o.parse().ok()).ok_or_else(|| DavError::Status(res.status(), "sin Upload-Offset".into()))
    }

    /// Sends a piece; the new offset, and with the last piece the file's etag and id.
    pub fn tus_patch(&self, url: &str, offset: u64, piece: impl Read, len: usize) -> DavResult<(u64, Written)> {
        let res = self
            .req("PATCH", url)
            .set("Tus-Resumable", "1.0.0")
            .set("Upload-Offset", &offset.to_string())
            .set("Content-Type", "application/offset+octet-stream")
            .set("Content-Length", &len.to_string())
            .send(piece)
            .map_err(from_ureq)?;
        let next = res.header("Upload-Offset").and_then(|o| o.parse().ok()).unwrap_or(offset + len as u64);
        Ok((next, written(&res)))
    }

    /// A public link to see (and download) the file or folder, without an account.
    /// A public read-only link to a file or folder, with a password (the cloud refuses links without one).
    pub fn create_link(&self, space: &str, item: &str, password: &str) -> DavResult<String> {
        let url = format!("{}/graph/v1beta1/drives/{}/items/{}/createLink", self.base, space, item);
        let res = self
            .req("POST", &url)
            .set("Content-Type", "application/json")
            .send_string(&serde_json::json!({ "type": "view", "password": password }).to_string())
            .map_err(from_ureq)?;
        let v: serde_json::Value = res.into_json().map_err(|e| DavError::Net(e.to_string()))?;
        v["link"]["webUrl"].as_str().map(str::to_string).ok_or_else(|| DavError::Status(200, "no devolvió el enlace".into()))
    }

    /// Whether the address answers at all (short wait: it is asked before choosing the one at home).
    pub fn reachable(base: &str, wait: Duration) -> bool {
        ureq::AgentBuilder::new()
            .timeout(wait)
            .build()
            .get(&format!("{}/status.php", base.trim_end_matches('/')))
            .call()
            .is_ok()
    }
}

fn written(res: &ureq::Response) -> Written {
    Written {
        etag: res.header("OC-ETag").or_else(|| res.header("ETag")).unwrap_or_default().trim_matches('"').to_string(),
        fileid: res.header("OC-FileId").unwrap_or_default().to_string(),
    }
}

/// A new app password of the user, made by the cloud with the account's own password: what the app keeps (the
/// account's password is never kept). A year long; when it ends, the app asks for the password again.
pub fn app_password(base: &str, user: &str, password: &str, label: &str) -> DavResult<String> {
    let url = format!("{}/auth-app/tokens", base.trim_end_matches('/'));
    let res = agent()
        .post(&url)
        .set("Authorization", &basic(user, password))
        .query("label", label)
        .query("expiry", "8760h")
        .call()
        .map_err(from_ureq)?;
    let v: serde_json::Value = res.into_json().map_err(|e| DavError::Net(e.to_string()))?;
    v["token"].as_str().filter(|t| !t.is_empty()).map(str::to_string).ok_or_else(|| DavError::Status(200, "no devolvió la contraseña de aplicación".into()))
}

/// Seconds since 1970 of a file's date.
pub fn unix(t: SystemTime) -> i64 {
    match t.duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_secs() as i64,
        Err(e) => -(e.duration().as_secs() as i64),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A real answer of OpenCloud 9.1.1 (a folder with a subfolder, and a file with its checksums).
    const ANSWER: &str = r#"<d:multistatus xmlns:s="http://sabredav.org/ns" xmlns:d="DAV:" xmlns:oc="http://owncloud.org/ns"><d:response><d:href>/dav/spaces/8e18$3453/Sync/</d:href><d:propstat><d:prop><d:resourcetype><d:collection/></d:resourcetype><d:getlastmodified>Tue, 15 Dec 2026 10:42:04 GMT</d:getlastmodified><d:getetag>"2625914e"</d:getetag><oc:fileid>8e18$3453!daf7</oc:fileid><oc:permissions>RDNVCKZP</oc:permissions><oc:size>5</oc:size></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat><d:propstat><d:prop><d:getcontentlength></d:getcontentlength><oc:checksums></oc:checksums></d:prop><d:status>HTTP/1.1 404 Not Found</d:status></d:propstat></d:response><d:response><d:href>/dav/spaces/8e18$3453/Sync/sub%20dos/</d:href><d:propstat><d:prop><d:resourcetype><d:collection/></d:resourcetype><d:getlastmodified>Tue, 15 Dec 2026 10:42:04 GMT</d:getlastmodified><d:getetag>"62934d3f"</d:getetag><oc:fileid>8e18$3453!ccd2</oc:fileid><oc:permissions>RDNVCKZP</oc:permissions><oc:size>5</oc:size></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response><d:response><d:href>/dav/spaces/8e18$3453/Sync/Caf%C3%A9%20%26%20t%C3%A9.txt</d:href><d:propstat><d:prop><d:resourcetype/><d:getcontentlength>5</d:getcontentlength><d:getlastmodified>Tue, 14 Nov 2023 22:13:20 GMT</d:getlastmodified><d:getetag>"2a7ca0e2"</d:getetag><oc:fileid>8e18$3453!af92</oc:fileid><oc:checksums><oc:checksum>SHA1:63BBFEA82B8880ED33CDB762AA11FAB722A90A24 MD5:916f ADLER32:05d9</oc:checksum></oc:checksums><oc:permissions>RDNVWZP</oc:permissions></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response></d:multistatus>"#;

    #[test]
    fn reads_propfind() {
        let v = parse_propfind(ANSWER);
        assert_eq!(v.len(), 3);
        assert_eq!(v[0].path, "/Sync");
        assert!(v[0].is_dir);
        assert_eq!(v[0].size, 5);
        assert_eq!(v[0].etag, "2625914e");
        assert_eq!(v[1].path, "/Sync/sub dos");
        assert_eq!(v[1].name, "sub dos");
        let f = &v[2];
        assert_eq!(f.path, "/Sync/Café & té.txt");
        assert!(!f.is_dir);
        assert_eq!(f.size, 5);
        assert_eq!(f.mtime, 1_700_000_000);
        assert_eq!(f.fileid, "8e18$3453!af92");
        assert_eq!(f.sha1.as_deref(), Some("63bbfea82b8880ed33cdb762aa11fab722a90a24"));
        assert_eq!(f.permissions, "RDNVWZP");
    }

    /// A folder's icon, as OpenCloud 9.1.1 answers it (a dead property in El Archivador's namespace).
    #[test]
    fn reads_folder_icon() {
        let xml = r#"<d:multistatus xmlns:d="DAV:"><d:response><d:href>/dav/spaces/x$y/M%C3%BAsica/</d:href><d:propstat><d:prop><d:resourcetype><d:collection/></d:resourcetype><icon xmlns="http://elarchivador.pistation.dev/ns">music</icon></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response><d:response><d:href>/dav/spaces/x$y/Otra/</d:href><d:propstat><d:prop><d:resourcetype><d:collection/></d:resourcetype></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat><d:propstat><d:prop><icon xmlns="http://elarchivador.pistation.dev/ns"></icon></d:prop><d:status>HTTP/1.1 404 Not Found</d:status></d:propstat></d:response></d:multistatus>"#;
        let v = parse_propfind(xml);
        assert_eq!(v[0].icon, "music");
        assert_eq!(v[0].path, "/Música");
        assert_eq!(v[1].icon, "");
    }

    #[test]
    fn paths() {
        assert_eq!(clean("a//b/"), "/a/b");
        assert_eq!(clean(""), "/");
        assert_eq!(join("/", "x"), "/x");
        assert_eq!(join("/a", "x"), "/a/x");
        assert_eq!(split("/a/b/c"), ("/a/b".to_string(), "c".to_string()));
        assert_eq!(split("/c"), ("/".to_string(), "c".to_string()));
        assert_eq!(encode_path("/Música/a b&c"), "/M%C3%BAsica/a%20b%26c");
        assert_eq!(href_path("/dav/spaces/x$y/"), "/");
        assert_eq!(href_path("https://h/dav/spaces/x$y/a%20b/"), "/a b");
    }

    #[test]
    fn tus_address_goes_through_the_address_in_use() {
        let conn = Conn::new("http://192.168.1.202:8040/", "u", "p");
        assert_eq!(
            conn.local_url("https://elarchivador.pistation.dev/data/tus/abc/eyJ.x?y=1"),
            "http://192.168.1.202:8040/data/tus/abc/eyJ.x?y=1"
        );
        assert_eq!(conn.local_url("/data/tus/abc"), "http://192.168.1.202:8040/data/tus/abc");
    }
}
