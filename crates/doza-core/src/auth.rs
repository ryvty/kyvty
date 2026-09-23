//! ely.by accounts over the Yggdrasil-compatible auth server, plus the
//! authlib-injector agent that makes the game talk to ely.by for skins and
//! multiplayer sessions.

use crate::{http, Error, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

pub const AUTHSERVER: &str = "https://authserver.ely.by/auth";
pub const AUTHLIB_LATEST: &str = "https://authlib-injector.yushi.moe/artifact/latest.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub uuid: String,
    pub name: String,
    pub client_token: String,
    #[serde(default)]
    pub added: u64,
}

#[derive(Debug, Clone)]
pub struct Session {
    pub account: Account,
    pub access_token: String,
}

// ------------------------------------------------------------------ protocol

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AuthResponse {
    access_token: String,
    client_token: String,
    selected_profile: Option<Profile>,
    #[serde(default)]
    available_profiles: Vec<Profile>,
}

#[derive(Deserialize)]
struct Profile {
    id: String,
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AuthError {
    #[serde(default)]
    error: String,
    #[serde(default)]
    error_message: String,
}

/// Turns an auth-server error body into a friendly error.
pub fn map_error(status: u16, body: &str) -> Error {
    let parsed: AuthError = serde_json::from_str(body).unwrap_or(AuthError {
        error: String::new(),
        error_message: String::new(),
    });
    let msg = parsed.error_message.clone();
    let lower = msg.to_lowercase();
    if lower.contains("two factor") || lower.contains("two-factor") {
        return Error::TwoFactorRequired;
    }
    if lower.contains("invalid credentials") || lower.contains("invalid username or password") {
        return Error::Auth("Wrong login or password.".into());
    }
    if lower.contains("account has been suspended") || lower.contains("banned") {
        return Error::Auth("This ely.by account is blocked.".into());
    }
    if lower.contains("token") && (lower.contains("invalid") || lower.contains("expired")) {
        return Error::Auth("Session expired. Sign in again.".into());
    }
    if status == 429 {
        return Error::Auth("Too many attempts. Wait a minute and try again.".into());
    }
    Error::Auth(if msg.is_empty() {
        format!("ely.by returned {status} {}", parsed.error)
            .trim()
            .to_string()
    } else {
        msg
    })
}

async fn post(c: &Client, endpoint: &str, body: serde_json::Value) -> Result<(u16, String)> {
    let r = c
        .post(format!("{AUTHSERVER}/{endpoint}"))
        .json(&body)
        .timeout(Duration::from_secs(20))
        .send()
        .await?;
    let status = r.status().as_u16();
    Ok((status, r.text().await.unwrap_or_default()))
}

fn session_from(resp: AuthResponse) -> Result<Session> {
    let profile = resp
        .selected_profile
        .or_else(|| resp.available_profiles.into_iter().next())
        .ok_or_else(|| Error::Auth("This ely.by account has no Minecraft profile.".into()))?;
    Ok(Session {
        account: Account {
            uuid: profile.id,
            name: profile.name,
            client_token: resp.client_token,
            added: crate::instance::now(),
        },
        access_token: resp.access_token,
    })
}

/// Signs in with login (nickname or e-mail) and password. When the account
/// uses 2FA, pass the current code in `totp`; without it you get
/// `Error::TwoFactorRequired`.
pub async fn login(c: &Client, login: &str, password: &str, totp: Option<&str>) -> Result<Session> {
    let password = match totp.map(str::trim).filter(|t| !t.is_empty()) {
        Some(code) => format!("{password}:{code}"),
        None => password.to_string(),
    };
    let client_token = uuid::Uuid::new_v4().simple().to_string();
    let (status, body) = post(
        c,
        "authenticate",
        json!({
            "username": login.trim(),
            "password": password,
            "clientToken": client_token,
            "requestUser": true,
        }),
    )
    .await?;
    if status != 200 {
        return Err(map_error(status, &body));
    }
    session_from(serde_json::from_str(&body)?)
}

pub async fn validate(c: &Client, access_token: &str) -> Result<bool> {
    let (status, _) = post(c, "validate", json!({ "accessToken": access_token })).await?;
    Ok(status == 200 || status == 204)
}

pub async fn refresh(c: &Client, s: &Session) -> Result<Session> {
    let (status, body) = post(
        c,
        "refresh",
        json!({
            "accessToken": s.access_token,
            "clientToken": s.account.client_token,
            "requestUser": true,
        }),
    )
    .await?;
    if status != 200 {
        return Err(map_error(status, &body));
    }
    let mut fresh = session_from(serde_json::from_str(&body)?)?;
    fresh.account.added = s.account.added;
    Ok(fresh)
}

pub async fn invalidate(c: &Client, s: &Session) {
    let _ = post(
        c,
        "invalidate",
        json!({ "accessToken": s.access_token, "clientToken": s.account.client_token }),
    )
    .await;
}

/// Returns a session that is valid right now, refreshing it if needed. If
/// ely.by can't be reached, the old token is used so offline play still
/// starts (the game just won't join online servers).
pub async fn ensure_valid(c: &Client, s: &Session) -> Result<Session> {
    match validate(c, &s.access_token).await {
        Ok(true) => Ok(s.clone()),
        Ok(false) => refresh(c, s).await,
        Err(Error::Http(_)) => Ok(s.clone()),
        Err(e) => Err(e),
    }
}

// ---------------------------------------------------------------- storage

/// Where access tokens live. The desktop app plugs in the OS keychain.
pub trait SecretStore: Send + Sync {
    fn get(&self, key: &str) -> Option<String>;
    fn set(&self, key: &str, value: &str) -> Result<()>;
    fn delete(&self, key: &str);
}

/// Plain JSON file; used when no keychain is available.
pub struct FileSecrets {
    path: PathBuf,
    lock: Mutex<()>,
}

impl FileSecrets {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            lock: Mutex::new(()),
        }
    }
    fn read(&self) -> HashMap<String, String> {
        std::fs::read(&self.path)
            .ok()
            .and_then(|d| serde_json::from_slice(&d).ok())
            .unwrap_or_default()
    }
    fn write(&self, m: &HashMap<String, String>) -> Result<()> {
        if let Some(d) = self.path.parent() {
            std::fs::create_dir_all(d)?;
        }
        std::fs::write(&self.path, serde_json::to_vec(m)?)?;
        Ok(())
    }
}

