use doza_core::args::{split_user_args, substitute, Vars};
use doza_core::launch::{self, LaunchOptions};
use doza_core::meta::{self, Env, LibKind, Maven, VersionJson};
use doza_core::{crash, loaders, logparse, mods, mrpack, Paths};
use std::io::Write;
use std::path::PathBuf;

fn fixture(name: &str) -> VersionJson {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap()
}

fn opts(game_dir: PathBuf) -> LaunchOptions {
    LaunchOptions {
        java: "C:/java/bin/java.exe".into(),
        memory_mb: 4096,
        optimized_flags: true,
        extra_jvm: vec!["-Dfoo=bar".into()],
        game_dir,
        width: None,
        height: None,
        player: "Steve".into(),
        uuid: "0123456789abcdef0123456789abcdef".into(),
        access_token: "secret-token".into(),
        authlib: Some((
            "C:/doza/authlib/authlib-injector.jar".into(),
            "ely.by".into(),
        )),
        server: None,
        game_assets: None,
        launcher_version: "0.1.0".into(),
    }
}

#[test]
fn maven_paths() {
    let m = Maven::parse("org.lwjgl:lwjgl:3.3.3:natives-windows").unwrap();
    assert_eq!(
        m.path(),
        "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-windows.jar"
    );
    let m = Maven::parse("de.oceanlabs.mcp:mcp_config:1.20.1-20230612.114412@zip").unwrap();
    assert_eq!(
        m.path(),
        "de/oceanlabs/mcp/mcp_config/1.20.1-20230612.114412/mcp_config-1.20.1-20230612.114412.zip"
    );
    assert!(Maven::parse("broken").is_none());
    assert_eq!(Maven::parse("a.b:c:1").unwrap().key(), "a.b:c:");
}

#[test]
fn rules_follow_mojang_semantics() {
    let v = fixture("vanilla-1.21.4.json");
    let libs = meta::resolve_libraries(&v, &Env::windows_x64());
    let paths: Vec<&str> = libs.iter().map(|l| l.path.as_str()).collect();
    assert!(paths.iter().any(|p| p.ends_with("natives-windows.jar")));
    assert!(!paths
        .iter()
        .any(|p| p.contains("macos") || p.contains("objc")));
    assert_eq!(libs.len(), 4);
}

#[test]
fn fabric_merges_over_vanilla() {
    let merged = meta::merge(
        &fixture("fabric-1.21.4.json"),
        &fixture("vanilla-1.21.4.json"),
    );
    assert_eq!(merged.id, "fabric-loader-0.16.9-1.21.4");
    assert_eq!(
        merged.main_class.as_deref(),
        Some("net.fabricmc.loader.impl.launch.knot.KnotClient")
    );
    assert_eq!(merged.jar.as_deref(), Some("1.21.4"));
    assert_eq!(merged.java_version.as_ref().unwrap().major_version, 21);
    assert!(merged.inherits_from.is_none());
    // Fabric's asm 9.7.1 replaces vanilla's 9.3.
    let asm: Vec<_> = merged
        .libraries
        .iter()
        .filter(|l| l.name.starts_with("org.ow2.asm:asm:"))
        .collect();
    assert_eq!(asm.len(), 1);
    assert_eq!(asm[0].name, "org.ow2.asm:asm:9.7.1");
    // Child libraries go first on the classpath.
    assert_eq!(merged.libraries[0].name, "org.ow2.asm:asm:9.7.1");

    let libs = meta::resolve_libraries(&merged, &Env::windows_x64());
    let fabric = libs
        .iter()
        .find(|l| l.path.contains("fabric-loader"))
        .unwrap();
    assert_eq!(
        fabric.url.as_deref(),
        Some(
            "https://maven.fabricmc.net/net/fabricmc/fabric-loader/0.16.9/fabric-loader-0.16.9.jar"
        )
    );
    assert_eq!(fabric.sha1.as_deref(), Some("f1"));
}

