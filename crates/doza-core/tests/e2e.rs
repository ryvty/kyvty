//! Real-network end-to-end checks. They download Minecraft, Java and loaders
//! and start the game far enough to prove the command line is right.
//!
//! Run with: `cargo test -p doza-core --test e2e -- --ignored --test-threads=1`
//! Set `DOZA_E2E_DIR` to reuse downloads between runs.

use doza_core::download::{no_progress, ProgressFn};
use doza_core::instance::Instance;
use doza_core::launch::{self, LaunchOptions};
use doza_core::loaders::{self, LoaderKind};
use doza_core::meta::VersionJson;
use doza_core::{auth, modrinth, skins, Core};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, BufReader};

fn root() -> PathBuf {
    let p = std::env::var("DOZA_E2E_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir().join("doza-e2e"));
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn progress() -> ProgressFn {
    let last = Arc::new(std::sync::Mutex::new(String::new()));
    Arc::new(move |p| {
        let key = p.stage.clone();
        let mut l = last.lock().unwrap();
        if *l != key {
            eprintln!(
                "  stage {key}: {} files, {} bytes",
                p.total_files, p.total_bytes
            );
            *l = key;
        }
    })
}

/// Starts the game and waits for "Setting user:", which Minecraft prints
/// after the classpath, main class, arguments and loader all worked.
async fn smoke(
    core: &Core,
    name: &str,
    mc: &str,
    loader: LoaderKind,
    loader_version: Option<String>,
) {
    let t0 = Instant::now();
    let mut inst = Instance::new(&core.paths, name, mc, loader, loader_version);
    inst.save(&core.paths).unwrap();
    let (v, java, major): (VersionJson, PathBuf, u32) = core
        .prepare_instance(&mut inst, None, &progress())
        .await
        .expect("install");
    eprintln!(
        "{name}: installed {} in {:?} (java {major})",
        v.id,
        t0.elapsed()
    );

    let game_dir = inst.game_dir(&core.paths);
    let game_assets = v.asset_index.as_ref().and_then(|ai| {
        let path = core
            .paths
            .assets()
            .join("indexes")
            .join(format!("{}.json", ai.id));
        let index = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
        doza_core::assets::materialize_legacy(&index, &core.paths.assets(), &ai.id, &game_dir)
            .ok()?
    });
    let opts = LaunchOptions {
        java,
        memory_mb: 2048,
        optimized_flags: true,
        extra_jvm: vec![],
        game_dir,
        width: Some(854),
        height: Some(480),
        player: "DozaCI".into(),
        uuid: "00000000000000000000000000000000".into(),
        access_token: "0".into(),
        authlib: None,
        server: None,
        game_assets,
        launcher_version: "e2e".into(),
    };
    let plan = launch::build(&core.paths, &core.env, &v, &opts).unwrap();
    let mut child = launch::spawn(&plan, major).unwrap();
    let out = child.stdout.take().unwrap();
    let err = child.stderr.take().unwrap();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    for pipe in [
        Box::new(out) as Box<dyn tokio::io::AsyncRead + Unpin + Send>,
        Box::new(err) as Box<dyn tokio::io::AsyncRead + Unpin + Send>,
    ] {
        let tx = tx.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(pipe).lines();
            while let Ok(Some(l)) = lines.next_line().await {
                let _ = tx.send(l);
            }
        });
    }
    drop(tx);

    let mut parser = doza_core::logparse::LogParser::new();
    let mut tail: Vec<String> = Vec::new();
    let deadline = tokio::time::sleep(Duration::from_secs(420));
    tokio::pin!(deadline);
    let ok = loop {
        tokio::select! {
            line = rx.recv() => match line {
                Some(raw) => {
                    for l in parser.push(&raw) {
                        if tail.len() > 60 { tail.remove(0); }
                        tail.push(format!("[{}] {}", l.level, l.message));
                        if l.message.contains("ClassNotFoundException") || l.message.contains("NoClassDefFoundError") {
                            break;
                        }
                        if l.message.contains("Setting user: DozaCI") {
                            break;
                        }
                    }
                    if tail.iter().any(|t| t.contains("Setting user: DozaCI")) { break true; }
                    if tail.iter().any(|t| t.contains("ClassNotFoundException") || t.contains("NoClassDefFoundError")) { break false; }
                }
                None => break false,
            },
            _ = &mut deadline => break false,
        }
    };
    let _ = child.kill().await;
    if !ok {
        panic!(
            "{name}: game did not reach 'Setting user'. Last lines:\n{}",
            tail.join("\n")
        );
    }
    eprintln!("{name}: game started in {:?}", t0.elapsed());
}

