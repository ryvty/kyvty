//! Mod loaders: Fabric, Quilt, Forge and NeoForge.

use crate::meta::{Maven, VersionJson};
use crate::{http, Error, Paths, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Read;
use std::path::Path;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LoaderKind {
    Vanilla,
    Fabric,
    Quilt,
    Forge,
    NeoForge,
}

impl LoaderKind {
    pub fn modrinth_name(self) -> Option<&'static str> {
        match self {
            LoaderKind::Vanilla => None,
            LoaderKind::Fabric => Some("fabric"),
            LoaderKind::Quilt => Some("quilt"),
            LoaderKind::Forge => Some("forge"),
            LoaderKind::NeoForge => Some("neoforge"),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoaderVersion {
    pub version: String,
    pub stable: bool,
}

const FABRIC_META: &str = "https://meta.fabricmc.net/v2";
const QUILT_META: &str = "https://meta.quiltmc.org/v3";
const FORGE_MAVEN: &str = "https://maven.minecraftforge.net/net/minecraftforge/forge";
const FORGE_META: &str = "https://files.minecraftforge.net/net/minecraftforge/forge";
const NEOFORGE_MAVEN: &str = "https://maven.neoforged.net/releases/net/neoforged/neoforge";
const NEOFORGE_API: &str =
    "https://maven.neoforged.net/api/maven/versions/releases/net/neoforged/neoforge";

#[derive(Deserialize)]
struct FabricLoaderEntry {
    loader: FabricLoader,
}

#[derive(Deserialize)]
struct FabricLoader {
    version: String,
    #[serde(default)]
    stable: Option<bool>,
}

#[derive(Deserialize)]
struct NeoVersions {
    versions: Vec<String>,
}

#[derive(Deserialize)]
struct ForgePromos {
    promos: HashMap<String, String>,
}

/// NeoForge versions encode the Minecraft version: `21.1.77` is for 1.21.1,
/// `20.4.237` for 1.20.4 and `21.0.x` for 1.21. From 26.x on they follow the
/// new Minecraft numbering (`26.1.0.5` is for 26.1).
pub fn neoforge_mc_version(v: &str) -> Option<String> {
    let base = v.split('-').next()?;
    let parts: Vec<u32> = base
        .split('.')
        .map(|p| p.parse().ok())
        .collect::<Option<_>>()?;
    let (major, minor) = (*parts.first()?, *parts.get(1)?);
    if major >= 26 {
        let patch = parts.get(2).copied().unwrap_or(0);
        return Some(if parts.len() >= 4 && patch != 0 {
            format!("{major}.{minor}.{patch}")
        } else {
            format!("{major}.{minor}")
        });
    }
    Some(if minor == 0 {
        format!("1.{major}")
    } else {
        format!("1.{major}.{minor}")
    })
}

/// Available loader versions for a Minecraft version, newest first.
pub async fn versions(
    c: &Client,
    cache: &Path,
    kind: LoaderKind,
    mc: &str,
) -> Result<Vec<LoaderVersion>> {
    let ttl = Duration::from_secs(30 * 60);
    match kind {
        LoaderKind::Vanilla => Ok(vec![]),
        LoaderKind::Fabric | LoaderKind::Quilt => {
            let base = if kind == LoaderKind::Fabric {
                FABRIC_META
            } else {
                QUILT_META
            };
            let url = format!("{base}/versions/loader/{mc}");
            let file = cache.join(format!("loader-{kind:?}-{mc}.json").to_lowercase());
            let list: Vec<FabricLoaderEntry> = http::cached_json(c, &url, &file, ttl).await?;
            Ok(list
                .into_iter()
                .map(|e| LoaderVersion {
                    stable: e.loader.stable.unwrap_or(!e.loader.version.contains('-')),
                    version: e.loader.version,
                })
                .collect())
        }
        LoaderKind::NeoForge => {
            let list: NeoVersions =
                http::cached_json(c, NEOFORGE_API, &cache.join("neoforge-versions.json"), ttl)
                    .await?;
            let mut out: Vec<LoaderVersion> = list
                .versions
                .into_iter()
                .filter(|v| neoforge_mc_version(v).as_deref() == Some(mc))
                .map(|v| LoaderVersion {
                    stable: !v.contains("beta") && !v.contains("alpha"),
                    version: v,
                })
                .collect();
            out.reverse();
            Ok(out)
        }
        LoaderKind::Forge => {
            let meta: HashMap<String, Vec<String>> = http::cached_json(
                c,
                &format!("{FORGE_META}/maven-metadata.json"),
                &cache.join("forge-versions.json"),
                ttl,
            )
            .await?;
            let promos: ForgePromos = http::cached_json(
                c,
                &format!("{FORGE_META}/promotions_slim.json"),
                &cache.join("forge-promos.json"),
                ttl,
            )
            .await
            .unwrap_or(ForgePromos {
                promos: HashMap::new(),
            });
            let recommended = promos.promos.get(&format!("{mc}-recommended")).cloned();
            let mut out: Vec<LoaderVersion> = meta
                .get(mc)
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .map(|full| LoaderVersion {
                    stable: recommended
                        .as_deref()
                        .is_some_and(|r| full.split('-').nth(1) == Some(r)),
                    version: full,
                })
                .collect();
            out.reverse();
            Ok(out)
        }
    }
}

/// Installs the loader profile and returns its version id. The vanilla
/// version must already be installed (the installers need its jar).
pub async fn install(
    c: &Client,
    paths: &Paths,
    kind: LoaderKind,
    mc: &str,
    loader: &str,
    java: &Path,
) -> Result<String> {
    match kind {
        LoaderKind::Vanilla => Ok(mc.to_string()),
        LoaderKind::Fabric | LoaderKind::Quilt => {
            let base = if kind == LoaderKind::Fabric {
                FABRIC_META
            } else {
                QUILT_META
            };
            let url = format!("{base}/versions/loader/{mc}/{loader}/profile/json");
            let profile: VersionJson = http::get_json(c, &url).await?;
            let id = profile.id.clone();
            let path = paths.version_json(&id);
            std::fs::create_dir_all(path.parent().unwrap())?;
            std::fs::write(&path, serde_json::to_vec_pretty(&profile)?)?;
            Ok(id)
        }
        LoaderKind::Forge => {
            let url = format!("{FORGE_MAVEN}/{loader}/forge-{loader}-installer.jar");
            run_installer(c, paths, &url, java, &["--installClient"]).await
        }
        LoaderKind::NeoForge => {
            let url = format!("{NEOFORGE_MAVEN}/{loader}/neoforge-{loader}-installer.jar");
            run_installer(
                c,
                paths,
                &url,
                java,
                &["--install-client", "--installClient"],
            )
            .await
        }
    }
}

fn read_entry(zip: &mut zip::ZipArchive<std::fs::File>, name: &str) -> Option<Vec<u8>> {
    let mut e = zip.by_name(name).ok()?;
    let mut buf = Vec::new();
    e.read_to_end(&mut buf).ok()?;
    Some(buf)
}

#[derive(Deserialize)]
struct LegacyInstallProfile {
    install: LegacyInstall,
    #[serde(rename = "versionInfo")]
    version_info: serde_json::Value,
}

#[derive(Deserialize)]
struct LegacyInstall {
    path: String,
    #[serde(rename = "filePath")]
    file_path: String,
}

/// Forge ≤ 1.12.2 installers carry everything inside the jar, so we unpack them
/// ourselves. Newer ones (and NeoForge) run headless.
async fn run_installer(
    c: &Client,
    paths: &Paths,
    url: &str,
    java: &Path,
    flags: &[&str],
) -> Result<String> {
    let tmp = paths.cache().join("installers");
    std::fs::create_dir_all(&tmp)?;
    let jar = tmp.join(url.rsplit('/').next().unwrap_or("installer.jar"));
    if !jar.exists() {
        let bytes = http::get_bytes(c, url).await?;
        let part = jar.with_extension("part");
        std::fs::write(&part, bytes)?;
        std::fs::rename(part, &jar)?;
    }
    let mut zip = zip::ZipArchive::new(std::fs::File::open(&jar)?)?;
    let profile = read_entry(&mut zip, "install_profile.json")
        .ok_or_else(|| Error::other("installer has no install_profile.json"))?;

    if let Ok(legacy) = serde_json::from_slice::<LegacyInstallProfile>(&profile) {
        let id = legacy.version_info["id"]
            .as_str()
            .ok_or_else(|| Error::other("installer version has no id"))?
            .to_string();
        let path = paths.version_json(&id);
        std::fs::create_dir_all(path.parent().unwrap())?;
        std::fs::write(&path, serde_json::to_vec_pretty(&legacy.version_info)?)?;
        let maven = Maven::parse(&legacy.install.path)
            .ok_or_else(|| Error::other("bad forge coordinates"))?;
        let dst = paths.library(&maven.path());
        std::fs::create_dir_all(dst.parent().unwrap())?;
        let data = read_entry(&mut zip, &legacy.install.file_path)
            .ok_or_else(|| Error::other("installer is missing the universal jar"))?;
        std::fs::write(dst, data)?;
        return Ok(id);
    }

    let version: serde_json::Value = serde_json::from_slice(
        &read_entry(&mut zip, "version.json")
            .ok_or_else(|| Error::other("installer has no version.json"))?,
    )?;
    let id = version["id"]
        .as_str()
        .ok_or_else(|| Error::other("installer version has no id"))?
        .to_string();
    drop(zip);

    // The installers refuse to run without a launcher profile file.
    let profiles = paths.root.join("launcher_profiles.json");
    if !profiles.exists() {
        std::fs::write(&profiles, br#"{"profiles":{}}"#)?;
    }

    let mut last_err = String::new();
    for flag in flags {
        let mut cmd = tokio::process::Command::new(java);
        cmd.arg("-jar")
            .arg(&jar)
            .arg(flag)
            .arg(&paths.root)
            .current_dir(&tmp);
        #[cfg(windows)]
        cmd.creation_flags(0x0800_0000);
        let out = cmd.output().await?;
        if out.status.success() && paths.version_json(&id).exists() {
            return Ok(id);
        }
        last_err = String::from_utf8_lossy(&out.stdout)
            .lines()
            .chain(String::from_utf8_lossy(&out.stderr).lines())
            .rev()
            .take(12)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join("\n");
    }
    Err(Error::other(format!(
        "loader installer failed:\n{last_err}"
    )))
}