#[test]
fn modern_launch_command() {
    let paths = Paths::new("C:/doza");
    let merged = meta::merge(
        &fixture("fabric-1.21.4.json"),
        &fixture("vanilla-1.21.4.json"),
    );
    let plan = launch::build(
        &paths,
        &Env::windows_x64(),
        &merged,
        &opts("C:/doza/instances/x/.minecraft".into()),
    )
    .unwrap();
    let a = &plan.args;

    for arg in a {
        assert!(!arg.contains("${"), "unresolved placeholder in {arg}");
    }
    let main = a
        .iter()
        .position(|x| x == "net.fabricmc.loader.impl.launch.knot.KnotClient")
        .unwrap();
    let agent = a.iter().position(|x| x.starts_with("-javaagent:")).unwrap();
    assert!(agent < main);
    assert!(a[agent].ends_with("authlib-injector.jar=ely.by"));
    assert!(a.contains(&"-Xmx4096M".to_string()));
    assert!(a.contains(&"-XX:+UseG1GC".to_string()));
    assert!(a.contains(&"-Dfoo=bar".to_string()));
    assert!(a.contains(&"-DFabricMcEmu= net.minecraft.client.main.Main ".to_string()));
    assert!(!a.contains(&"--demo".to_string()));
    assert!(!a.contains(&"--width".to_string()));

    let cp = &a[a.iter().position(|x| x == "-cp").unwrap() + 1];
    assert!(cp.contains(';'));
    assert!(cp.ends_with("fabric-loader-0.16.9-1.21.4.jar"));
    assert!(!cp.contains("macos"));

    let user = a.iter().position(|x| x == "--username").unwrap();
    assert_eq!(a[user + 1], "Steve");
    assert!(main < user);
    let token = a.iter().position(|x| x == "--accessToken").unwrap();
    assert_eq!(a[token + 1], "secret-token");
    assert!(launch::redact(a, "secret-token")
        .iter()
        .all(|x| !x.contains("secret-token")));
}

#[test]
fn quick_play_and_resolution() {
    let paths = Paths::new("C:/doza");
    let v = fixture("vanilla-1.21.4.json");
    let mut o = opts("C:/g".into());
    o.server = Some("mc.example.org:25566".into());
    o.width = Some(1280);
    o.height = Some(720);
    let a = launch::build(&paths, &Env::windows_x64(), &v, &o)
        .unwrap()
        .args;
    let qp = a
        .iter()
        .position(|x| x == "--quickPlayMultiplayer")
        .unwrap();
    assert_eq!(a[qp + 1], "mc.example.org:25566");
    let w = a.iter().position(|x| x == "--width").unwrap();
    assert_eq!(a[w + 1], "1280");
    assert!(!a.contains(&"--server".to_string()));
}

#[test]
fn legacy_forge_launch() {
    let paths = Paths::new("C:/doza");
    let merged = meta::merge(
        &fixture("forge-1.12.2.json"),
        &fixture("legacy-1.12.2.json"),
    );
    let env = Env::windows_x64();
    let libs = meta::resolve_libraries(&merged, &env);

    // Natives: lwjgl-platform for windows and twitch with ${arch} → 64.
    let natives: Vec<_> = libs
        .iter()
        .filter(|l| matches!(l.kind, LibKind::Native { .. }))
        .collect();
    assert_eq!(natives.len(), 2);
    assert!(natives
        .iter()
        .any(|l| l.path.ends_with("natives-windows.jar")));
    assert!(natives
        .iter()
        .any(|l| l.path.ends_with("natives-windows-64.jar")));
    // Server-only lib is skipped, processor-generated jar has no url.
    assert!(!libs.iter().any(|l| l.path.contains("lzma")));
    let forge = libs
        .iter()
        .find(|l| l.path.contains("forge-1.12.2"))
        .unwrap();
    assert!(forge.url.is_none());
    let scala = libs
        .iter()
        .find(|l| l.path.contains("scala-library"))
        .unwrap();
    assert!(scala
        .url
        .as_deref()
        .unwrap()
        .starts_with("https://maven.minecraftforge.net/"));
    let lw = libs
        .iter()
        .find(|l| l.path.contains("launchwrapper"))
        .unwrap();
    assert!(lw
        .url
        .as_deref()
        .unwrap()
        .starts_with("https://libraries.minecraft.net/"));

    let mut o = opts("C:/g".into());
    o.server = Some("play.example.org".into());
    let a = launch::build(&paths, &env, &merged, &o).unwrap().args;
    for arg in &a {
        assert!(!arg.contains("${"), "unresolved placeholder in {arg}");
    }
    assert!(a.contains(&"-cp".to_string()));
    assert!(a
        .iter()
        .any(|x| x.starts_with("-Djava.library.path=") && x.contains("1.12.2-forge")));
    let tweak = a.iter().position(|x| x == "--tweakClass").unwrap();
    assert_eq!(
        a[tweak + 1],
        "net.minecraftforge.fml.common.launcher.FMLTweaker"
    );
    let server = a.iter().position(|x| x == "--server").unwrap();
    assert_eq!(a[server + 1], "play.example.org");
    assert_eq!(a[server + 3], "25565");
    assert_eq!(merged.java_version.unwrap().component, "jre-legacy");
}

