use chrono::Utc;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use urlencoding::encode;

use crate::config::GphotoConfig;
use crate::error::{AppError, AppResult};

const AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const REVOKE_URL: &str = "https://oauth2.googleapis.com/revoke";

/// Token set returned by Google.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenSet {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_at: i64,
    pub scope: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TokenResponse {
    access_token: String,
    #[serde(default)]
    expires_in: i64,
    #[serde(default)]
    refresh_token: Option<String>,
    #[serde(default)]
    scope: Option<String>,
}

/// Builds the Google consent URL that opens in the system browser.
///
/// `access_type=offline` + `prompt=consent` guarantees Google hands back a
/// refresh token so GPhoto can renew the session without asking again.
pub fn build_auth_url(cfg: &GphotoConfig, state: &str) -> String {
    format!(
        "{AUTH_URL}?client_id={}&redirect_uri={}&response_type=code&scope={}&access_type=offline&prompt=consent&include_granted_scopes=true&state={}",
        encode(&cfg.client_id),
        encode(&cfg.redirect_uri),
        encode(&cfg.scope_string()),
        encode(state),
    )
}

/// Exchanges the authorization code for an access + refresh token.
pub async fn exchange_code(cfg: &GphotoConfig, code: &str) -> AppResult<TokenSet> {
    let client = Client::new();
    let form = [
        ("code", code),
        ("client_id", cfg.client_id.as_str()),
        ("client_secret", cfg.client_secret.as_str()),
        ("redirect_uri", cfg.redirect_uri.as_str()),
        ("grant_type", "authorization_code"),
    ];
    let resp = client.post(TOKEN_URL).form(&form).send().await?;
    let status = resp.status();
    let body = resp.text().await?;
    if !status.is_success() {
        return Err(AppError::Message(format!(
            "Google token exchange failed ({status}): {}",
            compact(&body)
        )));
    }
    let parsed: TokenResponse = serde_json::from_str(&body)?;
    Ok(TokenSet {
        access_token: parsed.access_token,
        refresh_token: parsed.refresh_token,
        expires_at: Utc::now().timestamp() + parsed.expires_in,
        scope: parsed.scope,
    })
}

/// Renews an access token using the stored refresh token.
pub async fn refresh_access_token(cfg: &GphotoConfig, refresh_token: &str) -> AppResult<TokenSet> {
    let client = Client::new();
    let form = [
        ("refresh_token", refresh_token),
        ("client_id", cfg.client_id.as_str()),
        ("client_secret", cfg.client_secret.as_str()),
        ("grant_type", "refresh_token"),
    ];
    let resp = client.post(TOKEN_URL).form(&form).send().await?;
    let status = resp.status();
    let body = resp.text().await?;
    if !status.is_success() {
        return Err(AppError::Message(format!(
            "Could not refresh the Google session ({status}): {}",
            compact(&body)
        )));
    }
    let parsed: TokenResponse = serde_json::from_str(&body)?;
    Ok(TokenSet {
        access_token: parsed.access_token,
        // Google omits refresh_token on renewal - keep the old one.
        refresh_token: parsed.refresh_token.or_else(|| Some(refresh_token.to_string())),
        expires_at: Utc::now().timestamp() + parsed.expires_in,
        scope: parsed.scope,
    })
}

/// Revokes the token at Google so the user can re-authorise from scratch.
pub async fn revoke(cfg: &GphotoConfig, token: &str) -> AppResult<()> {
    let client = Client::new();
    let resp = client
        .post(REVOKE_URL)
        .form(&[("token", token), ("client_id", cfg.client_id.as_str())])
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(AppError::Message(format!(
            "Revoke failed with status {}",
            resp.status()
        )));
    }
    Ok(())
}

fn compact(body: &str) -> String {
    let trimmed = body.trim();
    let mut out: String = trimmed.chars().take(300).collect();
    if trimmed.chars().count() > 300 {
        out.push_str("...");
    }
    out
}
