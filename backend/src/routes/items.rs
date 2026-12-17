use crate::error::AppError;
use crate::models::{
    CreateItemInput, CreatedPublicShare, Item, ItemRow, ListItemsQuery, PublicShareStatus,
    PublicSharedItemResponse, PublicSharedRecord, SetLinksInput, ShareEntry, UpdateItemInput,
    UpsertShareInput,
};
use crate::quota::{calc_item_bytes, enforce_and_apply_quota, recalculate_user_usage};
use crate::routes::auth::{generate_random_token, hash_share_token, SessionContext};
use crate::routes::workspaces::{
    ensure_item_unlocked_tx, ensure_public_item_unlocked_tx, item_blocked_by_locked_workspaces,
    locked_workspace_ids_for_session,
};
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use chrono::Utc;
use serde_json::json;
use sqlx::{QueryBuilder, Sqlite, SqlitePool, Transaction};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

fn build_fts_query(raw: &str) -> Option<String> {
    let tokens: Vec<String> = raw
        .split_whitespace()
        .map(|t| t.replace('"', "").trim().to_string())
        .filter(|t| !t.is_empty())
        .map(|t| format!("\"{t}\"*"))
        .collect();

    if tokens.is_empty() {
        None
    } else {
        Some(tokens.join(" "))
    }
}

pub(crate) struct ItemAccess {
    pub(crate) owner_id: Option<String>,
    pub(crate) item_type: String,
    pub(crate) access_role: String,
}

pub(crate) async fn resolve_access_tx(
    tx: &mut Transaction<'_, Sqlite>,
    item_id: &str,
    user_id: &str,
) -> Result<ItemAccess, AppError> {
    let row: Option<(Option<String>, String, Option<String>)> =
        sqlx::query_as("SELECT owner_id, type, parent_id FROM items WHERE id = ?")
            .bind(item_id)
            .fetch_optional(&mut **tx)
            .await?;

    let Some((owner_id, item_type, parent_id)) = row else {
        return Err(AppError::NotFound);
    };

    if owner_id.as_deref() == Some(user_id) {
        return Ok(ItemAccess {
            owner_id,
            item_type,
            access_role: "owner".to_string(),
        });
    }

    let direct: Option<(String,)> = sqlx::query_as(
        "SELECT permission FROM item_shares WHERE item_id = ? AND shared_with_user_id = ?",
    )
    .bind(item_id)
    .bind(user_id)
    .fetch_optional(&mut **tx)
    .await?;

    if let Some((perm,)) = direct {
        return Ok(ItemAccess {
            owner_id,
            item_type,
            access_role: perm,
        });
    }

    if item_type == "record" {
        if let Some(ref pid) = parent_id {
            let inherited: Option<(String,)> = sqlx::query_as(
                "SELECT permission FROM item_shares WHERE item_id = ? AND shared_with_user_id = ?",
            )
            .bind(pid)
            .bind(user_id)
            .fetch_optional(&mut **tx)
            .await?;

            if let Some((perm,)) = inherited {
                return Ok(ItemAccess {
                    owner_id,
                    item_type,
                    access_role: perm,
                });
            }
        }
    }

    Err(AppError::Forbidden("you do not have access to this item".into()))
}

const ITEM_SELECT_COLUMNS: &str = "i.id, i.type, i.title, i.parent_id, i.owner_id, u.username AS owner_username, CASE WHEN i.owner_id = ? THEN 'owner' WHEN sh.permission IS NOT NULL THEN sh.permission WHEN psh.permission IS NOT NULL THEN psh.permission ELSE 'view' END AS access_role, i.properties_json, i.content_json, i.search_text, i.sort_order, i.is_archived, i.created_at, i.updated_at";

