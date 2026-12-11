use futures_util::StreamExt;
use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION, CONTENT_TYPE, LOCATION};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::path::Path;

use crate::error::{AppError, AppResult};
use crate::models::{Photo, StorageInfo};

const FILES_URL: &str = "https://www.googleapis.com/drive/v3/files";
const ABOUT_URL: &str = "https://www.googleapis.com/drive/v3/about";
const UPLOAD_URL: &str = "https://www.googleapis.com/upload/drive/v3/files";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountProfile {
    pub email: String,
    pub display_name: String,
    pub photo_url: Option<String>,
    pub storage: StorageInfo,
}

#[derive(Debug, Deserialize)]
struct AboutResponse {
    #[serde(default)]
    user: Option<AboutUser>,
    #[serde(rename = "storageQuota", default)]
    storage_quota: Option<StorageQuota>,
}

#[derive(Debug, Deserialize)]
struct AboutUser {
    #[serde(default)]
    display_name: String,
    #[serde(default)]
    email_address: String,
    #[serde(default)]
    permission_id: String,
    #[serde(default)]
    photo_link: Option<String>,
}

#[derive(Debug, Deserialize)]
struct StorageQuota {
    #[serde(default)]
    limit: Option<i64>,
    #[serde(default)]
    usage: Option<i64>,
}

#[derive(Debug, Deserialize)]
struct FileListResponse {
    #[serde(default)]
    next_page_token: Option<String>,
    #[serde(default)]
    files: Vec<DriveFile>,
}

#[derive(Debug, Deserialize, Clone)]
struct DriveFile {
    id: String,
    name: String,
    #[serde(default)]
    mime_type: String,
    #[serde(default)]
    size: Option<i64>,
    #[serde(default)]
    time_created: Option<String>,
    #[serde(default)]
    thumbnail_link: Option<String>,
    #[serde(default)]
    web_content_link: Option<String>,
}

/// A page of image files coming back from Google Drive.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DrivePage {
    pub files: Vec<Photo>,
    pub next_page_token: Option<String>,
}

/// Reads the profile + storage quota of the account owning the token.
pub async fn about(token: &str) -> AppResult<AccountProfile> {
    let client = Client::new();
    let resp = client
        .get(ABOUT_URL)
        .query(&[("fields", "user,storageQuota"), ("supportsAllDrives", "true")])
        .bearer_auth(token)
        .send()
        .await?;
    let status = resp.status();
    let body = resp.text().await?;
    if !status.is_success() {
        return Err(AppError::Message(format!(
            "Drive about.get failed ({status}): {}",
            body.chars().take(240).collect::<String>()
        )));
    }
    let parsed: AboutResponse = serde_json::from_str(&body)?;
    let quota = parsed.storage_quota.unwrap_or(StorageQuota { limit: None, usage: None });
    let total = quota.limit.unwrap_or(15 * 1024 * 1024 * 1024);
    let used = quota.usage.unwrap_or(0);
    let user = parsed.user.unwrap_or(AboutUser {
        display_name: String::new(),
        email_address: String::new(),
        permission_id: String::new(),
        photo_link: None,
    });
    Ok(AccountProfile {
        email: user.email_address,
        display_name: user.display_name,
        photo_url: user.photo_link,
        storage: StorageInfo {
            total,
            used,
            free: (total - used).max(0),
        },
    })
}

/// Lists every image file of the account, newest first.
pub async fn list_images(
    token: &str,
    account_id: i64,
    account_email: &str,
    page_token: Option<&str>,
    max_results: u32,
) -> AppResult<DrivePage> {
    let client = Client::new();
    let mut params: Vec<(&str, String)> = vec![
        (
            "q",
            "mimeType contains 'image/' and trashed=false".to_string(),
        ),
        (
            "fields",
            "nextPageToken,files(id,name,mimeType,size,timeCreated,thumbnailLink,webContentLink)"
                .to_string(),
        ),
        ("orderBy", "createdTime desc".to_string()),
        ("spaces", "drive".to_string()),
        ("pageSize", max_results.min(1000).to_string()),
        ("includeItemsFromAllDrives", "true".to_string()),
        ("supportsAllDrives", "true".to_string()),
        ("corpora", "user".to_string()),
    ];
    if let Some(pt) = page_token {
        params.push(("pageToken", pt.to_string()));
    }

    let resp = client
        .get(FILES_URL)
        .query(&params)
        .bearer_auth(token)
        .send()
        .await?;
    let status = resp.status();
    let body = resp.text().await?;
    if !status.is_success() {
        return Err(AppError::Message(format!(
            "Drive files.list failed ({status}): {}",
            body.chars().take(240).collect::<String>()
        )));
    }
    let parsed: FileListResponse = serde_json::from_str(&body)?;

    let files = parsed
        .files
        .into_iter()
        .map(|f| {
            let modified = f
                .time_created
                .as_deref()
                .and_then(parse_rfc3339)
                .unwrap_or_default();
            let file_id = f.id.clone();
            let thumbnail_url = f.thumbnail_link.clone().or_else(|| {
                f.web_content_link.as_ref().map(|_| {
                    format!("https://drive.google.com/thumbnail?id={}&sz=w640", f.id)
                })
            });
            Photo {
                id: format!("drive:{}:{}", account_id, file_id),
                source: "drive".into(),
                name: f.name,
                account_id: Some(account_id),
                account_email: Some(account_email.to_string()),
                drive_file_id: Some(file_id),
                local_path: None,
                mime_type: Some(f.mime_type),
                size: f.size.unwrap_or(0),
                modified_at: modified,
                thumbnail_url,
                thumbnail_data: None,
                width: None,
                height: None,
            }
        })
        .collect();

    Ok(DrivePage {
        files,
        next_page_token: parsed.next_page_token,
    })
}

