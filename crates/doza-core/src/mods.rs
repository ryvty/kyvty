//! Installed content of an instance: reading mod metadata straight from the
//! jars (Fabric, Quilt, Forge, NeoForge, legacy mcmod.info) and toggling.

use crate::{Error, Result};
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModInfo {
    pub file: String,
    pub enabled: bool,
    pub size: u64,
    pub id: Option<String>,
    pub name: String,
    pub version: Option<String>,
    pub description: Option<String>,
    pub authors: Vec<String>,
    pub loader: Option<String>,
    pub icon: Option<String>,
    /// Modrinth project, when the file was installed through Doza.
    pub project_id: Option<String>,
}

/// Remembers which Modrinth project each file came from.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ContentIndex {
    #[serde(default)]
    pub files: HashMap<String, IndexEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexEntry {
    pub project_id: String,
    pub version_id: String,
    #[serde(default)]
    pub sha1: Option<String>,
}

impl ContentIndex {
    fn path(dir: &Path) -> PathBuf {
        dir.join(".doza-index.json")
    }
    pub fn load(dir: &Path) -> Self {
        std::fs::read(Self::path(dir))
            .ok()
            .and_then(|d| serde_json::from_slice(&d).ok())
            .unwrap_or_default()
    }
    pub fn save(&self, dir: &Path) -> Result<()> {
        std::fs::create_dir_all(dir)?;
        std::fs::write(Self::path(dir), serde_json::to_vec_pretty(self)?)?;
        Ok(())
    }
    pub fn has_project(&self, project: &str) -> Option<&str> {
        self.files
            .iter()
            .find(|(_, e)| e.project_id == project)
            .map(|(f, _)| f.as_str())
    }
}

fn read_entry<R: Read + std::io::Seek>(
    zip: &mut zip::ZipArchive<R>,
    name: &str,
    max: u64,
) -> Option<Vec<u8>> {
    let mut e = zip.by_name(name.trim_start_matches('/')).ok()?;
    if e.size() > max {
        return None;
    }
    let mut buf = Vec::with_capacity(e.size() as usize);
    e.read_to_end(&mut buf).ok()?;
    Some(buf)
}