async fn fetch_item_tx(
    tx: &mut Transaction<'_, Sqlite>,
    item_id: &str,
    user_id: &str,
) -> Result<ItemRow, AppError> {
    sqlx::query_as(
        "SELECT i.id, i.type, i.title, i.parent_id, i.owner_id, u.username AS owner_username, CASE WHEN i.owner_id = ? THEN 'owner' WHEN sh.permission IS NOT NULL THEN sh.permission WHEN psh.permission IS NOT NULL THEN psh.permission ELSE 'view' END AS access_role, i.properties_json, i.content_json, i.search_text, i.sort_order, i.is_archived, i.created_at, i.updated_at FROM items i LEFT JOIN users u ON u.id = i.owner_id LEFT JOIN item_shares sh ON sh.item_id = i.id AND sh.shared_with_user_id = ? LEFT JOIN item_shares psh ON i.type = 'record' AND psh.item_id = i.parent_id AND psh.shared_with_user_id = ? WHERE i.id = ?",
    )
    .bind(user_id)
    .bind(user_id)
    .bind(user_id)
    .bind(item_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(AppError::from)
}

pub async fn list_items(
    State(pool): State<SqlitePool>,
    ctx: SessionContext,
    Query(query): Query<ListItemsQuery>,
) -> Result<Json<Vec<Item>>, AppError> {
    let user = &ctx.user;
    let fts_term = query.q.as_deref().and_then(build_fts_query);

    let mut qb: QueryBuilder<Sqlite> = QueryBuilder::new("SELECT ");
    qb.push(
        "i.id, i.type, i.title, i.parent_id, i.owner_id, u.username AS owner_username, CASE WHEN i.owner_id = ",
    );
    qb.push_bind(user.id.clone());
    qb.push(
        " THEN 'owner' WHEN sh.permission IS NOT NULL THEN sh.permission WHEN psh.permission IS NOT NULL THEN psh.permission ELSE 'view' END AS access_role, i.properties_json, i.content_json, i.search_text, i.sort_order, i.is_archived, i.created_at, i.updated_at FROM items i LEFT JOIN users u ON u.id = i.owner_id LEFT JOIN item_shares sh ON sh.item_id = i.id AND sh.shared_with_user_id = ",
    );
    qb.push_bind(user.id.clone());
    qb.push(
        " LEFT JOIN item_shares psh ON i.type = 'record' AND psh.item_id = i.parent_id AND psh.shared_with_user_id = ",
    );
    qb.push_bind(user.id.clone());

    if fts_term.is_some() {
        qb.push(" INNER JOIN items_fts f ON f.item_id = i.id");
    }

    qb.push(" WHERE i.is_archived = 0 AND (i.owner_id = ");
    qb.push_bind(user.id.clone());
    qb.push(" OR sh.permission IS NOT NULL OR psh.permission IS NOT NULL)");

    if let Some(ref fts) = fts_term {
        qb.push(" AND items_fts MATCH ");
        qb.push_bind(fts.clone());
    }
    if let Some(ref item_type) = query.item_type {
        qb.push(" AND i.type = ");
        qb.push_bind(item_type.clone());
    }
    if let Some(ref parent_id) = query.parent_id {
        if parent_id == "null" {
            qb.push(" AND i.parent_id IS NULL");
        } else {
            qb.push(" AND i.parent_id = ");
            qb.push_bind(parent_id.clone());
        }
    }

    if fts_term.is_some() {
        qb.push(" ORDER BY f.rank, i.updated_at DESC");
    } else {
        qb.push(" ORDER BY i.sort_order ASC, i.updated_at DESC");
    }

    let _ = ITEM_SELECT_COLUMNS;
    let rows: Vec<ItemRow> = qb.build_query_as().fetch_all(&pool).await?;
    let raw_items: Vec<Item> = rows.into_iter().map(Item::try_from).collect::<Result<_, _>>()?;

    let locked_ws = locked_workspace_ids_for_session(&pool, &ctx.token_hash).await?;
    if locked_ws.is_empty() {
        return Ok(Json(raw_items));
    }

    let mut parent_cache: HashMap<String, (String, Option<String>)> = raw_items
        .iter()
        .map(|it| (it.id.clone(), (it.item_type.clone(), it.parent_id.clone())))
        .collect();

    let mut visible = Vec::with_capacity(raw_items.len());
    for mut item in raw_items {
        if item.item_type == "workspace" {
            if locked_ws.contains(&item.id) {
                item.properties = json!({});
                item.content = json!({});
                item.search_text.clear();
            }
            visible.push(item);
            continue;
        }
        if !item_blocked_by_locked_workspaces(
            &pool,
            item.parent_id.as_deref(),
            &mut parent_cache,
            &locked_ws,
        )
        .await?
        {
            visible.push(item);
        }
    }

    Ok(Json(visible))
}

pub async fn create_item(
    State(pool): State<SqlitePool>,
    ctx: SessionContext,
    Json(input): Json<CreateItemInput>,
) -> Result<(StatusCode, Json<Item>), AppError> {
    let user = &ctx.user;
    if input.item_type.trim().is_empty() {
        return Err(AppError::BadRequest("type cannot be empty".into()));
    }

    let id = Uuid::new_v4().to_string();
    let now = Utc::now().timestamp_millis();
    let title = input.title.unwrap_or_else(|| "Untitled".to_string());
    let properties_json = serde_json::to_string(&input.properties.unwrap_or_else(|| json!({})))?;
    let content_json = serde_json::to_string(&input.content.unwrap_or_else(|| json!({})))?;
    let search_text = input.search_text.unwrap_or_default();

    let mut tx = pool.begin().await?;

    let owner_id = if let Some(ref pid) = input.parent_id {
        let parent_access = resolve_access_tx(&mut tx, pid, &user.id).await?;
        if parent_access.access_role != "owner" && parent_access.access_role != "edit" {
            return Err(AppError::Forbidden(
                "edit permission required on parent item".into(),
            ));
        }
        ensure_item_unlocked_tx(&mut tx, pid, &ctx.token_hash).await?;
        parent_access.owner_id.unwrap_or_else(|| user.id.clone())
    } else {
        user.id.clone()
    };

    let item_bytes = calc_item_bytes(&title, &properties_json, &content_json, &search_text);
    enforce_and_apply_quota(&mut tx, &owner_id, item_bytes).await?;

    sqlx::query(
        "INSERT INTO items (id, type, title, parent_id, owner_id, properties_json, content_json, search_text, sort_order, is_archived, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, 0, 0, ?, ?)",
    )
    .bind(&id)
    .bind(&input.item_type)
    .bind(&title)
    .bind(&input.parent_id)
    .bind(&owner_id)
    .bind(&properties_json)
    .bind(&content_json)
    .bind(&search_text)
    .bind(now)
    .bind(now)
    .execute(&mut *tx)
    .await?;

    sqlx::query("INSERT INTO items_fts (item_id, title, search_text) VALUES (?, ?, ?)")
        .bind(&id)
        .bind(&title)
        .bind(&search_text)
        .execute(&mut *tx)
        .await?;

    let row = fetch_item_tx(&mut tx, &id, &user.id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(Item::try_from(row)?)))
}