#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn e2e_vanilla_latest() {
    let core = Core::new(root());
    let m = core.manifest().await.unwrap();
    smoke(
        &core,
        "vanilla",
        &m.latest.release,
        LoaderKind::Vanilla,
        None,
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn e2e_fabric() {
    let core = Core::new(root());
    smoke(&core, "fabric", "1.21.4", LoaderKind::Fabric, None).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn e2e_quilt() {
    let core = Core::new(root());
    smoke(&core, "quilt", "1.20.1", LoaderKind::Quilt, None).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn e2e_neoforge() {
    let core = Core::new(root());
    smoke(&core, "neoforge", "1.21.1", LoaderKind::NeoForge, None).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn e2e_forge_modern() {
    let core = Core::new(root());
    let list = loaders::versions(&core.http, &core.paths.cache(), LoaderKind::Forge, "1.20.1")
        .await
        .unwrap();
    let v = list
        .iter()
        .find(|l| l.stable)
        .or(list.first())
        .unwrap()
        .version
        .clone();
    smoke(&core, "forge-1.20.1", "1.20.1", LoaderKind::Forge, Some(v)).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn e2e_forge_legacy() {
    let core = Core::new(root());
    smoke(
        &core,
        "forge-1.12.2",
        "1.12.2",
        LoaderKind::Forge,
        Some("1.12.2-14.23.5.2860".into()),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn e2e_old_vanilla() {
    let core = Core::new(root());
    smoke(&core, "old", "1.8.9", LoaderKind::Vanilla, None).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn e2e_services() {
    let core = Core::new(root());

    // authlib-injector downloads and passes its sha256 check.
    let jar = auth::ensure_authlib(&core.http, &core.paths.authlib())
        .await
        .unwrap();
    assert!(std::fs::metadata(&jar).unwrap().len() > 100_000);

    // ely.by answers with a friendly error for bad credentials.
    let err = auth::login(
        &core.http,
        "doza-ci-nonexistent-user",
        "wrong-password",
        None,
    )
    .await
    .expect_err("login must fail");
    eprintln!("ely.by says: {err}");
    assert!(matches!(err, doza_core::Error::Auth(_)));

    // Skin lookup works for an existing account and for a missing one.
    let s = skins::lookup(&core.http, "ErickSkrauch").await.unwrap();
    assert!(s
        .skin
        .as_deref()
        .unwrap_or("")
        .starts_with("data:image/png;base64,"));
    let none = skins::lookup(&core.http, "zz_no_such_player_doza")
        .await
        .unwrap();
    assert!(none.skin.is_none());

    // Modrinth: search, then install a mod that pulls a dependency.
    let q = modrinth::SearchQuery {
        query: "sodium extra".into(),
        project_type: "mod".into(),
        loader: Some("fabric".into()),
        game_version: Some("1.21.4".into()),
        ..Default::default()
    };
    let r = modrinth::search(&core.http, &q).await.unwrap();
    assert!(!r.hits.is_empty());
    let dir = root().join("modrinth-test");
    let _ = std::fs::remove_dir_all(&dir);
    let installed = modrinth::install(
        &core.http,
        &dir,
        "sodium-extra",
        None,
        Some("fabric"),
        "1.21.4",
    )
    .await
    .unwrap();
    eprintln!("installed: {installed:?}");
    assert!(
        installed.len() >= 2,
        "dependency (sodium) should come along"
    );
    let mods = doza_core::mods::scan(&dir.join("mods"));
    assert!(mods.iter().any(|m| m.id.as_deref() == Some("sodium")));
    let updates = modrinth::check_updates(&core.http, &dir.join("mods"), Some("fabric"), "1.21.4")
        .await
        .unwrap();
    eprintln!("updates: {}", updates.len());

    // Java detection never panics.
    let _ = doza_core::java::detect().await;
    let _ = no_progress();
}
