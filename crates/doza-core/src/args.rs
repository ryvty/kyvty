//! Turning version arguments into a command line.

use crate::meta::{rules_allow, Argument, Env, VersionJson};
use std::collections::HashMap;

pub type Vars = HashMap<String, String>;

/// Replaces `${name}` placeholders. Unknown placeholders are left untouched.
pub fn substitute(s: &str, vars: &Vars) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(start) = rest.find("${") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        match after.find('}') {
            Some(end) => {
                let key = &after[..end];
                match vars.get(key) {
                    Some(v) => out.push_str(v),
                    None => {
                        out.push_str("${");
                        out.push_str(key);
                        out.push('}');
                    }
                }
                rest = &after[end + 1..];
            }
            None => {
                out.push_str(&rest[start..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

fn eval(list: &[Argument], env: &Env) -> Vec<String> {
    let mut out = Vec::new();
    for a in list {
        match a {
            Argument::Plain(s) => out.push(s.clone()),
            Argument::Conditional { rules, value } => {
                if rules_allow(Some(rules), env) {
                    out.extend(value.to_vec());
                }
            }
        }
    }
    out
}

/// JVM arguments declared by the version (before our own flags are added).
pub fn jvm_args(v: &VersionJson, env: &Env, vars: &Vars) -> Vec<String> {
    let raw = match &v.arguments {
        Some(a) if !a.jvm.is_empty() => eval(&a.jvm, env),
        _ => {
            let mut d = Vec::new();
            if env.os == "windows" {
                d.push("-XX:HeapDumpPath=MojangTricksIntelDriversForPerformance_javaw.exe_minecraft.exe.heapdump".into());
            }
            d.push("-Djava.library.path=${natives_directory}".into());
            d.push("-cp".into());
            d.push("${classpath}".into());
            d
        }
    };
    raw.iter().map(|s| substitute(s, vars)).collect()
}

/// Game arguments, for both the modern and the legacy format.
pub fn game_args(v: &VersionJson, env: &Env, vars: &Vars) -> Vec<String> {
    let raw: Vec<String> = match (&v.arguments, &v.minecraft_arguments) {
        (Some(a), _) if !a.game.is_empty() => eval(&a.game, env),
        (_, Some(s)) => s.split_whitespace().map(str::to_owned).collect(),
        _ => Vec::new(),
    };
    raw.iter().map(|s| substitute(s, vars)).collect()
}

/// Aikar-style G1 flags. They cut GC pauses noticeably on modded clients.
pub fn optimized_jvm_flags() -> Vec<String> {
    [
        "-XX:+UseG1GC",
        "-XX:+ParallelRefProcEnabled",
        "-XX:MaxGCPauseMillis=200",
        "-XX:+UnlockExperimentalVMOptions",
        "-XX:+DisableExplicitGC",
        "-XX:G1NewSizePercent=30",
        "-XX:G1MaxNewSizePercent=40",
        "-XX:G1HeapRegionSize=8M",
        "-XX:G1ReservePercent=20",
        "-XX:G1HeapWastePercent=5",
        "-XX:G1MixedGCCountTarget=4",
        "-XX:InitiatingHeapOccupancyPercent=15",
        "-XX:G1MixedGCLiveThresholdPercent=90",
        "-XX:G1RSetUpdatingPauseTimePercent=5",
        "-XX:SurvivorRatio=32",
        "-XX:+PerfDisableSharedMem",
        "-XX:MaxTenuringThreshold=1",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

/// Splits a user-typed argument string, honouring double quotes.
pub fn split_user_args(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut has = false;
    for c in s.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                has = true;
            }
            c if c.is_whitespace() && !quoted => {
                if has {
                    out.push(std::mem::take(&mut cur));
                    has = false;
                }
            }
            c => {
                cur.push(c);
                has = true;
            }
        }
    }
    if has {
        out.push(cur);
    }
    out
}
