//! The account: connecting (the account's password, typed once, becomes an app password of this PC, which is all
//! that is kept, in Windows' credential store or, on Linux, in a file only the user can read), and the connection everything else uses, through the address at
//! home when it answers.

use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::State;

use crate::config::Account;
use crate::dav::{self, Conn, DavError};
use crate::Core;

/// The secrets' service in the credential store; the account is `<user>@<address>`.
#[cfg(windows)]
const SERVICE: &str = "El Archivador";

fn secret_key(account: &Account) -> String {
    format!("{}@{}", account.user, account.url)
}

/// Linux: a file of its own that only the user can read. Not the desktop's wallet: without a desktop session (the Steam
/// Deck's Game Mode) nothing opens it. It is an app password: it can be revoked, and is not the account's.
#[cfg(target_os = "linux")]
fn secret_file() -> std::path::PathBuf {
    crate::linux::config_dir().join("secret.json")
}

#[cfg(target_os = "linux")]
fn secret_get(account: &Account) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(secret_file()).ok()?).ok()?;
    (v["account"].as_str()? == secret_key(account)).then(|| v["secret"].as_str().map(String::from))?
}

#[cfg(target_os = "linux")]
fn secret_set(account: &Account, secret: &str) -> Result<(), String> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let path = secret_file();
    let write = || -> std::io::Result<()> {
        std::fs::create_dir_all(path.parent().unwrap())?;
        // made again, so that it never keeps wider permissions than these
        let _ = std::fs::remove_file(&path);
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path)?;
        f.write_all(serde_json::json!({ "account": secret_key(account), "secret": secret }).to_string().as_bytes())
    };
    write().map_err(|e| format!("No se pudo guardar la contraseña: {e}"))
}

#[cfg(target_os = "linux")]
fn secret_delete(_: &Account) {
    let _ = std::fs::remove_file(secret_file());
}

#[cfg(windows)]
fn secret_get(account: &Account) -> Option<String> {
    keyring::Entry::new(SERVICE, &secret_key(account)).ok()?.get_password().ok()
}

#[cfg(windows)]
fn secret_set(account: &Account, secret: &str) -> Result<(), String> {
    keyring::Entry::new(SERVICE, &secret_key(account)).and_then(|e| e.set_password(secret)).map_err(|e| format!("No se pudo guardar la contraseña en Windows: {e}"))
}

#[cfg(windows)]
fn secret_delete(account: &Account) {
    if let Ok(e) = keyring::Entry::new(SERVICE, &secret_key(account)) {
        let _ = e.delete_credential();
    }
}

#[derive(Default)]
pub struct Cache {
    secret: Option<String>,
    /// whether the address at home answered, and when that was seen
    lan: Option<(bool, Instant)>,
    /// the app password was refused: everything waits for connecting again
    pub refused: bool,
}

#[cfg(test)]
impl Cache {
    pub fn with_secret(secret: &str) -> Self {
        Cache { secret: Some(secret.to_string()), ..Default::default() }
    }
}

/// "elarchivador.pistation.dev/" → "https://elarchivador.pistation.dev".
pub fn normalize(url: &str) -> String {
    let url = url.trim().trim_end_matches('/');
    if url.is_empty() || url.contains("://") { url.to_string() } else { format!("https://{url}") }
}

impl Core {
    /// The connection to the account, through the address at home if it answers (looked at every two minutes).
    pub fn conn(&self) -> Result<Conn, DavError> {
        let account = self.store.get().account.ok_or(DavError::Auth)?;
        let mut cache = self.account.lock().unwrap();
        if cache.refused {
            return Err(DavError::Auth);
        }
        if cache.secret.is_none() {
            cache.secret = secret_get(&account);
        }
        let secret = cache.secret.clone().ok_or(DavError::Auth)?;
        let mut base = account.url.clone();
        if let Some(lan) = account.lan_url.as_deref().filter(|l| !l.is_empty()) {
            let fresh = cache.lan.filter(|(_, at)| at.elapsed() < Duration::from_secs(120));
            let at_home = match fresh {
                Some((ok, _)) => ok,
                None => {
                    drop(cache);
                    let ok = Conn::reachable(lan, Duration::from_millis(1500));
                    cache = self.account.lock().unwrap();
                    cache.lan = Some((ok, Instant::now()));
                    ok
                }
            };
            if at_home {
                base = lan.to_string();
            }
        }
        Ok(Conn::new(&base, &account.user, &secret))
    }

    /// The cloud refused the app password: stop asking with it until the account is connected again.
    pub fn refused(&self) {
        let mut cache = self.account.lock().unwrap();
        if !cache.refused {
            cache.refused = true;
            drop(cache);
            crate::notify(self, "Hay que volver a conectar la cuenta", "El Archivador no acepta la contraseña de esta app (caducó o se revocó).");
            crate::emit_account(self);
        }
    }

