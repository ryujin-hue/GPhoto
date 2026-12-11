use std::fmt;

#[derive(Debug)]
pub enum AppError {
    Db(rusqlite::Error),
    Http(reqwest::Error),
    Io(std::io::Error),
    Json(serde_json::Error),
    Image(image::ImageError),
    Header(reqwest::header::InvalidHeaderValue),
    Tauri(tauri::Error),
    /// The access token was rejected (401) - refresh it and try again.
    Auth(String),
    Message(String),
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AppError::Db(e) => write!(f, "database error: {}", e),
            AppError::Http(e) => write!(f, "network error: {}", e),
            AppError::Io(e) => write!(f, "io error: {}", e),
            AppError::Json(e) => write!(f, "json error: {}", e),
            AppError::Image(e) => write!(f, "image error: {}", e),
            AppError::Header(e) => write!(f, "header error: {}", e),
            AppError::Tauri(e) => write!(f, "tauri error: {}", e),
            AppError::Auth(m) => write!(f, "auth error: {}", m),
            AppError::Message(m) => write!(f, "{}", m),
        }
    }
}

impl std::error::Error for AppError {}

impl From<rusqlite::Error> for AppError {
    fn from(e: rusqlite::Error) -> Self {
        AppError::Db(e)
    }
}
impl From<reqwest::Error> for AppError {
    fn from(e: reqwest::Error) -> Self {
        AppError::Http(e)
    }
}
impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        AppError::Io(e)
    }
}
impl From<serde_json::Error> for AppError {
    fn from(e: serde_json::Error) -> Self {
        AppError::Json(e)
    }
}
impl From<image::ImageError> for AppError {
    fn from(e: image::ImageError) -> Self {
        AppError::Image(e)
    }
}
impl From<reqwest::header::InvalidHeaderValue> for AppError {
    fn from(e: reqwest::header::InvalidHeaderValue) -> Self {
        AppError::Header(e)
    }
}
impl From<tauri::Error> for AppError {
    fn from(e: tauri::Error) -> Self {
        AppError::Tauri(e)
    }
}

pub type AppResult<T> = Result<T, AppError>;
