use crate::error::AppError;
use crate::routes::auth::AdminUser;
use axum::body::Body;
use axum::extract::{Query, State};
use axum::http::header::{CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_TYPE};
use axum::http::{HeaderValue, StatusCode};
use axum::response::Response;
use axum::Json;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, SqlitePool};
use std::env;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::OnceLock;
use std::time::Duration;

const CACHE_TTL_MS: i64 = 5 * 60 * 1000;
static GITHUB_API_CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
static APK_STREAM_CLIENT: OnceLock<reqwest::Client> = OnceLock::new();

fn get_github_api_client() -> Result<&'static reqwest::Client, AppError> {
    if let Some(c) = GITHUB_API_CLIENT.get() {
        return Ok(c);
    }
    let built = reqwest::Client::builder()
        .user_agent("NoteCraft-Server/0.1")
        .local_address(IpAddr::V4(Ipv4Addr::UNSPECIFIED))
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| AppError::BadRequest(format!("http client init failed: {e}")))?;
    Ok(GITHUB_API_CLIENT.get_or_init(|| built))
}

fn get_apk_stream_client() -> Result<&'static reqwest::Client, AppError> {
    if let Some(c) = APK_STREAM_CLIENT.get() {
        return Ok(c);
    }
    let built = reqwest::Client::builder()
        .user_agent("NoteCraft-Server/0.1")
        .local_address(IpAddr::V4(Ipv4Addr::UNSPECIFIED))
        .connect_timeout(Duration::from_secs(10))
        .read_timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| AppError::BadRequest(format!("http client init failed: {e}")))?;
    Ok(APK_STREAM_CLIENT.get_or_init(|| built))
}

