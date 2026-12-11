use serde::{Deserialize, Serialize};

/// A connected Google account (one Drive storage pool).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub id: i64,
    pub email: String,
    pub google_account_id: String,
    pub quota_total: i64,
    pub quota_used: i64,
    pub expires_at: i64,
    pub connected_at: i64,
    /// true when the account has a refresh token (can be renewed offline)
    pub renewable: bool,
}

/// A photo coming either from the local device or from Google Drive.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Photo {
    pub id: String,
    /// "device" | "drive"
    pub source: String,
    pub name: String,
    pub account_id: Option<i64>,
    pub account_email: Option<String>,
    pub drive_file_id: Option<String>,
    pub local_path: Option<String>,
    pub mime_type: Option<String>,
    pub size: i64,
    /// unix seconds
    pub modified_at: i64,
    /// remote thumbnail (Drive) or data-url thumbnail (device)
    pub thumbnail_url: Option<String>,
    pub thumbnail_data: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

/// Aggregated storage usage for one account.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageInfo {
    pub total: i64,
    pub used: i64,
    pub free: i64,
}

/// Result of a GitHub release lookup.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub release_url: String,
    pub release_notes: String,
    pub published_at: String,
    pub asset_name: String,
    pub asset_url: String,
    pub asset_size: u64,
    pub prerelease: bool,
}

/// App identity + build info shown in Settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub identifier: String,
    pub platform: String,
}

/// Runtime permission status for reading device media.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionState {
    pub read_media_images: bool,
    pub read_external_storage: bool,
    pub can_request: bool,
    pub permanently_denied: bool,
}

/// Result of a single backup operation.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupResult {
    pub local_path: String,
    pub file_name: String,
    pub account_email: String,
    pub drive_file_id: String,
    pub skipped: bool,
    pub message: String,
}

/// Aggregate Smart Backup report.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupSummary {
    pub target_email: Option<String>,
    pub total_local: usize,
    pub already_backed_up: usize,
    pub uploaded: usize,
    pub failed: usize,
    pub free_space: i64,
    pub results: Vec<BackupResult>,
}
