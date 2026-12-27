use crate::error::AppError;
use crate::models::UserLookupItem;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use axum::body::Body;
use axum::extract::{FromRequestParts, Query, State};
use axum::http::header::{AUTHORIZATION, COOKIE, SET_COOKIE};
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderValue, Request, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::Utc;
use rand_core::{OsRng, RngCore};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{FromRow, SqlitePool};
use std::env;
use uuid::Uuid;

pub const SESSION_COOKIE_NAME: &str = "notecraft_session";
const SESSION_TTL_SECS: i64 = 30 * 24 * 60 * 60;
pub const DEFAULT_QUOTA_BYTES: i64 = 524_288_000;

#[derive(Debug, Clone, FromRow)]
struct AuthUserRow {
    id: String,
    username: String,
    role: String,
    is_active: i64,
    quota_bytes: i64,
    used_bytes: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct AuthUser {
    pub id: String,
    pub username: String,
    pub role: String,
    pub is_active: bool,
    pub quota_bytes: i64,
    pub used_bytes: i64,
}

impl From<AuthUserRow> for AuthUser {
    fn from(r: AuthUserRow) -> Self {
        Self {
            id: r.id,
            username: r.username,
            role: r.role,
            is_active: r.is_active != 0,
            quota_bytes: r.quota_bytes,
            used_bytes: r.used_bytes,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SessionContext {
    pub user: AuthUser,
    pub token_hash: String,
    pub session_expires_at: i64,
}

#[derive(Debug, Serialize)]
pub struct DesktopSessionResponse {
    #[serde(flatten)]
    pub user: AuthUser,
    pub token: String,
}

pub struct AdminUser(pub AuthUser);

#[derive(Debug, Serialize)]
pub struct AuthMeResponse {
    pub authenticated: bool,
    pub needs_setup: bool,
    pub user: Option<AuthUser>,
}

#[derive(Debug, Deserialize)]
pub struct AuthCredentials {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Deserialize)]
pub struct ChangePasswordInput {
    pub current_password: String,
    pub new_password: String,
}

#[derive(Debug, Deserialize)]
pub struct LookupQuery {
    pub q: Option<String>,
}

pub fn hash_password(password: &str) -> Result<String, AppError> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| AppError::BadRequest(format!("hashing failed: {e}")))
}

pub fn verify_password_hash(password: &str, hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

pub fn hash_share_token(raw_token: &str) -> String {
    hash_session_token(raw_token)
}

pub fn generate_random_token() -> String {
    generate_session_token()
}

pub(crate) fn hash_session_token(raw_token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(raw_token.as_bytes());
    hex::encode(hasher.finalize())
}

fn generate_session_token() -> String {
    let mut bytes = [0_u8; 32];
    OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

fn extract_token_from_headers(headers: &HeaderMap) -> Option<String> {
    if let Some(auth_val) = headers.get(AUTHORIZATION).and_then(|v| v.to_str().ok()) {
        if let Some(bearer) = auth_val.strip_prefix("Bearer ") {
            let trimmed = bearer.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }

    let cookie_header = headers.get(COOKIE)?.to_str().ok()?;
    for part in cookie_header.split(';') {
        let trimmed = part.trim();
        if let Some((name, val)) = trimmed.split_once('=') {
            if name.trim() == SESSION_COOKIE_NAME && !val.trim().is_empty() {
                return Some(val.trim().to_string());
            }
        }
    }
    None
}

fn build_session_cookie(raw_token: &str, max_age_secs: i64) -> String {
    let secure_flag = if env::var("COOKIE_SECURE").as_deref() == Ok("true") {
        "; Secure"
    } else {
        ""
    };
    format!(
        "{SESSION_COOKIE_NAME}={raw_token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={max_age_secs}{secure_flag}"
    )
}

#[derive(Debug, Clone, FromRow)]
struct SessionLookupRow {
    id: String,
    username: String,
    role: String,
    is_active: i64,
    quota_bytes: i64,
    used_bytes: i64,
    token_hash: String,
    expires_at: i64,
}

async fn lookup_session_by_headers(
    pool: &SqlitePool,
    headers: &HeaderMap,
) -> Result<Option<SessionContext>, sqlx::Error> {
    let Some(raw_token) = extract_token_from_headers(headers) else {
        return Ok(None);
    };
    let token_hash = hash_session_token(&raw_token);
    let now = Utc::now().timestamp_millis();

    let row: Option<SessionLookupRow> = sqlx::query_as(
        "SELECT u.id, u.username, u.role, u.is_active, u.quota_bytes, u.used_bytes, s.token_hash, s.expires_at FROM sessions s INNER JOIN users u ON u.id = s.user_id WHERE s.token_hash = ? AND s.expires_at > ? AND u.is_active = 1",
    )
    .bind(&token_hash)
    .bind(now)
    .fetch_optional(pool)
    .await?;

    if let Some(r) = row {
        return Ok(Some(SessionContext {
            user: AuthUser {
                id: r.id,
                username: r.username,
                role: r.role,
                is_active: r.is_active != 0,
                quota_bytes: r.quota_bytes,
                used_bytes: r.used_bytes,
            },
            token_hash: r.token_hash,
            session_expires_at: r.expires_at,
        }));
    }

    if raw_token.starts_with("ncmcp_") {
        let token_row: Option<SessionLookupRow> = sqlx::query_as(
            "SELECT u.id, u.username, u.role, u.is_active, u.quota_bytes, u.used_bytes, t.token_hash, COALESCE(t.expires_at, ?) AS expires_at FROM api_tokens t INNER JOIN users u ON u.id = t.user_id WHERE t.token_hash = ? AND (t.expires_at IS NULL OR t.expires_at > ?) AND u.is_active = 1",
        )
        .bind(now + SESSION_TTL_SECS * 1000)
        .bind(&token_hash)
        .bind(now)
        .fetch_optional(pool)
        .await?;

        if let Some(r) = token_row {
            let _ = sqlx::query("UPDATE api_tokens SET last_used_at = ? WHERE token_hash = ?")
                .bind(now)
                .bind(&token_hash)
                .execute(pool)
                .await;
            return Ok(Some(SessionContext {
                user: AuthUser {
                    id: r.id,
                    username: r.username,
                    role: r.role,
                    is_active: r.is_active != 0,
                    quota_bytes: r.quota_bytes,
                    used_bytes: r.used_bytes,
                },
                token_hash: r.token_hash,
                session_expires_at: r.expires_at,
            }));
        }
    }

    Ok(None)
}

async fn lookup_user_by_headers(
    pool: &SqlitePool,
    headers: &HeaderMap,
) -> Result<Option<AuthUser>, sqlx::Error> {
    Ok(lookup_session_by_headers(pool, headers)
        .await?
        .map(|ctx| ctx.user))
}

impl FromRequestParts<SqlitePool> for SessionContext {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &SqlitePool,
    ) -> Result<Self, Self::Rejection> {
        if let Some(ctx) = parts.extensions.get::<SessionContext>() {
            return Ok(ctx.clone());
        }
        lookup_session_by_headers(state, &parts.headers)
            .await?
            .ok_or(AppError::Unauthorized)
    }
}

impl FromRequestParts<SqlitePool> for AuthUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &SqlitePool,
    ) -> Result<Self, Self::Rejection> {
        if let Some(user) = parts.extensions.get::<AuthUser>() {
            return Ok(user.clone());
        }
        Ok(SessionContext::from_request_parts(parts, state).await?.user)
    }
}

impl FromRequestParts<SqlitePool> for AdminUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &SqlitePool,
    ) -> Result<Self, Self::Rejection> {
        let user = AuthUser::from_request_parts(parts, state).await?;
        if user.role != "admin" {
            return Err(AppError::Forbidden("admin role required".into()));
        }
        Ok(AdminUser(user))
    }
}

