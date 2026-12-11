mod android;
mod config;
mod gphoto_plugin;
mod db;
mod drive;
mod error;
mod local;
mod models;
mod oauth;
mod updater;

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::Utc;
use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use config::GphotoConfig;
use db::Db;
use error::{AppError, AppResult};
use local::ThumbCache;
use models::{
    Account, AppInfo, BackupResult, BackupSummary, PermissionState, Photo, UpdateInfo,
};

// ---------------------------------------------------------------- app state

pub struct AppState {
    pub db: Db,
    pub thumbs: ThumbCache,
    pub cfg: Mutex<GphotoConfig>,
}

impl AppState {
    fn config(&self) -> GphotoConfig {
        self.cfg.lock().map(|c| c.clone()).unwrap_or_default()
    }
}

fn state(app: &AppHandle) -> State<'_, AppState> {
    app.state::<AppState>()
}

fn config_of(app: &AppHandle) -> GphotoConfig {
    state(app).config()
}

// ---------------------------------------------------------------- commands

/// Replaces a stored secret with a marker so it never reaches the web view.
fn mask_secret(secret: &str) -> String {
    if secret.is_empty() {
        String::new()
    } else {
        "***".to_string()
    }
}

#[tauri::command]
fn app_info(app: AppHandle) -> AppInfo {
    let pkg = app.package_info();
    AppInfo {
        name: pkg.name.clone(),
        version: pkg.version.to_string(),
        identifier: app.config().identifier.clone(),
        platform: std::env::consts::OS.to_string(),
    }
}

#[tauri::command]
fn get_config(app: AppHandle) -> GphotoConfig {
    let mut cfg = config_of(&app);
    cfg.client_secret = mask_secret(&cfg.client_secret);
    cfg
}

#[tauri::command]
fn set_config(
    app: AppHandle,
    client_id: Option<String>,
    client_secret: Option<String>,
) -> Result<GphotoConfig, String> {
    let s = state(&app);
    {
        let mut cfg = s.config();
        if let Some(v) = client_id {
            if !v.trim().is_empty() {
                cfg.client_id = v.trim().to_string();
                s.db
                    .set_setting("client_id", &cfg.client_id)
                    .map_err(|e| e.to_string())?;
            }
        }
        if let Some(v) = client_secret {
            if !v.trim().is_empty() {
                cfg.client_secret = v.trim().to_string();
                s.db
                    .set_setting("client_secret", &cfg.client_secret)
                    .map_err(|e| e.to_string())?;
            }
        }
        let mut guard = s
            .cfg
            .lock()
            .map_err(|_| "config lock poisoned".to_string())?;
        *guard = cfg;
    }
    let mut cfg = config_of(&app);
    cfg.client_secret = mask_secret(&cfg.client_secret);
    Ok(cfg)
}

