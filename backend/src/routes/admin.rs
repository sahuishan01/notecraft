use crate::error::AppError;
use crate::models::{AdminCreateUserInput, AdminUpdateUserInput, UserSummary, UserSummaryRow};
use crate::routes::auth::{hash_password, AdminUser, DEFAULT_QUOTA_BYTES};
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use chrono::Utc;
use sqlx::SqlitePool;
use uuid::Uuid;

fn validate_role(role: &str) -> Result<(), AppError> {
    if role == "admin" || role == "user" {
        Ok(())
    } else {
        Err(AppError::BadRequest("role must be 'admin' or 'user'".into()))
    }
}

pub async fn list_users(
    State(pool): State<SqlitePool>,
    _admin: AdminUser,
) -> Result<Json<Vec<UserSummary>>, AppError> {
    let rows: Vec<UserSummaryRow> = sqlx::query_as(
        "SELECT u.id, u.username, u.role, u.is_active, u.quota_bytes, u.used_bytes, (SELECT COUNT(*) FROM items i WHERE i.owner_id = u.id AND i.is_archived = 0) AS item_count, u.created_at FROM users u ORDER BY u.created_at ASC",
    )
    .fetch_all(&pool)
    .await?;

    Ok(Json(rows.into_iter().map(UserSummary::from).collect()))
}

pub async fn create_user(
    State(pool): State<SqlitePool>,
    _admin: AdminUser,
    Json(input): Json<AdminCreateUserInput>,
) -> Result<(StatusCode, Json<UserSummary>), AppError> {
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

    let role = input.role.unwrap_or_else(|| "user".to_string());
    validate_role(&role)?;
    let quota_bytes = input.quota_bytes.unwrap_or(DEFAULT_QUOTA_BYTES);
    if quota_bytes < 1024 {
        return Err(AppError::BadRequest(
            "quota_bytes must be at least 1024 bytes".into(),
        ));
    }

    let password_hash = hash_password(&input.password)?;
    let id = Uuid::new_v4().to_string();
    let now = Utc::now().timestamp_millis();

    sqlx::query(
        "INSERT INTO users (id, username, password_hash, role, is_active, quota_bytes, used_bytes, created_at) VALUES (?, ?, ?, ?, 1, ?, 0, ?)",
    )
    .bind(&id)
    .bind(&username)
    .bind(&password_hash)
    .bind(&role)
    .bind(quota_bytes)
    .bind(now)
    .execute(&pool)
    .await
    .map_err(|e| match e {
        sqlx::Error::Database(ref db_err) if db_err.is_unique_violation() => {
            AppError::BadRequest("username already exists".into())
        }
        other => AppError::Database(other),
    })?;

    Ok((
        StatusCode::CREATED,
        Json(UserSummary {
            id,
            username,
            role,
            is_active: true,
            quota_bytes,
            used_bytes: 0,
            item_count: 0,
            created_at: now,
        }),
    ))
}

