//! Extraction of legacy (pre-1.19 style) native libraries.

use crate::Result;
use std::io::Read;
use std::path::{Path, PathBuf};

/// Extracts every native jar into `dir`. Skips the work if the same set of
/// jars was already extracted.
pub fn extract(jars: &[(PathBuf, Vec<String>)], dir: &Path) -> Result<()> {
    let marker = dir.join(".doza-natives");
    let fingerprint = jars
        .iter()
        .map(|(p, _)| p.to_string_lossy().to_string())
        .collect::<Vec<_>>()
        .join("\n");
    if std::fs::read_to_string(&marker).ok().as_deref() == Some(fingerprint.as_str()) {
        return Ok(());
    }
    std::fs::create_dir_all(dir)?;
    for (jar, exclude) in jars {
        let file = std::fs::File::open(jar)?;
        let mut zip = zip::ZipArchive::new(file)?;
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i)?;
            let name = entry.name().to_string();
            if entry.is_dir()
                || name.starts_with("META-INF/")
                || exclude.iter().any(|e| name.starts_with(e.as_str()))
                || !crate::paths::is_safe_rel(&name)
            {
                continue;
            }
            let out = crate::paths::join_rel(dir, &name);
            if let Some(p) = out.parent() {
                std::fs::create_dir_all(p)?;
            }
            let mut buf = Vec::with_capacity(entry.size() as usize);
            entry.read_to_end(&mut buf)?;
            std::fs::write(out, buf)?;
        }
    }
    std::fs::write(marker, fingerprint)?;
    Ok(())
}