#[tauri::command]
fn list_accounts(app: AppHandle) -> Result<Vec<Account>, String> {
    state(&app).db.list_accounts().map_err(|e| e.to_string())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OauthStart {
    url: String,
    state: String,
}

/// Builds the Google consent URL. The frontend opens it in the system browser.
#[tauri::command]
fn oauth_start(app: AppHandle) -> Result<OauthStart, String> {
    let cfg = config_of(&app);
    if !cfg.is_configured() {
        return Err(
            "Google OAuth is not configured yet. Add your Client ID in Settings first.".to_string(),
        );
    }
    let nonce = random_nonce();
    state(&app)
        .db
        .set_setting("oauth_state", &nonce)
        .map_err(|e| e.to_string())?;
    Ok(OauthStart {
        url: oauth::build_auth_url(&cfg, &nonce),
        state: nonce,
    })
}

/// Finishes the OAuth handshake once the browser redirects back via gphoto://callback.
#[tauri::command]
async fn oauth_complete(app: AppHandle, code: String, state_value: String) -> Result<Account, String> {
    let expected = state(&app).db.get_setting("oauth_state").unwrap_or_default();
    if !expected.is_empty() && state_value != expected {
        return Err("OAuth state mismatch - the sign-in was aborted".to_string());
    }
    let cfg = config_of(&app);
    let tokens = oauth::exchange_code(&cfg, &code).await.map_err(|e| e.to_string())?;
    let profile = drive::about(&tokens.access_token).await.map_err(|e| e.to_string())?;

    let db = &state(&app).db;
    let id = db
        .upsert_account(
            &profile.email,
            &profile.display_name,
            &tokens.access_token,
            tokens.refresh_token.as_deref(),
            tokens.expires_at,
        )
        .map_err(|e| e.to_string())?;
    db.update_quota(id, profile.storage.total, profile.storage.used)
        .map_err(|e| e.to_string())?;
    db.set_setting("oauth_state", "").ok();

    let accounts = db.list_accounts().map_err(|e| e.to_string())?;
    accounts
        .into_iter()
        .find(|a| a.id == id)
        .ok_or_else(|| "The account could not be stored".to_string())
}

#[tauri::command]
async fn disconnect_account(app: AppHandle, account_id: i64) -> Result<(), String> {
    let db = &state(&app).db;
    if let Ok(Some((token, _, _))) = db.account_tokens(account_id) {
        let cfg = config_of(&app);
        let _ = oauth::revoke(&cfg, &token).await;
    }
    db.delete_photos_of_account(account_id).map_err(|e| e.to_string())?;
    db.delete_account(account_id).map_err(|e| e.to_string())?;
    Ok(())
}

/// Refreshes the storage quota of every connected account.
#[tauri::command]
async fn refresh_quotas(app: AppHandle) -> Result<Vec<Account>, String> {
    let accounts = state(&app).db.list_accounts().map_err(|e| e.to_string())?;
    for account in accounts {
        if let Ok(token) = ensure_token(&app, account.id).await {
            if let Ok(profile) = drive::about(&token).await {
                let _ = state(&app)
                    .db
                    .update_quota(account.id, profile.storage.total, profile.storage.used);
            }
        }
    }
    state(&app).db.list_accounts().map_err(|e| e.to_string())
}

#[tauri::command]
fn list_photos(app: AppHandle) -> Result<Vec<Photo>, String> {
    state(&app).db.list_photos().map_err(|e| e.to_string())
}

/// Scans the local device storage.
#[tauri::command]
async fn scan_device_photos(app: AppHandle) -> Result<Vec<Photo>, String> {
    let photos = local::scan_photos().map_err(|e| e.to_string())?;
    state(&app)
        .db
        .upsert_photos(&photos)
        .map_err(|e| e.to_string())?;
    state(&app).db.list_photos().map_err(|e| e.to_string())
}

/// Syncs every connected Google Drive account (all pages).
#[tauri::command]
async fn sync_drive_photos(app: AppHandle) -> Result<Vec<Photo>, String> {
    let accounts = state(&app).db.list_accounts().map_err(|e| e.to_string())?;
    let mut all: Vec<Photo> = Vec::new();

    for account in accounts {
        let token = match ensure_token(&app, account.id).await {
            Ok(t) => t,
            Err(e) => {
                log::warn!("account {} could not be refreshed: {}", account.email, e);
                continue;
            }
        };
        let mut page_token: Option<String> = None;
        for _ in 0..50 {
            let page = match drive::list_images(
                &token,
                account.id,
                &account.email,
                page_token.as_deref(),
                1000,
            )
            .await
            {
                Ok(p) => p,
                Err(e) => {
                    log::warn!("drive listing failed for {}: {}", account.email, e);
                    break;
                }
            };
            all.extend(page.files.clone());
            state(&app)
                .db
                .upsert_photos(&page.files)
                .map_err(|e| e.to_string())?;
            match page.next_page_token {
                Some(next) if !next.is_empty() => page_token = Some(next),
                _ => break,
            }
        }
        if let Ok(profile) = drive::about(&token).await {
            let _ = state(&app)
                .db
                .update_quota(account.id, profile.storage.total, profile.storage.used);
        }
    }
    state(&app).db.list_photos().map_err(|e| e.to_string())
}

/// Lazily renders a thumbnail for a local photo as a data URL.
#[tauri::command]
fn device_thumbnail(app: AppHandle, path: String, size: Option<u32>) -> Option<String> {
    let size = size.unwrap_or(480).clamp(64, 2048);
    let key = format!("{}@{}", path, size);
    if let Some(cached) = state(&app).thumbs.get(&key) {
        return Some(cached);
    }
    let data = local::thumbnail(&path, size)?;
    state(&app).thumbs.put(&key, &data);
    Some(data)
}

/// Local cache path of a Drive thumbnail (`{account}_{file}_{size}.jpg`).
fn thumb_cache_path(
    app: &AppHandle,
    account_id: i64,
    file_id: &str,
    size: u32,
) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_cache_dir()
        .map_err(|error| error.to_string())?
        .join("thumbs");
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    let safe: String = file_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    Ok(dir.join(format!("{}_{}_{}.jpg", account_id, safe, size)))
}