pub async fn get_item(
    State(pool): State<SqlitePool>,
    ctx: SessionContext,
    Path(id): Path<String>,
) -> Result<Json<Item>, AppError> {
    let mut tx = pool.begin().await?;
    resolve_access_tx(&mut tx, &id, &ctx.user.id).await?;
    ensure_item_unlocked_tx(&mut tx, &id, &ctx.token_hash).await?;
    let row = fetch_item_tx(&mut tx, &id, &ctx.user.id).await?;
    tx.commit().await?;
    Ok(Json(Item::try_from(row)?))
}

pub async fn update_item(
    State(pool): State<SqlitePool>,
    ctx: SessionContext,
    Path(id): Path<String>,
    Json(input): Json<UpdateItemInput>,
) -> Result<Json<Item>, AppError> {
    let user = &ctx.user;
    let mut tx = pool.begin().await?;
    let access = resolve_access_tx(&mut tx, &id, &user.id).await?;
    if access.access_role != "owner" && access.access_role != "edit" {
        return Err(AppError::Forbidden("read-only shared item".into()));
    }
    ensure_item_unlocked_tx(&mut tx, &id, &ctx.token_hash).await?;

    let existing: (String, Option<String>, String, String, String, i64, i64) = sqlx::query_as(
        "SELECT title, parent_id, properties_json, content_json, search_text, sort_order, is_archived FROM items WHERE id = ?",
    )
    .bind(&id)
    .fetch_one(&mut *tx)
    .await?;

    let (
        old_title,
        old_parent_id,
        old_props_json,
        old_content_json,
        old_search_text,
        old_sort_order,
        old_is_archived,
    ) = existing;

    let old_bytes = calc_item_bytes(
        &old_title,
        &old_props_json,
        &old_content_json,
        &old_search_text,
    );

    let title = input.title.unwrap_or(old_title);
    let parent_id = match input.parent_id {
        Some(Some(ref pid)) => {
            if pid == &id {
                return Err(AppError::BadRequest("cannot move item into itself".into()));
            }
            let target_access = resolve_access_tx(&mut tx, pid, &user.id).await?;
            if target_access.access_role != "owner" && target_access.access_role != "edit" {
                return Err(AppError::Forbidden(
                    "edit permission required on target parent".into(),
                ));
            }
            ensure_item_unlocked_tx(&mut tx, pid, &ctx.token_hash).await?;
            // Walk ancestors to block moving a folder inside its own descendant
            let mut cursor: Option<String> = Some(pid.clone());
            let mut visited = HashSet::new();
            while let Some(curr) = cursor {
                if curr == id {
                    return Err(AppError::BadRequest(
                        "cannot move item into its own descendant".into(),
                    ));
                }
                if !visited.insert(curr.clone()) {
                    break;
                }
                let parent_row: Option<(Option<String>,)> =
                    sqlx::query_as("SELECT parent_id FROM items WHERE id = ?")
                        .bind(&curr)
                        .fetch_optional(&mut *tx)
                        .await?;
                cursor = parent_row.and_then(|(p,)| p);
            }
            Some(pid.clone())
        }
        Some(None) => None,
        None => old_parent_id,
    };
    let properties_json = match input.properties {
        Some(v) => serde_json::to_string(&v)?,
        None => old_props_json,
    };
    let content_json = match input.content {
        Some(v) => serde_json::to_string(&v)?,
        None => old_content_json,
    };
    let search_text = input.search_text.unwrap_or(old_search_text);
    let sort_order = input.sort_order.unwrap_or(old_sort_order);
    let is_archived = match input.is_archived {
        Some(true) => 1,
        Some(false) => 0,
        None => old_is_archived,
    };

    let new_bytes = calc_item_bytes(&title, &properties_json, &content_json, &search_text);
    if let Some(ref owner_id) = access.owner_id {
        enforce_and_apply_quota(&mut tx, owner_id, new_bytes - old_bytes).await?;
    }

    let now = Utc::now().timestamp_millis();
    sqlx::query(
        "UPDATE items SET title = ?, parent_id = ?, properties_json = ?, content_json = ?, search_text = ?, sort_order = ?, is_archived = ?, updated_at = ? WHERE id = ?",
    )
    .bind(&title)
    .bind(&parent_id)
    .bind(&properties_json)
    .bind(&content_json)
    .bind(&search_text)
    .bind(sort_order)
    .bind(is_archived)
    .bind(now)
    .bind(&id)
    .execute(&mut *tx)
    .await?;

    sqlx::query("DELETE FROM items_fts WHERE item_id = ?")
        .bind(&id)
        .execute(&mut *tx)
        .await?;

    if is_archived == 0 {
        sqlx::query("INSERT INTO items_fts (item_id, title, search_text) VALUES (?, ?, ?)")
            .bind(&id)
            .bind(&title)
            .bind(&search_text)
            .execute(&mut *tx)
            .await?;
    }

    let updated = fetch_item_tx(&mut tx, &id, &user.id).await?;
    tx.commit().await?;
    Ok(Json(Item::try_from(updated)?))
}

