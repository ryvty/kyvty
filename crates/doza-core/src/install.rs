//! The `Core` facade: installs versions, runtimes and loaders, and prepares
//! launches. Everything the desktop app calls goes through here.

use crate::assets::{self, AssetIndex};
use crate::auth::{self, Session};
use crate::download::{self, Progress, ProgressFn, Task, Verified};
use crate::instance::Instance;
use crate::launch::{self, LaunchOptions, LaunchPlan};
use crate::loaders::{self, LoaderKind};
use crate::meta::{self, Env, LibKind, VersionJson, VersionManifest};
use crate::{http, java, mrpack, natives, Error, Paths, Result};
use reqwest::Client;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

pub struct Core {
    pub paths: Paths,
    pub http: Client,
    pub env: Env,
    concurrency: AtomicUsize,
    verified: Arc<Verified>,
}

/// Per-launch settings that come from the app's global settings.
#[derive(Debug, Clone)]
pub struct GlobalLaunch {
    pub memory_mb: u32,
    pub optimized_flags: bool,
    pub jvm_args: String,
    pub java_path: Option<String>,
    pub server: Option<String>,
}

pub struct Prepared {
    pub plan: LaunchPlan,
    pub java_major: u32,
    pub session: Session,
    pub version: VersionJson,
}