pub async fn update_user(
    State(pool): State<SqlitePool>,
    AdminUser(admin): AdminUser,
    Path(id): Path<String>,
    Json(input): Json<AdminUpdateUserInput>,
) -> Result<Json<UserSummary>, AppError> {
    let mut tx = pool.begin().await?;

    let existing: Option<UserSummaryRow> = sqlx::query_as(
        "SELECT u.id, u.username, u.role, u.is_active, u.quota_bytes, u.used_bytes, (SELECT COUNT(*) FROM items i WHERE i.owner_id = u.id AND i.is_archived = 0) AS item_count, u.created_at FROM users u WHERE u.id = ?",
    )
    .bind(&id)
    .fetch_optional(&mut *tx)
    .await?;
    let existing = existing.ok_or(AppError::NotFound)?;

    let next_role = match input.role {
        Some(r) => {
            validate_role(&r)?;
            r
        }
        None => existing.role.clone(),
    };
    let next_active = match input.is_active {
        Some(a) => a,
        None => existing.is_active != 0,
    };
    let next_quota = match input.quota_bytes {
        Some(q) => {
            if q < 1024 {
                return Err(AppError::BadRequest(
                    "quota_bytes must be at least 1024 bytes".into(),
                ));
            }
            q
        }
        None => existing.quota_bytes,
    };

    if existing.role == "admin" && (next_role != "admin" || !next_active) {
        if admin.id == id && !next_active {
            return Err(AppError::BadRequest("cannot suspend your own account".into()));
        }
        let (other_admins,): (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM users WHERE role = 'admin' AND is_active = 1 AND id != ?",
        )
        .bind(&id)
        .fetch_one(&mut *tx)
        .await?;
        if other_admins == 0 {
            return Err(AppError::BadRequest(
                "cannot remove or suspend the last active admin".into(),
            ));
        }
    }

    sqlx::query("UPDATE users SET role = ?, is_active = ?, quota_bytes = ? WHERE id = ?")
        .bind(&next_role)
        .bind(if next_active { 1_i64 } else { 0_i64 })
        .bind(next_quota)
        .bind(&id)
        .execute(&mut *tx)
        .await?;

    if let Some(ref pw) = input.password {
        if pw.len() < 8 {
            return Err(AppError::BadRequest(
                "password must be at least 8 characters".into(),
            ));
        }
        let pw_hash = hash_password(pw)?;
        sqlx::query("UPDATE users SET password_hash = ? WHERE id = ?")
            .bind(&pw_hash)
            .bind(&id)
            .execute(&mut *tx)
            .await?;
    }

    if !next_active {
        sqlx::query("DELETE FROM sessions WHERE user_id = ?")
            .bind(&id)
            .execute(&mut *tx)
            .await?;
    }

    let updated: UserSummaryRow = sqlx::query_as(
        "SELECT u.id, u.username, u.role, u.is_active, u.quota_bytes, u.used_bytes, (SELECT COUNT(*) FROM items i WHERE i.owner_id = u.id AND i.is_archived = 0) AS item_count, u.created_at FROM users u WHERE u.id = ?",
    )
    .bind(&id)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(Json(UserSummary::from(updated)))
}

pub async fn delete_user(
    State(pool): State<SqlitePool>,
    att_dir: Option<axum::extract::Extension<crate::routes::attachments::AttachmentsDir>>,
    AdminUser(admin): AdminUser,
    Path(id): Path<String>,
) -> Result<StatusCode, AppError> {
    if admin.id == id {
        return Err(AppError::BadRequest("cannot delete your own account".into()));
    }

    let mut tx = pool.begin().await?;
    let target: Option<(String,)> = sqlx::query_as("SELECT role FROM users WHERE id = ?")
        .bind(&id)
        .fetch_optional(&mut *tx)
        .await?;
    let Some((role,)) = target else {
        return Err(AppError::NotFound);
    };

    if role == "admin" {
        let (other_admins,): (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM users WHERE role = 'admin' AND is_active = 1 AND id != ?",
        )
        .bind(&id)
        .fetch_one(&mut *tx)
        .await?;
        if other_admins == 0 {
            return Err(AppError::BadRequest("cannot delete the last active admin".into()));
        }
    }

    let attachment_paths = if let Some(axum::extract::Extension(ref dir)) = att_dir {
        crate::routes::attachments::collect_user_attachment_paths(&mut tx, &dir.0, &id).await?
    } else {
        Vec::new()
    };

    sqlx::query("DELETE FROM items_fts WHERE item_id IN (SELECT id FROM items WHERE owner_id = ?)")
        .bind(&id)
        .execute(&mut *tx)
        .await?;

    sqlx::query("DELETE FROM users WHERE id = ?")
        .bind(&id)
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;
    crate::routes::attachments::remove_files_best_effort(attachment_paths).await;
    Ok(StatusCode::NO_CONTENT)
}
