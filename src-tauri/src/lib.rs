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

use std::sync::{Mutex, OnceLock};
use std::io::Write;
use std::time::{SystemTime, UNIX_EPOCH};

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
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
    cfg.client_secret = if cfg.client_secret.is_empty() {
        String::new()
    } else {
        "***".to_string()
    };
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
    Ok(GphotoConfig {
        client_secret: "***".to_string(),
        ..config_of(&app)
    })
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

/// Lazily renders a thumbnail for a local photo.
#[tauri::command]
fn device_thumbnail(app: AppHandle, path: String) -> Option<String> {
    if let Some(cached) = state(&app).thumbs.get(&path) {
        return Some(cached);
    }
    let data = local::thumbnail(&path)?;
    state(&app).thumbs.put(&path, &data);
    Some(data)
}

/// Fallback thumbnail for a Drive photo when Drive has no thumbnailLink.
#[tauri::command]
async fn drive_thumbnail(app: AppHandle, file_id: String) -> Result<String, String> {
    let accounts = state(&app).db.list_accounts().map_err(|e| e.to_string())?;
    for account in accounts {
        let token = match ensure_token(&app, account.id).await {
            Ok(t) => t,
            Err(_) => continue,
        };
        if let Ok(bytes) = download_bytes(&token, &file_id).await {
            if let Some(data) = thumbnail_from_bytes(&bytes) {
                return Ok(data);
            }
        }
    }
    Err("The thumbnail could not be generated".to_string())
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

/// Reads startup diagnostics for explicit user export.
#[tauri::command]
fn read_startup_diagnostics(app: AppHandle) -> Result<String, String> {
    let path = app.path().app_data_dir().map_err(|error| error.to_string())?
        .join("startup-diagnostics.log");
    std::fs::read_to_string(path).map_err(|error| format!("Could not read startup diagnostics: {}", error))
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

async fn download_bytes(token: &str, file_id: &str) -> Result<Vec<u8>, String> {
    let client = reqwest::Client::new();
    let resp = client
        .get(format!("https://www.googleapis.com/drive/v3/files/{file_id}"))
        .query(&[("alt", "media"), ("supportsAllDrives", "true")])
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("status {}", resp.status()));
    }
    let bytes = resp.bytes().await.map_err(|e| e.to_string())?;
    Ok(bytes.to_vec())
}

fn thumbnail_from_bytes(bytes: &[u8]) -> Option<String> {
    let image = image::load_from_memory(bytes).ok()?;
    let thumb = image.thumbnail(480, 480);
    let mut buffer = std::io::Cursor::new(Vec::new());
    thumb.write_to(&mut buffer, image::ImageFormat::Png).ok()?;
    Some(format!(
        "data:image/png;base64,{}",
        B64.encode(buffer.into_inner())
    ))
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

// ---------------------------------------------------------------- startup diagnostics

/// Append startup checkpoints to the app-private data directory.
/// This file is intentionally local: it contains technical errors, not user photos or tokens.
fn record_startup_diagnostic(app: &AppHandle, message: &str) {
    if let Ok(dir) = app.path().app_data_dir() {
        if std::fs::create_dir_all(&dir).is_ok() {
            if let Ok(mut file) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(dir.join("startup-diagnostics.log"))
            {
                let _ = writeln!(file, "[{}] {}", Utc::now().to_rfc3339(), message);
            }
        }
    }
}

/// Path of the diagnostics file, captured during setup so the run-error
/// handler can still persist a final message even when the window never opens.
static DIAGNOSTICS_FILE: OnceLock<std::path::PathBuf> = OnceLock::new();

/// Writes the final error of a failed startup into the diagnostics file.
fn record_run_error(message: &str) {
    if let Some(path) = DIAGNOSTICS_FILE.get() {
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
        {
            let _ = writeln!(file, "[{}] {}", Utc::now().to_rfc3339(), message);
        }
    }
}

/// Opens the database and recovers from a corrupted database file left behind
/// by an earlier crash. A damaged database must never turn into a permanent
/// launch crash loop: the broken file is quarantined and a fresh one is created.
fn open_db_with_recovery(data_dir: &std::path::Path, app: &AppHandle) -> AppResult<Db> {
    let db_path = data_dir.join("gphoto.db");
    match Db::open(&db_path) {
        Ok(db) => Ok(db),
        Err(first_error) => {
            record_startup_diagnostic(
                app,
                &format!(
                    "sqlite_open:error: {} - quarantining the database",
                    first_error
                ),
            );
            let stamp = Utc::now().format("%Y%m%d-%H%M%S");
            for suffix in ["", "-wal", "-shm"] {
                let damaged = std::path::PathBuf::from(format!("{}{}", db_path.display(), suffix));
                if damaged.exists() {
                    let quarantined = std::path::PathBuf::from(format!(
                        "{}.corrupt-{}{}",
                        db_path.display(),
                        stamp,
                        suffix
                    ));
                    let _ = std::fs::rename(&damaged, &quarantined);
                }
            }
            record_startup_diagnostic(app, "sqlite_recovery:database_quarantined_reopening");
            Db::open(&db_path).map_err(|second_error| {
                record_startup_diagnostic(app, &format!("sqlite_recovery:error: {}", second_error));
                second_error
            })
        }
    }
}

// ------------------------------------------------------------------ setup

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_deep_link::init())
        .plugin(gphoto_plugin::init())
        .setup(|app| {
            record_startup_diagnostic(app.handle(), "tauri_setup:begin");

            let data_dir = app.path().app_data_dir().map_err(|error| {
                record_startup_diagnostic(app.handle(), &format!("app_data_dir:error: {}", error));
                error
            })?;
            std::fs::create_dir_all(&data_dir).map_err(|error| {
                record_startup_diagnostic(app.handle(), &format!("create_app_data_dir:error: {}", error));
                error
            })?;
            record_startup_diagnostic(app.handle(), "app_data_dir:ready");
            let _ = DIAGNOSTICS_FILE.set(data_dir.join("startup-diagnostics.log"));

            let db = open_db_with_recovery(&data_dir, app.handle())?;
            record_startup_diagnostic(app.handle(), "sqlite:ready");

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
            record_startup_diagnostic(app.handle(), "app_state:ready");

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
            read_startup_diagnostics,
        ])
        .run(tauri::generate_context!())
        .unwrap_or_else(|error| {
            // Never panic here: the release profile uses panic = "abort", so a
            // panic would kill the process without any diagnostic trail. The
            // message is persisted first, then the process exits cleanly.
            record_run_error(&format!("run:error: {}", error));
            std::process::exit(1);
        });
}
