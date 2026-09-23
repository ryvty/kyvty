use doza_core::auth::{Accounts, FileSecrets, SecretStore};
use doza_core::logparse::LogLine;
use doza_core::{Core, Result};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub memory_mb: u32,
    pub optimized_flags: bool,
    pub jvm_args: String,
    pub java_path: Option<String>,
    pub concurrency: u32,
    pub language: String,
    pub hide_on_launch: bool,
    pub show_snapshots: bool,
    pub last_instance: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            memory_mb: 4096,
            optimized_flags: true,
            jvm_args: String::new(),
            java_path: None,
            concurrency: 48,
            language: String::new(),
            hide_on_launch: false,
            show_snapshots: false,
            last_instance: None,
        }
    }
}

pub struct Running {
    pub kill: Option<tokio::sync::oneshot::Sender<()>>,
}

pub struct AppState {
    pub core: Arc<Core>,
    pub accounts: Accounts,
    pub settings: Mutex<Settings>,
    pub settings_path: PathBuf,
    pub running: Mutex<HashMap<String, Running>>,
    pub busy: Mutex<HashSet<String>>,
    pub logs: Mutex<HashMap<String, VecDeque<LogLine>>>,
}

pub const LOG_CAP: usize = 5000;

impl AppState {
    pub fn new(root: PathBuf) -> Self {
        let core = Arc::new(Core::new(&root));
        let settings_path = root.join("settings.json");
        let settings: Settings = std::fs::read(&settings_path)
            .ok()
            .and_then(|d| serde_json::from_slice(&d).ok())
            .unwrap_or_default();
        core.set_concurrency(settings.concurrency as usize);
        let accounts = Accounts::new(root.join("accounts.json"), secrets(&root));
        Self {
            core,
            accounts,
            settings: Mutex::new(settings),
            settings_path,
            running: Mutex::new(HashMap::new()),
            busy: Mutex::new(HashSet::new()),
            logs: Mutex::new(HashMap::new()),
        }
    }

    pub fn settings(&self) -> Settings {
        self.settings.lock().unwrap().clone()
    }

    pub fn save_settings(&self, s: Settings) -> Result<()> {
        self.core.set_concurrency(s.concurrency as usize);
        if let Some(d) = self.settings_path.parent() {
            std::fs::create_dir_all(d)?;
        }
        std::fs::write(&self.settings_path, serde_json::to_vec_pretty(&s)?)?;
        *self.settings.lock().unwrap() = s;
        Ok(())
    }
}

#[cfg(windows)]
struct Keychain {
    fallback: FileSecrets,
}

#[cfg(windows)]
impl SecretStore for Keychain {
    fn get(&self, key: &str) -> Option<String> {
        keyring::Entry::new("doza-launcher", key)
            .and_then(|e| e.get_password())
            .ok()
            .or_else(|| self.fallback.get(key))
    }
    fn set(&self, key: &str, value: &str) -> Result<()> {
        match keyring::Entry::new("doza-launcher", key).and_then(|e| e.set_password(value)) {
            Ok(()) => {
                self.fallback.delete(key);
                Ok(())
            }
            Err(_) => self.fallback.set(key, value),
        }
    }
    fn delete(&self, key: &str) {
        if let Ok(e) = keyring::Entry::new("doza-launcher", key) {
            let _ = e.delete_credential();
        }
        self.fallback.delete(key);
    }
}

fn secrets(root: &std::path::Path) -> Box<dyn SecretStore> {
    let fallback = FileSecrets::new(root.join("tokens.json"));
    #[cfg(windows)]
    return Box::new(Keychain { fallback });
    #[cfg(not(windows))]
    Box::new(fallback)
}
