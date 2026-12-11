use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, Manager};

use crate::config::GphotoConfig;
use crate::error::{AppError, AppResult};
use crate::models::UpdateInfo;

const GH_API: &str = "https://api.github.com";

#[derive(Debug, Deserialize)]
struct GhRelease {
    tag_name: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    html_url: Option<String>,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Debug, Clone, Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgress {
    pub downloaded: u64,
    pub total: u64,
    pub percent: f64,
}

/// Queries the GitHub releases API for the newest published release.
pub async fn check(app: &AppHandle, cfg: &GphotoConfig) -> AppResult<UpdateInfo> {
    let client = Client::new();
    let url = format!("{GH_API}/repos/{}/releases/latest", cfg.github_repo);
    let resp = client
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .header("User-Agent", "GPhoto-Android-Updater")
        .send()
        .await?;
    let status = resp.status();
    if !status.is_success() {
        return Err(AppError::Message(format!(
            "GitHub release lookup failed ({status})"
        )));
    }
    let release: GhRelease = resp.json().await?;

    let apk = release
        .assets
        .iter()
        .find(|a| a.name.ends_with(".apk"))
        .cloned();

    let current = app.package_info().version.to_string();
    let latest = release.tag_name.trim_start_matches('v').to_string();
    let has_apk = apk.is_some();

    Ok(UpdateInfo {
        update_available: has_apk && is_newer(&latest, &current),
        current_version: current,
        latest_version: latest,
        release_url: release
            .html_url
            .unwrap_or_else(|| format!("https://github.com/{}/releases/latest", cfg.github_repo)),
        release_notes: release.body.unwrap_or_default(),
        published_at: release.published_at.unwrap_or_default(),
        asset_name: apk.as_ref().map(|a| a.name.clone()).unwrap_or_default(),
        asset_url: apk.as_ref().map(|a| a.browser_download_url.clone()).unwrap_or_default(),
        asset_size: apk.as_ref().map(|a| a.size).unwrap_or(0),
        prerelease: release.prerelease,
    })
}

/// Downloads the release APK and reports progress over the `update://progress` event.
pub async fn download(app: &AppHandle, url: &str, file_name: &str) -> AppResult<String> {
    use futures_util::StreamExt;
    use tokio::io::AsyncWriteExt;

    let dir: PathBuf = app.path().app_data_dir()?.join("updates");
    fs::create_dir_all(&dir)?;
    let safe_name = file_name.rsplit('/').next().unwrap_or("gphoto-update.apk");
    let dest = dir.join(safe_name);

    let client = Client::new();
    let resp = client
        .get(url)
        .header("Accept", "application/octet-stream")
        .header("User-Agent", "GPhoto-Android-Updater")
        .send()
        .await?;
    let status = resp.status();
    if !status.is_success() {
        return Err(AppError::Message(format!(
            "Download failed ({status})"
        )));
    }
    let total = resp.content_length().unwrap_or(0);
    let mut file = tokio::fs::File::create(&dest).await?;
    let mut downloaded: u64 = 0;
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        file.write_all(&chunk).await?;
        downloaded += chunk.len() as u64;
        let percent = if total > 0 {
            (downloaded as f64 / total as f64) * 100.0
        } else {
            0.0
        };
        let _ = app.emit(
            "update://progress",
            DownloadProgress {
                downloaded,
                total,
                percent,
            },
        );
    }
    file.flush().await?;
    Ok(dest.to_string_lossy().to_string())
}

/// Hands the downloaded APK to the Android package installer.
pub fn install(app: &AppHandle, path: &str) -> AppResult<()> {
    use tauri_plugin_opener::OpenerExt;
    let p = PathBuf::from(path);
    if !p.exists() {
        return Err(AppError::Message("The downloaded APK is missing".into()));
    }
    app.opener()
        .open_path(path.to_string(), None::<&str>)
        .map_err(|e| AppError::Message(format!("Could not start the installer: {e}")))
}

/// Compares two semantic versions (`1.2.3` vs `v1.2.4`).
pub fn is_newer(candidate: &str, current: &str) -> bool {
    let c = parse_version(candidate);
    let cur = parse_version(current);
    for i in 0..c.len().max(cur.len()) {
        let a = c.get(i).copied().unwrap_or(0);
        let b = cur.get(i).copied().unwrap_or(0);
        if a != b {
            return a > b;
        }
    }
    false
}

fn parse_version(value: &str) -> Vec<u64> {
    let cleaned = value.trim().trim_start_matches('v');
    let core = cleaned
        .split(['-', '+'])
        .next()
        .unwrap_or(cleaned)
        .to_string();
    core.split('.')
        .map(|part| {
            part.chars()
                .take_while(|c| c.is_ascii_digit())
                .collect::<String>()
                .parse::<u64>()
                .unwrap_or(0)
        })
        .collect()
}