/// Returns a cached thumbnail file for a Drive photo, fetching it when needed.
///
/// The returned path can be rendered with `convertFileSrc` in the web view.
#[tauri::command]
async fn drive_thumbnail(
    app: AppHandle,
    file_id: String,
    account_id: Option<i64>,
    size: Option<u32>,
) -> Result<String, String> {
    let size = size.unwrap_or(400).clamp(64, 2048);
    let accounts = state(&app).db.list_accounts().map_err(|e| e.to_string())?;
    let candidates: Vec<Account> = match account_id {
        Some(id) => accounts.into_iter().filter(|a| a.id == id).collect(),
        None => accounts,
    };
    if candidates.is_empty() {
        return Err("Connect a Google account to load Drive thumbnails".to_string());
    }

    // Disk cache first: no network, no token work.
    for account in &candidates {
        let path = thumb_cache_path(&app, account.id, &file_id, size)?;
        if path.is_file() {
            return Ok(path.to_string_lossy().to_string());
        }
    }

    let mut last_error = "The thumbnail could not be generated".to_string();
    for account in &candidates {
        let dest = thumb_cache_path(&app, account.id, &file_id, size)?;
        let token = match ensure_token(&app, account.id).await {
            Ok(token) => token,
            Err(error) => {
                last_error = error.to_string();
                continue;
            }
        };
        let bytes = match drive::thumbnail_bytes(&token, &file_id, size).await {
            Ok(bytes) => bytes,
            Err(AppError::Auth(_)) => {
                let fresh = match force_token(&app, account.id).await {
                    Ok(token) => token,
                    Err(error) => {
                        last_error = error.to_string();
                        continue;
                    }
                };
                match drive::thumbnail_bytes(&fresh, &file_id, size).await {
                    Ok(bytes) => bytes,
                    Err(error) => {
                        last_error = error.to_string();
                        continue;
                    }
                }
            }
            Err(error) => {
                last_error = error.to_string();
                continue;
            }
        };
        std::fs::write(&dest, &bytes).map_err(|error| error.to_string())?;
        return Ok(dest.to_string_lossy().to_string());
    }
    Err(last_error)
}

#[tauri::command]
async fn delete_photo(
    app: AppHandle,
    id: String,
    source: String,
    local_path: Option<String>,
    drive_file_id: Option<String>,
    account_id: Option<i64>,
) -> Result<(), String> {
    if source == "drive" {
        if let (Some(file_id), Some(account)) = (drive_file_id, account_id) {
            let token = ensure_token(&app, account).await.map_err(|e| e.to_string())?;
            drive::trash_file(&token, &file_id).await.map_err(|e| e.to_string())?;
        }
    } else if let Some(path) = local_path {
        std::fs::remove_file(&path).map_err(|e| e.to_string())?;
    }
    state(&app).db.delete_photos(&[id]).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
async fn backup_photo(app: AppHandle, path: String) -> Result<BackupResult, String> {
    let summary = backup_paths(&app, vec![path.clone()]).await?;
    summary
        .results
        .into_iter()
        .next()
        .ok_or_else(|| "Nothing was backed up".to_string())
}

/// Smart Backup: uploads local photos to the account with the most free space.
#[tauri::command]
async fn backup_all(app: AppHandle, paths: Option<Vec<String>>) -> Result<BackupSummary, String> {
    let paths = match paths {
        Some(p) if !p.is_empty() => p,
        _ => local::scan_photos()
            .map_err(|e| e.to_string())?
            .into_iter()
            .filter_map(|p| p.local_path)
            .collect(),
    };
    backup_paths(&app, paths).await
}

#[tauri::command]
async fn download_photo(app: AppHandle, id: String) -> Result<String, String> {
    let photos = state(&app).db.list_photos().map_err(|e| e.to_string())?;
    let photo = photos
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| "The photo could not be found".to_string())?;

    let dir = app.path().app_cache_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let dest = dir.join(&photo.name);

    if photo.source == "drive" {
        let file_id = photo
            .drive_file_id
            .ok_or_else(|| "This file has no Drive id".to_string())?;
        let account_id = photo.account_id.ok_or_else(|| "No account".to_string())?;
        let token = ensure_token(&app, account_id).await.map_err(|e| e.to_string())?;
        drive::download_file(&token, &file_id, &dest)
            .await
            .map_err(|e| e.to_string())?;
    } else {
        let src = photo
            .local_path
            .ok_or_else(|| "This file has no local path".to_string())?;
        std::fs::copy(&src, &dest).map_err(|e| e.to_string())?;
    }
    Ok(dest.to_string_lossy().to_string())
}