/// Uploads a local file to the account (resumable upload, works for big files).
pub async fn upload_file(token: &str, path: &Path, name: &str, mime: &str) -> AppResult<String> {
    let client = Client::new();
    let bytes = tokio::fs::read(path).await?;

    let mut headers = HeaderMap::new();
    headers.insert(AUTHORIZATION, HeaderValue::from_str(&format!("Bearer {token}"))?);
    headers.insert(
        CONTENT_TYPE,
        HeaderValue::from_static("application/json; charset=UTF-8"),
    );
    headers.insert(
        "x-upload-content-type",
        HeaderValue::from_str(mime).unwrap_or(HeaderValue::from_static("application/octet-stream")),
    );
    headers.insert(
        "x-upload-content-length",
        HeaderValue::from_str(&bytes.len().to_string())?,
    );

    let meta = serde_json::json!({
        "name": name,
        "mimeType": mime,
        "parents": ["root"],
    });

    let resp = client
        .post(UPLOAD_URL)
        .query(&[("uploadType", "resumable"), ("supportsAllDrives", "true")])
        .headers(headers)
        .json(&meta)
        .send()
        .await?;
    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(AppError::Message(format!(
            "Drive upload could not start ({status}): {}",
            body.chars().take(240).collect::<String>()
        )));
    }
    let location = resp
        .headers()
        .get(LOCATION)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.to_string())
        .ok_or_else(|| AppError::Message("Drive did not return an upload session".into()))?;

    let put = client
        .put(&location)
        .header(CONTENT_TYPE, mime)
        .body(bytes)
        .send()
        .await?;
    let put_status = put.status();
    if !put_status.is_success() {
        let body = put.text().await.unwrap_or_default();
        return Err(AppError::Message(format!(
            "Drive upload failed ({put_status}): {}",
            body.chars().take(240).collect::<String>()
        )));
    }
    let json: serde_json::Value = put.json().await?;
    let id = json
        .get("id")
        .and_then(|v| v.as_str())
        .ok_or_else(|| AppError::Message("Drive upload did not return a file id".into()))?
        .to_string();
    Ok(id)
}

/// Downloads a Drive file into `dest`.
pub async fn download_file(token: &str, file_id: &str, dest: &Path) -> AppResult<u64> {
    let client = Client::new();
    let resp = client
        .get(format!("{FILES_URL}/{file_id}"))
        .query(&[("alt", "media"), ("supportsAllDrives", "true")])
        .bearer_auth(token)
        .send()
        .await?;
    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(AppError::Message(format!(
            "Drive download failed ({status}): {}",
            body.chars().take(240).collect::<String>()
        )));
    }
    let total = resp.content_length().unwrap_or(0);
    let mut file = tokio::fs::File::create(dest).await?;
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        tokio::io::AsyncWriteExt::write_all(&mut file, &chunk).await?;
    }
    tokio::io::AsyncWriteExt::flush(&mut file).await?;
    Ok(total)
}

/// Moves a file to the Drive trash bin.
pub async fn trash_file(token: &str, file_id: &str) -> AppResult<()> {
    let client = Client::new();
    let resp = client
        .patch(format!("{FILES_URL}/{file_id}"))
        .query(&[("supportsAllDrives", "true")])
        .bearer_auth(token)
        .json(&serde_json::json!({ "trashed": true }))
        .send()
        .await?;
    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(AppError::Message(format!(
            "Drive delete failed ({status}): {}",
            body.chars().take(240).collect::<String>()
        )));
    }
    Ok(())
}

/// Returns the shareable web link of a file.
pub async fn web_link(token: &str, file_id: &str) -> AppResult<String> {
    let client = Client::new();
    let resp = client
        .get(format!("{FILES_URL}/{file_id}"))
        .query(&[("fields", "webViewLink"), ("supportsAllDrives", "true")])
        .bearer_auth(token)
        .send()
        .await?;
    let status = resp.status();
    let body = resp.text().await?;
    if !status.is_success() {
        return Err(AppError::Message(format!(
            "Drive link lookup failed ({status})"
        )));
    }
    let json: serde_json::Value = serde_json::from_str(&body)?;
    Ok(json
        .get("webViewLink")
        .and_then(|v| v.as_str())
        .unwrap_or(&format!("https://drive.google.com/file/d/{file_id}/view"))
        .to_string())
}

fn parse_rfc3339(value: &str) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(value)
        .ok()
        .map(|dt| dt.timestamp())
}
