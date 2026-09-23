//! Commands the UI calls. Thin wrappers over doza-core.

use crate::game;
use crate::state::{AppState, Settings};
use doza_core::auth::{self, Account, AccountList};
use doza_core::instance::Instance;
use doza_core::java::SystemJava;
use doza_core::loaders::{self, LoaderKind, LoaderVersion};
use doza_core::logparse::LogLine;
use doza_core::modrinth::{self, Installed, Project, SearchQuery, SearchResult, Update, Version};
use doza_core::mods::{self, ModInfo};
use doza_core::skins::{self, SkinInfo};
use doza_core::{Error, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

type S<'a> = State<'a, AppState>;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    version: String,
    data_dir: String,
    os: String,
}

#[tauri::command]
pub fn app_info(s: S) -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION").into(),
        data_dir: s.core.paths.root.to_string_lossy().into(),
        os: std::env::consts::OS.into(),
    }
}

#[tauri::command]
pub fn settings_get(s: S) -> Settings {
    s.settings()
}

#[tauri::command]
pub fn settings_set(s: S, settings: Settings) -> Result<()> {
    s.save_settings(settings)
}

// ------------------------------------------------------------------ versions

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionRow {
    id: String,
    kind: String,
    release_time: String,
    installed: bool,
}

#[tauri::command]
pub async fn versions_list(s: S<'_>) -> Result<Vec<VersionRow>> {
    let m = s.core.manifest().await?;
    Ok(m.versions
        .into_iter()
        .map(|v| VersionRow {
            installed: s.core.paths.version_jar(&v.id).exists(),
            id: v.id,
            kind: v.kind,
            release_time: v.release_time,
        })
        .collect())
}

#[tauri::command]
pub async fn loader_versions(
    s: S<'_>,
    loader: LoaderKind,
    mc: String,
) -> Result<Vec<LoaderVersion>> {
    loaders::versions(&s.core.http, &s.core.paths.cache(), loader, &mc).await
}

// ----------------------------------------------------------------- instances

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceView {
    #[serde(flatten)]
    inst: Instance,
    mod_count: usize,
    running: bool,
    busy: bool,
}

fn view(s: &AppState, inst: Instance) -> InstanceView {
    InstanceView {
        mod_count: inst.mod_count(&s.core.paths),
        running: s.running.lock().unwrap().contains_key(&inst.id),
        busy: s.busy.lock().unwrap().contains(&inst.id),
        inst,
    }
}

