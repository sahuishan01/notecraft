use crate::error::AppError;
use crate::models::{PluginState, PluginStateRow, SetKvInput, UpdatePluginStateInput};
use crate::routes::auth::AuthUser;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use chrono::Utc;
use serde_json::{json, Value};
use sqlx::SqlitePool;

pub async fn list_plugins(
    State(pool): State<SqlitePool>,
    user: AuthUser,
) -> Result<Json<Vec<PluginState>>, AppError> {
    let rows: Vec<PluginStateRow> = sqlx::query_as(
        "SELECT plugin_id, enabled, settings_json, updated_at FROM user_plugin_state WHERE user_id = ? ORDER BY plugin_id ASC",
    )
    .bind(&user.id)
    .fetch_all(&pool)
    .await?;

    let plugins: Result<Vec<PluginState>, _> = rows.into_iter().map(PluginState::try_from).collect();
    Ok(Json(plugins?))
}

pub async fn upsert_plugin(
    State(pool): State<SqlitePool>,
    user: AuthUser,
    Path(id): Path<String>,
    Json(input): Json<UpdatePluginStateInput>,
) -> Result<Json<PluginState>, AppError> {
    let now = Utc::now().timestamp_millis();
    let enabled = if input.enabled { 1_i64 } else { 0_i64 };
    let settings_json = serde_json::to_string(&input.settings.unwrap_or_else(|| json!({})))?;

    sqlx::query(
        "INSERT INTO user_plugin_state (user_id, plugin_id, enabled, settings_json, updated_at) VALUES (?, ?, ?, ?, ?) ON CONFLICT(user_id, plugin_id) DO UPDATE SET enabled = excluded.enabled, settings_json = excluded.settings_json, updated_at = excluded.updated_at",
    )
    .bind(&user.id)
    .bind(&id)
    .bind(enabled)
    .bind(&settings_json)
    .bind(now)
    .execute(&pool)
    .await?;

    let row: PluginStateRow = sqlx::query_as(
        "SELECT plugin_id, enabled, settings_json, updated_at FROM user_plugin_state WHERE user_id = ? AND plugin_id = ?",
    )
    .bind(&user.id)
    .bind(&id)
    .fetch_one(&pool)
    .await?;

    Ok(Json(PluginState::try_from(row)?))
}

pub async fn get_kv(
    State(pool): State<SqlitePool>,
    user: AuthUser,
    Path((id, key)): Path<(String, String)>,
) -> Result<Json<Value>, AppError> {
    let row: Option<(String,)> = sqlx::query_as(
        "SELECT value_json FROM user_plugin_kv WHERE user_id = ? AND plugin_id = ? AND key = ?",
    )
    .bind(&user.id)
    .bind(&id)
    .bind(&key)
    .fetch_optional(&pool)
    .await?;

    match row {
        Some((raw,)) => {
            let val: Value = serde_json::from_str(&raw)?;
            Ok(Json(json!({ "value": val })))
        }
        None => Ok(Json(json!({ "value": Value::Null }))),
    }
}

pub async fn set_kv(
    State(pool): State<SqlitePool>,
    user: AuthUser,
    Path((id, key)): Path<(String, String)>,
    Json(input): Json<SetKvInput>,
) -> Result<StatusCode, AppError> {
    let now = Utc::now().timestamp_millis();
    let value_json = serde_json::to_string(&input.value)?;

    sqlx::query(
        "INSERT INTO user_plugin_kv (user_id, plugin_id, key, value_json, updated_at) VALUES (?, ?, ?, ?, ?) ON CONFLICT(user_id, plugin_id, key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
    )
    .bind(&user.id)
    .bind(&id)
    .bind(&key)
    .bind(&value_json)
    .bind(now)
    .execute(&pool)
    .await?;

    Ok(StatusCode::NO_CONTENT)
}
