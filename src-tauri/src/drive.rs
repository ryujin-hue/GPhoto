use futures_util::StreamExt;
use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION, CONTENT_TYPE, LOCATION};
use reqwest::{Client, StatusCode};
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
#[serde(rename_all = "camelCase")]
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
#[serde(rename_all = "camelCase")]
struct FileListResponse {
    #[serde(default)]
    next_page_token: Option<String>,
    #[serde(default)]
    files: Vec<DriveFile>,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct DriveFile {
    id: String,
    name: String,
    #[serde(default)]
    mime_type: String,
    #[serde(default)]
    size: Option<i64>,
    #[serde(default)]
    created_time: Option<String>,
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
            "nextPageToken,files(id,name,mimeType,size,createdTime,thumbnailLink,webContentLink)"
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
                .created_time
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

/// Fetches a small JPEG preview of a Drive image.
///
/// Uses the authenticated `thumbnailLink` (resized to `size` px) and only falls
/// back to the full media stream when Drive does not provide a thumbnail.
pub async fn thumbnail_bytes(token: &str, file_id: &str, size: u32) -> AppResult<Vec<u8>> {
    let client = Client::new();

    if let Some(link) = thumbnail_link(&client, token, file_id).await? {
        let url = sized_thumbnail_url(&link, size);
        let resp = client.get(&url).bearer_auth(token).send().await?;
        let status = resp.status();
        if status.is_success() {
            return Ok(resp.bytes().await?.to_vec());
        }
        if status == StatusCode::UNAUTHORIZED {
            return Err(AppError::Auth(format!(
                "Drive thumbnail request failed ({status})"
            )));
        }
        // Any other status falls through to the media fallback below.
    }

    let bytes = media_bytes(&client, token, file_id).await?;
    resize_jpeg(&bytes, size)
}

/// Reads the authenticated `thumbnailLink` of a file, when Drive provides one.
async fn thumbnail_link(
    client: &Client,
    token: &str,
    file_id: &str,
) -> AppResult<Option<String>> {
    let resp = client
        .get(format!("{FILES_URL}/{file_id}"))
        .query(&[("fields", "thumbnailLink"), ("supportsAllDrives", "true")])
        .bearer_auth(token)
        .send()
        .await?;
    let status = resp.status();
    if status == StatusCode::UNAUTHORIZED {
        return Err(AppError::Auth(format!(
            "Drive metadata request failed ({status})"
        )));
    }
    if !status.is_success() {
        return Ok(None);
    }
    let json: serde_json::Value = resp.json().await?;
    Ok(json
        .get("thumbnailLink")
        .and_then(|value| value.as_str())
        .map(|value| value.to_string()))
}

/// Downloads the full file bytes (`?alt=media`). Last-resort preview source.
async fn media_bytes(client: &Client, token: &str, file_id: &str) -> AppResult<Vec<u8>> {
    let resp = client
        .get(format!("{FILES_URL}/{file_id}"))
        .query(&[("alt", "media"), ("supportsAllDrives", "true")])
        .bearer_auth(token)
        .send()
        .await?;
    let status = resp.status();
    if status == StatusCode::UNAUTHORIZED {
        return Err(AppError::Auth(format!("Drive download failed ({status})")));
    }
    if !status.is_success() {
        return Err(AppError::Message(format!("Drive download failed ({status})")));
    }
    Ok(resp.bytes().await?.to_vec())
}

/// Rewrites the size directive of a Google thumbnail URL (`=s220` -> `=s400`).
fn sized_thumbnail_url(link: &str, size: u32) -> String {
    if let Some(index) = link.rfind('=') {
        let suffix = &link[index + 1..];
        let starts_with_size = matches!(suffix.chars().next(), Some('s' | 'w' | 'h' | 'p'));
        let looks_like_size = starts_with_size
            && suffix.len() <= 24
            && suffix
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == 'x');
        if looks_like_size {
            return format!("{}=s{}", &link[..index], size);
        }
        return link.to_string();
    }
    format!("{}=s{}", link, size)
}

/// Decodes image bytes and re-encodes a downscaled JPEG.
fn resize_jpeg(bytes: &[u8], size: u32) -> AppResult<Vec<u8>> {
    let image = image::load_from_memory(bytes)?;
    let thumb = image.thumbnail(size, size).to_rgb8();
    let mut buffer = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(thumb).write_to(&mut buffer, image::ImageFormat::Jpeg)?;
    Ok(buffer.into_inner())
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