#[derive(Debug, Clone, FromRow)]
struct UpdateConfigRow {
    mode: String,
    github_repo: String,
    tag_prefix: String,
    manual_version_name: String,
    manual_version_code: i64,
    manual_apk_url: String,
    manual_sha256: String,
    manual_notes: String,
    mandatory: i64,
    cached_json: String,
    cached_at: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct AppUpdateConfig {
    pub mode: String,
    pub github_repo: String,
    pub tag_prefix: String,
    pub manual_version_name: String,
    pub manual_version_code: i64,
    pub manual_apk_url: String,
    pub manual_sha256: String,
    pub manual_notes: String,
    pub mandatory: bool,
}

impl From<UpdateConfigRow> for AppUpdateConfig {
    fn from(r: UpdateConfigRow) -> Self {
        Self {
            mode: env::var("UPDATE_MODE").unwrap_or(r.mode),
            github_repo: env::var("UPDATE_GITHUB_REPO").unwrap_or(r.github_repo),
            tag_prefix: env::var("UPDATE_TAG_PREFIX").unwrap_or(r.tag_prefix),
            manual_version_name: r.manual_version_name,
            manual_version_code: r.manual_version_code,
            manual_apk_url: r.manual_apk_url,
            manual_sha256: r.manual_sha256,
            manual_notes: r.manual_notes,
            mandatory: r.mandatory != 0,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct UpdateConfigInput {
    pub mode: String,
    pub github_repo: Option<String>,
    pub tag_prefix: Option<String>,
    pub manual_version_name: Option<String>,
    pub manual_version_code: Option<i64>,
    pub manual_apk_url: Option<String>,
    pub manual_sha256: Option<String>,
    pub manual_notes: Option<String>,
    pub mandatory: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct CheckUpdateQuery {
    pub version_code: Option<i64>,
    pub platform: Option<String>,
}

#[derive(Debug, Clone, FromRow)]
struct DesktopUpdateCacheRow {
    tag_prefix: String,
    cached_json: String,
    cached_at: i64,
}

fn is_windows_platform(platform: Option<&str>) -> bool {
    platform.is_some_and(|p| p.trim().eq_ignore_ascii_case("windows"))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CachedGithubRelease {
    version_name: String,
    version_code: i64,
    apk_url: String,
    sha256: String,
    release_notes: String,
}

#[derive(Debug, Serialize)]
pub struct AppUpdateCheckResponse {
    pub update_available: bool,
    pub mode: String,
    pub latest_version_name: String,
    pub latest_version_code: i64,
    pub sha256: String,
    pub release_notes: String,
    pub mandatory: bool,
    pub download_path: String,
}

#[derive(Debug, Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
}

#[derive(Debug, Deserialize)]
struct GhRelease {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    body: Option<String>,
    assets: Vec<GhAsset>,
}

fn parse_version_code(version_name: &str, body: &str) -> i64 {
    for line in body.lines() {
        let lower = line.trim().to_ascii_lowercase();
        if let Some(rest) = lower.strip_prefix("versioncode:") {
            if let Ok(code) = rest.trim().parse::<i64>() {
                return code;
            }
        }
    }
    let clean = version_name.split('-').next().unwrap_or(version_name);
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

fn parse_sha256_for_apk(sums_text: &str, apk_name: &str) -> String {
    for line in sums_text.lines() {
        let mut parts = line.split_whitespace();
        let Some(hash) = parts.next() else { continue };
        let Some(file) = parts.next() else { continue };
        if (file == apk_name || file.ends_with(&format!("/{apk_name}")))
            && hash.len() == 64
            && hash.chars().all(|c| c.is_ascii_hexdigit())
        {
            return hash.to_ascii_lowercase();
        }
    }
    String::new()
}

async fn load_config_row(pool: &SqlitePool) -> Result<UpdateConfigRow, AppError> {
    let row: UpdateConfigRow = sqlx::query_as(
        "SELECT mode, github_repo, tag_prefix, manual_version_name, manual_version_code, manual_apk_url, manual_sha256, manual_notes, mandatory, cached_json, cached_at FROM app_update_config WHERE id = 1",
    )
    .fetch_one(pool)
    .await?;
    Ok(row)
}

fn parse_semver_tuple(version_name: &str) -> (i64, i64, i64) {
    let clean = version_name
        .trim()
        .trim_start_matches('v')
        .split('-')
        .next()
        .unwrap_or(version_name);
    let mut parts = clean.split('.').filter_map(|p| p.parse::<i64>().ok());
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

struct ReleaseCandidate<'a> {
    version_code: i64,
    semver: (i64, i64, i64),
    release: &'a GhRelease,
    asset: &'a GhAsset,
    version_name: String,
    body: String,
}

fn select_best_release<'a>(
    releases: &'a [GhRelease],
    tag_prefix: &str,
    preferred_suffix: &str,
    preferred_prefix: Option<&str>,
) -> Option<(&'a GhRelease, &'a GhAsset, String, i64, String)> {
    let mut best: Option<ReleaseCandidate<'a>> = None;

    for rel in releases {
        if rel.draft || rel.prerelease || !rel.tag_name.starts_with(tag_prefix) {
            continue;
        }
        let target_asset = preferred_prefix
            .and_then(|pref| {
                rel.assets.iter().find(|a| {
                    a.name.starts_with(pref)
                        && a.name.ends_with(preferred_suffix)
                        && a.browser_download_url.starts_with("https://")
                })
            })
            .or_else(|| {
                rel.assets.iter().find(|a| {
                    a.name.ends_with(preferred_suffix)
                        && a.browser_download_url.starts_with("https://")
                })
            });
        let Some(target_asset) = target_asset else {
            continue;
        };

        let version_name = rel
            .tag_name
            .strip_prefix(tag_prefix)
            .unwrap_or(&rel.tag_name)
            .to_string();
        let body = rel.body.clone().unwrap_or_default();
        let version_code = parse_version_code(&version_name, &body);
        let semver = parse_semver_tuple(&version_name);

        let is_newer = match best {
            Some(ref b) => (version_code, semver) > (b.version_code, b.semver),
            None => true,
        };
        if is_newer {
            best = Some(ReleaseCandidate {
                version_code,
                semver,
                release: rel,
                asset: target_asset,
                version_name,
                body,
            });
        }
    }

    best.map(|b| (b.release, b.asset, b.version_name, b.version_code, b.body))
}

async fn fetch_latest_github_release(
    repo: &str,
    tag_prefix: &str,
    preferred_suffix: &str,
    preferred_prefix: Option<&str>,
) -> Result<Option<CachedGithubRelease>, AppError> {
    if !repo.contains('/') || repo.contains("..") {
        return Err(AppError::BadRequest("invalid github_repo format".into()));
    }

    let client = get_github_api_client()?;

    let url = format!("https://api.github.com/repos/{repo}/releases?per_page=50");
    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| AppError::BadRequest(format!("github fetch failed: {e}")))?;

    if !resp.status().is_success() {
        return Err(AppError::BadRequest(format!(
            "github releases returned HTTP {}",
            resp.status()
        )));
    }

    let releases: Vec<GhRelease> = resp
        .json()
        .await
        .map_err(|e| AppError::BadRequest(format!("invalid github release json: {e}")))?;

    let Some((rel, target_asset, version_name, version_code, body)) =
        select_best_release(&releases, tag_prefix, preferred_suffix, preferred_prefix)
    else {
        return Ok(None);
    };

    let mut sha256 = String::new();
    if let Some(sums_asset) = rel
        .assets
        .iter()
        .find(|a| a.name == "SHA256SUMS.txt" && a.browser_download_url.starts_with("https://"))
    {
        if let Ok(sums_resp) = client.get(&sums_asset.browser_download_url).send().await {
            if let Ok(text) = sums_resp.text().await {
                sha256 = parse_sha256_for_apk(&text, &target_asset.name);
            }
        }
    }

    Ok(Some(CachedGithubRelease {
        version_name,
        version_code,
        apk_url: target_asset.browser_download_url.clone(),
        sha256,
        release_notes: body,
    }))
}

async fn resolve_github_cached(
    pool: &SqlitePool,
    row: &UpdateConfigRow,
    cfg: &AppUpdateConfig,
) -> Result<Option<CachedGithubRelease>, AppError> {
    let now = Utc::now().timestamp_millis();
    let cached = if !row.cached_json.is_empty() {
        serde_json::from_str::<CachedGithubRelease>(&row.cached_json).ok()
    } else {
        None
    };

    if let Some(ref rel) = cached {
        if row.cached_at + CACHE_TTL_MS > now {
            return Ok(Some(rel.clone()));
        }
    }

    match fetch_latest_github_release(&cfg.github_repo, &cfg.tag_prefix, ".apk", None).await {
        Ok(Some(rel)) => {
            let json = serde_json::to_string(&rel)?;
            sqlx::query("UPDATE app_update_config SET cached_json = ?, cached_at = ? WHERE id = 1")
                .bind(&json)
                .bind(now)
                .execute(pool)
                .await?;
            Ok(Some(rel))
        }
        Ok(None) => Ok(None),
        Err(err) => {
            if let Some(stale) = cached {
                Ok(Some(stale))
            } else {
                Err(err)
            }
        }
    }
}

async fn resolve_desktop_github_cached(
    pool: &SqlitePool,
    cfg: &AppUpdateConfig,
) -> Result<Option<CachedGithubRelease>, AppError> {
    let cache_row: DesktopUpdateCacheRow = sqlx::query_as(
        "SELECT tag_prefix, cached_json, cached_at FROM desktop_update_cache WHERE id = 1",
    )
    .fetch_one(pool)
    .await?;

    let prefix = env::var("DESKTOP_UPDATE_TAG_PREFIX").unwrap_or(cache_row.tag_prefix);
    let now = Utc::now().timestamp_millis();
    let cached = if !cache_row.cached_json.is_empty() {
        serde_json::from_str::<CachedGithubRelease>(&cache_row.cached_json).ok()
    } else {
        None
    };

    if let Some(ref rel) = cached {
        if cache_row.cached_at + CACHE_TTL_MS > now {
            return Ok(Some(rel.clone()));
        }
    }

    match fetch_latest_github_release(
        &cfg.github_repo,
        &prefix,
        ".exe",
        Some("notecraft-desktop-setup"),
    )
    .await
    {
        Ok(Some(rel)) => {
            let json = serde_json::to_string(&rel)?;
            sqlx::query("UPDATE desktop_update_cache SET cached_json = ?, cached_at = ? WHERE id = 1")
                .bind(&json)
                .bind(now)
                .execute(pool)
                .await?;
            Ok(Some(rel))
        }
        Ok(None) => Ok(None),
        Err(err) => {
            if let Some(stale) = cached {
                Ok(Some(stale))
            } else {
                Err(err)
            }
        }
    }
}

pub async fn check_update(
    State(pool): State<SqlitePool>,
    Query(query): Query<CheckUpdateQuery>,
) -> Result<Json<AppUpdateCheckResponse>, AppError> {
    let row = load_config_row(&pool).await?;
    let cfg = AppUpdateConfig::from(row.clone());
    let client_code = query.version_code.unwrap_or(0);
    let is_win = is_windows_platform(query.platform.as_deref());
    let download_endpoint = if is_win {
        "/api/v1/app/update/download?platform=windows"
    } else {
        "/api/v1/app/update/download"
    };

    if cfg.mode == "disabled" {
        return Ok(Json(AppUpdateCheckResponse {
            update_available: false,
            mode: cfg.mode,
            latest_version_name: String::new(),
            latest_version_code: 0,
            sha256: String::new(),
            release_notes: String::new(),
            mandatory: false,
            download_path: String::new(),
        }));
    }

    if cfg.mode == "manual" && !is_win {
        let available = !cfg.manual_apk_url.is_empty() && cfg.manual_version_code > client_code;
        return Ok(Json(AppUpdateCheckResponse {
            update_available: available,
            mode: cfg.mode,
            latest_version_name: cfg.manual_version_name,
            latest_version_code: cfg.manual_version_code,
            sha256: cfg.manual_sha256,
            release_notes: cfg.manual_notes,
            mandatory: cfg.mandatory,
            download_path: download_endpoint.to_string(),
        }));
    }

    let latest = if is_win {
        resolve_desktop_github_cached(&pool, &cfg).await.ok().flatten()
    } else {
        resolve_github_cached(&pool, &row, &cfg).await.ok().flatten()
    };

    if let Some(rel) = latest {
        let available = rel.version_code > client_code;
        Ok(Json(AppUpdateCheckResponse {
            update_available: available,
            mode: cfg.mode,
            latest_version_name: rel.version_name,
            latest_version_code: rel.version_code,
            sha256: rel.sha256,
            release_notes: rel.release_notes,
            mandatory: cfg.mandatory,
            download_path: download_endpoint.to_string(),
        }))
    } else {
        Ok(Json(AppUpdateCheckResponse {
            update_available: false,
            mode: cfg.mode,
            latest_version_name: String::new(),
            latest_version_code: 0,
            sha256: String::new(),
            release_notes: String::new(),
            mandatory: false,
            download_path: String::new(),
        }))
    }
}

pub async fn download_update(
    State(pool): State<SqlitePool>,
    Query(query): Query<CheckUpdateQuery>,
) -> Result<Response, AppError> {
    let row = load_config_row(&pool).await?;
    let cfg = AppUpdateConfig::from(row.clone());
    let is_win = is_windows_platform(query.platform.as_deref());

    let asset_url = match cfg.mode.as_str() {
        "disabled" => return Err(AppError::NotFound),
        "manual" if !is_win => cfg.manual_apk_url.clone(),
        _ if is_win => resolve_desktop_github_cached(&pool, &cfg)
            .await?
            .map(|r| r.apk_url)
            .ok_or(AppError::NotFound)?,
        _ => resolve_github_cached(&pool, &row, &cfg)
            .await?
            .map(|r| r.apk_url)
            .ok_or(AppError::NotFound)?,
    };

    if !asset_url.starts_with("https://") {
        return Err(AppError::BadRequest(
            "download URL must use https://".into(),
        ));
    }

    let client = get_apk_stream_client()?;

    let upstream = client
        .get(&asset_url)
        .send()
        .await
        .map_err(|e| AppError::BadRequest(format!("upstream download failed: {e}")))?;

    if !upstream.status().is_success() {
        return Err(AppError::BadRequest(format!(
            "upstream installer returned HTTP {}",
            upstream.status()
        )));
    }

    let content_len = upstream.content_length();
    let stream = upstream.bytes_stream();
    let body = Body::from_stream(stream);
    let mut res = Response::new(body);
    *res.status_mut() = StatusCode::OK;
    let (content_type, content_disp) = if is_win {
        (
            "application/vnd.microsoft.portable-executable",
            "attachment; filename=\"notecraft-desktop-setup.exe\"",
        )
    } else {
        (
            "application/vnd.android.package-archive",
            "attachment; filename=\"notecraft-update.apk\"",
        )
    };
    res.headers_mut().insert(
        CONTENT_TYPE,
        content_type.parse().expect("valid header"),
    );
    res.headers_mut().insert(
        CONTENT_DISPOSITION,
        content_disp.parse().expect("valid header"),
    );
    if let Some(len) = content_len {
        if let Ok(val) = HeaderValue::from_str(&len.to_string()) {
            res.headers_mut().insert(CONTENT_LENGTH, val);
        }
    }
    Ok(res)
}

pub async fn get_admin_update_config(
    State(pool): State<SqlitePool>,
    _admin: AdminUser,
) -> Result<Json<AppUpdateConfig>, AppError> {
    let row = load_config_row(&pool).await?;
    Ok(Json(AppUpdateConfig::from(row)))
}

pub async fn put_admin_update_config(
    State(pool): State<SqlitePool>,
    _admin: AdminUser,
    Json(input): Json<UpdateConfigInput>,
) -> Result<Json<AppUpdateConfig>, AppError> {
    if !matches!(
        input.mode.as_str(),
        "github_releases" | "manual" | "disabled"
    ) {
        return Err(AppError::BadRequest(
            "mode must be 'github_releases', 'manual', or 'disabled'".into(),
        ));
    }

    let existing = load_config_row(&pool).await?;
    let github_repo = input.github_repo.unwrap_or(existing.github_repo);
    let tag_prefix = input.tag_prefix.unwrap_or(existing.tag_prefix);
    let manual_version_name = input
        .manual_version_name
        .unwrap_or(existing.manual_version_name);
    let manual_version_code = input
        .manual_version_code
        .unwrap_or(existing.manual_version_code);
    let manual_apk_url = input.manual_apk_url.unwrap_or(existing.manual_apk_url);
    let manual_sha256 = input
        .manual_sha256
        .unwrap_or(existing.manual_sha256)
        .trim()
        .to_ascii_lowercase();
    let manual_notes = input.manual_notes.unwrap_or(existing.manual_notes);
    let mandatory = input.mandatory.unwrap_or(existing.mandatory != 0);

    if input.mode == "manual" && !manual_apk_url.is_empty() && !manual_apk_url.starts_with("https://")
    {
        return Err(AppError::BadRequest(
            "manual_apk_url must use https://".into(),
        ));
    }
    if !manual_sha256.is_empty()
        && (manual_sha256.len() != 64 || !manual_sha256.chars().all(|c| c.is_ascii_hexdigit()))
    {
        return Err(AppError::BadRequest(
            "manual_sha256 must be a 64-character hex SHA-256 digest".into(),
        ));
    }

    let now = Utc::now().timestamp_millis();
    sqlx::query(
        "UPDATE app_update_config SET mode = ?, github_repo = ?, tag_prefix = ?, manual_version_name = ?, manual_version_code = ?, manual_apk_url = ?, manual_sha256 = ?, manual_notes = ?, mandatory = ?, cached_json = '', cached_at = 0, updated_at = ? WHERE id = 1",
    )
    .bind(&input.mode)
    .bind(&github_repo)
    .bind(&tag_prefix)
    .bind(&manual_version_name)
    .bind(manual_version_code)
    .bind(&manual_apk_url)
    .bind(&manual_sha256)
    .bind(&manual_notes)
    .bind(if mandatory { 1_i64 } else { 0_i64 })
    .bind(now)
    .execute(&pool)
    .await?;

    let updated = load_config_row(&pool).await?;
    Ok(Json(AppUpdateConfig::from(updated)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_highest_version_release_even_when_sorted_lexicographically() {
        let releases = vec![
            GhRelease {
                tag_name: "android-v0.3.9".to_string(),
                draft: false,
                prerelease: false,
                body: Some("VersionCode: 18".to_string()),
                assets: vec![GhAsset {
                    name: "notecraft-0.3.9-release.apk".to_string(),
                    browser_download_url: "https://github.com/a/b/releases/download/android-v0.3.9/app.apk".to_string(),
                }],
            },
            GhRelease {
                tag_name: "android-v0.3.10".to_string(),
                draft: false,
                prerelease: false,
                body: Some("VersionCode: 19".to_string()),
                assets: vec![GhAsset {
                    name: "notecraft-0.3.10-release.apk".to_string(),
                    browser_download_url: "https://github.com/a/b/releases/download/android-v0.3.10/app.apk".to_string(),
                }],
            },
        ];

        let (_, _, vname, code, _) =
            select_best_release(&releases, "android-v", ".apk", None).unwrap();
        assert_eq!(vname, "0.3.10");
        assert_eq!(code, 19);
    }
}
