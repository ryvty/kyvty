//! Modrinth modpacks (`.mrpack`).

use crate::download::Task;
use crate::loaders::LoaderKind;
use crate::paths::{is_safe_rel, join_rel};
use crate::{Error, Result};
use serde::Deserialize;
use std::collections::HashMap;
use std::io::Read;
use std::path::Path;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackIndex {
    pub format_version: u32,
    pub game: String,
    pub version_id: String,
    pub name: String,
    #[serde(default)]
    pub summary: Option<String>,
    pub files: Vec<PackFile>,
    pub dependencies: HashMap<String, String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackFile {
    pub path: String,
    pub hashes: HashMap<String, String>,
    #[serde(default)]
    pub env: Option<HashMap<String, String>>,
    pub downloads: Vec<String>,
    #[serde(default)]
    pub file_size: Option<u64>,
}

pub fn read_index(pack: &Path) -> Result<PackIndex> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(pack)?)?;
    let mut e = zip
        .by_name("modrinth.index.json")
        .map_err(|_| Error::other("not a Modrinth pack: modrinth.index.json is missing"))?;
    let mut buf = Vec::new();
    e.read_to_end(&mut buf)?;
    let index: PackIndex = serde_json::from_slice(&buf)?;
    if index.game != "minecraft" {
        return Err(Error::other("this pack is not for Minecraft"));
    }
    Ok(index)
}

impl PackIndex {
    pub fn minecraft(&self) -> Result<&str> {
        self.dependencies
            .get("minecraft")
            .map(String::as_str)
            .ok_or_else(|| Error::other("pack does not say which Minecraft it needs"))
    }

    pub fn loader(&self) -> (LoaderKind, Option<String>) {
        let d = &self.dependencies;
        if let Some(v) = d.get("fabric-loader") {
            (LoaderKind::Fabric, Some(v.clone()))
        } else if let Some(v) = d.get("quilt-loader") {
            (LoaderKind::Quilt, Some(v.clone()))
        } else if let Some(v) = d.get("neoforge") {
            (LoaderKind::NeoForge, Some(v.clone()))
        } else if let Some(v) = d.get("forge") {
            // Modrinth stores just the Forge part; our ids are `mc-forge`.
            let mc = d.get("minecraft").cloned().unwrap_or_default();
            let full = if v.starts_with(&format!("{mc}-")) {
                v.clone()
            } else {
                format!("{mc}-{v}")
            };
            (LoaderKind::Forge, Some(full))
        } else {
            (LoaderKind::Vanilla, None)
        }
    }

    /// Files to download for the client side.
    pub fn tasks(&self, game_dir: &Path) -> Vec<Task> {
        self.files
            .iter()
            .filter(|f| {
                f.env
                    .as_ref()
                    .and_then(|e| e.get("client"))
                    .is_none_or(|c| c != "unsupported")
            })
            .filter(|f| is_safe_rel(&f.path))
            .filter_map(|f| {
                let url = f.downloads.first()?;
                Some(
                    Task::new(url, join_rel(game_dir, &f.path))
                        .sha1(f.hashes.get("sha1").cloned())
                        .size(f.file_size),
                )
            })
            .collect()
    }
}

/// Copies `overrides/` then `client-overrides/` into the game folder.
pub fn extract_overrides(pack: &Path, game_dir: &Path) -> Result<()> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(pack)?)?;
    for prefix in ["overrides/", "client-overrides/"] {
        for i in 0..zip.len() {
            let mut e = zip.by_index(i)?;
            let name = e.name().to_string();
            let Some(rel) = name.strip_prefix(prefix) else {
                continue;
            };
            if e.is_dir() || rel.is_empty() || !is_safe_rel(rel) {
                continue;
            }
            let out = join_rel(game_dir, rel);
            if let Some(d) = out.parent() {
                std::fs::create_dir_all(d)?;
            }
            let mut buf = Vec::with_capacity(e.size() as usize);
            e.read_to_end(&mut buf)?;
            std::fs::write(out, buf)?;
        }
    }
    Ok(())
}