pub async fn require_auth(
    State(pool): State<SqlitePool>,
    mut req: Request<Body>,
    next: Next,
) -> Result<Response, AppError> {
    let ctx = lookup_session_by_headers(&pool, req.headers())
        .await?
        .ok_or(AppError::Unauthorized)?;
    req.extensions_mut().insert(ctx.user.clone());
    req.extensions_mut().insert(ctx);
    Ok(next.run(req).await)
}

async fn create_session(pool: &SqlitePool, user_id: &str) -> Result<String, AppError> {
    let raw_token = generate_session_token();
    let token_hash = hash_session_token(&raw_token);
    let now = Utc::now().timestamp_millis();
    let expires_at = now + SESSION_TTL_SECS * 1000;

    sqlx::query("DELETE FROM sessions WHERE expires_at <= ?")
        .bind(now)
        .execute(pool)
        .await?;

    sqlx::query(
        "INSERT INTO sessions (token_hash, user_id, expires_at, created_at) VALUES (?, ?, ?, ?)",
    )
    .bind(&token_hash)
    .bind(user_id)
    .bind(expires_at)
    .bind(now)
    .execute(pool)
    .await?;

    Ok(raw_token)
}

pub async fn me(
    State(pool): State<SqlitePool>,
    headers: HeaderMap,
) -> Result<Json<AuthMeResponse>, AppError> {
    let (user_count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM users")
        .fetch_one(&pool)
        .await?;
    let user = lookup_user_by_headers(&pool, &headers).await?;

    Ok(Json(AuthMeResponse {
        authenticated: user.is_some(),
        needs_setup: user_count == 0,
        user,
    }))
}

fn is_desktop_client(headers: &HeaderMap) -> bool {
    headers
        .get("x-client-mode")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.eq_ignore_ascii_case("desktop"))
}

