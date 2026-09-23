//! Parallel, verified, resumable-by-skip file downloads.

use crate::{Error, Result};
use futures::{stream, StreamExt};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, UNIX_EPOCH};
use tokio::io::AsyncWriteExt;

#[derive(Debug, Clone)]
pub struct Task {
    pub url: String,
    pub path: PathBuf,
    pub sha1: Option<String>,
    pub size: Option<u64>,
}

impl Task {
    pub fn new(url: impl Into<String>, path: impl Into<PathBuf>) -> Self {
        Self {
            url: url.into(),
            path: path.into(),
            sha1: None,
            size: None,
        }
    }
    pub fn sha1(mut self, s: Option<String>) -> Self {
        self.sha1 = s;
        self
    }
    pub fn size(mut self, s: Option<u64>) -> Self {
        self.size = s;
        self
    }
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub stage: String,
    pub done_files: u64,
    pub total_files: u64,
    pub done_bytes: u64,
    pub total_bytes: u64,
}

pub type ProgressFn = Arc<dyn Fn(Progress) + Send + Sync>;

pub fn no_progress() -> ProgressFn {
    Arc::new(|_| {})
}

/// Remembers files already hashed (by size and mtime), so a launch doesn't
/// rehash thousands of files every time.
#[derive(Default, Serialize, Deserialize)]
struct VerifiedIndex {
    files: HashMap<String, (u64, u64)>,
}

pub struct Verified {
    path: PathBuf,
    inner: Mutex<VerifiedIndex>,
}

impl Verified {
    pub fn load(path: PathBuf) -> Self {
        let inner = std::fs::read(&path)
            .ok()
            .and_then(|d| serde_json::from_slice(&d).ok())
            .unwrap_or_default();
        Self {
            path,
            inner: Mutex::new(inner),
        }
    }

    fn stamp(p: &Path) -> Option<(u64, u64)> {
        let m = std::fs::metadata(p).ok()?;
        let t = m
            .modified()
            .ok()?
            .duration_since(UNIX_EPOCH)
            .ok()?
            .as_millis() as u64;
        Some((m.len(), t))
    }

    fn is_fresh(&self, p: &Path) -> bool {
        let key = p.to_string_lossy().to_string();
        match (self.inner.lock().unwrap().files.get(&key), Self::stamp(p)) {
            (Some(a), Some(b)) => *a == b,
            _ => false,
        }
    }

    fn mark(&self, p: &Path) {
        if let Some(s) = Self::stamp(p) {
            let key = p.to_string_lossy().to_string();
            self.inner.lock().unwrap().files.insert(key, s);
        }
    }

    pub fn save(&self) {
        let inner = self.inner.lock().unwrap();
        if let Some(dir) = self.path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(data) = serde_json::to_vec(&*inner) {
            let tmp = self.path.with_extension("tmp");
            if std::fs::write(&tmp, data).is_ok() {
                let _ = std::fs::rename(tmp, &self.path);
            }
        }
    }
}

pub fn sha1_file(p: &Path) -> std::io::Result<String> {
    use std::io::Read;
    let mut f = std::fs::File::open(p)?;
    let mut h = Sha1::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex::encode(h.finalize()))
}

/// True when the file on disk already satisfies the task.
fn is_valid(t: &Task, verified: &Verified) -> bool {
    let Ok(meta) = std::fs::metadata(&t.path) else {
        return false;
    };
    if let Some(size) = t.size {
        if meta.len() != size {
            return false;
        }
    }
    match &t.sha1 {
        None => true,
        Some(expected) => {
            if verified.is_fresh(&t.path) {
                return true;
            }
            let ok = sha1_file(&t.path)
                .map(|h| h.eq_ignore_ascii_case(expected))
                .unwrap_or(false);
            if ok {
                verified.mark(&t.path);
            }
            ok
        }
    }
}

