//! Skin and cape lookup on ely.by for any nickname.

use crate::{http, Error, Result};
use base64::Engine;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const SKINSYSTEM: &str = "https://skinsystem.ely.by";

#[derive(Debug, Deserialize)]
struct Texture {
    url: String,
    #[serde(default)]
    metadata: Option<HashMap<String, String>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkinInfo {
    pub name: String,
    /// PNG as a data URL, so the viewer never needs CORS.
    pub skin: Option<String>,
    pub cape: Option<String>,
    pub slim: bool,
    pub skin_url: Option<String>,
}

fn data_url(bytes: &[u8]) -> String {
    format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    )
}

pub fn valid_nickname(name: &str) -> bool {
    (1..=32).contains(&name.len())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

pub async fn lookup(c: &Client, name: &str) -> Result<SkinInfo> {
    let name = name.trim();
    if !valid_nickname(name) {
        return Err(Error::other(
            "Nicknames use latin letters, digits and _ only.",
        ));
    }
    let r = c
        .get(format!("{SKINSYSTEM}/textures/{name}"))
        .send()
        .await?
        .error_for_status()?;
    let mut info = SkinInfo {
        name: name.into(),
        skin: None,
        cape: None,
        slim: false,
        skin_url: None,
    };
    if r.status().as_u16() == 204 {
        return Ok(info);
    }
    let body = r.text().await?;
    if body.trim().is_empty() {
        return Ok(info);
    }
    let textures: HashMap<String, Texture> = serde_json::from_str(&body)?;
    if let Some(s) = textures.get("SKIN") {
        info.slim = s
            .metadata
            .as_ref()
            .and_then(|m| m.get("model"))
            .is_some_and(|m| m == "slim");
        info.skin = Some(data_url(&http::get_bytes(c, &s.url).await?));
        info.skin_url = Some(s.url.clone());
    }
    if let Some(cape) = textures.get("CAPE") {
        if let Ok(bytes) = http::get_bytes(c, &cape.url).await {
            info.cape = Some(data_url(&bytes));
        }
    }
    Ok(info)
}
