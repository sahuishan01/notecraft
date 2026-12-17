use crate::error::AppError;
use crate::models::{AttachmentMeta, AttachmentRow};
use crate::quota::{enforce_and_apply_quota, recalculate_user_usage};
use crate::routes::auth::{hash_share_token, SessionContext};
use crate::routes::items::resolve_access_tx;
use crate::routes::workspaces::{ensure_item_unlocked_tx, ensure_public_item_unlocked_tx};
use axum::body::Bytes;
use axum::extract::{Extension, Path, State};
use axum::http::header::{
    ACCEPT_RANGES, CACHE_CONTROL, CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_RANGE,
    CONTENT_SECURITY_POLICY, CONTENT_TYPE, RANGE,
};
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::Utc;
use sqlx::{Sqlite, SqlitePool, Transaction};
use std::path::{Path as FsPath, PathBuf};
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use uuid::Uuid;

pub const MAX_ATTACHMENT_BYTES: usize = 25 * 1024 * 1024;
const X_CONTENT_TYPE_OPTIONS: HeaderName = HeaderName::from_static("x-content-type-options");

#[derive(Clone, Debug)]
pub struct AttachmentsDir(pub PathBuf);

pub fn default_attachments_dir() -> PathBuf {
    std::env::var("ATTACHMENTS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("./data/attachments"))
}

fn percent_decode_utf8(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (
                (bytes[i + 1] as char).to_digit(16),
                (bytes[i + 2] as char).to_digit(16),
            ) {
                out.push(((h << 4) | l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn sanitize_filename(raw: &str) -> String {
    let decoded = percent_decode_utf8(raw);
    let cleaned: String = decoded
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '/' | '\\' | '"' | ';' | '\0') {
                '_'
            } else {
                c
            }
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.');
    let truncated: String = trimmed.chars().take(160).collect();
    if truncated.is_empty() {
        "attachment.bin".to_string()
    } else {
        truncated
    }
}

fn sanitize_mime_type(raw: Option<&str>) -> String {
    let candidate = raw
        .unwrap_or("application/octet-stream")
        .split(';')
        .next()
        .unwrap_or("application/octet-stream")
        .trim()
        .to_ascii_lowercase();
    if candidate.contains('/')
        && candidate.len() <= 120
        && candidate
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'-' | b'+' | b'.'))
    {
        candidate
    } else {
        "application/octet-stream".to_string()
    }
}

fn is_safe_inline_mime(mime: &str) -> bool {
    matches!(
        mime,
        "image/png"
            | "image/jpeg"
            | "image/jpg"
            | "image/gif"
            | "image/webp"
            | "image/avif"
            | "application/pdf"
            | "audio/webm"
            | "audio/ogg"
            | "audio/mpeg"
            | "audio/mp3"
            | "audio/mp4"
            | "audio/x-m4a"
            | "audio/aac"
            | "audio/wav"
            | "audio/x-wav"
            | "audio/flac"
            | "video/mp4"
            | "video/webm"
            | "video/ogg"
    )
}

fn safe_storage_path(base_dir: &FsPath, storage_rel: &str) -> Result<PathBuf, AppError> {
    let rel = FsPath::new(storage_rel);
    if rel.is_absolute()
        || rel
            .components()
            .any(|c| !matches!(c, std::path::Component::Normal(_)))
    {
        return Err(AppError::BadRequest("invalid storage path".into()));
    }
    Ok(base_dir.join(rel))
}

fn parse_byte_range(header_val: &str, total_len: u64) -> Result<Option<(u64, u64)>, ()> {
    let trimmed = header_val.trim();
    if !trimmed.starts_with("bytes=") {
        return Err(());
    }
    let spec = &trimmed[6..];
    if spec.contains(',') || spec.is_empty() {
        return Err(());
    }
    let Some((start_s, end_s)) = spec.split_once('-') else {
        return Err(());
    };
    if total_len == 0 {
        return Err(());
    }

    if start_s.is_empty() {
        let suffix: u64 = end_s.parse().map_err(|_| ())?;
        if suffix == 0 {
            return Err(());
        }
        let start = total_len.saturating_sub(suffix);
        return Ok(Some((start, total_len - 1)));
    }

    let start: u64 = start_s.parse().map_err(|_| ())?;
    if start >= total_len {
        return Err(());
    }
    let end = if end_s.is_empty() {
        total_len - 1
    } else {
        let parsed_end: u64 = end_s.parse().map_err(|_| ())?;
        if parsed_end < start {
            return Err(());
        }
        parsed_end.min(total_len - 1)
    };
    Ok(Some((start, end)))
}

async fn serve_attachment_file(
    row: &AttachmentRow,
    base_dir: &FsPath,
    headers: &HeaderMap,
    is_public: bool,
) -> Result<Response, AppError> {
    let file_path = safe_storage_path(base_dir, &row.storage_path)?;
    let mut file = tokio::fs::File::open(&file_path)
        .await
        .map_err(|_| AppError::NotFound)?;
    let meta = file.metadata().await.map_err(|_| AppError::NotFound)?;
    let total_len = meta.len();

    let safe_name = sanitize_filename(&row.filename);
    let safe_inline = is_safe_inline_mime(&row.mime_type);
    let disposition = if safe_inline {
        format!("inline; filename=\"{safe_name}\"")
    } else {
        format!("attachment; filename=\"{safe_name}\"")
    };

    let range_hdr = headers.get(RANGE).and_then(|v| v.to_str().ok());
    let (status, start, end, body_bytes) = if let Some(raw_range) = range_hdr {
        match parse_byte_range(raw_range, total_len) {
            Ok(Some((s, e))) => {
                let len = (e - s + 1) as usize;
                file.seek(std::io::SeekFrom::Start(s))
                    .await
                    .map_err(|_| AppError::NotFound)?;
                let mut buf = vec![0u8; len];
                file.read_exact(&mut buf)
                    .await
                    .map_err(|_| AppError::NotFound)?;
                (StatusCode::PARTIAL_CONTENT, s, e, buf)
            }
            _ => {
                let mut resp = (StatusCode::RANGE_NOT_SATISFIABLE, Vec::new()).into_response();
                resp.headers_mut().insert(
                    CONTENT_RANGE,
                    HeaderValue::from_str(&format!("bytes */{total_len}"))
                        .unwrap_or_else(|_| HeaderValue::from_static("bytes */0")),
                );
                return Ok(resp);
            }
        }
    } else {
        let mut buf = Vec::with_capacity(total_len as usize);
        file.read_to_end(&mut buf)
            .await
            .map_err(|_| AppError::NotFound)?;
        let e = total_len.saturating_sub(1);
        (StatusCode::OK, 0, e, buf)
    };

    let content_len = body_bytes.len();
    let mut response = (status, body_bytes).into_response();
    let hdrs = response.headers_mut();
    if let Ok(v) = HeaderValue::from_str(&row.mime_type) {
        hdrs.insert(CONTENT_TYPE, v);
    }
    if let Ok(v) = HeaderValue::from_str(&content_len.to_string()) {
        hdrs.insert(CONTENT_LENGTH, v);
    }
    hdrs.insert(ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    hdrs.insert(X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    if let Ok(v) = HeaderValue::from_str(&disposition) {
        hdrs.insert(CONTENT_DISPOSITION, v);
    }
    if !safe_inline {
        hdrs.insert(
            CONTENT_SECURITY_POLICY,
            HeaderValue::from_static("default-src 'none'; sandbox"),
        );
    }
    hdrs.insert(
        CACHE_CONTROL,
        HeaderValue::from_static(if is_public {
            "no-store"
        } else {
            "private, max-age=3600"
        }),
    );
    if status == StatusCode::PARTIAL_CONTENT {
        if let Ok(v) = HeaderValue::from_str(&format!("bytes {start}-{end}/{total_len}")) {
            hdrs.insert(CONTENT_RANGE, v);
        }
    }

    Ok(response)
}

pub async fn upload_attachment(
    State(pool): State<SqlitePool>,
    Extension(att_dir): Extension<AttachmentsDir>,
    ctx: SessionContext,
    headers: HeaderMap,
    body: Bytes,
) -> Result<(StatusCode, Json<AttachmentMeta>), AppError> {
    let user = &ctx.user;
    if body.is_empty() {
        return Err(AppError::BadRequest("attachment body cannot be empty".into()));
    }
    if body.len() > MAX_ATTACHMENT_BYTES {
        return Err(AppError::PayloadTooLarge(format!(
            "attachment exceeds maximum size of {} bytes",
            MAX_ATTACHMENT_BYTES
        )));
    }

    let filename = sanitize_filename(
        headers
            .get("x-file-name")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("attachment.bin"),
    );
    let mime_type = sanitize_mime_type(headers.get(CONTENT_TYPE).and_then(|v| v.to_str().ok()));
    let item_id = headers
        .get("x-item-id")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let mut tx = pool.begin().await?;

    let owner_id = if let Some(ref iid) = item_id {
        let access = resolve_access_tx(&mut tx, iid, &user.id).await?;
        if access.access_role != "owner" && access.access_role != "edit" {
            return Err(AppError::Forbidden(
                "edit permission required on target item".into(),
            ));
        }
        ensure_item_unlocked_tx(&mut tx, iid, &ctx.token_hash).await?;
        access.owner_id.unwrap_or_else(|| user.id.clone())
    } else {
        user.id.clone()
    };

    let size_bytes = body.len() as i64;
    enforce_and_apply_quota(&mut tx, &owner_id, size_bytes).await?;

    let id = Uuid::new_v4().to_string();
    let now = Utc::now().timestamp_millis();
    let storage_rel = format!("{owner_id}/{id}");
    let target_path = safe_storage_path(&att_dir.0, &storage_rel)?;
    if let Some(parent) = target_path.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| AppError::BadRequest(format!("failed to prepare attachment dir: {e}")))?;
    }
    tokio::fs::write(&target_path, &body)
        .await
        .map_err(|e| AppError::BadRequest(format!("failed to store attachment: {e}")))?;

    let insert_res = sqlx::query(
        "INSERT INTO attachments (id, owner_id, item_id, filename, mime_type, size_bytes, storage_path, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(&owner_id)
    .bind(&item_id)
    .bind(&filename)
    .bind(&mime_type)
    .bind(size_bytes)
    .bind(&storage_rel)
    .bind(now)
    .execute(&mut *tx)
    .await;

    if let Err(err) = insert_res {
        let _ = tokio::fs::remove_file(&target_path).await;
        return Err(AppError::Database(err));
    }

    if let Err(err) = tx.commit().await {
        let _ = tokio::fs::remove_file(&target_path).await;
        return Err(AppError::Database(err));
    }

    let row = AttachmentRow {
        id,
        owner_id,
        item_id,
        filename,
        mime_type,
        size_bytes,
        storage_path: storage_rel,
        created_at: now,
    };

    Ok((StatusCode::CREATED, Json(AttachmentMeta::from(row))))
}

pub async fn get_attachment(
    State(pool): State<SqlitePool>,
    Extension(att_dir): Extension<AttachmentsDir>,
    ctx: SessionContext,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let user = &ctx.user;
    let mut tx = pool.begin().await?;
    let row: Option<AttachmentRow> = sqlx::query_as(
        "SELECT id, owner_id, item_id, filename, mime_type, size_bytes, storage_path, created_at FROM attachments WHERE id = ?",
    )
    .bind(&id)
    .fetch_optional(&mut *tx)
    .await?;

    let Some(att) = row else {
        return Err(AppError::NotFound);
    };

    let allowed = if att.owner_id == user.id {
        true
    } else if let Some(ref iid) = att.item_id {
        resolve_access_tx(&mut tx, iid, &user.id).await.is_ok()
    } else {
        false
    };

    if !allowed {
        return Err(AppError::Forbidden(
            "you do not have access to this attachment".into(),
        ));
    }

    if let Some(ref iid) = att.item_id {
        ensure_item_unlocked_tx(&mut tx, iid, &ctx.token_hash).await?;
    }

    tx.commit().await?;

    serve_attachment_file(&att, &att_dir.0, &headers, false).await
}

pub async fn get_public_shared_attachment(
    State(pool): State<SqlitePool>,
    Extension(att_dir): Extension<AttachmentsDir>,
    Path((raw_token, att_id)): Path<(String, String)>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    if raw_token.len() < 32 || !raw_token.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(AppError::NotFound);
    }

    let token_hash = hash_share_token(&raw_token);
    let mut tx = pool.begin().await?;
    let row: Option<AttachmentRow> = sqlx::query_as(
        "SELECT a.id, a.owner_id, a.item_id, a.filename, a.mime_type, a.size_bytes, a.storage_path, a.created_at \
         FROM public_shares ps \
         INNER JOIN items i ON i.id = ps.item_id \
         INNER JOIN attachments a ON a.item_id = i.id \
         WHERE ps.token_hash = ? AND i.is_archived = 0 AND a.id = ?",
    )
    .bind(&token_hash)
    .bind(&att_id)
    .fetch_optional(&mut *tx)
    .await?;

    let Some(att) = row else {
        return Err(AppError::NotFound);
    };

    if let Some(ref iid) = att.item_id {
        ensure_public_item_unlocked_tx(&mut tx, iid).await?;
    }
    tx.commit().await?;

    serve_attachment_file(&att, &att_dir.0, &headers, true).await
}

pub async fn list_item_attachments(
    State(pool): State<SqlitePool>,
    ctx: SessionContext,
    Path(item_id): Path<String>,
) -> Result<Json<Vec<AttachmentMeta>>, AppError> {
    let mut tx = pool.begin().await?;
    resolve_access_tx(&mut tx, &item_id, &ctx.user.id).await?;
    ensure_item_unlocked_tx(&mut tx, &item_id, &ctx.token_hash).await?;
    tx.commit().await?;

    let rows: Vec<AttachmentRow> = sqlx::query_as(
        "SELECT id, owner_id, item_id, filename, mime_type, size_bytes, storage_path, created_at FROM attachments WHERE item_id = ? ORDER BY created_at DESC",
    )
    .bind(&item_id)
    .fetch_all(&pool)
    .await?;

    Ok(Json(rows.into_iter().map(AttachmentMeta::from).collect()))
}

pub async fn delete_attachment(
    State(pool): State<SqlitePool>,
    Extension(att_dir): Extension<AttachmentsDir>,
    ctx: SessionContext,
    Path(id): Path<String>,
) -> Result<StatusCode, AppError> {
    let user = &ctx.user;
    let mut tx = pool.begin().await?;
    let row: Option<AttachmentRow> = sqlx::query_as(
        "SELECT id, owner_id, item_id, filename, mime_type, size_bytes, storage_path, created_at FROM attachments WHERE id = ?",
    )
    .bind(&id)
    .fetch_optional(&mut *tx)
    .await?;

    let Some(att) = row else {
        return Err(AppError::NotFound);
    };

    let can_delete = if att.owner_id == user.id {
        true
    } else if let Some(ref iid) = att.item_id {
        resolve_access_tx(&mut tx, iid, &user.id)
            .await
            .map(|a| a.access_role == "owner" || a.access_role == "edit")
            .unwrap_or(false)
    } else {
        false
    };

    if !can_delete {
        return Err(AppError::Forbidden(
            "you do not have permission to delete this attachment".into(),
        ));
    }
    if let Some(ref iid) = att.item_id {
        ensure_item_unlocked_tx(&mut tx, iid, &ctx.token_hash).await?;
    }

    sqlx::query("DELETE FROM attachments WHERE id = ?")
        .bind(&id)
        .execute(&mut *tx)
        .await?;

    recalculate_user_usage(&mut tx, &att.owner_id).await?;
    tx.commit().await?;

    if let Ok(path) = safe_storage_path(&att_dir.0, &att.storage_path) {
        let _ = tokio::fs::remove_file(path).await;
    }

    Ok(StatusCode::NO_CONTENT)
}

pub async fn collect_item_attachment_paths(
    tx: &mut Transaction<'_, Sqlite>,
    base_dir: &FsPath,
    item_id: &str,
) -> Result<Vec<PathBuf>, AppError> {
    let rows: Vec<(String,)> = sqlx::query_as(
        "SELECT storage_path FROM attachments WHERE item_id = ? OR item_id IN (SELECT id FROM items WHERE parent_id = ? AND type = 'record')",
    )
    .bind(item_id)
    .bind(item_id)
    .fetch_all(&mut **tx)
    .await?;

    Ok(rows
        .into_iter()
        .filter_map(|(rel,)| safe_storage_path(base_dir, &rel).ok())
        .collect())
}

pub async fn collect_user_attachment_paths(
    tx: &mut Transaction<'_, Sqlite>,
    base_dir: &FsPath,
    owner_id: &str,
) -> Result<Vec<PathBuf>, AppError> {
    let rows: Vec<(String,)> =
        sqlx::query_as("SELECT storage_path FROM attachments WHERE owner_id = ?")
            .bind(owner_id)
            .fetch_all(&mut **tx)
            .await?;

    Ok(rows
        .into_iter()
        .filter_map(|(rel,)| safe_storage_path(base_dir, &rel).ok())
        .collect())
}

pub async fn remove_files_best_effort(paths: Vec<PathBuf>) {
    for path in paths {
        let _ = tokio::fs::remove_file(path).await;
    }
}