#[tauri::command]
pub fn instances_list(s: S) -> Vec<InstanceView> {
    Instance::list(&s.core.paths)
        .into_iter()
        .map(|i| view(&s, i))
        .collect()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewInstance {
    name: String,
    mc_version: String,
    loader: LoaderKind,
    loader_version: Option<String>,
}

#[tauri::command]
pub fn instance_create(s: S, spec: NewInstance) -> Result<InstanceView> {
    let name = if spec.name.trim().is_empty() {
        match spec.loader {
            LoaderKind::Vanilla => spec.mc_version.clone(),
            l => format!("{} {:?}", spec.mc_version, l),
        }
    } else {
        spec.name
    };
    let inst = Instance::new(
        &s.core.paths,
        &name,
        &spec.mc_version,
        spec.loader,
        spec.loader_version,
    );
    inst.save(&s.core.paths)?;
    Ok(view(&s, inst))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstancePatch {
    name: Option<String>,
    memory_mb: Option<Option<u32>>,
    jvm_args: Option<Option<String>>,
    java_path: Option<Option<String>>,
    width: Option<Option<u32>>,
    height: Option<Option<u32>>,
    pinned: Option<bool>,
}

#[tauri::command]
pub fn instance_update(s: S, id: String, patch: InstancePatch) -> Result<InstanceView> {
    let mut inst = Instance::load(&s.core.paths, &id)?;
    if let Some(n) = patch.name.filter(|n| !n.trim().is_empty()) {
        inst.name = n.trim().into();
    }
    if let Some(v) = patch.memory_mb {
        inst.memory_mb = v;
    }
    if let Some(v) = patch.jvm_args {
        inst.jvm_args = v.filter(|x| !x.trim().is_empty());
    }
    if let Some(v) = patch.java_path {
        inst.java_path = v.filter(|x| !x.trim().is_empty());
    }
    if let Some(v) = patch.width {
        inst.width = v;
    }
    if let Some(v) = patch.height {
        inst.height = v;
    }
    if let Some(v) = patch.pinned {
        inst.pinned = v;
    }
    inst.save(&s.core.paths)?;
    Ok(view(&s, inst))
}

#[tauri::command]
pub fn instance_delete(s: S, id: String) -> Result<()> {
    if s.running.lock().unwrap().contains_key(&id) {
        return Err(Error::other("Close the game first."));
    }
    Instance::delete(&s.core.paths, &id)
}

#[tauri::command]
pub fn instance_launch(app: AppHandle, id: String, server: Option<String>) -> Result<()> {
    game::start(app, id, server.filter(|s| !s.trim().is_empty()))
}

#[tauri::command]
pub fn instance_kill(app: AppHandle, id: String) -> bool {
    game::kill(&app, &id)
}

#[tauri::command]
pub fn instance_logs(s: S, id: String) -> Vec<LogLine> {
    s.logs
        .lock()
        .unwrap()
        .get(&id)
        .map(|q| q.iter().cloned().collect())
        .unwrap_or_default()
}

fn sub_dir(kind: &str) -> Result<&'static str> {
    Ok(match kind {
        "" | "game" => "",
        "mods" => "mods",
        "resourcepacks" => "resourcepacks",
        "shaderpacks" => "shaderpacks",
        "screenshots" => "screenshots",
        "saves" => "saves",
        "logs" => "logs",
        "config" => "config",
        _ => return Err(Error::other("unknown folder")),
    })
}

#[tauri::command]
pub fn open_folder(app: AppHandle, s: S, id: Option<String>, kind: String) -> Result<()> {
    let path = match id {
        Some(id) => {
            let inst = Instance::load(&s.core.paths, &id)?;
            let p = inst.game_dir(&s.core.paths).join(sub_dir(&kind)?);
            std::fs::create_dir_all(&p)?;
            p
        }
        None => s.core.paths.root.clone(),
    };
    app.opener()
        .open_path(path.to_string_lossy(), None::<&str>)
        .map_err(|e| Error::other(e.to_string()))
}

#[tauri::command]
pub fn open_url(app: AppHandle, url: String) -> Result<()> {
    if !url.starts_with("https://") {
        return Err(Error::other("only https links"));
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| Error::other(e.to_string()))
}

// ------------------------------------------------------------------ accounts

#[tauri::command]
pub fn accounts_list(s: S) -> AccountList {
    s.accounts.list()
}

#[tauri::command]
pub async fn account_login(
    s: S<'_>,
    login: String,
    password: String,
    totp: Option<String>,
) -> Result<Account> {
    let session = auth::login(&s.core.http, &login, &password, totp.as_deref()).await?;
    s.accounts.save(&session)?;
    Ok(session.account)
}

#[tauri::command]
pub fn account_select(s: S, uuid: String) -> Result<()> {
    s.accounts.select(&uuid)
}

#[tauri::command]
pub async fn account_remove(s: S<'_>, uuid: String) -> Result<()> {
    if let Some(session) = s.accounts.remove(&uuid)? {
        auth::invalidate(&s.core.http, &session).await;
    }
    Ok(())
}

#[tauri::command]
pub async fn skin_lookup(s: S<'_>, name: String) -> Result<SkinInfo> {
    skins::lookup(&s.core.http, &name).await
}

// ---------------------------------------------------------------------- mods

fn content_path(s: &AppState, id: &str, kind: &str) -> Result<(Instance, PathBuf)> {
    let inst = Instance::load(&s.core.paths, id)?;
    let dir = inst.game_dir(&s.core.paths).join(sub_dir(kind)?);
    Ok((inst, dir))
}

#[tauri::command]
pub async fn mods_list(s: S<'_>, id: String, kind: String) -> Result<Vec<ModInfo>> {
    let (_, dir) = content_path(&s, &id, &kind)?;
    tokio::task::spawn_blocking(move || mods::scan(&dir))
        .await
        .map_err(|e| Error::other(e.to_string()))
}

#[tauri::command]
pub fn mod_toggle(s: S, id: String, kind: String, file: String, enabled: bool) -> Result<String> {
    let (_, dir) = content_path(&s, &id, &kind)?;
    mods::set_enabled(&dir, &file, enabled)
}

#[tauri::command]
pub fn mod_remove(s: S, id: String, kind: String, file: String) -> Result<()> {
    let (_, dir) = content_path(&s, &id, &kind)?;
    mods::remove(&dir, &file)
}

#[tauri::command]
pub async fn modrinth_search(s: S<'_>, query: SearchQuery) -> Result<SearchResult> {
    modrinth::search(&s.core.http, &query).await
}

#[tauri::command]
pub async fn modrinth_project(s: S<'_>, id: String) -> Result<Project> {
    modrinth::project(&s.core.http, &id).await
}

#[tauri::command]
pub async fn modrinth_versions(
    s: S<'_>,
    id: String,
    loader: Option<String>,
    mc: Option<String>,
) -> Result<Vec<Version>> {
    let loaders = loader
        .as_deref()
        .map(modrinth::compatible_loaders)
        .unwrap_or_default();
    modrinth::versions(&s.core.http, &id, &loaders, mc.as_deref()).await
}

#[tauri::command]
pub async fn modrinth_install(
    s: S<'_>,
    instance_id: String,
    project_id: String,
    version_id: Option<String>,
) -> Result<Vec<Installed>> {
    let inst = Instance::load(&s.core.paths, &instance_id)?;
    modrinth::install(
        &s.core.http,
        &inst.game_dir(&s.core.paths),
        &project_id,
        version_id.as_deref(),
        inst.loader.modrinth_name(),
        &inst.mc_version,
    )
    .await
}

#[tauri::command]
pub async fn modpack_install(
    app: AppHandle,
    s: S<'_>,
    project_id: String,
    version_id: Option<String>,
) -> Result<InstanceView> {
    let version = match version_id {
        Some(v) => modrinth::version(&s.core.http, &v).await?,
        None => {
            let list = modrinth::versions(&s.core.http, &project_id, &[], None).await?;
            modrinth::pick_best(&list)
                .cloned()
                .ok_or_else(|| Error::NotFound("modpack version".into()))?
        }
    };
    let file = version
        .primary_file()
        .ok_or_else(|| Error::other("modpack has no file"))?;
    let path = s.core.paths.cache().join("packs").join(&file.filename);
    doza_core::download::download_one(
        &s.core.http,
        &doza_core::download::Task::new(&file.url, &path).sha1(file.hashes.get("sha1").cloned()),
    )
    .await?;
    let project = modrinth::project(&s.core.http, &project_id).await.ok();
    let progress = game::progress_fn(&app, &format!("pack:{project_id}"));
    let inst = s
        .core
        .import_mrpack(&path, project.as_ref().map(|p| p.title.as_str()), &progress)
        .await?;
    let _ = std::fs::remove_file(&path);
    Ok(view(&s, inst))
}

#[tauri::command]
pub async fn mrpack_import(app: AppHandle, s: S<'_>, path: String) -> Result<InstanceView> {
    let progress = game::progress_fn(&app, "pack:file");
    let inst = s
        .core
        .import_mrpack(&PathBuf::from(path), None, &progress)
        .await?;
    Ok(view(&s, inst))
}

#[tauri::command]
pub async fn pick_mrpack(app: AppHandle) -> Option<String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .add_filter("Modrinth modpack", &["mrpack"])
        .pick_file(move |f| {
            let _ = tx.send(
                f.and_then(|f| f.into_path().ok())
                    .map(|p| p.to_string_lossy().to_string()),
            );
        });
    rx.await.ok().flatten()
}

