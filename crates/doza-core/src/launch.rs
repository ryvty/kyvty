//! Builds the java command line and starts the game.

use crate::args::{self, Vars};
use crate::meta::{resolve_libraries, Env, LibKind, VersionJson};
use crate::{Error, Paths, Result};
use std::path::{Path, PathBuf};
use std::process::Stdio;

#[derive(Debug, Clone)]
pub struct LaunchOptions {
    pub java: PathBuf,
    pub memory_mb: u32,
    pub optimized_flags: bool,
    pub extra_jvm: Vec<String>,
    pub game_dir: PathBuf,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub player: String,
    pub uuid: String,
    pub access_token: String,
    /// authlib-injector jar and the auth server it should point to.
    pub authlib: Option<(PathBuf, String)>,
    /// `host[:port]` to join right after start.
    pub server: Option<String>,
    /// Directory with legacy virtual assets, if the version needs one.
    pub game_assets: Option<PathBuf>,
    pub launcher_version: String,
}

#[derive(Debug, Clone)]
pub struct LaunchPlan {
    pub java: PathBuf,
    pub args: Vec<String>,
    pub cwd: PathBuf,
}

fn p(path: &Path) -> String {
    path.to_string_lossy().to_string()
}

pub fn classpath(paths: &Paths, env: &Env, v: &VersionJson) -> Vec<PathBuf> {
    let mut cp: Vec<PathBuf> = resolve_libraries(v, env)
        .into_iter()
        .filter(|l| l.kind == LibKind::Classpath)
        .map(|l| paths.library(&l.path))
        .collect();
    cp.push(paths.version_jar(&v.id));
    cp
}

pub fn build(paths: &Paths, env: &Env, v: &VersionJson, o: &LaunchOptions) -> Result<LaunchPlan> {
    let main_class = v
        .main_class
        .clone()
        .ok_or_else(|| Error::other(format!("{} has no main class", v.id)))?;

    let mut env = env.clone();
    if o.width.is_some() && o.height.is_some() {
        env.features.insert("has_custom_resolution".into(), true);
    }
    if o.server.is_some() {
        env.features
            .insert("is_quick_play_multiplayer".into(), true);
    }

    let cp = classpath(paths, &env, v)
        .iter()
        .map(|p| p.to_string_lossy().to_string())
        .collect::<Vec<_>>()
        .join(env.classpath_separator());

    let asset_index = v
        .asset_index
        .as_ref()
        .map(|a| a.id.clone())
        .or_else(|| v.assets.clone())
        .unwrap_or_else(|| "legacy".into());
    let assets_root = paths.assets();
    let game_assets = o.game_assets.clone().unwrap_or_else(|| assets_root.clone());

    let mut vars = Vars::new();
    let mut set = |k: &str, val: String| {
        vars.insert(k.to_string(), val);
    };
    set("auth_player_name", o.player.clone());
    set("version_name", v.id.clone());
    set("game_directory", p(&o.game_dir));
    set("assets_root", p(&assets_root));
    set("game_assets", p(&game_assets));
    set("assets_index_name", asset_index);
    set("auth_uuid", o.uuid.clone());
    set("auth_access_token", o.access_token.clone());
    set(
        "auth_session",
        format!("token:{}:{}", o.access_token, o.uuid),
    );
    set("auth_xuid", "0".into());
    set("clientid", "0".into());
    set("user_type", "mojang".into());
    set("user_properties", "{}".into());
    set(
        "version_type",
        v.kind.clone().unwrap_or_else(|| "release".into()),
    );
    set("natives_directory", p(&paths.natives(&v.id)));
    set("launcher_name", "doza".into());
    set("launcher_version", o.launcher_version.clone());
    set("classpath", cp);
    set("classpath_separator", env.classpath_separator().into());
    set("library_directory", p(&paths.libraries()));
    if let (Some(w), Some(h)) = (o.width, o.height) {
        set("resolution_width", w.to_string());
        set("resolution_height", h.to_string());
    }
    if let Some(s) = &o.server {
        set("quickPlayMultiplayer", s.clone());
    }

    let mut out: Vec<String> = Vec::new();
    let mem = o.memory_mb.max(512);
    out.push(format!("-Xmx{mem}M"));
    out.push(format!("-Xms{}M", (mem / 2).max(512)));
    let user_picked_gc = o
        .extra_jvm
        .iter()
        .any(|a| a.starts_with("-XX:+Use") && a.ends_with("GC"));
    if o.optimized_flags && !user_picked_gc {
        out.extend(args::optimized_jvm_flags());
    }
    out.push("-Dfile.encoding=UTF-8".into());
    out.push("-Dstdout.encoding=UTF-8".into());
    out.push("-Dstderr.encoding=UTF-8".into());
    out.push("-Dlog4j2.formatMsgNoLookups=true".into());
    out.extend(o.extra_jvm.iter().cloned());
    if let Some((jar, server)) = &o.authlib {
        out.push(format!("-javaagent:{}={}", p(jar), server));
        out.push("-Dauthlibinjector.noShowServerName".into());
    }
    out.extend(args::jvm_args(v, &env, &vars));
    if let Some(log) = v.logging.as_ref().and_then(|l| l.client.as_ref()) {
        let file = paths.assets().join("log_configs").join(&log.file.id);
        if file.exists() {
            let mut lv = Vars::new();
            lv.insert("path".into(), p(&file));
            out.push(args::substitute(&log.argument, &lv));
        }
    }
    out.push(main_class);

    let game = args::game_args(v, &env, &vars);
    let modern_quick_play = game.iter().any(|a| a == "--quickPlayMultiplayer");
    let has_width = game.iter().any(|a| a == "--width");
    out.extend(game);
    if let Some(server) = &o.server {
        if !modern_quick_play {
            let (host, port) = server
                .rsplit_once(':')
                .unwrap_or((server.as_str(), "25565"));
            out.extend(["--server".into(), host.into(), "--port".into(), port.into()]);
        }
    }
    if let (Some(w), Some(h), false) = (o.width, o.height, has_width) {
        out.extend([
            "--width".into(),
            w.to_string(),
            "--height".into(),
            h.to_string(),
        ]);
    }

    Ok(LaunchPlan {
        java: o.java.clone(),
        args: out,
        cwd: o.game_dir.clone(),
    })
}

/// Quotes one argument for a Java `@argfile`.
fn argfile_quote(a: &str) -> String {
    format!("\"{}\"", a.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Starts the game with piped output. Very long command lines go through a
/// Java `@argfile` so Windows' 32k limit never bites.
pub fn spawn(plan: &LaunchPlan, java_major: u32) -> Result<tokio::process::Child> {
    std::fs::create_dir_all(&plan.cwd)?;
    let mut cmd = tokio::process::Command::new(&plan.java);
    let total: usize = plan.args.iter().map(|a| a.len() + 3).sum();
    if total > 30_000 && java_major >= 9 {
        let file = plan.cwd.join(".doza-args.txt");
        let body = plan
            .args
            .iter()
            .map(|a| argfile_quote(a))
            .collect::<Vec<_>>()
            .join("\n");
        std::fs::write(&file, body)?;
        cmd.arg(format!("@{}", file.to_string_lossy()));
    } else {
        cmd.args(&plan.args);
    }
    cmd.current_dir(&plan.cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(false);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000);
    Ok(cmd.spawn()?)
}

/// Hides the access token in anything shown to the user.
pub fn redact(args: &[String], token: &str) -> Vec<String> {
    if token.is_empty() {
        return args.to_vec();
    }
    args.iter().map(|a| a.replace(token, "••••••")).collect()
}