    /// Wherever an error of the cloud is seen: a refused credential stops everything until connecting again.
    pub fn check(&self, err: &DavError) {
        if *err == DavError::Auth {
            self.refused();
        }
    }

    pub fn using_lan(&self) -> bool {
        let account = self.store.get().account;
        let lan = account.and_then(|a| a.lan_url).filter(|l| !l.is_empty());
        lan.is_some() && matches!(self.account.lock().unwrap().lan, Some((true, _)))
    }
}

#[derive(Serialize, Clone)]
pub struct AccountView {
    account: Option<Account>,
    /// connected and accepted (false: the app password was refused, connect again)
    ok: bool,
    /// going through the address at home now
    lan: bool,
    computer: String,
}

pub fn view(core: &Core) -> AccountView {
    let account = core.store.get().account;
    let ok = account.is_some() && !core.account.lock().unwrap().refused;
    AccountView { account, ok, lan: core.using_lan(), computer: computer() }
}

pub fn computer() -> String {
    #[cfg(target_os = "linux")]
    if let Some(name) = std::fs::read_to_string("/proc/sys/kernel/hostname").ok().map(|n| n.trim().to_string()).filter(|n| !n.is_empty()) {
        return name;
    }
    std::env::var("COMPUTERNAME").unwrap_or_else(|_| "este PC".into())
}

#[tauri::command]
pub fn account_get(core: State<'_, Arc<Core>>) -> AccountView {
    view(&core)
}

/// Connects with the account's password: the cloud makes this PC an app password of its own (it shows in the
/// web's preferences, where it can be revoked), which is what is kept.
#[tauri::command]
pub async fn account_connect(core: State<'_, Arc<Core>>, url: String, user: String, password: String, lan_url: Option<String>) -> Result<AccountView, String> {
    let core = core.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let url = normalize(&url);
        let user = user.trim().to_string();
        if url.is_empty() || user.is_empty() || password.is_empty() {
            return Err("Faltan la dirección, el usuario o la contraseña.".to_string());
        }
        let label = format!("El Archivador · {}", computer());
        let secret = match dav::app_password(&url, &user, &password, &label) {
            Ok(token) => token,
            Err(DavError::Auth) => return Err("No reconoce ese usuario o esa contraseña.".into()),
            Err(DavError::Net(e)) => return Err(format!("No se pudo llegar a {url}: {e}")),
            // a server without app passwords, or a password that is already an app password: what was typed, if it works
            Err(_) => password.clone(),
        };
        let me = Conn::new(&url, &user, &secret).me().map_err(|e| match e {
            DavError::Auth => "No reconoce ese usuario o esa contraseña.".to_string(),
            e => e.to_string(),
        })?;
        let lan_url = lan_url.map(|l| normalize(&l)).filter(|l| !l.is_empty());
        let account = Account { url, user, name: if me.name.is_empty() { me.login } else { me.name }, lan_url };
        if let Some(old) = core.store.get().account {
            secret_delete(&old);
        }
        secret_set(&account, &secret)?;
        core.store.update(|c| c.account = Some(account));
        *core.account.lock().unwrap() = Cache { secret: Some(secret), ..Default::default() };
        let _ = core.conn(); // looks at the address at home now
        crate::emit_account(&core);
        core.sync.wake_all();
        Ok(view(&core))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The address at home: kept, and looked at again now.
#[tauri::command]
pub fn account_set_lan(core: State<'_, Arc<Core>>, lan_url: Option<String>) -> AccountView {
    let lan_url = lan_url.map(|l| normalize(&l)).filter(|l| !l.is_empty());
    core.store.update(|c| {
        if let Some(a) = c.account.as_mut() {
            a.lan_url = lan_url;
        }
    });
    core.account.lock().unwrap().lan = None;
    let _ = core.conn();
    view(&core)
}

/// Forgets the account on this PC. The synced folders stay (waiting for an account) and nothing is deleted anywhere.
#[tauri::command]
pub fn account_disconnect(core: State<'_, Arc<Core>>) -> AccountView {
    core.transfers.cancel_all();
    if let Some(account) = core.store.get().account {
        secret_delete(&account);
    }
    core.store.update(|c| c.account = None);
    *core.account.lock().unwrap() = Cache::default();
    crate::emit_account(&core);
    view(&core)
}

#[cfg(test)]
mod tests {
    use super::normalize;

    #[test]
    fn addresses() {
        assert_eq!(normalize(" elarchivador.pistation.dev/ "), "https://elarchivador.pistation.dev");
        assert_eq!(normalize("http://192.168.1.202:8040"), "http://192.168.1.202:8040");
        assert_eq!(normalize(""), "");
    }
}
