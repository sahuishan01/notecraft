use crate::error::AppError;
use sqlx::{Sqlite, Transaction};

pub fn calc_item_bytes(
    title: &str,
    properties_json: &str,
    content_json: &str,
    search_text: &str,
) -> i64 {
    (title.len() + properties_json.len() + content_json.len() + search_text.len()) as i64
}

pub async fn enforce_and_apply_quota(
    tx: &mut Transaction<'_, Sqlite>,
    owner_id: &str,
    delta_bytes: i64,
) -> Result<(), AppError> {
    let row: Option<(i64, i64)> =
        sqlx::query_as("SELECT quota_bytes, used_bytes FROM users WHERE id = ?")
            .bind(owner_id)
            .fetch_optional(&mut **tx)
            .await?;

    let Some((quota_bytes, used_bytes)) = row else {
        return Err(AppError::NotFound);
    };

    if delta_bytes > 0 && used_bytes + delta_bytes > quota_bytes {
        return Err(AppError::PayloadTooLarge(format!(
            "used {} + {} exceeds quota of {} bytes",
            used_bytes, delta_bytes, quota_bytes
        )));
    }

    let next_used = (used_bytes + delta_bytes).max(0);
    sqlx::query("UPDATE users SET used_bytes = ? WHERE id = ?")
        .bind(next_used)
        .bind(owner_id)
        .execute(&mut **tx)
        .await?;

    Ok(())
}

pub async fn recalculate_user_usage(
    tx: &mut Transaction<'_, Sqlite>,
    owner_id: &str,
) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE users SET used_bytes = \
         COALESCE((SELECT SUM(LENGTH(title) + LENGTH(properties_json) + LENGTH(content_json) + LENGTH(search_text)) FROM items WHERE owner_id = ?), 0) + \
         COALESCE((SELECT SUM(size_bytes) FROM attachments WHERE owner_id = ?), 0) \
         WHERE id = ?",
    )
    .bind(owner_id)
    .bind(owner_id)
    .bind(owner_id)
    .execute(&mut **tx)
    .await?;

    Ok(())
}
