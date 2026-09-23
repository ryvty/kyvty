//! Java runtimes: Mojang's official builds, downloaded on demand, plus
//! detection of Java already installed on the machine.

use crate::download::{self, ProgressFn, Task, Verified};
use crate::{http, Error, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

pub const RUNTIMES_URL: &str = "https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";

pub fn platform_key() -> &'static str {
    if cfg!(windows) {
        if cfg!(target_arch = "aarch64") {
            "windows-arm64"
        } else if cfg!(target_arch = "x86") {
            "windows-x86"
        } else {
            "windows-x64"
        }
    } else if cfg!(target_os = "macos") {
        if cfg!(target_arch = "aarch64") {
            "mac-os-arm64"
        } else {
            "mac-os"
        }
    } else if cfg!(target_arch = "x86") {
        "linux-i386"
    } else {
        "linux"
    }
}

type AllRuntimes = HashMap<String, HashMap<String, Vec<RuntimeEntry>>>;

#[derive(Debug, Deserialize)]
struct RuntimeEntry {
    manifest: ManifestRef,
    version: RuntimeVersion,
}

#[derive(Debug, Deserialize)]
struct ManifestRef {
    url: String,
}

#[derive(Debug, Deserialize)]
struct RuntimeVersion {
    name: String,
}

#[derive(Debug, Deserialize)]
struct RuntimeManifest {
    files: HashMap<String, RuntimeFile>,
}

#[derive(Debug, Deserialize)]
struct RuntimeFile {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    executable: bool,
    #[serde(default)]
    downloads: Option<RuntimeDownloads>,
    #[serde(default)]
    target: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RuntimeDownloads {
    raw: RuntimeRaw,
}

#[derive(Debug, Deserialize)]
struct RuntimeRaw {
    sha1: String,
    size: u64,
    url: String,
}

/// Path of the java binary inside a runtime directory.
pub fn java_in(dir: &Path) -> PathBuf {
    let bin = if cfg!(target_os = "macos") {
        dir.join("jre.bundle/Contents/Home/bin")
    } else {
        dir.join("bin")
    };
    bin.join(if cfg!(windows) { "java.exe" } else { "java" })
}

/// Makes sure a Mojang runtime component is installed and returns its java.
pub async fn ensure_runtime(
    c: &Client,
    runtimes: &Path,
    cache: &Path,
    component: &str,
    concurrency: usize,
    verified: &Arc<Verified>,
    progress: &ProgressFn,
) -> Result<PathBuf> {
    let dir = runtimes.join(component);
    let marker = dir.join(".doza-complete");
    let java = java_in(&dir);
    if marker.exists() && java.exists() {
        return Ok(java);
    }

    let all: AllRuntimes = http::cached_json(
        c,
        RUNTIMES_URL,
        &cache.join("java-runtimes.json"),
        Duration::from_secs(24 * 3600),
    )
    .await?;
    let entry = all
        .get(platform_key())
        .and_then(|p| p.get(component))
        .and_then(|v| v.first())
        .ok_or_else(|| {
            Error::NotFound(format!("Java runtime {component} for {}", platform_key()))
        })?;
    let manifest: RuntimeManifest = http::get_json(c, &entry.manifest.url).await?;

    let mut tasks = Vec::new();
    let mut executables = Vec::new();
    let mut links = Vec::new();
    for (name, f) in &manifest.files {
        if !crate::paths::is_safe_rel(name) {
            continue;
        }
        let path = crate::paths::join_rel(&dir, name);
        match f.kind.as_str() {
            "directory" => std::fs::create_dir_all(&path)?,
            "file" => {
                if let Some(d) = &f.downloads {
                    tasks.push(
                        Task::new(&d.raw.url, &path)
                            .sha1(Some(d.raw.sha1.clone()))
                            .size(Some(d.raw.size)),
                    );
                    if f.executable {
                        executables.push(path);
                    }
                }
            }
            "link" => {
                if let Some(t) = &f.target {
                    links.push((path, t.clone()));
                }
            }
            _ => {}
        }
    }
    download::download_all(c, tasks, concurrency, verified, "java", progress).await?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for p in executables {
            let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755));
        }
        for (p, target) in links {
            let _ = std::fs::remove_file(&p);
            let _ = std::os::unix::fs::symlink(target, &p);
        }
    }
    #[cfg(not(unix))]
    let _ = (executables, links);

    std::fs::write(&marker, &entry.version.name)?;
    Ok(java)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemJava {
    pub path: String,
    pub version: String,
    pub major: u32,
}

/// Parses `java -version` output into (full version, major).
pub fn parse_version(output: &str) -> Option<(String, u32)> {
    let re = regex::Regex::new(r#"version "([^"]+)""#).ok()?;
    let v = re.captures(output)?.get(1)?.as_str().to_string();
    let mut parts = v.split(['.', '_', '-', '+']);
    let first: u32 = parts.next()?.parse().ok()?;
    let major = if first == 1 {
        parts.next()?.parse().ok()?
    } else {
        first
    };
    Some((v, major))
}

pub async fn probe(java: &Path) -> Option<SystemJava> {
    let mut cmd = tokio::process::Command::new(java);
    cmd.arg("-version");
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000);
    let out = tokio::time::timeout(Duration::from_secs(5), cmd.output())
        .await
        .ok()?
        .ok()?;
    let text =
        String::from_utf8_lossy(&out.stderr).to_string() + &String::from_utf8_lossy(&out.stdout);
    let (version, major) = parse_version(&text)?;
    Some(SystemJava {
        path: java.to_string_lossy().to_string(),
        version,
        major,
    })
}

/// Looks for Java in JAVA_HOME, PATH and the usual install folders.
pub async fn detect() -> Vec<SystemJava> {
    let exe = if cfg!(windows) { "java.exe" } else { "java" };
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(home) = std::env::var("JAVA_HOME") {
        candidates.push(Path::new(&home).join("bin").join(exe));
    }
    if let Some(path) = std::env::var_os("PATH") {
        for d in std::env::split_paths(&path) {
            candidates.push(d.join(exe));
        }
    }
    let roots: Vec<PathBuf> = if cfg!(windows) {
        ["ProgramFiles", "ProgramFiles(x86)"]
            .iter()
            .filter_map(std::env::var_os)
            .flat_map(|pf| {
                [
                    "Java",
                    "Eclipse Adoptium",
                    "Zulu",
                    "Microsoft",
                    "BellSoft",
                    "Amazon Corretto",
                ]
                .iter()
                .map(move |v| Path::new(&pf).join(v))
            })
            .collect()
    } else {
        vec![
            "/usr/lib/jvm".into(),
            "/Library/Java/JavaVirtualMachines".into(),
        ]
    };
    for root in roots {
        if let Ok(rd) = std::fs::read_dir(root) {
            for e in rd.flatten() {
                candidates.push(e.path().join("bin").join(exe));
                candidates.push(e.path().join("Contents/Home/bin").join(exe));
            }
        }
    }

    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for c in candidates {
        let Ok(real) = std::fs::canonicalize(&c) else {
            continue;
        };
        if !seen.insert(real.clone()) {
            continue;
        }
        if let Some(j) = probe(&c).await {
            out.push(j);
        }
    }
    out.sort_by(|a, b| b.major.cmp(&a.major));
    out
}