pub async fn register(
    State(pool): State<SqlitePool>,
    headers: HeaderMap,
    Json(input): Json<AuthCredentials>,
) -> Result<Response, AppError> {
    let username = input.username.trim().to_string();
    if username.len() < 3 {
        return Err(AppError::BadRequest(
            "username must be at least 3 characters".into(),
        ));
    }
    if input.password.len() < 8 {
        return Err(AppError::BadRequest(
            "password must be at least 8 characters".into(),
        ));
    }

    let (user_count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM users")
        .fetch_one(&pool)
        .await?;
    if user_count > 0 {
        return Err(AppError::Forbidden(
            "only administrators can create additional users".into(),
        ));
    }

    let role = if user_count == 0 {
        "admin".to_string()
    } else {
        "user".to_string()
    };
    let password_hash = hash_password(&input.password)?;
    let user_id = Uuid::new_v4().to_string();
    let now = Utc::now().timestamp_millis();

    sqlx::query(
        "INSERT INTO users (id, username, password_hash, role, is_active, quota_bytes, used_bytes, created_at) VALUES (?, ?, ?, ?, 1, ?, 0, ?)",
    )
    .bind(&user_id)
    .bind(&username)
    .bind(&password_hash)
    .bind(&role)
    .bind(DEFAULT_QUOTA_BYTES)
    .bind(now)
    .execute(&pool)
    .await
    .map_err(|e| match e {
        sqlx::Error::Database(ref db_err) if db_err.is_unique_violation() => {
            AppError::BadRequest("username already exists".into())
        }
        other => AppError::Database(other),
    })?;

    let raw_token = create_session(&pool, &user_id).await?;
    let cookie = build_session_cookie(&raw_token, SESSION_TTL_SECS);
    let user = AuthUser {
        id: user_id,
        username,
        role,
        is_active: true,
        quota_bytes: DEFAULT_QUOTA_BYTES,
        used_bytes: 0,
    };
    let mut res = if is_desktop_client(&headers) {
        (
            StatusCode::CREATED,
            Json(DesktopSessionResponse {
                user,
                token: raw_token,
            }),
        )
            .into_response()
    } else {
        (StatusCode::CREATED, Json(user)).into_response()
    };
    if let Ok(val) = HeaderValue::from_str(&cookie) {
        res.headers_mut().insert(SET_COOKIE, val);
    }
    Ok(res)
}

pub async fn login(
    State(pool): State<SqlitePool>,
    headers: HeaderMap,
    Json(input): Json<AuthCredentials>,
) -> Result<Response, AppError> {
    let username = input.username.trim();
    let row: Option<(AuthUserRow, String)> = sqlx::query_as::<_, (String, String, String, i64, i64, i64, String)>(
        "SELECT id, username, role, is_active, quota_bytes, used_bytes, password_hash FROM users WHERE username = ?",
    )
    .bind(username)
    .fetch_optional(&pool)
    .await?
    .map(|(id, username, role, is_active, quota_bytes, used_bytes, password_hash)| {
        (
            AuthUserRow {
                id,
                username,
                role,
                is_active,
                quota_bytes,
                used_bytes,
            },
            password_hash,
        )
    });

    let (user_row, password_hash) = row.ok_or(AppError::Unauthorized)?;
    if user_row.is_active == 0 {
        return Err(AppError::Forbidden("account is suspended".into()));
    }

    let parsed_hash = PasswordHash::new(&password_hash).map_err(|_| AppError::Unauthorized)?;
    Argon2::default()
        .verify_password(input.password.as_bytes(), &parsed_hash)
        .map_err(|_| AppError::Unauthorized)?;

    let user = AuthUser::from(user_row);
    let raw_token = create_session(&pool, &user.id).await?;
    let cookie = build_session_cookie(&raw_token, SESSION_TTL_SECS);
    let mut res = if is_desktop_client(&headers) {
        (
            StatusCode::OK,
            Json(DesktopSessionResponse {
                user,
                token: raw_token,
            }),
        )
            .into_response()
    } else {
        (StatusCode::OK, Json(user)).into_response()
    };
    if let Ok(val) = HeaderValue::from_str(&cookie) {
        res.headers_mut().insert(SET_COOKIE, val);
    }
    Ok(res)
}

pub async fn logout(State(pool): State<SqlitePool>, headers: HeaderMap) -> Result<Response, AppError> {
    if let Some(raw_token) = extract_token_from_headers(&headers) {
        let token_hash = hash_session_token(&raw_token);
        sqlx::query("DELETE FROM sessions WHERE token_hash = ?")
            .bind(&token_hash)
            .execute(&pool)
            .await?;
    }

    let cookie = build_session_cookie("", 0);
    let mut res = StatusCode::NO_CONTENT.into_response();
    if let Ok(val) = HeaderValue::from_str(&cookie) {
        res.headers_mut().insert(SET_COOKIE, val);
    }
    Ok(res)
}

pub async fn change_password(
    State(pool): State<SqlitePool>,
    user: AuthUser,
    headers: HeaderMap,
    Json(input): Json<ChangePasswordInput>,
) -> Result<StatusCode, AppError> {
    if input.new_password.len() < 8 {
        return Err(AppError::BadRequest(
            "new_password must be at least 8 characters".into(),
        ));
    }

    let current_hash: String = sqlx::query_scalar("SELECT password_hash FROM users WHERE id = ?")
        .bind(&user.id)
        .fetch_one(&pool)
        .await?;

    let parsed = PasswordHash::new(&current_hash).map_err(|_| AppError::Unauthorized)?;
    Argon2::default()
        .verify_password(input.current_password.as_bytes(), &parsed)
        .map_err(|_| AppError::Unauthorized)?;

    let next_hash = hash_password(&input.new_password)?;
    sqlx::query("UPDATE users SET password_hash = ? WHERE id = ?")
        .bind(&next_hash)
        .bind(&user.id)
        .execute(&pool)
        .await?;

    if let Some(raw_token) = extract_token_from_headers(&headers) {
        let current_token_hash = hash_session_token(&raw_token);
        sqlx::query("DELETE FROM sessions WHERE user_id = ? AND token_hash != ?")
            .bind(&user.id)
            .bind(&current_token_hash)
            .execute(&pool)
            .await?;
    }

    Ok(StatusCode::NO_CONTENT)
}

pub async fn lookup_users(
    State(pool): State<SqlitePool>,
    user: AuthUser,
    Query(query): Query<LookupQuery>,
) -> Result<Json<Vec<UserLookupItem>>, AppError> {
    let pattern = format!("%{}%", query.q.unwrap_or_default().trim());
    let rows: Vec<UserLookupItem> = sqlx::query_as(
        "SELECT id, username FROM users WHERE is_active = 1 AND id != ? AND username LIKE ? ORDER BY username ASC LIMIT 20",
    )
    .bind(&user.id)
    .bind(&pattern)
    .fetch_all(&pool)
    .await?;

    Ok(Json(rows))
}
