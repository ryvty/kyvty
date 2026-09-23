//! Modrinth: search, install with dependencies, updates.

use crate::download::sha1_file;
use crate::mods::{ContentIndex, IndexEntry};
use crate::{http, Error, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::path::Path;

pub const API: &str = "https://api.modrinth.com/v2";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchHit {
    pub project_id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    #[serde(default)]
    pub icon_url: Option<String>,
    #[serde(default)]
    pub downloads: u64,
    #[serde(default)]
    pub follows: u64,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub display_categories: Vec<String>,
    #[serde(default)]
    pub versions: Vec<String>,
    #[serde(default)]
    pub date_modified: String,
    pub project_type: String,
    #[serde(default)]
    pub color: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub hits: Vec<SearchHit>,
    pub total_hits: u64,
    pub offset: u64,
    pub limit: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Gallery {
    pub url: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub featured: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub icon_url: Option<String>,
    #[serde(default)]
    pub downloads: u64,
    #[serde(default)]
    pub followers: u64,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub loaders: Vec<String>,
    #[serde(default)]
    pub game_versions: Vec<String>,
    #[serde(default)]
    pub gallery: Vec<Gallery>,
    #[serde(default)]
    pub source_url: Option<String>,
    #[serde(default)]
    pub issues_url: Option<String>,
    #[serde(default)]
    pub wiki_url: Option<String>,
    #[serde(default)]
    pub discord_url: Option<String>,
    pub project_type: String,
    #[serde(default)]
    pub client_side: Option<String>,
    #[serde(default)]
    pub updated: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionFile {
    pub hashes: HashMap<String, String>,
    pub url: String,
    pub filename: String,
    #[serde(default)]
    pub primary: bool,
    #[serde(default)]
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Dependency {
    #[serde(default)]
    pub version_id: Option<String>,
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub file_name: Option<String>,
    pub dependency_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Version {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub version_number: String,
    #[serde(default)]
    pub version_type: String,
    #[serde(default)]
    pub game_versions: Vec<String>,
    #[serde(default)]
    pub loaders: Vec<String>,
    #[serde(default)]
    pub date_published: String,
    #[serde(default)]
    pub downloads: u64,
    pub files: Vec<VersionFile>,
    #[serde(default)]
    pub dependencies: Vec<Dependency>,
}

impl Version {
    pub fn primary_file(&self) -> Option<&VersionFile> {
        self.files
            .iter()
            .find(|f| f.primary)
            .or_else(|| self.files.first())
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchQuery {
    #[serde(default)]
    pub query: String,
    /// `mod`, `resourcepack`, `shader` or `modpack`.
    pub project_type: String,
    #[serde(default)]
    pub loader: Option<String>,
    #[serde(default)]
    pub game_version: Option<String>,
    #[serde(default)]
    pub categories: Vec<String>,
    /// `relevance`, `downloads`, `follows`, `newest` or `updated`.
    #[serde(default)]
    pub sort: Option<String>,
    #[serde(default)]
    pub offset: u64,
    #[serde(default)]
    pub limit: Option<u64>,
}

/// Loaders whose mods run on `loader` (Quilt runs Fabric mods).
pub fn compatible_loaders(loader: &str) -> Vec<&str> {
    match loader {
        "quilt" => vec!["quilt", "fabric"],
        other => vec![other],
    }
}

pub fn facets(q: &SearchQuery) -> String {
    let mut f: Vec<Vec<String>> = vec![vec![format!("project_type:{}", q.project_type)]];
    if let Some(l) = q
        .loader
        .as_deref()
        .filter(|_| matches!(q.project_type.as_str(), "mod" | "modpack"))
    {
        f.push(
            compatible_loaders(l)
                .iter()
                .map(|l| format!("categories:{l}"))
                .collect(),
        );
    }
    if let Some(v) = &q.game_version {
        f.push(vec![format!("versions:{v}")]);
    }
    for c in &q.categories {
        f.push(vec![format!("categories:{c}")]);
    }
    serde_json::to_string(&f).unwrap_or_default()
}

pub async fn search(c: &Client, q: &SearchQuery) -> Result<SearchResult> {
    let limit = q.limit.unwrap_or(24).min(100).to_string();
    let offset = q.offset.to_string();
    let facets = facets(q);
    let index = q.sort.as_deref().unwrap_or("relevance");
    let r = c
        .get(format!("{API}/search"))
        .query(&[
            ("query", q.query.as_str()),
            ("facets", facets.as_str()),
            ("index", index),
            ("offset", offset.as_str()),
            ("limit", limit.as_str()),
        ])
        .send()
        .await?
        .error_for_status()?;
    Ok(r.json().await?)
}

pub async fn project(c: &Client, id: &str) -> Result<Project> {
    http::get_json(c, &format!("{API}/project/{id}")).await
}

pub async fn versions(
    c: &Client,
    id: &str,
    loaders: &[&str],
    game_version: Option<&str>,
) -> Result<Vec<Version>> {
    let mut req = c.get(format!("{API}/project/{id}/version"));
    if !loaders.is_empty() {
        req = req.query(&[("loaders", serde_json::to_string(loaders)?)]);
    }
    if let Some(v) = game_version {
        req = req.query(&[("game_versions", serde_json::to_string(&[v])?)]);
    }
    Ok(req.send().await?.error_for_status()?.json().await?)
}

pub async fn version(c: &Client, id: &str) -> Result<Version> {
    http::get_json(c, &format!("{API}/version/{id}")).await
}

/// Newest release (or newest anything, if there is no release).
pub fn pick_best(list: &[Version]) -> Option<&Version> {
    list.iter()
        .find(|v| v.version_type == "release")
        .or_else(|| list.first())
}

/// Folder inside the game directory for a project type.
pub fn content_dir(project_type: &str) -> &'static str {
    match project_type {
        "resourcepack" => "resourcepacks",
        "shader" => "shaderpacks",
        "datapack" => "datapacks",
        _ => "mods",
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Installed {
    pub file: String,
    pub project_id: String,
    pub version: String,
}

async fn download_file(c: &Client, f: &VersionFile, dir: &Path) -> Result<()> {
    if !crate::paths::is_safe_rel(&f.filename) || f.filename.contains(['/', '\\']) {
        return Err(Error::other("bad file name from Modrinth"));
    }
    let task = crate::download::Task::new(&f.url, dir.join(&f.filename))
        .sha1(f.hashes.get("sha1").cloned())
        .size(Some(f.size).filter(|s| *s > 0));
    crate::download::download_one(c, &task).await?;
    Ok(())
}

/// Installs a project (a specific version, or the best match) into
/// `game_dir`, pulling in required dependencies. Returns what was installed.
pub async fn install(
    c: &Client,
    game_dir: &Path,
    project_id: &str,
    version_id: Option<&str>,
    loader: Option<&str>,
    mc: &str,
) -> Result<Vec<Installed>> {
    let mut installed = Vec::new();
    let mut queue: Vec<(String, Option<String>)> =
        vec![(project_id.to_string(), version_id.map(str::to_owned))];
    let mut visited = HashSet::new();

    while let Some((pid, vid)) = queue.pop() {
        if !visited.insert(pid.clone()) {
            continue;
        }
        let v = match vid {
            Some(id) => version(c, &id).await?,
            None => {
                let loaders = loader.map(compatible_loaders).unwrap_or_default();
                let proj = project(c, &pid).await?;
                let use_loaders = if proj.project_type == "mod" {
                    loaders
                } else {
                    vec![]
                };
                let list = versions(c, &pid, &use_loaders, Some(mc)).await?;
                match pick_best(&list) {
                    Some(v) => v.clone(),
                    None if pid == project_id => {
                        return Err(Error::NotFound(format!(
                            "{} has no build for {mc}",
                            proj.title
                        )))
                    }
                    None => continue,
                }
            }
        };
        let kind = if v.loaders.iter().any(|l| l == "minecraft") {
            "resourcepack"
        } else if v
            .loaders
            .iter()
            .any(|l| ["iris", "optifine", "canvas"].contains(&l.as_str()))
        {
            "shader"
        } else if v.loaders.iter().any(|l| l == "datapack") {
            "datapack"
        } else {
            "mod"
        };
        let dir = game_dir.join(content_dir(kind));
        std::fs::create_dir_all(&dir)?;
        let mut index = ContentIndex::load(&dir);

        // Already there (maybe at another version): leave it alone.
        if pid != project_id && index.has_project(&pid).is_some() {
            continue;
        }
        let file = v
            .primary_file()
            .ok_or_else(|| Error::other("version has no files"))?
            .clone();
        if let Some(old) = index.has_project(&pid).map(str::to_owned) {
            if old != file.filename {
                let _ = std::fs::remove_file(dir.join(&old));
                let _ = std::fs::remove_file(dir.join(format!("{old}.disabled")));
                index.files.remove(&old);
            }
        }
        download_file(c, &file, &dir).await?;
        index.files.insert(
            file.filename.clone(),
            IndexEntry {
                project_id: pid.clone(),
                version_id: v.id.clone(),
                sha1: file.hashes.get("sha1").cloned(),
            },
        );
        index.save(&dir)?;
        installed.push(Installed {
            file: file.filename.clone(),
            project_id: pid.clone(),
            version: v.version_number.clone(),
        });

        for d in &v.dependencies {
            if d.dependency_type != "required" {
                continue;
            }
            if let Some(dp) = &d.project_id {
                queue.push((dp.clone(), d.version_id.clone()));
            } else if let Some(dv) = &d.version_id {
                if let Ok(dver) = version(c, dv).await {
                    queue.push((dver.project_id.clone(), Some(dver.id)));
                }
            }
        }
    }
    Ok(installed)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Update {
    pub file: String,
    pub project_id: String,
    pub current: Option<String>,
    pub latest: Version,
}

/// Finds newer versions for every jar in `dir` that Modrinth knows about,
/// including jars that were not installed through Doza.
pub async fn check_updates(
    c: &Client,
    dir: &Path,
    loader: Option<&str>,
    mc: &str,
) -> Result<Vec<Update>> {
    let files: Vec<(String, String)> = {
        let dir = dir.to_path_buf();
        tokio::task::spawn_blocking(move || {
            std::fs::read_dir(&dir)
                .into_iter()
                .flatten()
                .flatten()
                .filter_map(|e| {
                    let name = e.file_name().to_string_lossy().to_string();
                    let ok = name.ends_with(".jar") || name.ends_with(".zip");
                    ok.then(|| sha1_file(&e.path()).ok().map(|h| (h, name)))
                        .flatten()
                })
                .collect()
        })
        .await
        .map_err(|e| Error::other(e.to_string()))?
    };
    if files.is_empty() {
        return Ok(vec![]);
    }
    let hashes: Vec<&String> = files.iter().map(|(h, _)| h).collect();
    let current: HashMap<String, Version> = c
        .post(format!("{API}/version_files"))
        .json(&json!({ "hashes": hashes, "algorithm": "sha1" }))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let mut body = json!({ "hashes": hashes, "algorithm": "sha1", "game_versions": [mc] });
    if let Some(l) = loader {
        body["loaders"] = json!(compatible_loaders(l));
    }
    let latest: HashMap<String, Version> = c
        .post(format!("{API}/version_files/update"))
        .json(&body)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    let mut out = Vec::new();
    for (hash, name) in files {
        let (Some(now), Some(new)) = (current.get(&hash), latest.get(&hash)) else {
            continue;
        };
        if now.id != new.id && new.date_published > now.date_published {
            out.push(Update {
                file: name,
                project_id: new.project_id.clone(),
                current: Some(now.version_number.clone()),
                latest: new.clone(),
            });
        }
    }
    Ok(out)
}

/// Replaces `old_file` with `latest` and keeps the index in sync.
pub async fn apply_update(
    c: &Client,
    dir: &Path,
    old_file: &str,
    latest: &Version,
) -> Result<String> {
    let file = latest
        .primary_file()
        .ok_or_else(|| Error::other("version has no files"))?;
    download_file(c, file, dir).await?;
    if old_file != file.filename && !old_file.contains(['/', '\\']) {
        let _ = std::fs::remove_file(dir.join(old_file));
    }
    let mut index = ContentIndex::load(dir);
    index.files.remove(old_file);
    index.files.insert(
        file.filename.clone(),
        IndexEntry {
            project_id: latest.project_id.clone(),
            version_id: latest.id.clone(),
            sha1: file.hashes.get("sha1").cloned(),
        },
    );
    index.save(dir)?;
    Ok(file.filename.clone())
}