pub async fn delete_item(
    State(pool): State<SqlitePool>,
    att_dir: Option<axum::extract::Extension<crate::routes::attachments::AttachmentsDir>>,
    ctx: SessionContext,
    Path(id): Path<String>,
) -> Result<StatusCode, AppError> {
    let user = &ctx.user;
    let mut tx = pool.begin().await?;
    let access = resolve_access_tx(&mut tx, &id, &user.id).await?;
    let can_delete = access.access_role == "owner"
        || (access.item_type == "record" && access.access_role == "edit");
    if !can_delete {
        return Err(AppError::Forbidden(
            "only the owner can delete this item".into(),
        ));
    }
    ensure_item_unlocked_tx(&mut tx, &id, &ctx.token_hash).await?;

    let item_parent_row: Option<(Option<String>,)> =
        sqlx::query_as("SELECT parent_id FROM items WHERE id = ?")
            .bind(&id)
            .fetch_optional(&mut *tx)
            .await?;
    let promoted_parent_id = item_parent_row.and_then(|(p,)| p);

    let attachment_paths = if let Some(axum::extract::Extension(ref dir)) = att_dir {
        crate::routes::attachments::collect_item_attachment_paths(&mut tx, &dir.0, &id).await?
    } else {
        Vec::new()
    };

    // Preserve child folders/notes/boards by moving them up one level; only delete child 'record' rows.
    sqlx::query("UPDATE items SET parent_id = ? WHERE parent_id = ? AND type != 'record'")
        .bind(&promoted_parent_id)
        .bind(&id)
        .execute(&mut *tx)
        .await?;

    sqlx::query(
        "DELETE FROM items_fts WHERE item_id = ? OR item_id IN (SELECT id FROM items WHERE parent_id = ? AND type = 'record')",
    )
    .bind(&id)
    .bind(&id)
    .execute(&mut *tx)
    .await?;

    sqlx::query("DELETE FROM items WHERE parent_id = ? AND type = 'record'")
        .bind(&id)
        .execute(&mut *tx)
        .await?;

    sqlx::query("DELETE FROM items WHERE id = ?")
        .bind(&id)
        .execute(&mut *tx)
        .await?;

    if let Some(ref owner_id) = access.owner_id {
        recalculate_user_usage(&mut tx, owner_id).await?;
    }

    tx.commit().await?;
    crate::routes::attachments::remove_files_best_effort(attachment_paths).await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn set_links(
    State(pool): State<SqlitePool>,
    ctx: SessionContext,
    Path(id): Path<String>,
    Json(input): Json<SetLinksInput>,
) -> Result<StatusCode, AppError> {
    let user = &ctx.user;
    let relation = input.relation.unwrap_or_else(|| "mentions".to_string());
    let mut tx = pool.begin().await?;
    let access = resolve_access_tx(&mut tx, &id, &user.id).await?;
    if access.access_role != "owner" && access.access_role != "edit" {
        return Err(AppError::Forbidden("read-only shared item".into()));
    }
    ensure_item_unlocked_tx(&mut tx, &id, &ctx.token_hash).await?;

    sqlx::query("DELETE FROM item_links WHERE source_id = ? AND relation = ?")
        .bind(&id)
        .bind(&relation)
        .execute(&mut *tx)
        .await?;

    let unique_targets: HashSet<String> = input
        .target_ids
        .into_iter()
        .filter(|t| t != &id && !t.trim().is_empty())
        .collect();

    for target_id in unique_targets {
        if resolve_access_tx(&mut tx, &target_id, &user.id).await.is_ok()
            && ensure_item_unlocked_tx(&mut tx, &target_id, &ctx.token_hash)
                .await
                .is_ok()
        {
            sqlx::query(
                "INSERT OR IGNORE INTO item_links (source_id, target_id, relation) VALUES (?, ?, ?)",
            )
            .bind(&id)
            .bind(&target_id)
            .bind(&relation)
            .execute(&mut *tx)
            .await?;
        }
    }

    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn get_backlinks(
    State(pool): State<SqlitePool>,
    ctx: SessionContext,
    Path(id): Path<String>,
) -> Result<Json<Vec<Item>>, AppError> {
    let user = &ctx.user;
    let mut tx = pool.begin().await?;
    resolve_access_tx(&mut tx, &id, &user.id).await?;
    ensure_item_unlocked_tx(&mut tx, &id, &ctx.token_hash).await?;
    tx.commit().await?;

    let rows: Vec<ItemRow> = sqlx::query_as(
        "SELECT DISTINCT i.id, i.type, i.title, i.parent_id, i.owner_id, u.username AS owner_username, CASE WHEN i.owner_id = ? THEN 'owner' WHEN sh.permission IS NOT NULL THEN sh.permission WHEN psh.permission IS NOT NULL THEN psh.permission ELSE 'view' END AS access_role, i.properties_json, i.content_json, i.search_text, i.sort_order, i.is_archived, i.created_at, i.updated_at FROM items i INNER JOIN item_links l ON l.source_id = i.id LEFT JOIN users u ON u.id = i.owner_id LEFT JOIN item_shares sh ON sh.item_id = i.id AND sh.shared_with_user_id = ? LEFT JOIN item_shares psh ON i.type = 'record' AND psh.item_id = i.parent_id AND psh.shared_with_user_id = ? WHERE l.target_id = ? AND i.is_archived = 0 AND (i.owner_id = ? OR sh.permission IS NOT NULL OR psh.permission IS NOT NULL) ORDER BY i.updated_at DESC",
    )
    .bind(&user.id)
    .bind(&user.id)
    .bind(&user.id)
    .bind(&id)
    .bind(&user.id)
    .fetch_all(&pool)
    .await?;

    let raw_items: Vec<Item> = rows.into_iter().map(Item::try_from).collect::<Result<_, _>>()?;
    let locked_ws = locked_workspace_ids_for_session(&pool, &ctx.token_hash).await?;
    if locked_ws.is_empty() {
        return Ok(Json(raw_items));
    }

    let mut parent_cache = HashMap::new();
    let mut visible = Vec::with_capacity(raw_items.len());
    for item in raw_items {
        if item.item_type == "workspace" && locked_ws.contains(&item.id) {
            continue;
        }
        if !item_blocked_by_locked_workspaces(
            &pool,
            item.parent_id.as_deref(),
            &mut parent_cache,
            &locked_ws,
        )
        .await?
        {
            visible.push(item);
        }
    }
    Ok(Json(visible))
}

pub async fn list_shares(
    State(pool): State<SqlitePool>,
    ctx: SessionContext,
    Path(id): Path<String>,
) -> Result<Json<Vec<ShareEntry>>, AppError> {
    let mut tx = pool.begin().await?;
    let access = resolve_access_tx(&mut tx, &id, &ctx.user.id).await?;
    if access.access_role != "owner" {
        return Err(AppError::Forbidden(
            "only the owner can manage sharing".into(),
        ));
    }
    ensure_item_unlocked_tx(&mut tx, &id, &ctx.token_hash).await?;
    tx.commit().await?;

    let rows: Vec<ShareEntry> = sqlx::query_as(
        "SELECT s.shared_with_user_id AS user_id, u.username, s.permission, s.created_at FROM item_shares s INNER JOIN users u ON u.id = s.shared_with_user_id WHERE s.item_id = ? ORDER BY u.username ASC",
    )
    .bind(&id)
    .fetch_all(&pool)
    .await?;

    Ok(Json(rows))
}

pub async fn upsert_share(
    State(pool): State<SqlitePool>,
    ctx: SessionContext,
    Path(id): Path<String>,
    Json(input): Json<UpsertShareInput>,
) -> Result<StatusCode, AppError> {
    let user = &ctx.user;
    if input.permission != "view" && input.permission != "edit" {
        return Err(AppError::BadRequest(
            "permission must be 'view' or 'edit'".into(),
        ));
    }
    if input.user_id == user.id {
        return Err(AppError::BadRequest("cannot share item with yourself".into()));
    }

    let mut tx = pool.begin().await?;
    let access = resolve_access_tx(&mut tx, &id, &user.id).await?;
    if access.access_role != "owner" {
        return Err(AppError::Forbidden(
            "only the owner can share this item".into(),
        ));
    }
    ensure_item_unlocked_tx(&mut tx, &id, &ctx.token_hash).await?;

    let target_exists: Option<(String,)> =
        sqlx::query_as("SELECT id FROM users WHERE id = ? AND is_active = 1")
            .bind(&input.user_id)
            .fetch_optional(&mut *tx)
            .await?;
    if target_exists.is_none() {
        return Err(AppError::NotFound);
    }

    let now = Utc::now().timestamp_millis();
    sqlx::query(
        "INSERT INTO item_shares (item_id, shared_with_user_id, permission, created_by, created_at) VALUES (?, ?, ?, ?, ?) ON CONFLICT(item_id, shared_with_user_id) DO UPDATE SET permission = excluded.permission",
    )
    .bind(&id)
    .bind(&input.user_id)
    .bind(&input.permission)
    .bind(&user.id)
    .bind(now)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn delete_share(
    State(pool): State<SqlitePool>,
    ctx: SessionContext,
    Path((id, target_user_id)): Path<(String, String)>,
) -> Result<StatusCode, AppError> {
    let mut tx = pool.begin().await?;
    let access = resolve_access_tx(&mut tx, &id, &ctx.user.id).await?;
    if access.access_role != "owner" {
        return Err(AppError::Forbidden(
            "only the owner can revoke sharing".into(),
        ));
    }
    ensure_item_unlocked_tx(&mut tx, &id, &ctx.token_hash).await?;

    sqlx::query("DELETE FROM item_shares WHERE item_id = ? AND shared_with_user_id = ?")
        .bind(&id)
        .bind(&target_user_id)
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn get_public_share_status(
    State(pool): State<SqlitePool>,
    ctx: SessionContext,
    Path(id): Path<String>,
) -> Result<Json<PublicShareStatus>, AppError> {
    let mut tx = pool.begin().await?;
    let access = resolve_access_tx(&mut tx, &id, &ctx.user.id).await?;
    if access.access_role != "owner" {
        return Err(AppError::Forbidden(
            "only the owner can manage public links".into(),
        ));
    }
    ensure_item_unlocked_tx(&mut tx, &id, &ctx.token_hash).await?;
    tx.commit().await?;

    let row: Option<(i64,)> =
        sqlx::query_as("SELECT created_at FROM public_shares WHERE item_id = ?")
            .bind(&id)
            .fetch_optional(&pool)
            .await?;

    Ok(Json(PublicShareStatus {
        active: row.is_some(),
        created_at: row.map(|(ts,)| ts),
    }))
}

pub async fn create_or_rotate_public_share(
    State(pool): State<SqlitePool>,
    ctx: SessionContext,
    Path(id): Path<String>,
) -> Result<Json<CreatedPublicShare>, AppError> {
    let user = &ctx.user;
    let mut tx = pool.begin().await?;
    let access = resolve_access_tx(&mut tx, &id, &user.id).await?;
    if access.access_role != "owner" {
        return Err(AppError::Forbidden(
            "only the owner can create a public share link".into(),
        ));
    }
    ensure_item_unlocked_tx(&mut tx, &id, &ctx.token_hash).await?;

    let raw_token = generate_random_token();
    let token_hash = hash_share_token(&raw_token);
    let now = Utc::now().timestamp_millis();

    sqlx::query(
        "INSERT INTO public_shares (token_hash, item_id, created_by, created_at) VALUES (?, ?, ?, ?) ON CONFLICT(item_id) DO UPDATE SET token_hash = excluded.token_hash, created_at = excluded.created_at",
    )
    .bind(&token_hash)
    .bind(&id)
    .bind(&user.id)
    .bind(now)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(Json(CreatedPublicShare {
        path: format!("/share/{raw_token}"),
        token: raw_token,
        created_at: now,
    }))
}

pub async fn delete_public_share(
    State(pool): State<SqlitePool>,
    ctx: SessionContext,
    Path(id): Path<String>,
) -> Result<StatusCode, AppError> {
    let mut tx = pool.begin().await?;
    let access = resolve_access_tx(&mut tx, &id, &ctx.user.id).await?;
    if access.access_role != "owner" {
        return Err(AppError::Forbidden(
            "only the owner can revoke a public share link".into(),
        ));
    }
    ensure_item_unlocked_tx(&mut tx, &id, &ctx.token_hash).await?;

    sqlx::query("DELETE FROM public_shares WHERE item_id = ?")
        .bind(&id)
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Strictly isolated anonymous read-only endpoint:
/// - Resolves SHA-256 token hash to a single item_id
/// - Never leaks owner_id, usernames, backlinks, or unrelated items
/// - Blocks items inside any locked workspace
/// - If item is a 'database', returns ONLY its non-archived child 'record' rows
pub async fn get_public_shared_item(
    State(pool): State<SqlitePool>,
    Path(raw_token): Path<String>,
) -> Result<Json<PublicSharedItemResponse>, AppError> {
    if raw_token.len() < 32 || !raw_token.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(AppError::NotFound);
    }

    let token_hash = hash_share_token(&raw_token);
    let mut tx = pool.begin().await?;
    let row: Option<(String, String, String, String, String, i64, i64)> = sqlx::query_as(
        "SELECT i.id, i.type, i.title, i.properties_json, i.content_json, i.created_at, i.updated_at FROM public_shares ps INNER JOIN items i ON i.id = ps.item_id WHERE ps.token_hash = ? AND i.is_archived = 0",
    )
    .bind(&token_hash)
    .fetch_optional(&mut *tx)
    .await?;

    let Some((id, item_type, title, props_json, content_json, created_at, updated_at)) = row else {
        return Err(AppError::NotFound);
    };

    ensure_public_item_unlocked_tx(&mut tx, &id).await?;
    tx.commit().await?;

    let records = if item_type == "database" {
        let child_rows: Vec<(String, String, String, String, String, i64, i64)> = sqlx::query_as(
            "SELECT id, type, title, properties_json, content_json, created_at, updated_at FROM items WHERE parent_id = ? AND type = 'record' AND is_archived = 0 ORDER BY sort_order ASC, updated_at DESC",
        )
        .bind(&id)
        .fetch_all(&pool)
        .await?;

        let mut parsed = Vec::with_capacity(child_rows.len());
        for (rid, rtype, rtitle, rprops, rcontent, rcreated, rupdated) in child_rows {
            parsed.push(PublicSharedRecord {
                id: rid,
                item_type: rtype,
                title: rtitle,
                properties: serde_json::from_str(&rprops)?,
                content: serde_json::from_str(&rcontent)?,
                created_at: rcreated,
                updated_at: rupdated,
            });
        }
        parsed
    } else {
        Vec::new()
    };

    Ok(Json(PublicSharedItemResponse {
        id,
        item_type,
        title,
        properties: serde_json::from_str(&props_json)?,
        content: serde_json::from_str(&content_json)?,
        created_at,
        updated_at,
        records,
    }))
}
