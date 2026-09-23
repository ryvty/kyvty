//! Reads a crashed game's log and says what most likely went wrong.

use regex::Regex;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagnosis {
    /// Stable key; the UI translates it.
    pub kind: String,
    /// Extra detail pulled from the log (mod names, versions).
    pub detail: Option<String>,
}

fn d(kind: &str, detail: Option<String>) -> Diagnosis {
    Diagnosis {
        kind: kind.into(),
        detail,
    }
}

fn first_capture(re: &str, text: &str) -> Option<String> {
    Regex::new(re)
        .ok()?
        .captures(text)?
        .get(1)
        .map(|m| m.as_str().trim().to_string())
}

/// Most specific findings first. Empty when nothing is recognised.
pub fn analyze(log: &str) -> Vec<Diagnosis> {
    let mut out = Vec::new();
    let has = |s: &str| log.contains(s);

    if has("UnsupportedClassVersionError")
        || has("compiled by a more recent version of the Java Runtime")
    {
        let detail = first_capture(r"class file version (\d+)\.\d+", log)
            .and_then(|v| v.parse::<u32>().ok())
            .map(|v| format!("Java {}", v.saturating_sub(44)));
        out.push(d("java_too_old", detail));
    }
    if has("Could not reserve enough space for") || has("Invalid maximum heap size") {
        out.push(d("heap_reserve", None));
    }
    if has("java.lang.OutOfMemoryError") {
        out.push(d("out_of_memory", None));
    }

    // Fabric / Quilt dependency resolution
    if has("Incompatible mods found!")
        || has("Mod resolution encountered an incompatible mod set")
        || has("Some of your mods are incompatible")
    {
        let re = Regex::new(r"(?m)^\s*-\s*(?:Mod|Install|Replace)\s.*$").unwrap();
        let lines: Vec<&str> = re
            .find_iter(log)
            .map(|m| m.as_str().trim())
            .take(6)
            .collect();
        out.push(d(
            "mod_dependencies",
            (!lines.is_empty()).then(|| lines.join("\n")),
        ));
    }
    // Forge / NeoForge
    if has("Missing or unsupported mandatory dependencies")
        || has("Mod ID: '") && has("Requested by: '")
    {
        let re = Regex::new(r"Mod ID: '([^']+)', Requested by: '([^']+)'").unwrap();
        let lines: Vec<String> = re
            .captures_iter(log)
            .take(6)
            .map(|c| format!("{} ← {}", &c[1], &c[2]))
            .collect();
        out.push(d(
            "mod_dependencies",
            (!lines.is_empty()).then(|| lines.join("\n")),
        ));
    }
    if has("DuplicateModsFoundException")
        || has("Found duplicate mods")
        || has("Duplicate mods found")
    {
        out.push(d(
            "duplicate_mods",
            first_capture(r"Mod ID: '([^']+)'", log),
        ));
    }
    if has("Mixin apply failed")
        || has("MixinApplyError")
        || has("InvalidInjectionException")
        || has("MixinTransformerError")
    {
        let detail = first_capture(r"Mixin apply for mod (\S+) failed", log)
            .or_else(|| first_capture(r"from mod (\S+)", log))
            .or_else(|| first_capture(r"(\S+)\.mixins\.json", log));
        out.push(d("mixin_conflict", detail));
    }
    if has("Pixel format not accelerated")
        || has("GLFW error 65542")
        || has("GLFW error 65543")
        || has("WGL: The driver does not appear to support OpenGL")
        || has("No OpenGL context")
    {
        out.push(d("gpu_driver", None));
    }
    if (has("NoClassDefFoundError") || has("ClassNotFoundException")) && out.is_empty() {
        out.push(d(
            "missing_class",
            first_capture(
                r"(?:NoClassDefFoundError|ClassNotFoundException):\s*(\S+)",
                log,
            ),
        ));
    }
    if has("Failed to verify authentication") || has("Invalid session") {
        out.push(d("session", None));
    }
    out.dedup();
    out
}