#[tauri::command]
async fn share_photo(app: AppHandle, id: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let photos = state(&app).db.list_photos().map_err(|e| e.to_string())?;
    let photo = photos
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| "The photo could not be found".to_string())?;

    if photo.source == "drive" {
        let file_id = photo
            .drive_file_id
            .ok_or_else(|| "This file has no Drive id".to_string())?;
        let account_id = photo.account_id.ok_or_else(|| "No account".to_string())?;
        let token = ensure_token(&app, account_id).await.map_err(|e| e.to_string())?;
        let link = drive::web_link(&token, &file_id).await.map_err(|e| e.to_string())?;
        app.opener()
            .open_url(link, None::<&str>)
            .map_err(|e| e.to_string())?;
    } else {
        let path = photo
            .local_path
            .ok_or_else(|| "This file has no local path".to_string())?;
        app.opener()
            .open_path(path, None::<&str>)
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
async fn check_for_update(app: AppHandle) -> Result<UpdateInfo, String> {
    let cfg = config_of(&app);
    updater::check(&app, &cfg).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn download_update(app: AppHandle, url: String, file_name: String) -> Result<String, String> {
    updater::download(&app, &url, &file_name)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn install_update(app: AppHandle, path: String) -> Result<(), String> {
    updater::install(&app, &path).map_err(|e| e.to_string())
}

#[tauri::command]
fn permission_state(app: AppHandle) -> PermissionState {
    android::permission_state(&app)
}

#[tauri::command]
fn request_media_permission(app: AppHandle) -> PermissionState {
    android::request_media_permissions(&app)
}

#[tauri::command]
fn open_app_settings(app: AppHandle) -> Result<(), String> {
    android::open_app_settings(&app)
}

// ---------------------------------------------------------------- helpers

/// Returns a valid access token, refreshing it when it is about to expire.
async fn ensure_token(app: &AppHandle, account_id: i64) -> AppResult<String> {
    let db = &state(app).db;
    let (access, refresh, expires_at) = db
        .account_tokens(account_id)?
        .ok_or_else(|| AppError::Message("The account is not connected".into()))?;
    let now = Utc::now().timestamp();
    if expires_at > now + 60 {
        return Ok(access);
    }
    let refresh = refresh.filter(|r| !r.is_empty()).ok_or_else(|| {
        AppError::Message("The Google session expired - please reconnect the account".into())
    })?;
    let cfg = config_of(app);
    let tokens = oauth::refresh_access_token(&cfg, &refresh).await?;
    db.update_tokens(
        account_id,
        &tokens.access_token,
        tokens.refresh_token.as_deref(),
        tokens.expires_at,
    )?;
    Ok(tokens.access_token)
}

/// Refreshes the token even when it has not expired yet (used after a 401).
async fn force_token(app: &AppHandle, account_id: i64) -> AppResult<String> {
    let db = &state(app).db;
    let (_, refresh, _) = db
        .account_tokens(account_id)?
        .ok_or_else(|| AppError::Message("The account is not connected".into()))?;
    let refresh = refresh.filter(|r| !r.is_empty()).ok_or_else(|| {
        AppError::Message("The Google session expired - please reconnect the account".into())
    })?;
    let cfg = config_of(app);
    let tokens = oauth::refresh_access_token(&cfg, &refresh).await?;
    db.update_tokens(
        account_id,
        &tokens.access_token,
        tokens.refresh_token.as_deref(),
        tokens.expires_at,
    )?;
    Ok(tokens.access_token)
}

async fn backup_paths(app: &AppHandle, paths: Vec<String>) -> Result<BackupSummary, String> {
    let db = &state(app).db;
    let accounts = db.list_accounts().map_err(|e| e.to_string())?;
    if accounts.is_empty() {
        return Err("Connect a Google account before starting a backup".to_string());
    }

    // Smart Backup picks the account with the most free space.
    let mut target: Option<Account> = None;
    for account in &accounts {
        let free = account.quota_total - account.quota_used;
        let better = match &target {
            None => true,
            Some(current) => free > (current.quota_total - current.quota_used),
        };
        if better {
            target = Some(account.clone());
        }
    }
    let target = target.ok_or_else(|| "No Google account available".to_string())?;
    let token = ensure_token(app, target.id).await.map_err(|e| e.to_string())?;

    let mut results: Vec<BackupResult> = Vec::new();
    let mut uploaded = 0usize;
    let mut skipped = 0usize;
    let mut failed = 0usize;

    for path in paths {
        let file_name = std::path::Path::new(&path)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "photo".to_string());

        if db.backup_for(&path).map_err(|e| e.to_string())?.is_some() {
            skipped += 1;
            results.push(BackupResult {
                local_path: path.clone(),
                file_name,
                account_email: target.email.clone(),
                drive_file_id: String::new(),
                skipped: true,
                message: "Already backed up".into(),
            });
            continue;
        }

        let source_path = std::path::Path::new(&path);
        if !source_path.exists() {
            failed += 1;
            results.push(BackupResult {
                local_path: path.clone(),
                file_name,
                account_email: target.email.clone(),
                drive_file_id: String::new(),
                skipped: false,
                message: "The file no longer exists".into(),
            });
            continue;
        }

        let mime = match source_path.extension().and_then(|e| e.to_str()) {
            Some("jpg") | Some("jpeg") => "image/jpeg",
            Some("png") => "image/png",
            Some("webp") => "image/webp",
            Some("gif") => "image/gif",
            _ => "application/octet-stream",
        };

        match drive::upload_file(&token, source_path, &file_name, mime).await {
            Ok(file_id) => {
                let _ = db.record_backup(&path, &file_id, &target.email, &file_name);
                uploaded += 1;
                results.push(BackupResult {
                    local_path: path.clone(),
                    file_name,
                    account_email: target.email.clone(),
                    drive_file_id: file_id,
                    skipped: false,
                    message: "Backed up".into(),
                });
            }
            Err(e) => {
                failed += 1;
                results.push(BackupResult {
                    local_path: path.clone(),
                    file_name,
                    account_email: target.email.clone(),
                    drive_file_id: String::new(),
                    skipped: false,
                    message: e.to_string(),
                });
            }
        }
    }

    let free = (target.quota_total - target.quota_used).max(0);
    Ok(BackupSummary {
        target_email: Some(target.email),
        total_local: results.len(),
        already_backed_up: skipped,
        uploaded,
        failed,
        free_space: free,
        results,
    })
}

fn random_nonce() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id() as u128;
    let mixed = nanos ^ (pid << 64) ^ nanos.rotate_left(17);
    format!("{:032x}", mixed)
}

// ------------------------------------------------------------------ setup

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_deep_link::init())
        .plugin(gphoto_plugin::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;

            let db = Db::open(&data_dir.join("gphoto.db"))?;

            let mut cfg = GphotoConfig::from_tauri_config();
            cfg.apply_env_overrides();
            if let Some(v) = db.get_setting("client_id") {
                if !v.trim().is_empty() {
                    cfg.client_id = v;
                }
            }
            if let Some(v) = db.get_setting("client_secret") {
                if !v.trim().is_empty() {
                    cfg.client_secret = v;
                }
            }

            app.manage(AppState {
                db,
                thumbs: ThumbCache::default(),
                cfg: Mutex::new(cfg),
            });

            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            {
                use tauri_plugin_deep_link::DeepLinkExt;
                let _ = app.deep_link().register_all();
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
            get_config,
            set_config,
            list_accounts,
            oauth_start,
            oauth_complete,
            disconnect_account,
            refresh_quotas,
            list_photos,
            scan_device_photos,
            sync_drive_photos,
            device_thumbnail,
            drive_thumbnail,
            delete_photo,
            backup_photo,
            backup_all,
            download_photo,
            share_photo,
            check_for_update,
            download_update,
            install_update,
            permission_state,
            request_media_permission,
            open_app_settings,
        ])
        .run(tauri::generate_context!())
        .expect("error while running GPhoto");
}
