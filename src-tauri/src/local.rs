use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use image::ImageReader;

use crate::error::AppResult;
use crate::models::Photo;

const IMAGE_EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "png", "webp", "gif", "bmp", "heic", "heif", "avif", "dng",
];

/// Folders that are scanned on the device.
const SCAN_SUBDIRS: &[&str] = &[
    "DCIM/Camera",
    "DCIM",
    "Pictures",
    "Pictures/Screenshots",
    "Pictures/Downloads",
    "Download",
    "Movies",
    "Documents",
];

const MAX_DEPTH: usize = 3;
const MAX_FILES: usize = 4000;

/// In-memory LRU-ish cache of generated thumbnails (data URLs).
#[derive(Default)]
pub struct ThumbCache {
    entries: Mutex<HashMap<String, String>>,
}

impl ThumbCache {
    pub fn get(&self, key: &str) -> Option<String> {
        self.entries.lock().ok()?.get(key).cloned()
    }

    pub fn put(&self, key: &str, value: &str) {
        if let Ok(mut map) = self.entries.lock() {
            if map.len() > 400 {
                map.clear();
            }
            map.insert(key.to_string(), value.to_string());
        }
    }
}

/// Candidate roots of the shared storage.
fn storage_roots() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Ok(env_root) = std::env::var("ANDROID_STORAGE") {
        roots.push(PathBuf::from(env_root));
    }
    roots.push(PathBuf::from("/storage/emulated/0"));
    roots.push(PathBuf::from("/sdcard"));
    roots.retain(|p| p.exists());
    roots.dedup();
    roots
}

/// Scans the device for local photos (metadata only - thumbnails are lazy).
pub fn scan_photos() -> AppResult<Vec<Photo>> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut photos: Vec<Photo> = Vec::new();

    for root in storage_roots() {
        for sub in SCAN_SUBDIRS {
            let dir = root.join(sub);
            if dir.is_dir() {
                walk(&dir, 0, &mut seen, &mut photos);
            }
        }
    }

    photos.sort_by(|a, b| b.modified_at.cmp(&a.modified_at));
    Ok(photos)
}

fn walk(dir: &Path, depth: usize, seen: &mut HashSet<String>, out: &mut Vec<Photo>) {
    if depth > MAX_DEPTH || out.len() >= MAX_FILES {
        return;
    }
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let file_name = entry.file_name().to_string_lossy().to_string();
        if file_name.starts_with('.') {
            continue;
        }
        let file_type = match entry.file_type() {
            Ok(t) => t,
            Err(_) => continue,
        };
        if file_type.is_dir() {
            walk(&path, depth + 1, seen, out);
            continue;
        }
        if !file_type.is_file() {
            continue;
        }
        let ext = path
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if !IMAGE_EXTENSIONS.contains(&ext.as_str()) {
            continue;
        }
        let key = path.to_string_lossy().to_string();
        if !seen.insert(key.clone()) {
            continue;
        }
        let meta = match entry.metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };
        let size = meta.len() as i64;
        let file_modified = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let modified_at = exif_timestamp(&path).unwrap_or(file_modified);
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "photo".to_string());

        out.push(Photo {
            id: format!("device:{key}"),
            source: "device".into(),
            name,
            account_id: None,
            account_email: None,
            drive_file_id: None,
            local_path: Some(key),
            mime_type: Some(mime_for(&ext)),
            size,
            modified_at,
            thumbnail_url: None,
            thumbnail_data: None,
            width: None,
            height: None,
        });
    }
}

/// Creates a downscaled JPEG data-url for a local photo.
///
/// JPEG keeps the payload small, which matters for the 4-column grid on Android.
pub fn thumbnail(path: &str, max: u32) -> Option<String> {
    let reader = ImageReader::open(path).ok()?.with_guessed_format().ok()?;
    let image = reader.decode().ok()?;
    let thumb = image.thumbnail(max, max).to_rgb8();
    let mut buffer = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(thumb)
        .write_to(&mut buffer, image::ImageFormat::Jpeg)
        .ok()?;
    Some(format!("data:image/jpeg;base64,{}", B64.encode(buffer.into_inner())))
}

/// Reads the capture timestamp out of the EXIF metadata (falls back to mtime).
fn exif_timestamp(path: &Path) -> Option<i64> {
    let file = fs::File::open(path).ok()?;
    let mut reader = exif::Reader::new();
    let exif = reader
        .read_from_container(&mut std::io::BufReader::new(file))
        .ok()?;
    let field = exif.get_field(exif::Tag::DateTimeOriginal, exif::In::PRIMARY)?;
    let exif::Value::Ascii(parts) = &field.value else {
        return None;
    };
    let raw = parts.first()?;
    let dt = exif::DateTime::from_ascii(raw).ok()?;
    let date = chrono::NaiveDate::from_ymd_opt(dt.year as i32, dt.month as u32, dt.day as u32)?;
    let time = chrono::NaiveTime::from_hms_opt(dt.hour as u32, dt.minute as u32, dt.second as u32)?;
    let naive = date.and_time(time);
    // The EXIF offset is the local time offset from UTC.
    let offset_minutes = dt.offset.unwrap_or(0) as i64;
    Some(naive.and_utc().timestamp() - offset_minutes * 60)
}

fn mime_for(ext: &str) -> String {
    match ext {
        "jpg" | "jpeg" => "image/jpeg".into(),
        "png" => "image/png".into(),
        "webp" => "image/webp".into(),
        "gif" => "image/gif".into(),
        "bmp" => "image/bmp".into(),
        "heic" | "heif" => "image/heic".into(),
        "avif" => "image/avif".into(),
        "dng" => "image/x-adobe-dng".into(),
        _ => "image/*".into(),
    }
}
