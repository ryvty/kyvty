//! Mojang version metadata: manifest, version JSON, rules, libraries and
//! `inheritsFrom` merging.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub const MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
pub const LIBRARIES_URL: &str = "https://libraries.minecraft.net/";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionManifest {
    pub latest: Latest,
    pub versions: Vec<ManifestEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Latest {
    pub release: String,
    pub snapshot: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestEntry {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
    #[serde(default)]
    pub release_time: String,
    #[serde(default)]
    pub sha1: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionJson {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inherits_from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub main_class: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minecraft_arguments: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arguments: Option<Arguments>,
    #[serde(default)]
    pub libraries: Vec<Library>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset_index: Option<AssetIndexRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assets: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub downloads: Option<VersionDownloads>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub java_version: Option<JavaVersion>,
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logging: Option<Logging>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jar: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Arguments {
    #[serde(default)]
    pub game: Vec<Argument>,
    #[serde(default)]
    pub jvm: Vec<Argument>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Argument {
    Plain(String),
    Conditional { rules: Vec<Rule>, value: ArgValue },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ArgValue {
    One(String),
    Many(Vec<String>),
}

impl ArgValue {
    pub fn to_vec(&self) -> Vec<String> {
        match self {
            ArgValue::One(s) => vec![s.clone()],
            ArgValue::Many(v) => v.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rule {
    pub action: Action,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub os: Option<OsRule>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub features: Option<HashMap<String, bool>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Allow,
    Disallow,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OsRule {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arch: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Library {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub downloads: Option<LibDownloads>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rules: Option<Vec<Rule>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub natives: Option<HashMap<String, String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extract: Option<Extract>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha1: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    /// Legacy Forge: `false` means server-only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clientreq: Option<bool>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LibDownloads {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact: Option<Artifact>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub classifiers: Option<HashMap<String, Artifact>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Artifact {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha1: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    #[serde(default)]
    pub url: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Extract {
    #[serde(default)]
    pub exclude: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetIndexRef {
    pub id: String,
    pub url: String,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
    #[serde(default)]
    pub total_size: Option<u64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VersionDownloads {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client: Option<Artifact>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JavaVersion {
    pub component: String,
    pub major_version: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Logging {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client: Option<LoggingClient>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoggingClient {
    pub argument: String,
    pub file: LoggingFile,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoggingFile {
    pub id: String,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
    pub url: String,
}

// ---------------------------------------------------------------- environment

/// What rules are evaluated against.
#[derive(Debug, Clone)]
pub struct Env {
    /// Mojang OS name: `windows`, `linux` or `osx`.
    pub os: &'static str,
    /// `x86` (32-bit), `x86_64` or `arm64`.
    pub arch: &'static str,
    pub os_version: String,
    pub features: HashMap<String, bool>,
}

impl Env {
    pub fn current() -> Self {
        let os = if cfg!(windows) {
            "windows"
        } else if cfg!(target_os = "macos") {
            "osx"
        } else {
            "linux"
        };
        let arch = if cfg!(target_arch = "x86") {
            "x86"
        } else if cfg!(target_arch = "aarch64") {
            "arm64"
        } else {
            "x86_64"
        };
        Self {
            os,
            arch,
            os_version: if cfg!(windows) {
                "10.0".into()
            } else {
                String::new()
            },
            features: HashMap::new(),
        }
    }

    pub fn windows_x64() -> Self {
        Self {
            os: "windows",
            arch: "x86_64",
            os_version: "10.0".into(),
            features: HashMap::new(),
        }
    }

    pub fn with_feature(mut self, k: &str, v: bool) -> Self {
        self.features.insert(k.into(), v);
        self
    }

    pub fn classpath_separator(&self) -> &'static str {
        if self.os == "windows" {
            ";"
        } else {
            ":"
        }
    }

    fn bits(&self) -> &'static str {
        if self.arch == "x86" {
            "32"
        } else {
            "64"
        }
    }
}

impl Rule {
    fn matches(&self, env: &Env) -> bool {
        if let Some(os) = &self.os {
            if let Some(name) = &os.name {
                if name != env.os {
                    return false;
                }
            }
            if let Some(arch) = &os.arch {
                if arch != env.arch {
                    return false;
                }
            }
            if let Some(ver) = &os.version {
                match regex::Regex::new(ver) {
                    Ok(re) if re.is_match(&env.os_version) => {}
                    _ => return false,
                }
            }
        }
        if let Some(features) = &self.features {
            for (k, want) in features {
                if env.features.get(k).copied().unwrap_or(false) != *want {
                    return false;
                }
            }
        }
        true
    }
}

/// Mojang semantics: no rules means allowed; otherwise the last matching rule
/// decides and the default is disallow.
pub fn rules_allow(rules: Option<&[Rule]>, env: &Env) -> bool {
    let Some(rules) = rules else { return true };
    if rules.is_empty() {
        return true;
    }
    let mut allowed = false;
    for r in rules {
        if r.matches(env) {
            allowed = r.action == Action::Allow;
        }
    }
    allowed
}

// ---------------------------------------------------------------------- maven

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Maven {
    pub group: String,
    pub artifact: String,
    pub version: String,
    pub classifier: Option<String>,
    pub ext: String,
}

impl Maven {
    pub fn parse(name: &str) -> Option<Self> {
        let (coords, ext) = match name.split_once('@') {
            Some((c, e)) => (c, e.to_string()),
            None => (name, "jar".to_string()),
        };
        let parts: Vec<&str> = coords.split(':').collect();
        if parts.len() < 3 || parts.iter().any(|p| p.is_empty()) {
            return None;
        }
        Some(Self {
            group: parts[0].into(),
            artifact: parts[1].into(),
            version: parts[2].into(),
            classifier: parts.get(3).map(|s| s.to_string()),
            ext,
        })
    }

    pub fn path(&self) -> String {
        let file = match &self.classifier {
            Some(c) => format!("{}-{}-{}.{}", self.artifact, self.version, c, self.ext),
            None => format!("{}-{}.{}", self.artifact, self.version, self.ext),
        };
        format!(
            "{}/{}/{}/{}",
            self.group.replace('.', "/"),
            self.artifact,
            self.version,
            file
        )
    }

    pub fn with_classifier(&self, c: &str) -> Self {
        Self {
            classifier: Some(c.into()),
            ..self.clone()
        }
    }

    /// Identity ignoring the version, used to dedupe merged libraries.
    pub fn key(&self) -> String {
        format!(
            "{}:{}:{}",
            self.group,
            self.artifact,
            self.classifier.as_deref().unwrap_or("")
        )
    }
}

// ----------------------------------------------------------------- libraries

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LibKind {
    Classpath,
    Native { exclude: Vec<String> },
}

#[derive(Debug, Clone)]
pub struct ResolvedLib {
    /// Relative path inside `libraries/`, forward slashes.
    pub path: String,
    /// Empty when the file is generated locally (Forge processors).
    pub url: Option<String>,
    pub sha1: Option<String>,
    pub size: Option<u64>,
    pub kind: LibKind,
}

pub fn normalize_url(url: &str) -> String {
    let url = url.replace(
        "http://files.minecraftforge.net/maven/",
        "https://maven.minecraftforge.net/",
    );
    let url = url.replace(
        "https://files.minecraftforge.net/maven/",
        "https://maven.minecraftforge.net/",
    );
    match url.strip_prefix("http://") {
        Some(rest) => format!("https://{rest}"),
        None => url,
    }
}

fn artifact_to_lib(a: &Artifact, fallback_path: String, kind: LibKind) -> ResolvedLib {
    ResolvedLib {
        path: a
            .path
            .clone()
            .filter(|p| !p.is_empty())
            .unwrap_or(fallback_path),
        url: (!a.url.is_empty()).then(|| normalize_url(&a.url)),
        sha1: a.sha1.clone(),
        size: a.size,
        kind,
    }
}

/// Turns the library list into concrete files for this environment.
pub fn resolve_libraries(v: &VersionJson, env: &Env) -> Vec<ResolvedLib> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for lib in &v.libraries {
        if !rules_allow(lib.rules.as_deref(), env) || lib.clientreq == Some(false) {
            continue;
        }
        let Some(maven) = Maven::parse(&lib.name) else {
            continue;
        };

        let native_classifier = lib
            .natives
            .as_ref()
            .and_then(|n| n.get(env.os))
            .map(|c| c.replace("${arch}", env.bits()));

        if let Some(classifier) = &native_classifier {
            let exclude = lib
                .extract
                .as_ref()
                .map(|e| e.exclude.clone())
                .unwrap_or_default();
            let kind = LibKind::Native { exclude };
            let fallback = maven.with_classifier(classifier).path();
            let native = lib
                .downloads
                .as_ref()
                .and_then(|d| d.classifiers.as_ref())
                .and_then(|c| c.get(classifier))
                .map(|a| artifact_to_lib(a, fallback.clone(), kind.clone()))
                .unwrap_or_else(|| ResolvedLib {
                    url: Some(format!(
                        "{}{}",
                        normalize_url(lib.url.as_deref().unwrap_or(LIBRARIES_URL)),
                        fallback
                    )),
                    path: fallback,
                    sha1: None,
                    size: None,
                    kind,
                });
            if seen.insert(native.path.clone()) {
                out.push(native);
            }
        }

        let artifact = lib.downloads.as_ref().and_then(|d| d.artifact.as_ref());
        let classpath = match artifact {
            Some(a) => Some(artifact_to_lib(a, maven.path(), LibKind::Classpath)),
            // Legacy native-only entries (lwjgl-platform) have no main jar.
            None if native_classifier.is_some() => None,
            None if lib.downloads.is_some() => None,
            None => {
                let base = normalize_url(lib.url.as_deref().unwrap_or(LIBRARIES_URL));
                let base = if base.ends_with('/') {
                    base
                } else {
                    format!("{base}/")
                };
                Some(ResolvedLib {
                    url: Some(format!("{base}{}", maven.path())),
                    path: maven.path(),
                    sha1: lib.sha1.clone(),
                    size: lib.size,
                    kind: LibKind::Classpath,
                })
            }
        };
        if let Some(l) = classpath {
            if seen.insert(l.path.clone()) {
                out.push(l);
            }
        }
    }
    out
}

// -------------------------------------------------------------------- merging

/// Merges a child profile (Fabric, Forge, ...) on top of its parent. Child
/// libraries win over parent libraries with the same group/artifact/classifier.
pub fn merge(child: &VersionJson, parent: &VersionJson) -> VersionJson {
    let mut keys = HashSet::new();
    let mut libraries = Vec::new();
    for lib in &child.libraries {
        keys.insert(lib_key(lib));
        libraries.push(lib.clone());
    }
    for lib in &parent.libraries {
        if !keys.contains(&lib_key(lib)) {
            libraries.push(lib.clone());
        }
    }

    let arguments = match (&child.arguments, &parent.arguments) {
        (None, None) => None,
        (c, p) => {
            let mut a = p.clone().unwrap_or_default();
            if let Some(c) = c {
                a.game.extend(c.game.iter().cloned());
                a.jvm.extend(c.jvm.iter().cloned());
            }
            Some(a)
        }
    };

    VersionJson {
        id: child.id.clone(),
        inherits_from: parent.inherits_from.clone(),
        main_class: child
            .main_class
            .clone()
            .or_else(|| parent.main_class.clone()),
        minecraft_arguments: child
            .minecraft_arguments
            .clone()
            .or_else(|| parent.minecraft_arguments.clone()),
        arguments,
        libraries,
        asset_index: child
            .asset_index
            .clone()
            .or_else(|| parent.asset_index.clone()),
        assets: child.assets.clone().or_else(|| parent.assets.clone()),
        downloads: child.downloads.clone().or_else(|| parent.downloads.clone()),
        java_version: child
            .java_version
            .clone()
            .or_else(|| parent.java_version.clone()),
        kind: child.kind.clone().or_else(|| parent.kind.clone()),
        logging: child.logging.clone().or_else(|| parent.logging.clone()),
        jar: child
            .jar
            .clone()
            .or_else(|| parent.jar.clone())
            .or_else(|| Some(parent.id.clone())),
    }
}

fn lib_key(lib: &Library) -> String {
    match Maven::parse(&lib.name) {
        // Native-bearing legacy entries share coordinates with plain ones only
        // when they are the same library, so the key is good enough.
        Some(m) => m.key(),
        None => lib.name.clone(),
    }
}

/// Java runtime component for a version; very old versions have none.
pub fn java_component(v: &VersionJson) -> (String, u32) {
    match &v.java_version {
        Some(j) => (j.component.clone(), j.major_version),
        None => ("jre-legacy".into(), 8),
    }
}
