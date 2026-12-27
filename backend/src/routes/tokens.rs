use crate::error::AppError;
use crate::routes::auth::{generate_random_token, hash_share_token, AuthUser};
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, SqlitePool};
use uuid::Uuid;

#[derive(Debug, Serialize, FromRow)]
pub struct ApiTokenSummary {
    pub id: String,
    pub name: String,
    pub token_prefix: String,
    pub scopes: String,
    pub last_used_at: Option<i64>,
    pub expires_at: Option<i64>,
    pub created_at: i64,
}

#[derive(Debug, Deserialize)]
pub struct CreateApiTokenInput {
    pub name: String,
    pub scopes: Option<String>,
    pub expires_in_days: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct CreatedApiToken {
    pub id: String,
    pub name: String,
    pub token_prefix: String,
    pub token: String,
    pub scopes: String,
    pub expires_at: Option<i64>,
    pub created_at: i64,
}

pub async fn list_tokens(
    State(pool): State<SqlitePool>,
    user: AuthUser,
) -> Result<Json<Vec<ApiTokenSummary>>, AppError> {
    let rows: Vec<ApiTokenSummary> = sqlx::query_as(
        "SELECT id, name, token_prefix, scopes, last_used_at, expires_at, created_at FROM api_tokens WHERE user_id = ? ORDER BY created_at DESC",
    )
    .bind(&user.id)
    .fetch_all(&pool)
    .await?;

    Ok(Json(rows))
}

pub async fn create_token(
    State(pool): State<SqlitePool>,
    user: AuthUser,
    Json(input): Json<CreateApiTokenInput>,
) -> Result<(StatusCode, Json<CreatedApiToken>), AppError> {
    let name = input.name.trim();
    if name.is_empty() || name.len() > 80 {
        return Err(AppError::BadRequest(
            "token name must be 1..80 characters".into(),
        ));
    }

    let scopes = input
        .scopes
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("all")
        .to_string();

    let now = Utc::now().timestamp_millis();
    let expires_at = input
        .expires_in_days
        .filter(|d| *d > 0)
        .map(|d| now + d * 24 * 60 * 60 * 1000);

    let id = Uuid::new_v4().to_string();
    let raw_token = format!("ncmcp_{}", generate_random_token());
    let token_prefix = raw_token.chars().take(14).collect::<String>();
    let token_hash = hash_share_token(&raw_token);

    sqlx::query(
        "INSERT INTO api_tokens (id, user_id, name, token_prefix, token_hash, scopes, expires_at, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(&user.id)
    .bind(name)
    .bind(&token_prefix)
    .bind(&token_hash)
    .bind(&scopes)
    .bind(expires_at)
    .bind(now)
    .execute(&pool)
    .await?;

    Ok((
        StatusCode::CREATED,
        Json(CreatedApiToken {
            id,
            name: name.to_string(),
            token_prefix,
            token: raw_token,
            scopes,
            expires_at,
            created_at: now,
        }),
    ))
}

pub async fn revoke_token(
    State(pool): State<SqlitePool>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<StatusCode, AppError> {
    let res = sqlx::query("DELETE FROM api_tokens WHERE id = ? AND user_id = ?")
        .bind(&id)
        .bind(&user.id)
        .execute(&pool)
        .await?;

    if res.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}
