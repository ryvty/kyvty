//! Instances: separate game folders, each with its own version, loader and
//! settings. Heavy files (libraries, assets) are shared through `Paths`.

use crate::loaders::LoaderKind;
use crate::{Error, Paths, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Instance {
    pub id: String,
    pub name: String,
    pub mc_version: String,
    pub loader: LoaderKind,
    #[serde(default)]
    pub loader_version: Option<String>,
    /// Version id to launch; empty until the loader has been installed.
    #[serde(default)]
    pub version_id: String,
    #[serde(default)]
    pub created: u64,
    #[serde(default)]
    pub last_played: Option<u64>,
    #[serde(default)]
    pub playtime_secs: u64,
    #[serde(default)]
    pub memory_mb: Option<u32>,
    #[serde(default)]
    pub jvm_args: Option<String>,
    #[serde(default)]
    pub java_path: Option<String>,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub pinned: bool,
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Folder-safe id derived from the name, unique inside `instances/`.
pub fn make_id(paths: &Paths, name: &str) -> String {
    let mut base: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    while base.contains("--") {
        base = base.replace("--", "-");
    }
    let base = base.trim_matches('-');
    let base = if base.is_empty() { "instance" } else { base };
    let base: String = base.chars().take(40).collect();
    let mut id = base.clone();
    let mut n = 2;
    while paths.instances().join(&id).exists() {
        id = format!("{base}-{n}");
        n += 1;
    }
    id
}

impl Instance {
    pub fn new(
        paths: &Paths,
        name: &str,
        mc: &str,
        loader: LoaderKind,
        loader_version: Option<String>,
    ) -> Self {
        Self {
            id: make_id(paths, name),
            name: name.trim().to_string(),
            mc_version: mc.into(),
            loader,
            loader_version,
            version_id: String::new(),
            created: now(),
            last_played: None,
            playtime_secs: 0,
            memory_mb: None,
            jvm_args: None,
            java_path: None,
            width: None,
            height: None,
            pinned: false,
        }
    }

    pub fn dir(&self, paths: &Paths) -> PathBuf {
        paths.instances().join(&self.id)
    }

    pub fn game_dir(&self, paths: &Paths) -> PathBuf {
        self.dir(paths).join(".minecraft")
    }

    pub fn save(&self, paths: &Paths) -> Result<()> {
        let dir = self.dir(paths);
        std::fs::create_dir_all(self.game_dir(paths))?;
        let tmp = dir.join("instance.json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(tmp, dir.join("instance.json"))?;
        Ok(())
    }

    pub fn load(paths: &Paths, id: &str) -> Result<Self> {
        let p = paths.instances().join(id).join("instance.json");
        let data = std::fs::read(&p).map_err(|_| Error::NotFound(format!("instance {id}")))?;
        let mut inst: Instance = serde_json::from_slice(&data)?;
        inst.id = id.to_string();
        Ok(inst)
    }

    pub fn list(paths: &Paths) -> Vec<Self> {
        let mut out: Vec<Self> = std::fs::read_dir(paths.instances())
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| Self::load(paths, &e.file_name().to_string_lossy()).ok())
            .collect();
        out.sort_by(|a, b| {
            b.pinned.cmp(&a.pinned).then(
                b.last_played
                    .unwrap_or(b.created)
                    .cmp(&a.last_played.unwrap_or(a.created)),
            )
        });
        out
    }

    pub fn delete(paths: &Paths, id: &str) -> Result<()> {
        if id.is_empty() || !crate::paths::is_safe_rel(id) || id.contains(['/', '\\']) {
            return Err(Error::other("bad instance id"));
        }
        std::fs::remove_dir_all(paths.instances().join(id))?;
        Ok(())
    }

    /// Number of mod jars (enabled or not) in the instance.
    pub fn mod_count(&self, paths: &Paths) -> usize {
        std::fs::read_dir(self.game_dir(paths).join("mods"))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| {
                let n = e.file_name().to_string_lossy().to_lowercase();
                n.ends_with(".jar") || n.ends_with(".jar.disabled")
            })
            .count()
    }
}
