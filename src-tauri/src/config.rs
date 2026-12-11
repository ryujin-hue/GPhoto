use serde::{Deserialize, Serialize};

/// Runtime configuration of GPhoto.
///
/// Values are resolved with the following priority:
///   1. value stored by the user in the Settings sheet (persisted in SQLite)
///   2. compile-time environment variable (GPHOTO_CLIENT_ID / GPHOTO_CLIENT_SECRET / GPHOTO_GITHUB_REPO)
///   3. the "plugins.gphoto" block of tauri.conf.json (embedded at compile time)
///   4. the built-in defaults
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GphotoConfig {
    pub client_id: String,
    pub client_secret: String,
    pub redirect_uri: String,
    pub scopes: Vec<String>,
    pub github_repo: String,
}

impl Default for GphotoConfig {
    fn default() -> Self {
        Self {
            client_id: "REPLACE_WITH_CLIENT_ID.apps.googleusercontent.com".into(),
            client_secret: "REPLACE_WITH_CLIENT_SECRET".into(),
            redirect_uri: "gphoto://callback".into(),
            scopes: vec![
                "https://www.googleapis.com/auth/drive.readonly".into(),
                "https://www.googleapis.com/auth/drive.file".into(),
            ],
            github_repo: "ryujin-hue/GPhoto".into(),
        }
    }
}

const EMBEDDED_TAURI_CONFIG: &str = include_str!("../tauri.conf.json");

impl GphotoConfig {
    /// Reads the "plugins.gphoto" block out of the embedded tauri.conf.json.
    pub fn from_tauri_config() -> Self {
        let mut cfg = GphotoConfig::default();
        let parsed: serde_json::Value = match serde_json::from_str(EMBEDDED_TAURI_CONFIG) {
            Ok(v) => v,
            Err(_) => return cfg,
        };
        if let Some(block) = parsed.get("plugins").and_then(|p| p.get("gphoto")) {
            if let Some(v) = block.get("clientId").and_then(|v| v.as_str()) {
                cfg.client_id = v.to_string();
            }
            if let Some(v) = block.get("clientSecret").and_then(|v| v.as_str()) {
                cfg.client_secret = v.to_string();
            }
            if let Some(v) = block.get("redirectUri").and_then(|v| v.as_str()) {
                cfg.redirect_uri = v.to_string();
            }
            if let Some(v) = block.get("githubRepo").and_then(|v| v.as_str()) {
                cfg.github_repo = v.to_string();
            }
            if let Some(arr) = block.get("scopes").and_then(|v| v.as_array()) {
                let scopes: Vec<String> = arr
                    .iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_string()))
                    .collect();
                if !scopes.is_empty() {
                    cfg.scopes = scopes;
                }
            }
        }
        cfg
    }

    /// Applies compile-time environment overrides (used by the CI build).
    ///
    /// `option_env!` bakes the values into the binary at compile time, which is
    /// the only way to ship them inside an Android APK.
    pub fn apply_env_overrides(&mut self) {
        if let Some(v) = option_env!("GPHOTO_CLIENT_ID") {
            if !v.trim().is_empty() {
                self.client_id = v.to_string();
            }
        }
        if let Some(v) = option_env!("GPHOTO_CLIENT_SECRET") {
            if !v.trim().is_empty() {
                self.client_secret = v.to_string();
            }
        }
        if let Some(v) = option_env!("GPHOTO_GITHUB_REPO") {
            if !v.trim().is_empty() {
                self.github_repo = v.to_string();
            }
        }
        if let Some(v) = option_env!("GPHOTO_REDIRECT_URI") {
            if !v.trim().is_empty() {
                self.redirect_uri = v.to_string();
            }
        }
    }

    pub fn scope_string(&self) -> String {
        self.scopes.join(" ")
    }

    pub fn is_configured(&self) -> bool {
        !self.client_id.starts_with("REPLACE_WITH") && self.client_id.contains(".apps.googleusercontent.com")
    }
}