fn icon<R: Read + std::io::Seek>(
    zip: &mut zip::ZipArchive<R>,
    path: Option<&str>,
) -> Option<String> {
    let path = path?;
    let bytes = read_entry(zip, path, 512 * 1024)?;
    let mime = if path.ends_with(".jpg") || path.ends_with(".jpeg") {
        "image/jpeg"
    } else {
        "image/png"
    };
    Some(format!(
        "data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

fn str_of(v: &Value) -> Option<String> {
    v.as_str().map(str::to_owned).filter(|s| !s.is_empty())
}

fn people(v: &Value) -> Vec<String> {
    match v {
        Value::Array(a) => a
            .iter()
            .filter_map(|p| match p {
                Value::String(s) => Some(s.clone()),
                Value::Object(o) => o.get("name").and_then(str_of),
                _ => None,
            })
            .collect(),
        Value::Object(o) => o.keys().cloned().collect(),
        Value::String(s) => s
            .split(',')
            .map(|x| x.trim().to_string())
            .filter(|x| !x.is_empty())
            .collect(),
        _ => vec![],
    }
}

fn fabric_icon(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Object(o) => o
            .iter()
            .filter_map(|(k, p)| Some((k.parse::<i64>().unwrap_or(0), p.as_str()?)))
            .min_by_key(|(size, _)| (size - 128).abs())
            .map(|(_, p)| p.to_string()),
        _ => None,
    }
}

fn manifest_version<R: Read + std::io::Seek>(zip: &mut zip::ZipArchive<R>) -> Option<String> {
    let m = read_entry(zip, "META-INF/MANIFEST.MF", 64 * 1024)?;
    String::from_utf8_lossy(&m).lines().find_map(|l| {
        l.strip_prefix("Implementation-Version:")
            .map(|v| v.trim().to_string())
    })
}

/// Reads mod metadata from a jar. Unknown formats still get a name.
pub fn read_mod(path: &Path) -> Result<ModInfo> {
    let file_name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let enabled = !file_name.ends_with(".disabled");
    let size = std::fs::metadata(path)?.len();
    let stem = file_name
        .trim_end_matches(".disabled")
        .trim_end_matches(".jar")
        .trim_end_matches(".zip")
        .to_string();
    let mut info = ModInfo {
        file: file_name.clone(),
        enabled,
        size,
        name: stem,
        ..Default::default()
    };
    let Ok(f) = std::fs::File::open(path) else {
        return Ok(info);
    };
    let Ok(mut zip) = zip::ZipArchive::new(f) else {
        return Ok(info);
    };

    if let Some(raw) = read_entry(&mut zip, "fabric.mod.json", 1 << 20) {
        // Some mods ship JSON with raw newlines inside strings.
        let text = String::from_utf8_lossy(&raw).replace(['\n', '\r', '\t'], " ");
        if let Ok(v) = serde_json::from_str::<Value>(&text) {
            info.loader = Some("fabric".into());
            info.id = str_of(&v["id"]);
            info.name = str_of(&v["name"])
                .or_else(|| info.id.clone())
                .unwrap_or(info.name);
            info.version = str_of(&v["version"]);
            info.description = str_of(&v["description"]);
            info.authors = people(&v["authors"]);
            info.icon = icon(&mut zip, fabric_icon(&v["icon"]).as_deref());
            return Ok(info);
        }
    }
    if let Some(raw) = read_entry(&mut zip, "quilt.mod.json", 1 << 20) {
        if let Ok(v) = serde_json::from_slice::<Value>(&raw) {
            let q = &v["quilt_loader"];
            let m = &q["metadata"];
            info.loader = Some("quilt".into());
            info.id = str_of(&q["id"]);
            info.name = str_of(&m["name"])
                .or_else(|| info.id.clone())
                .unwrap_or(info.name);
            info.version = str_of(&q["version"]);
            info.description = str_of(&m["description"]);
            info.authors = people(&m["contributors"]);
            info.icon = icon(&mut zip, fabric_icon(&m["icon"]).as_deref());
            return Ok(info);
        }
    }
    for (file, loader) in [
        ("META-INF/neoforge.mods.toml", "neoforge"),
        ("META-INF/mods.toml", "forge"),
    ] {
        let Some(raw) = read_entry(&mut zip, file, 1 << 20) else {
            continue;
        };
        let Ok(t) = toml::from_str::<toml::Value>(&String::from_utf8_lossy(&raw)) else {
            continue;
        };
        let Some(m) = t
            .get("mods")
            .and_then(|m| m.as_array())
            .and_then(|a| a.first())
        else {
            continue;
        };
        let get = |k: &str| {
            m.get(k)
                .and_then(|v| v.as_str())
                .map(str::to_owned)
                .filter(|s| !s.is_empty())
        };
        info.loader = Some(loader.into());
        info.id = get("modId");
        info.name = get("displayName")
            .or_else(|| info.id.clone())
            .unwrap_or(info.name);
        info.version = get("version");
        if info.version.as_deref().is_some_and(|v| v.contains("${")) {
            info.version = manifest_version(&mut zip);
        }
        info.description = get("description").map(|d| d.trim().to_string());
        info.authors = get("authors")
            .map(|a| people(&Value::String(a)))
            .unwrap_or_default();
        let logo = get("logoFile").or_else(|| {
            t.get("logoFile")
                .and_then(|v| v.as_str())
                .map(str::to_owned)
        });
        info.icon = icon(&mut zip, logo.as_deref());
        return Ok(info);
    }
    if let Some(raw) = read_entry(&mut zip, "mcmod.info", 1 << 20) {
        let text = String::from_utf8_lossy(&raw).replace(['\n', '\r', '\t'], " ");
        if let Ok(v) = serde_json::from_str::<Value>(&text) {
            let first = match &v {
                Value::Array(a) => a.first().cloned(),
                Value::Object(o) => o
                    .get("modList")
                    .and_then(|l| l.as_array())
                    .and_then(|a| a.first().cloned()),
                _ => None,
            };
            if let Some(m) = first {
                info.loader = Some("forge".into());
                info.id = str_of(&m["modid"]);
                info.name = str_of(&m["name"])
                    .or_else(|| info.id.clone())
                    .unwrap_or(info.name);
                info.version = str_of(&m["version"]);
                info.description = str_of(&m["description"]);
                info.authors = people(&m["authorList"]);
                info.icon = icon(&mut zip, m["logoFile"].as_str());
            }
        }
    }
    Ok(info)
}

/// Every jar in `dir`, sorted by name. Reads jars on all cores.
pub fn scan(dir: &Path) -> Vec<ModInfo> {
    let index = ContentIndex::load(dir);
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let n = p
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase();
            p.is_file()
                && [".jar", ".zip", ".jar.disabled", ".zip.disabled"]
                    .iter()
                    .any(|ext| n.ends_with(ext))
        })
        .collect();
    files.sort();
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .min(12);
    let chunk = files.len().div_ceil(threads).max(1);
    let mut out: Vec<ModInfo> = std::thread::scope(|s| {
        let hs: Vec<_> = files
            .chunks(chunk)
            .map(|part| {
                s.spawn(move || {
                    part.iter()
                        .filter_map(|p| read_mod(p).ok())
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        hs.into_iter()
            .flat_map(|h| h.join().unwrap_or_default())
            .collect()
    });
    for m in &mut out {
        let key = m.file.trim_end_matches(".disabled");
        m.project_id = index.files.get(key).map(|e| e.project_id.clone());
    }
    out.sort_by_key(|m| m.name.to_lowercase());
    out
}

fn safe_name(file: &str) -> Result<()> {
    if file.is_empty() || file.contains(['/', '\\']) || file.contains("..") {
        return Err(Error::other("bad file name"));
    }
    Ok(())
}

/// Enables or disables a jar by adding or removing `.disabled`.
pub fn set_enabled(dir: &Path, file: &str, enabled: bool) -> Result<String> {
    safe_name(file)?;
    let base = file.trim_end_matches(".disabled");
    let target = if enabled {
        base.to_string()
    } else {
        format!("{base}.disabled")
    };
    if target != file {
        std::fs::rename(dir.join(file), dir.join(&target))?;
    }
    Ok(target)
}

pub fn remove(dir: &Path, file: &str) -> Result<()> {
    safe_name(file)?;
    std::fs::remove_file(dir.join(file))?;
    let mut index = ContentIndex::load(dir);
    if index
        .files
        .remove(file.trim_end_matches(".disabled"))
        .is_some()
    {
        index.save(dir)?;
    }
    Ok(())
}
