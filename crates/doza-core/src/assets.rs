//! Asset index and objects, plus legacy virtual/resources layouts.

use crate::download::Task;
use crate::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub const RESOURCES_URL: &str = "https://resources.download.minecraft.net/";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetIndex {
    pub objects: HashMap<String, AssetObject>,
    #[serde(default, rename = "virtual")]
    pub is_virtual: bool,
    #[serde(default)]
    pub map_to_resources: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetObject {
    pub hash: String,
    pub size: u64,
}

pub fn object_path(assets: &Path, hash: &str) -> PathBuf {
    assets.join("objects").join(&hash[..2]).join(hash)
}

pub fn tasks(index: &AssetIndex, assets: &Path) -> Vec<Task> {
    index
        .objects
        .values()
        .filter(|o| o.hash.len() > 2)
        .map(|o| {
            // Content-addressed: the name is the hash, so size is a cheap and
            // sufficient check. No sha1 means no rehashing on every launch.
            Task::new(
                format!("{RESOURCES_URL}{}/{}", &o.hash[..2], o.hash),
                object_path(assets, &o.hash),
            )
            .size(Some(o.size))
        })
        .collect()
}

/// Old versions read assets by name. Returns the directory to pass as
/// `game_assets`, or `None` for modern versions.
pub fn materialize_legacy(
    index: &AssetIndex,
    assets: &Path,
    index_id: &str,
    game_dir: &Path,
) -> Result<Option<PathBuf>> {
    let target = if index.map_to_resources {
        game_dir.join("resources")
    } else if index.is_virtual {
        assets.join("virtual").join(index_id)
    } else {
        return Ok(None);
    };
    for (name, obj) in &index.objects {
        if !crate::paths::is_safe_rel(name) {
            continue;
        }
        let dst = crate::paths::join_rel(&target, name);
        if dst.metadata().map(|m| m.len() == obj.size).unwrap_or(false) {
            continue;
        }
        if let Some(d) = dst.parent() {
            std::fs::create_dir_all(d)?;
        }
        let src = object_path(assets, &obj.hash);
        let _ = std::fs::remove_file(&dst);
        if std::fs::hard_link(&src, &dst).is_err() {
            std::fs::copy(&src, &dst)?;
        }
    }
    Ok(Some(target))
}
