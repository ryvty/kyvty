use crate::Result;
use reqwest::{header, Client, StatusCode};
use serde::de::DeserializeOwned;
use std::path::Path;
use std::time::{Duration, SystemTime};

pub const USER_AGENT: &str = concat!(
    "doza-launcher/",
    env!("CARGO_PKG_VERSION"),
    " (github.com/ryvty/doza-launcher)"
);

pub fn client() -> Client {
    Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(Duration::from_secs(10))
        .read_timeout(Duration::from_secs(60))
        .pool_max_idle_per_host(64)
        .build()
        .expect("http client")
}

pub async fn get_json<T: DeserializeOwned>(c: &Client, url: &str) -> Result<T> {
    let r = c.get(url).send().await?.error_for_status()?;
    Ok(r.json().await?)
}

pub async fn get_bytes(c: &Client, url: &str) -> Result<Vec<u8>> {
    let r = c.get(url).send().await?.error_for_status()?;
    Ok(r.bytes().await?.to_vec())
}

/// Fetches JSON through an on-disk cache.
///
/// A cached copy younger than `max_age` is used without touching the network.
/// Otherwise the request is revalidated with its ETag. If the network is down,
/// the stale copy is returned, so the launcher keeps working offline.
pub async fn cached_json<T: DeserializeOwned>(
    c: &Client,
    url: &str,
    cache: &Path,
    max_age: Duration,
) -> Result<T> {
    let etag_path = cache.with_extension("etag");
    if let Ok(meta) = std::fs::metadata(cache) {
        let fresh = meta
            .modified()
            .ok()
            .and_then(|m| SystemTime::now().duration_since(m).ok())
            .is_some_and(|age| age < max_age);
        if fresh {
            if let Ok(v) = read_json(cache) {
                return Ok(v);
            }
        }
    }

    let mut req = c.get(url);
    if cache.exists() {
        if let Ok(tag) = std::fs::read_to_string(&etag_path) {
            req = req.header(header::IF_NONE_MATCH, tag.trim());
        }
    }
    match req.send().await {
        Ok(r) if r.status() == StatusCode::NOT_MODIFIED => {
            touch(cache);
            read_json(cache)
        }
        Ok(r) if r.status().is_success() => {
            let tag = r
                .headers()
                .get(header::ETAG)
                .and_then(|v| v.to_str().ok())
                .map(str::to_owned);
            let body = r.bytes().await?;
            let v: T = serde_json::from_slice(&body)?;
            if let Some(dir) = cache.parent() {
                std::fs::create_dir_all(dir)?;
            }
            std::fs::write(cache, &body)?;
            match tag {
                Some(t) => std::fs::write(&etag_path, t)?,
                None => {
                    let _ = std::fs::remove_file(&etag_path);
                }
            }
            Ok(v)
        }
        Ok(r) => {
            let err = r.error_for_status().unwrap_err();
            read_json(cache).map_err(|_| err.into())
        }
        Err(e) => read_json(cache).map_err(|_| e.into()),
    }
}

fn read_json<T: DeserializeOwned>(p: &Path) -> Result<T> {
    let data = std::fs::read(p)?;
    Ok(serde_json::from_slice(&data)?)
}

fn touch(p: &Path) {
    if let Ok(f) = std::fs::File::options().append(true).open(p) {
        let _ = f.set_modified(SystemTime::now());
    }
}
