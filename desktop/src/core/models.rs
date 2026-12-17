use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthUser {
    pub id: String,
    pub username: String,
    pub role: String,
    pub is_active: bool,
    pub quota_bytes: i64,
    pub used_bytes: i64,
    #[serde(default)]
    pub token: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthMeResponse {
    pub authenticated: bool,
    pub needs_setup: bool,
    pub user: Option<AuthUser>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    #[serde(rename = "type")]
    pub item_type: String,
    pub title: String,
    #[serde(default)]
    pub parent_id: Option<String>,
    #[serde(default)]
    pub owner_id: Option<String>,
    #[serde(default)]
    pub owner_username: Option<String>,
    #[serde(default)]
    pub access_role: Option<String>,
    #[serde(default)]
    pub properties: Value,
    #[serde(default)]
    pub content: Value,
    #[serde(default)]
    pub search_text: String,
    #[serde(default)]
    pub sort_order: i64,
    #[serde(default)]
    pub is_archived: bool,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct CreateItemInput {
    #[serde(rename = "type")]
    pub item_type: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub properties: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<Value>,
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdateItemInput {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub properties: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub search_text: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WorkspaceLockStatus {
    pub workspace_id: String,
    pub title: String,
    pub is_owner: bool,
    pub is_locked: bool,
    pub is_unlocked: bool,
    pub unlocked_until: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppUpdateCheck {
    pub update_available: bool,
    pub mode: String,
    pub latest_version_name: String,
    pub latest_version_code: i64,
    pub sha256: String,
    pub release_notes: String,
    pub mandatory: bool,
    pub download_path: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DesktopError {
    Unauthorized,
    Locked(String),
    Http { status: u16, message: String },
    Network(String),
    InvalidConfig(String),
    Parse(String),
}

impl fmt::Display for DesktopError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DesktopError::Unauthorized => write!(f, "Session expired or invalid credentials"),
            DesktopError::Locked(msg) => write!(f, "Workspace locked: {msg}"),
            DesktopError::Http { status, message } => write!(f, "HTTP {status}: {message}"),
            DesktopError::Network(msg) => write!(f, "Network error: {msg}"),
            DesktopError::InvalidConfig(msg) => write!(f, "Configuration error: {msg}"),
            DesktopError::Parse(msg) => write!(f, "Data parse error: {msg}"),
        }
    }
}

impl std::error::Error for DesktopError {}

/// Matches `backend/src/routes/updates.rs::parse_version_code` semantics (`maj*10000 + min*100 + pat`).
pub fn current_version_code() -> i64 {
    parse_semver_version_code(env!("CARGO_PKG_VERSION"))
}

pub fn parse_semver_version_code(version_name: &str) -> i64 {
    let clean = version_name
        .trim()
        .trim_start_matches('v')
        .split('-')
        .next()
        .unwrap_or(version_name);
    let parts: Vec<i64> = clean
        .split('.')
        .filter_map(|p| p.parse::<i64>().ok())
        .collect();
    match parts.as_slice() {
        [maj, min, pat, ..] => maj * 10_000 + min * 100 + pat,
        [maj, min] => maj * 10_000 + min * 100,
        [maj] => *maj,
        _ => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_version_codes_matching_backend() {
        assert_eq!(parse_semver_version_code("0.1.0"), 100);
        assert_eq!(parse_semver_version_code("v0.1.2"), 102);
        assert_eq!(parse_semver_version_code("1.2.3-rc1"), 10203);
        assert_eq!(current_version_code(), 100);
    }
}