async fn fetch_one(c: &Client, t: &Task, counter: &AtomicU64) -> Result<()> {
    if let Some(dir) = t.path.parent() {
        tokio::fs::create_dir_all(dir).await?;
    }
    let part = t.path.with_extension(format!(
        "{}part",
        t.path
            .extension()
            .map(|e| format!("{}.", e.to_string_lossy()))
            .unwrap_or_default()
    ));
    let mut resp = c.get(&t.url).send().await?.error_for_status()?;
    let mut file = tokio::fs::File::create(&part).await?;
    let mut hasher = Sha1::new();
    let mut written = 0u64;
    while let Some(chunk) = resp.chunk().await? {
        hasher.update(&chunk);
        file.write_all(&chunk).await?;
        written += chunk.len() as u64;
        counter.fetch_add(chunk.len() as u64, Ordering::Relaxed);
    }
    file.flush().await?;
    drop(file);
    if let Some(expected) = &t.sha1 {
        let got = hex::encode(hasher.finalize());
        if !got.eq_ignore_ascii_case(expected) {
            let _ = tokio::fs::remove_file(&part).await;
            counter.fetch_sub(written, Ordering::Relaxed);
            return Err(Error::Hash(t.path.display().to_string()));
        }
    }
    tokio::fs::rename(&part, &t.path).await?;
    Ok(())
}

/// Downloads every task that isn't already on disk, `concurrency` at a time.
pub async fn download_all(
    c: &Client,
    tasks: Vec<Task>,
    concurrency: usize,
    verified: &Arc<Verified>,
    stage: &str,
    progress: &ProgressFn,
) -> Result<()> {
    let mut seen = HashSet::new();
    let tasks: Vec<Task> = tasks
        .into_iter()
        .filter(|t| seen.insert(t.path.clone()))
        .collect();

    let verified_arc = verified.clone();
    let pending: Vec<Task> = tokio::task::spawn_blocking(move || {
        let threads = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4)
            .min(16);
        let chunk = tasks.len().div_ceil(threads).max(1);
        std::thread::scope(|s| {
            let handles: Vec<_> = tasks
                .chunks(chunk)
                .map(|part| {
                    let v = &verified_arc;
                    s.spawn(move || {
                        part.iter()
                            .filter(|t| !is_valid(t, v))
                            .cloned()
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            handles
                .into_iter()
                .flat_map(|h| h.join().unwrap_or_default())
                .collect()
        })
    })
    .await
    .map_err(|e| Error::other(e.to_string()))?;

    let total_files = pending.len() as u64;
    let total_bytes: u64 = pending.iter().filter_map(|t| t.size).sum();
    let bytes = Arc::new(AtomicU64::new(0));
    let files = Arc::new(AtomicU64::new(0));
    let report = |force: bool, last: &mut Instant| {
        if force || last.elapsed() >= Duration::from_millis(80) {
            *last = Instant::now();
            progress(Progress {
                stage: stage.into(),
                done_files: files.load(Ordering::Relaxed),
                total_files,
                done_bytes: bytes.load(Ordering::Relaxed),
                total_bytes,
            });
        }
    };
    let mut last = Instant::now() - Duration::from_secs(1);
    report(true, &mut last);
    if pending.is_empty() {
        return Ok(());
    }

    let mut results = stream::iter(pending.into_iter().map(|t| {
        let bytes = bytes.clone();
        let files = files.clone();
        async move {
            let mut attempt = 0u32;
            loop {
                match fetch_one(c, &t, &bytes).await {
                    Ok(()) => {
                        files.fetch_add(1, Ordering::Relaxed);
                        return Ok(t);
                    }
                    Err(e) if attempt >= 3 => {
                        return Err(Error::other(format!("{} ({})", e, t.url)));
                    }
                    Err(_) => {
                        attempt += 1;
                        tokio::time::sleep(Duration::from_millis(400 * 2u64.pow(attempt))).await;
                    }
                }
            }
        }
    }))
    .buffer_unordered(concurrency.max(1));

    let mut first_err = None;
    while let Some(r) = results.next().await {
        match r {
            Ok(t) => {
                if t.sha1.is_some() {
                    verified.mark(&t.path);
                }
            }
            Err(e) => {
                if first_err.is_none() {
                    first_err = Some(e);
                }
            }
        }
        report(false, &mut last);
    }
    report(true, &mut last);
    verified.save();
    match first_err {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

/// Single download with retries and no progress; for small one-off files.
pub async fn download_one(c: &Client, t: &Task) -> Result<()> {
    let counter = AtomicU64::new(0);
    let mut attempt = 0u32;
    loop {
        match fetch_one(c, t, &counter).await {
            Ok(()) => return Ok(()),
            Err(e) if attempt >= 2 => return Err(e),
            Err(_) => {
                attempt += 1;
                tokio::time::sleep(Duration::from_millis(500 * u64::from(attempt))).await;
            }
        }
    }
}
