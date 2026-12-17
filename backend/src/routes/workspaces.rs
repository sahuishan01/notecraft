use crate::error::AppError;
use crate::routes::auth::{hash_password, verify_password_hash, SessionContext};
use crate::routes::items::resolve_access_tx;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, Sqlite, SqlitePool, Transaction};
use std::collections::{HashMap, HashSet};

const WORKSPACE_UNLOCK_TTL_MS: i64 = 12 * 60 * 60 * 1000;

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct WorkspaceLockStatus {
    pub workspace_id: String,
    pub title: String,
    pub is_owner: bool,
    pub is_locked: bool,
    pub is_unlocked: bool,
    pub unlocked_until: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct SetWorkspaceLockInput {
    pub password: String,
    pub current_password: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct RemoveWorkspaceLockInput {
    pub current_password: String,
}

#[derive(Debug, Deserialize)]
pub struct UnlockWorkspaceInput {
    pub password: String,
    #[serde(default)]
    pub recovery: bool,
}

pub(crate) async fn find_locked_ancestor_tx(
    tx: &mut Transaction<'_, Sqlite>,
    start_item_id: &str,
    session_token_hash: Option<&str>,
) -> Result<Option<String>, AppError> {
    let now = Utc::now().timestamp_millis();
    let mut cursor: Option<String> = Some(start_item_id.to_string());
    let mut visited = HashSet::new();

    while let Some(curr) = cursor {
        if !visited.insert(curr.clone()) {
            break;
        }

        let row: Option<(String, Option<String>)> =
            sqlx::query_as("SELECT type, parent_id FROM items WHERE id = ?")
                .bind(&curr)
                .fetch_optional(&mut **tx)
                .await?;

        let Some((item_type, parent_id)) = row else {
            break;
        };

        if item_type == "workspace" {
            let locked: Option<(i64,)> =
                sqlx::query_as("SELECT updated_at FROM workspace_locks WHERE workspace_id = ?")
                    .bind(&curr)
                    .fetch_optional(&mut **tx)
                    .await?;

            if locked.is_some() {
                let unlocked = if let Some(th) = session_token_hash {
                    let unlock_row: Option<(i64,)> = sqlx::query_as(
                        "SELECT expires_at FROM workspace_unlocks WHERE session_token_hash = ? AND workspace_id = ? AND expires_at > ?",
                    )
                    .bind(th)
                    .bind(&curr)
                    .bind(now)
                    .fetch_optional(&mut **tx)
                    .await?;
                    unlock_row.is_some()
                } else {
                    false
                };

                if !unlocked {
                    return Ok(Some(curr));
                }
            }
        }

        cursor = parent_id;
    }

    Ok(None)
}

pub(crate) async fn ensure_item_unlocked_tx(
    tx: &mut Transaction<'_, Sqlite>,
    item_id: &str,
    session_token_hash: &str,
) -> Result<(), AppError> {
    if let Some(ws_id) = find_locked_ancestor_tx(tx, item_id, Some(session_token_hash)).await? {
        return Err(AppError::Locked(format!("workspace locked: {ws_id}")));
    }
    Ok(())
}

pub(crate) async fn ensure_public_item_unlocked_tx(
    tx: &mut Transaction<'_, Sqlite>,
    item_id: &str,
) -> Result<(), AppError> {
    if let Some(ws_id) = find_locked_ancestor_tx(tx, item_id, None).await? {
        return Err(AppError::Locked(format!("workspace locked: {ws_id}")));
    }
    Ok(())
}

pub(crate) async fn locked_workspace_ids_for_session(
    pool: &SqlitePool,
    session_token_hash: &str,
) -> Result<HashSet<String>, AppError> {
    let now = Utc::now().timestamp_millis();
    let rows: Vec<(String, Option<i64>)> = sqlx::query_as(
        "SELECT wl.workspace_id, wu.expires_at \
         FROM workspace_locks wl \
         LEFT JOIN workspace_unlocks wu \
           ON wu.workspace_id = wl.workspace_id \
          AND wu.session_token_hash = ? \
          AND wu.expires_at > ?",
    )
    .bind(session_token_hash)
    .bind(now)
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .filter_map(|(ws_id, expires)| if expires.is_none() { Some(ws_id) } else { None })
        .collect())
}

pub(crate) async fn item_blocked_by_locked_workspaces(
    pool: &SqlitePool,
    start_parent_id: Option<&str>,
    parent_cache: &mut HashMap<String, (String, Option<String>)>,
    locked_workspaces: &HashSet<String>,
) -> Result<bool, AppError> {
    if locked_workspaces.is_empty() {
        return Ok(false);
    }
    let mut cursor = start_parent_id.map(ToString::to_string);
    let mut visited = HashSet::new();

    while let Some(curr) = cursor {
        if !visited.insert(curr.clone()) {
            break;
        }
        if locked_workspaces.contains(&curr) {
            return Ok(true);
        }
        let info = if let Some(cached) = parent_cache.get(&curr) {
            cached.clone()
        } else {
            let fetched: Option<(String, Option<String>)> =
                sqlx::query_as("SELECT type, parent_id FROM items WHERE id = ?")
                    .bind(&curr)
                    .fetch_optional(pool)
                    .await?;
            let Some(val) = fetched else {
                break;
            };
            parent_cache.insert(curr.clone(), val.clone());
            val
        };
        if info.0 == "workspace" && locked_workspaces.contains(&curr) {
            return Ok(true);
        }
        cursor = info.1;
    }

    Ok(false)
}

async fn verify_owner_or_workspace_password_tx(
    tx: &mut Transaction<'_, Sqlite>,
    user_id: &str,
    workspace_lock_hash: &str,
    candidate_password: &str,
) -> Result<bool, AppError> {
    if verify_password_hash(candidate_password, workspace_lock_hash) {
        return Ok(true);
    }
    let owner_hash: Option<(String,)> =
        sqlx::query_as("SELECT password_hash FROM users WHERE id = ?")
            .bind(user_id)
            .fetch_optional(&mut **tx)
            .await?;
    Ok(owner_hash
        .map(|(h,)| verify_password_hash(candidate_password, &h))
        .unwrap_or(false))
}

#[derive(Debug, FromRow)]
struct WorkspaceLockQueryRow {
    id: String,
    title: String,
    owner_id: Option<String>,
    locked_id: Option<String>,
    expires_at: Option<i64>,
}

pub async fn list_workspace_locks(
    State(pool): State<SqlitePool>,
    ctx: SessionContext,
) -> Result<Json<Vec<WorkspaceLockStatus>>, AppError> {
    let now = Utc::now().timestamp_millis();
    let rows: Vec<WorkspaceLockQueryRow> = sqlx::query_as(
        "SELECT DISTINCT i.id, i.title, i.owner_id, wl.workspace_id AS locked_id, wu.expires_at \
         FROM items i \
         LEFT JOIN item_shares sh ON sh.item_id = i.id AND sh.shared_with_user_id = ? \
         LEFT JOIN workspace_locks wl ON wl.workspace_id = i.id \
         LEFT JOIN workspace_unlocks wu ON wu.workspace_id = i.id AND wu.session_token_hash = ? AND wu.expires_at > ? \
         WHERE i.type = 'workspace' AND i.is_archived = 0 AND (i.owner_id = ? OR sh.permission IS NOT NULL) \
         ORDER BY i.title ASC",
    )
    .bind(&ctx.user.id)
    .bind(&ctx.token_hash)
    .bind(now)
    .bind(&ctx.user.id)
    .fetch_all(&pool)
    .await?;

    let statuses = rows
        .into_iter()
        .map(|row| {
            let is_locked = row.locked_id.is_some();
            let is_unlocked = !is_locked || row.expires_at.is_some();
            WorkspaceLockStatus {
                workspace_id: row.id,
                title: row.title,
                is_owner: row.owner_id.as_deref() == Some(ctx.user.id.as_str()),
                is_locked,
                is_unlocked,
                unlocked_until: row.expires_at,
            }
        })
        .collect();

    Ok(Json(statuses))
}

pub async fn set_workspace_lock(
    State(pool): State<SqlitePool>,
    ctx: SessionContext,
    Path(id): Path<String>,
    Json(input): Json<SetWorkspaceLockInput>,
) -> Result<Json<WorkspaceLockStatus>, AppError> {
    if input.password.len() < 4 {
        return Err(AppError::BadRequest(
            "workspace password must be at least 4 characters".into(),
        ));
    }

    let mut tx = pool.begin().await?;
    let access = resolve_access_tx(&mut tx, &id, &ctx.user.id).await?;
    if access.item_type != "workspace" {
        return Err(AppError::BadRequest(
            "locks can only be attached to workspace items".into(),
        ));
    }
    if access.access_role != "owner" {
        return Err(AppError::Forbidden(
            "only the workspace owner can configure its lock".into(),
        ));
    }

    let existing_hash: Option<(String,)> =
        sqlx::query_as("SELECT password_hash FROM workspace_locks WHERE workspace_id = ?")
            .bind(&id)
            .fetch_optional(&mut *tx)
            .await?;

    if let Some((lock_hash,)) = existing_hash {
        let current = input.current_password.as_deref().unwrap_or("");
        if current.is_empty()
            || !verify_owner_or_workspace_password_tx(&mut tx, &ctx.user.id, &lock_hash, current)
                .await?
        {
            return Err(AppError::Unauthorized);
        }
    }

    let new_hash = hash_password(&input.password)?;
    let now = Utc::now().timestamp_millis();
    let unlocked_until = (now + WORKSPACE_UNLOCK_TTL_MS).min(ctx.session_expires_at);

    sqlx::query(
        "INSERT INTO workspace_locks (workspace_id, password_hash, updated_by, updated_at) VALUES (?, ?, ?, ?) \
         ON CONFLICT(workspace_id) DO UPDATE SET password_hash = excluded.password_hash, updated_by = excluded.updated_by, updated_at = excluded.updated_at",
    )
    .bind(&id)
    .bind(&new_hash)
    .bind(&ctx.user.id)
    .bind(now)
    .execute(&mut *tx)
    .await?;

    // Revoke other sessions' unlock grants and grant active session an unlocked lease
    sqlx::query("DELETE FROM workspace_unlocks WHERE workspace_id = ?")
        .bind(&id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO workspace_unlocks (session_token_hash, workspace_id, unlocked_at, expires_at) VALUES (?, ?, ?, ?)",
    )
    .bind(&ctx.token_hash)
    .bind(&id)
    .bind(now)
    .bind(unlocked_until)
    .execute(&mut *tx)
    .await?;

    let (title,): (String,) = sqlx::query_as("SELECT title FROM items WHERE id = ?")
        .bind(&id)
        .fetch_one(&mut *tx)
        .await?;

    tx.commit().await?;

    Ok(Json(WorkspaceLockStatus {
        workspace_id: id,
        title,
        is_owner: true,
        is_locked: true,
        is_unlocked: true,
        unlocked_until: Some(unlocked_until),
    }))
}

pub async fn remove_workspace_lock(
    State(pool): State<SqlitePool>,
    ctx: SessionContext,
    Path(id): Path<String>,
    Json(input): Json<RemoveWorkspaceLockInput>,
) -> Result<StatusCode, AppError> {
    let mut tx = pool.begin().await?;
    let access = resolve_access_tx(&mut tx, &id, &ctx.user.id).await?;
    if access.item_type != "workspace" {
        return Err(AppError::BadRequest(
            "only workspace items support workspace locks".into(),
        ));
    }
    if access.access_role != "owner" {
        return Err(AppError::Forbidden(
            "only the workspace owner can remove its lock".into(),
        ));
    }

    let existing_hash: Option<(String,)> =
        sqlx::query_as("SELECT password_hash FROM workspace_locks WHERE workspace_id = ?")
            .bind(&id)
            .fetch_optional(&mut *tx)
            .await?;

    let Some((lock_hash,)) = existing_hash else {
        tx.commit().await?;
        return Ok(StatusCode::NO_CONTENT);
    };

    if input.current_password.is_empty()
        || !verify_owner_or_workspace_password_tx(
            &mut tx,
            &ctx.user.id,
            &lock_hash,
            &input.current_password,
        )
        .await?
    {
        return Err(AppError::Unauthorized);
    }

    sqlx::query("DELETE FROM workspace_unlocks WHERE workspace_id = ?")
        .bind(&id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM workspace_locks WHERE workspace_id = ?")
        .bind(&id)
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn unlock_workspace(
    State(pool): State<SqlitePool>,
    ctx: SessionContext,
    Path(id): Path<String>,
    Json(input): Json<UnlockWorkspaceInput>,
) -> Result<Json<WorkspaceLockStatus>, AppError> {
    let mut tx = pool.begin().await?;
    let access = resolve_access_tx(&mut tx, &id, &ctx.user.id).await?;
    if access.item_type != "workspace" {
        return Err(AppError::BadRequest("target item is not a workspace".into()));
    }

    let lock_row: Option<(String,)> =
        sqlx::query_as("SELECT password_hash FROM workspace_locks WHERE workspace_id = ?")
            .bind(&id)
            .fetch_optional(&mut *tx)
            .await?;

    let (title,): (String,) = sqlx::query_as("SELECT title FROM items WHERE id = ?")
        .bind(&id)
        .fetch_one(&mut *tx)
        .await?;

    let Some((lock_hash,)) = lock_row else {
        tx.commit().await?;
        return Ok(Json(WorkspaceLockStatus {
            workspace_id: id,
            title,
            is_owner: access.access_role == "owner",
            is_locked: false,
            is_unlocked: true,
            unlocked_until: None,
        }));
    };

    let verified = if input.recovery {
        if access.access_role != "owner" {
            return Err(AppError::Forbidden(
                "only the workspace owner can unlock using account recovery".into(),
            ));
        }
        let owner_hash: (String,) =
            sqlx::query_as("SELECT password_hash FROM users WHERE id = ?")
                .bind(&ctx.user.id)
                .fetch_one(&mut *tx)
                .await?;
        verify_password_hash(&input.password, &owner_hash.0)
    } else {
        verify_password_hash(&input.password, &lock_hash)
    };

    if !verified {
        return Err(AppError::Unauthorized);
    }

    let now = Utc::now().timestamp_millis();
    let unlocked_until = (now + WORKSPACE_UNLOCK_TTL_MS).min(ctx.session_expires_at);

    sqlx::query(
        "INSERT INTO workspace_unlocks (session_token_hash, workspace_id, unlocked_at, expires_at) VALUES (?, ?, ?, ?) \
         ON CONFLICT(session_token_hash, workspace_id) DO UPDATE SET unlocked_at = excluded.unlocked_at, expires_at = excluded.expires_at",
    )
    .bind(&ctx.token_hash)
    .bind(&id)
    .bind(now)
    .bind(unlocked_until)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(Json(WorkspaceLockStatus {
        workspace_id: id,
        title,
        is_owner: access.access_role == "owner",
        is_locked: true,
        is_unlocked: true,
        unlocked_until: Some(unlocked_until),
    }))
}

pub async fn relock_workspace(
    State(pool): State<SqlitePool>,
    ctx: SessionContext,
    Path(id): Path<String>,
) -> Result<StatusCode, AppError> {
    sqlx::query("DELETE FROM workspace_unlocks WHERE session_token_hash = ? AND workspace_id = ?")
        .bind(&ctx.token_hash)
        .bind(&id)
        .execute(&pool)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn relock_all_workspaces(
    State(pool): State<SqlitePool>,
    ctx: SessionContext,
) -> Result<StatusCode, AppError> {
    sqlx::query("DELETE FROM workspace_unlocks WHERE session_token_hash = ?")
        .bind(&ctx.token_hash)
        .execute(&pool)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