#[tauri::command]
pub async fn pick_java(app: AppHandle) -> Option<String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    let mut d = app.dialog().file();
    if cfg!(windows) {
        d = d.add_filter("Java", &["exe"]);
    }
    d.pick_file(move |f| {
        let _ = tx.send(
            f.and_then(|f| f.into_path().ok())
                .map(|p| p.to_string_lossy().to_string()),
        );
    });
    rx.await.ok().flatten()
}

#[tauri::command]
pub async fn mods_check_updates(s: S<'_>, id: String) -> Result<Vec<Update>> {
    let (inst, dir) = content_path(&s, &id, "mods")?;
    modrinth::check_updates(
        &s.core.http,
        &dir,
        inst.loader.modrinth_name(),
        &inst.mc_version,
    )
    .await
}

#[tauri::command]
pub async fn mods_apply_update(
    s: S<'_>,
    id: String,
    file: String,
    latest: Version,
) -> Result<String> {
    let (_, dir) = content_path(&s, &id, "mods")?;
    modrinth::apply_update(&s.core.http, &dir, &file, &latest).await
}

#[tauri::command]
pub async fn java_detect() -> Vec<SystemJava> {
    doza_core::java::detect().await
}

#[tauri::command]
pub fn window_ready(app: AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.set_focus();
    }
}