impl Core {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        let paths = Paths::new(root);
        let verified = Arc::new(Verified::load(paths.cache().join("verified.json")));
        Self {
            paths,
            http: http::client(),
            env: Env::current(),
            concurrency: AtomicUsize::new(48),
            verified,
        }
    }

    pub fn set_concurrency(&self, n: usize) {
        self.concurrency.store(n.clamp(1, 256), Ordering::Relaxed);
    }

    fn conc(&self) -> usize {
        self.concurrency.load(Ordering::Relaxed)
    }

    pub async fn manifest(&self) -> Result<VersionManifest> {
        http::cached_json(
            &self.http,
            meta::MANIFEST_URL,
            &self.paths.cache().join("version_manifest_v2.json"),
            Duration::from_secs(10 * 60),
        )
        .await
    }

    /// Reads a version JSON from disk, fetching vanilla ones on first use.
    pub async fn raw_version(&self, id: &str) -> Result<VersionJson> {
        let path = self.paths.version_json(id);
        if let Ok(data) = std::fs::read(&path) {
            return Ok(serde_json::from_slice(&data)?);
        }
        let manifest = self.manifest().await?;
        let entry = manifest
            .versions
            .iter()
            .find(|v| v.id == id)
            .ok_or_else(|| Error::NotFound(format!("Minecraft {id}")))?;
        let bytes = http::get_bytes(&self.http, &entry.url).await?;
        if let Some(expected) = &entry.sha1 {
            use sha1::Digest;
            let got = hex::encode(sha1::Sha1::digest(&bytes));
            if !got.eq_ignore_ascii_case(expected) {
                return Err(Error::Hash(format!("{id}.json")));
            }
        }
        let v: VersionJson = serde_json::from_slice(&bytes)?;
        std::fs::create_dir_all(path.parent().unwrap())?;
        std::fs::write(&path, &bytes)?;
        Ok(v)
    }

    /// Version with its whole `inheritsFrom` chain merged in.
    pub async fn resolve(&self, id: &str) -> Result<VersionJson> {
        let mut v = self.raw_version(id).await?;
        let mut depth = 0;
        while let Some(parent) = v.inherits_from.clone() {
            depth += 1;
            if depth > 8 {
                return Err(Error::other("inheritsFrom chain is too deep"));
            }
            let p = self.raw_version(&parent).await?;
            v = meta::merge(&v, &p);
        }
        Ok(v)
    }

    /// Downloads everything a version needs: jar, libraries, assets, natives.
    pub async fn install_version(&self, id: &str, progress: &ProgressFn) -> Result<VersionJson> {
        progress(Progress {
            stage: "version".into(),
            ..Default::default()
        });
        let v = self.resolve(id).await?;
        let libs = meta::resolve_libraries(&v, &self.env);

        let mut tasks: Vec<Task> = Vec::new();
        let jar_id = v.jar.clone().unwrap_or_else(|| v.id.clone());
        if let Some(client) = v.downloads.as_ref().and_then(|d| d.client.as_ref()) {
            tasks.push(
                Task::new(&client.url, self.paths.version_jar(&jar_id))
                    .sha1(client.sha1.clone())
                    .size(client.size),
            );
        }
        for l in &libs {
            if let Some(url) = &l.url {
                tasks.push(
                    Task::new(url, self.paths.library(&l.path))
                        .sha1(l.sha1.clone())
                        .size(l.size),
                );
            }
        }
        if let Some(log) = v.logging.as_ref().and_then(|l| l.client.as_ref()) {
            tasks.push(
                Task::new(
                    &log.file.url,
                    self.paths.assets().join("log_configs").join(&log.file.id),
                )
                .sha1(log.file.sha1.clone())
                .size(log.file.size),
            );
        }
        download::download_all(
            &self.http,
            tasks,
            self.conc(),
            &self.verified,
            "libraries",
            progress,
        )
        .await?;

        // Loader profiles launch from their own folder; share the vanilla jar.
        if jar_id != v.id {
            let src = self.paths.version_jar(&jar_id);
            let dst = self.paths.version_jar(&v.id);
            let same = match (std::fs::metadata(&src), std::fs::metadata(&dst)) {
                (Ok(a), Ok(b)) => a.len() == b.len(),
                _ => false,
            };
            if !same && src.exists() {
                std::fs::create_dir_all(dst.parent().unwrap())?;
                let _ = std::fs::remove_file(&dst);
                if std::fs::hard_link(&src, &dst).is_err() {
                    std::fs::copy(&src, &dst)?;
                }
            }
        }

        if let Some(ai) = &v.asset_index {
            let index_path = self
                .paths
                .assets()
                .join("indexes")
                .join(format!("{}.json", ai.id));
            download::download_all(
                &self.http,
                vec![Task::new(&ai.url, &index_path)
                    .sha1(ai.sha1.clone())
                    .size(ai.size)],
                1,
                &self.verified,
                "assets",
                progress,
            )
            .await?;
            let index: AssetIndex = serde_json::from_slice(&std::fs::read(&index_path)?)?;
            let tasks = assets::tasks(&index, &self.paths.assets());
            download::download_all(
                &self.http,
                tasks,
                self.conc(),
                &self.verified,
                "assets",
                progress,
            )
            .await?;
        }

        let native_jars: Vec<(PathBuf, Vec<String>)> = libs
            .iter()
            .filter_map(|l| match &l.kind {
                LibKind::Native { exclude } => Some((self.paths.library(&l.path), exclude.clone())),
                LibKind::Classpath => None,
            })
            .collect();
        if !native_jars.is_empty() {
            natives::extract(&native_jars, &self.paths.natives(&v.id))?;
        }
        Ok(v)
    }

    /// Java for a version: the user's override, or Mojang's runtime.
    pub async fn java_for(
        &self,
        v: &VersionJson,
        override_path: Option<&str>,
        progress: &ProgressFn,
    ) -> Result<(PathBuf, u32)> {
        let (component, major) = meta::java_component(v);
        if let Some(p) = override_path.filter(|p| !p.trim().is_empty()) {
            let path = PathBuf::from(p.trim());
            let found = java::probe(&path)
                .await
                .ok_or_else(|| Error::other(format!("Java not found at {p}")))?;
            return Ok((path, found.major));
        }
        let java = java::ensure_runtime(
            &self.http,
            &self.paths.runtimes(),
            &self.paths.cache(),
            &component,
            self.conc(),
            &self.verified,
            progress,
        )
        .await?;
        Ok((java, major))
    }

    /// Installs vanilla, Java and the loader for an instance. Saves the
    /// resolved loader version back into the instance.
    pub async fn prepare_instance(
        &self,
        inst: &mut Instance,
        java_override: Option<&str>,
        progress: &ProgressFn,
    ) -> Result<(VersionJson, PathBuf, u32)> {
        let vanilla = self.install_version(&inst.mc_version, progress).await?;
        let (java, major) = self.java_for(&vanilla, java_override, progress).await?;

        let needs_loader = inst.loader != LoaderKind::Vanilla
            && (inst.version_id.is_empty() || !self.paths.version_json(&inst.version_id).exists());
        if needs_loader {
            progress(Progress {
                stage: "loader".into(),
                ..Default::default()
            });
            let lv = match &inst.loader_version {
                Some(v) => v.clone(),
                None => {
                    let list = loaders::versions(
                        &self.http,
                        &self.paths.cache(),
                        inst.loader,
                        &inst.mc_version,
                    )
                    .await?;
                    list.iter()
                        .find(|l| l.stable)
                        .or(list.first())
                        .map(|l| l.version.clone())
                        .ok_or_else(|| {
                            Error::NotFound(format!("{:?} for {}", inst.loader, inst.mc_version))
                        })?
                }
            };
            inst.version_id = loaders::install(
                &self.http,
                &self.paths,
                inst.loader,
                &inst.mc_version,
                &lv,
                &java,
            )
            .await?;
            inst.loader_version = Some(lv);
            inst.save(&self.paths)?;
        } else if inst.loader == LoaderKind::Vanilla && inst.version_id != inst.mc_version {
            inst.version_id = inst.mc_version.clone();
            inst.save(&self.paths)?;
        }

        let v = if inst.version_id == inst.mc_version {
            vanilla
        } else {
            self.install_version(&inst.version_id, progress).await?
        };
        Ok((v, java, major))
    }

    /// Everything up to (not including) starting the process.
    pub async fn prepare_launch(
        &self,
        inst: &mut Instance,
        session: &Session,
        g: &GlobalLaunch,
        progress: &ProgressFn,
    ) -> Result<Prepared> {
        let java_override = inst.java_path.clone().or_else(|| g.java_path.clone());
        let (v, java, major) = self
            .prepare_instance(inst, java_override.as_deref(), progress)
            .await?;
        let session = auth::ensure_valid(&self.http, session).await?;
        let authlib = auth::ensure_authlib(&self.http, &self.paths.authlib()).await?;

        let game_dir = inst.game_dir(&self.paths);
        std::fs::create_dir_all(&game_dir)?;
        let game_assets = match &v.asset_index {
            Some(ai) => {
                let path = self
                    .paths
                    .assets()
                    .join("indexes")
                    .join(format!("{}.json", ai.id));
                let index: AssetIndex = serde_json::from_slice(&std::fs::read(path)?)?;
                assets::materialize_legacy(&index, &self.paths.assets(), &ai.id, &game_dir)?
            }
            None => None,
        };

        let mut extra = crate::args::split_user_args(&g.jvm_args);
        if let Some(a) = &inst.jvm_args {
            extra.extend(crate::args::split_user_args(a));
        }
        let opts = LaunchOptions {
            java,
            memory_mb: inst.memory_mb.unwrap_or(g.memory_mb),
            optimized_flags: g.optimized_flags,
            extra_jvm: extra,
            game_dir,
            width: inst.width,
            height: inst.height,
            player: session.account.name.clone(),
            uuid: session.account.uuid.clone(),
            access_token: session.access_token.clone(),
            authlib: Some((authlib, "ely.by".into())),
            server: g.server.clone(),
            game_assets,
            launcher_version: env!("CARGO_PKG_VERSION").into(),
        };
        let plan = launch::build(&self.paths, &self.env, &v, &opts)?;
        Ok(Prepared {
            plan,
            java_major: major,
            session,
            version: v,
        })
    }

    /// Creates an instance from a `.mrpack` and downloads its files.
    pub async fn import_mrpack(
        &self,
        pack: &std::path::Path,
        name: Option<&str>,
        progress: &ProgressFn,
    ) -> Result<Instance> {
        let index = mrpack::read_index(pack)?;
        let mc = index.minecraft()?.to_string();
        let (loader, lv) = index.loader();
        let title = name
            .map(str::to_owned)
            .unwrap_or_else(|| index.name.clone());
        let inst = Instance::new(&self.paths, &title, &mc, loader, lv);
        inst.save(&self.paths)?;
        let game_dir = inst.game_dir(&self.paths);
        let result = async {
            download::download_all(
                &self.http,
                index.tasks(&game_dir),
                self.conc(),
                &self.verified,
                "mods",
                progress,
            )
            .await?;
            mrpack::extract_overrides(pack, &game_dir)
        }
        .await;
        if let Err(e) = result {
            let _ = Instance::delete(&self.paths, &inst.id);
            return Err(e);
        }
        Ok(inst)
    }
}