#[test]
fn placeholders_and_user_args() {
    let mut v = Vars::new();
    v.insert("a".into(), "1".into());
    assert_eq!(substitute("x${a}y${b}z${", &v), "x1y${b}z${");
    assert_eq!(
        split_user_args(r#"-Xss2M  "-Dpath=C:\My Games" -Dx=1"#),
        vec!["-Xss2M", r"-Dpath=C:\My Games", "-Dx=1"]
    );
}

#[test]
fn neoforge_versions_map_to_minecraft() {
    assert_eq!(
        loaders::neoforge_mc_version("21.1.77").as_deref(),
        Some("1.21.1")
    );
    assert_eq!(
        loaders::neoforge_mc_version("21.0.167").as_deref(),
        Some("1.21")
    );
    assert_eq!(
        loaders::neoforge_mc_version("20.4.237").as_deref(),
        Some("1.20.4")
    );
    assert_eq!(
        loaders::neoforge_mc_version("20.2.3-beta").as_deref(),
        Some("1.20.2")
    );
    assert_eq!(
        loaders::neoforge_mc_version("26.1.0.5-beta").as_deref(),
        Some("26.1")
    );
}

#[test]
fn java_version_parsing() {
    use doza_core::java::parse_version;
    assert_eq!(
        parse_version(r#"openjdk version "21.0.3" 2024-04-16"#),
        Some(("21.0.3".into(), 21))
    );
    assert_eq!(
        parse_version(r#"java version "1.8.0_402""#),
        Some(("1.8.0_402".into(), 8))
    );
    assert_eq!(parse_version("nope"), None);
}

#[test]
fn auth_errors_are_friendly() {
    use doza_core::auth::map_error;
    use doza_core::Error;
    let tfa = r#"{"error":"ForbiddenOperationException","errorMessage":"Account protected with two factor auth."}"#;
    assert!(matches!(map_error(401, tfa), Error::TwoFactorRequired));
    let bad = r#"{"error":"ForbiddenOperationException","errorMessage":"Invalid credentials. Invalid username or password."}"#;
    assert_eq!(map_error(401, bad).to_string(), "Wrong login or password.");
    assert!(map_error(500, "").to_string().contains("500"));
}

#[test]
fn crash_analysis() {
    let log = "Exception in thread \"main\" java.lang.UnsupportedClassVersionError: net/minecraft/client/main/Main has been compiled by a more recent version of the Java Runtime (class file version 65.0), this version of the Java Runtime only recognizes class file versions up to 52.0";
    let d = crash::analyze(log);
    assert_eq!(d[0].kind, "java_too_old");
    assert_eq!(d[0].detail.as_deref(), Some("Java 21"));

    let fabric = "net.fabricmc.loader.impl.FormattedException: Mod resolution encountered an incompatible mod set!\nA potential solution has been determined:\n\t - Install fabric-api, any version.\nUnmet dependency listing:\n\t - Mod 'Sodium Extra' (sodium-extra) 0.5.1 requires any version of sodium, which is missing!\n";
    let d = crash::analyze(fabric);
    assert_eq!(d[0].kind, "mod_dependencies");
    assert!(d[0].detail.as_ref().unwrap().contains("sodium"));

    let forge = "Missing or unsupported mandatory dependencies:\n\tMod ID: 'geckolib', Requested by: 'mowziesmobs', Expected range: '[4.4,)', Actual version: '[MISSING]'";
    let d = crash::analyze(forge);
    assert_eq!(d[0].detail.as_deref(), Some("geckolib ← mowziesmobs"));

    assert_eq!(
        crash::analyze("java.lang.OutOfMemoryError: Java heap space")[0].kind,
        "out_of_memory"
    );
    assert_eq!(
        crash::analyze("GLFW error 65542: WGL: The driver does not appear to support OpenGL")[0]
            .kind,
        "gpu_driver"
    );
    assert!(crash::analyze("all good").is_empty());
}

#[test]
fn log4j_xml_is_parsed() {
    let mut p = logparse::LogParser::new();
    let mut out = Vec::new();
    for line in [
        "<log4j:Event logger=\"ekx\" timestamp=\"1700000000000\" level=\"INFO\" thread=\"Render thread\">",
        "  <log4j:Message><![CDATA[Setting user: Steve]]></log4j:Message>",
        "</log4j:Event>",
        "plain stdout from a mod",
        "<log4j:Event logger=\"x\" timestamp=\"1\" level=\"ERROR\" thread=\"main\">",
        "  <log4j:Message><![CDATA[first line",
        "second line]]></log4j:Message>",
        "  <log4j:Throwable><![CDATA[java.lang.RuntimeException: boom",
        "\tat a.b.C.d(C.java:1)",
        "]]></log4j:Throwable>",
        "</log4j:Event>",
        "[12:00:00] [Render thread/WARN]: shaky",
    ] {
        out.extend(p.push(line));
    }
    assert_eq!(out.len(), 4);
    assert_eq!(out[0].message, "Setting user: Steve");
    assert_eq!(out[0].thread.as_deref(), Some("Render thread"));
    assert_eq!(out[0].time, Some(1700000000000));
    assert_eq!(out[1].level, "INFO");
    assert_eq!(out[2].level, "ERROR");
    assert!(out[2]
        .message
        .starts_with("first line\nsecond line\njava.lang.RuntimeException: boom"));
    assert_eq!(out[3].level, "WARN");
}

fn write_zip(path: &std::path::Path, entries: &[(&str, &[u8])]) {
    let f = std::fs::File::create(path).unwrap();
    let mut z = zip::ZipWriter::new(f);
    let o = zip::write::SimpleFileOptions::default();
    for (name, data) in entries {
        z.start_file(*name, o).unwrap();
        z.write_all(data).unwrap();
    }
    z.finish().unwrap();
}

#[test]
fn mod_metadata_and_toggling() {
    let dir = tempfile::tempdir().unwrap();
    let m = dir.path();
    write_zip(
        &m.join("sodium.jar"),
        &[
            (
                "fabric.mod.json",
                br#"{"id":"sodium","name":"Sodium","version":"0.6.0","description":"Fast
renderer","authors":["jellysquid",{"name":"IMS"}],"icon":{"32":"a.png","128":"b.png"}}"#,
            ),
            ("b.png", b"\x89PNG"),
        ],
    );
    write_zip(
        &m.join("jei.jar"),
        &[
            (
                "META-INF/mods.toml",
                b"modLoader=\"javafml\"\n[[mods]]\nmodId=\"jei\"\nversion=\"${file.jarVersion}\"\ndisplayName=\"Just Enough Items\"\nauthors=\"mezz, x\"\n",
            ),
            ("META-INF/MANIFEST.MF", b"Manifest-Version: 1.0\nImplementation-Version: 19.21.0.247\n"),
        ],
    );
    write_zip(
        &m.join("old.jar.disabled"),
        &[(
            "mcmod.info",
            br#"[{"modid":"old","name":"Old Mod","version":"1.0","authorList":["a"]}]"#,
        )],
    );
    std::fs::write(m.join("notes.txt"), "x").unwrap();

    let list = mods::scan(m);
    assert_eq!(list.len(), 3);
    let jei = list
        .iter()
        .find(|x| x.id.as_deref() == Some("jei"))
        .unwrap();
    assert_eq!(jei.version.as_deref(), Some("19.21.0.247"));
    assert_eq!(jei.authors, vec!["mezz", "x"]);
    let sodium = list
        .iter()
        .find(|x| x.id.as_deref() == Some("sodium"))
        .unwrap();
    assert_eq!(sodium.authors, vec!["jellysquid", "IMS"]);
    assert!(sodium
        .icon
        .as_deref()
        .unwrap()
        .starts_with("data:image/png;base64,"));
    let old = list.iter().find(|x| x.name == "Old Mod").unwrap();
    assert!(!old.enabled);

    assert_eq!(
        mods::set_enabled(m, "old.jar.disabled", true).unwrap(),
        "old.jar"
    );
    assert!(m.join("old.jar").exists());
    assert_eq!(
        mods::set_enabled(m, "sodium.jar", false).unwrap(),
        "sodium.jar.disabled"
    );
    assert!(mods::set_enabled(m, "../evil.jar", true).is_err());
    mods::remove(m, "jei.jar").unwrap();
    assert_eq!(mods::scan(m).len(), 2);
}

#[test]
fn mrpack_import_is_safe() {
    let dir = tempfile::tempdir().unwrap();
    let pack = dir.path().join("pack.mrpack");
    let index = br#"{
      "formatVersion": 1, "game": "minecraft", "versionId": "1.0", "name": "Test Pack",
      "files": [
        {"path": "mods/a.jar", "hashes": {"sha1": "aa", "sha512": "x"}, "downloads": ["https://cdn.modrinth.com/a.jar"], "fileSize": 10},
        {"path": "mods/server.jar", "hashes": {"sha1": "bb"}, "env": {"client": "unsupported", "server": "required"}, "downloads": ["https://cdn.modrinth.com/b.jar"], "fileSize": 10},
        {"path": "../escape.jar", "hashes": {"sha1": "cc"}, "downloads": ["https://cdn.modrinth.com/c.jar"], "fileSize": 10}
      ],
      "dependencies": {"minecraft": "1.20.1", "forge": "47.3.0"}
    }"#;
    write_zip(
        &pack,
        &[
            ("modrinth.index.json", index),
            ("overrides/config/a.toml", b"a=1"),
            ("client-overrides/config/a.toml", b"a=2"),
            ("overrides/../../evil.txt", b"no"),
        ],
    );
    let idx = mrpack::read_index(&pack).unwrap();
    assert_eq!(idx.minecraft().unwrap(), "1.20.1");
    assert_eq!(
        idx.loader(),
        (loaders::LoaderKind::Forge, Some("1.20.1-47.3.0".into()))
    );
    let game = dir.path().join("game");
    let tasks = idx.tasks(&game);
    assert_eq!(tasks.len(), 1);
    assert!(tasks[0].path.ends_with("mods/a.jar"));
    mrpack::extract_overrides(&pack, &game).unwrap();
    assert_eq!(
        std::fs::read_to_string(game.join("config/a.toml")).unwrap(),
        "a=2"
    );
    assert!(!dir.path().join("evil.txt").exists());
}

#[test]
fn instances_roundtrip() {
    use doza_core::instance::Instance;
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::new(dir.path());
    let a = Instance::new(
        &paths,
        "Survival Pack!",
        "1.21.4",
        loaders::LoaderKind::Fabric,
        None,
    );
    assert_eq!(a.id, "survival-pack");
    a.save(&paths).unwrap();
    let b = Instance::new(
        &paths,
        "Survival Pack!",
        "1.21.4",
        loaders::LoaderKind::Vanilla,
        None,
    );
    assert_eq!(b.id, "survival-pack-2");
    b.save(&paths).unwrap();
    assert_eq!(Instance::list(&paths).len(), 2);
    assert!(Instance::delete(&paths, "../x").is_err());
    Instance::delete(&paths, &b.id).unwrap();
    assert_eq!(Instance::list(&paths).len(), 1);
}

#[test]
fn legacy_assets_are_materialized() {
    use doza_core::assets::{self, AssetIndex};
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("assets");
    let idx: AssetIndex = serde_json::from_str(
        r#"{"virtual": true, "objects": {"sounds/a.ogg": {"hash": "0a1b2c", "size": 3}, "../bad": {"hash": "ffeedd", "size": 1}}}"#,
    )
    .unwrap();
    let tasks = assets::tasks(&idx, &root);
    assert_eq!(tasks.len(), 2);
    assert!(tasks
        .iter()
        .any(|t| t.url == "https://resources.download.minecraft.net/0a/0a1b2c"));
    let obj = assets::object_path(&root, "0a1b2c");
    std::fs::create_dir_all(obj.parent().unwrap()).unwrap();
    std::fs::write(&obj, b"abc").unwrap();
    let out = assets::materialize_legacy(&idx, &root, "pre-1.6", dir.path())
        .unwrap()
        .unwrap();
    assert_eq!(std::fs::read(out.join("sounds/a.ogg")).unwrap(), b"abc");
}