impl SecretStore for FileSecrets {
    fn get(&self, key: &str) -> Option<String> {
        let _g = self.lock.lock().unwrap();
        self.read().get(key).cloned()
    }
    fn set(&self, key: &str, value: &str) -> Result<()> {
        let _g = self.lock.lock().unwrap();
        let mut m = self.read();
        m.insert(key.into(), value.into());
        self.write(&m)
    }
    fn delete(&self, key: &str) {
        let _g = self.lock.lock().unwrap();
        let mut m = self.read();
        if m.remove(key).is_some() {
            let _ = self.write(&m);
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountList {
    #[serde(default)]
    pub selected: Option<String>,
    #[serde(default)]
    pub accounts: Vec<Account>,
}

pub struct Accounts {
    path: PathBuf,
    secrets: Box<dyn SecretStore>,
}

impl Accounts {
    pub fn new(path: PathBuf, secrets: Box<dyn SecretStore>) -> Self {
        Self { path, secrets }
    }

    pub fn list(&self) -> AccountList {
        std::fs::read(&self.path)
            .ok()
            .and_then(|d| serde_json::from_slice(&d).ok())
            .unwrap_or_default()
    }

    fn write(&self, l: &AccountList) -> Result<()> {
        if let Some(d) = self.path.parent() {
            std::fs::create_dir_all(d)?;
        }
        std::fs::write(&self.path, serde_json::to_vec_pretty(l)?)?;
        Ok(())
    }

    fn key(uuid: &str) -> String {
        format!("elyby:{uuid}")
    }

    pub fn save(&self, s: &Session) -> Result<()> {
        self.secrets
            .set(&Self::key(&s.account.uuid), &s.access_token)?;
        let mut l = self.list();
        l.accounts.retain(|a| a.uuid != s.account.uuid);
        l.accounts.push(s.account.clone());
        l.selected = Some(s.account.uuid.clone());
        self.write(&l)
    }

    pub fn select(&self, uuid: &str) -> Result<()> {
        let mut l = self.list();
        if !l.accounts.iter().any(|a| a.uuid == uuid) {
            return Err(Error::NotFound("account".into()));
        }
        l.selected = Some(uuid.into());
        self.write(&l)
    }

    pub fn remove(&self, uuid: &str) -> Result<Option<Session>> {
        let s = self.session(uuid);
        self.secrets.delete(&Self::key(uuid));
        let mut l = self.list();
        l.accounts.retain(|a| a.uuid != uuid);
        if l.selected.as_deref() == Some(uuid) {
            l.selected = l.accounts.first().map(|a| a.uuid.clone());
        }
        self.write(&l)?;
        Ok(s)
    }

    pub fn session(&self, uuid: &str) -> Option<Session> {
        let account = self.list().accounts.into_iter().find(|a| a.uuid == uuid)?;
        let access_token = self.secrets.get(&Self::key(uuid))?;
        Some(Session {
            account,
            access_token,
        })
    }

    pub fn selected(&self) -> Option<Session> {
        let l = self.list();
        let uuid = l
            .selected
            .or_else(|| l.accounts.first().map(|a| a.uuid.clone()))?;
        self.session(&uuid)
    }
}

// ----------------------------------------------------------- authlib-injector

#[derive(Deserialize)]
struct AuthlibLatest {
    version: String,
    download_url: String,
    checksums: HashMap<String, String>,
}

/// Downloads authlib-injector once and checks for updates at most daily.
pub async fn ensure_authlib(c: &Client, dir: &Path) -> Result<PathBuf> {
    let jar = dir.join("authlib-injector.jar");
    let stamp = dir.join("version.txt");
    let fresh = std::fs::metadata(&stamp)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|m| m.elapsed().ok())
        .is_some_and(|age| age < Duration::from_secs(24 * 3600));
    if jar.exists() && fresh {
        return Ok(jar);
    }
    let latest: AuthlibLatest = match http::get_json(c, AUTHLIB_LATEST).await {
        Ok(v) => v,
        Err(e) if jar.exists() => {
            let _ = e;
            return Ok(jar);
        }
        Err(e) => return Err(e),
    };
    let current = std::fs::read_to_string(&stamp).unwrap_or_default();
    if jar.exists() && current.trim() == latest.version {
        std::fs::write(&stamp, &latest.version)?;
        return Ok(jar);
    }
    let bytes = http::get_bytes(c, &latest.download_url).await?;
    if let Some(expected) = latest.checksums.get("sha256") {
        let got = hex::encode(Sha256::digest(&bytes));
        if !got.eq_ignore_ascii_case(expected) {
            return Err(Error::Hash("authlib-injector.jar".into()));
        }
    }
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join("authlib-injector.jar.part");
    std::fs::write(&tmp, &bytes)?;
    std::fs::rename(tmp, &jar)?;
    std::fs::write(&stamp, &latest.version)?;
    Ok(jar)
}
