use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::FromRow;

#[derive(Debug, Clone, FromRow)]
pub struct ItemRow {
    pub id: String,
    #[sqlx(rename = "type")]
    pub item_type: String,
    pub title: String,
    pub parent_id: Option<String>,
    pub owner_id: Option<String>,
    pub owner_username: Option<String>,
    pub access_role: String,
    pub properties_json: String,
    pub content_json: String,
    pub search_text: String,
    pub sort_order: i64,
    pub is_archived: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    #[serde(rename = "type")]
    pub item_type: String,
    pub title: String,
    pub parent_id: Option<String>,
    pub owner_id: Option<String>,
    pub owner_username: Option<String>,
    pub access_role: String,
    pub properties: Value,
    pub content: Value,
    pub search_text: String,
    pub sort_order: i64,
    pub is_archived: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

impl TryFrom<ItemRow> for Item {
    type Error = serde_json::Error;

    fn try_from(row: ItemRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: row.id,
            item_type: row.item_type,
            title: row.title,
            parent_id: row.parent_id,
            owner_id: row.owner_id,
            owner_username: row.owner_username,
            access_role: row.access_role,
            properties: serde_json::from_str(&row.properties_json)?,
            content: serde_json::from_str(&row.content_json)?,
            search_text: row.search_text,
            sort_order: row.sort_order,
            is_archived: row.is_archived != 0,
            created_at: row.created_at,
            updated_at: row.updated_at,
        })
    }
}

#[derive(Debug, Deserialize)]
pub struct CreateItemInput {
    #[serde(rename = "type")]
    pub item_type: String,
    pub title: Option<String>,
    pub parent_id: Option<String>,
    pub properties: Option<Value>,
    pub content: Option<Value>,
    pub search_text: Option<String>,
}

fn deserialize_optional_nullable<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer).map(Some)
}

#[derive(Debug, Deserialize)]
pub struct UpdateItemInput {
    pub title: Option<String>,
    #[serde(default, deserialize_with = "deserialize_optional_nullable")]
    pub parent_id: Option<Option<String>>,
    pub properties: Option<Value>,
    pub content: Option<Value>,
    pub search_text: Option<String>,
    pub sort_order: Option<i64>,
    pub is_archived: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct ListItemsQuery {
    #[serde(rename = "type")]
    pub item_type: Option<String>,
    pub parent_id: Option<String>,
    pub q: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SetLinksInput {
    pub target_ids: Vec<String>,
    pub relation: Option<String>,
}

#[derive(Debug, Clone, FromRow)]
pub struct PluginStateRow {
    pub plugin_id: String,
    pub enabled: i64,
    pub settings_json: String,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PluginState {
    pub plugin_id: String,
    pub enabled: bool,
    pub settings: Value,
    pub updated_at: i64,
}

impl TryFrom<PluginStateRow> for PluginState {
    type Error = serde_json::Error;

    fn try_from(row: PluginStateRow) -> Result<Self, Self::Error> {
        Ok(Self {
            plugin_id: row.plugin_id,
            enabled: row.enabled != 0,
            settings: serde_json::from_str(&row.settings_json)?,
            updated_at: row.updated_at,
        })
    }
}

#[derive(Debug, Deserialize)]
pub struct UpdatePluginStateInput {
    pub enabled: bool,
    pub settings: Option<Value>,
}

#[derive(Debug, Deserialize)]
pub struct SetKvInput {
    pub value: Value,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct UserLookupItem {
    pub id: String,
    pub username: String,
}

#[derive(Debug, Clone, FromRow)]
pub struct UserSummaryRow {
    pub id: String,
    pub username: String,
    pub role: String,
    pub is_active: i64,
    pub quota_bytes: i64,
    pub used_bytes: i64,
    pub item_count: i64,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct UserSummary {
    pub id: String,
    pub username: String,
    pub role: String,
    pub is_active: bool,
    pub quota_bytes: i64,
    pub used_bytes: i64,
    pub item_count: i64,
    pub created_at: i64,
}

impl From<UserSummaryRow> for UserSummary {
    fn from(r: UserSummaryRow) -> Self {
        Self {
            id: r.id,
            username: r.username,
            role: r.role,
            is_active: r.is_active != 0,
            quota_bytes: r.quota_bytes,
            used_bytes: r.used_bytes,
            item_count: r.item_count,
            created_at: r.created_at,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct AdminCreateUserInput {
    pub username: String,
    pub password: String,
    pub role: Option<String>,
    pub quota_bytes: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct AdminUpdateUserInput {
    pub role: Option<String>,
    pub is_active: Option<bool>,
    pub quota_bytes: Option<i64>,
    pub password: Option<String>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct ShareEntry {
    pub user_id: String,
    pub username: String,
    pub permission: String,
    pub created_at: i64,
}

#[derive(Debug, Deserialize)]
pub struct UpsertShareInput {
    pub user_id: String,
    pub permission: String,
}

#[derive(Debug, Serialize)]
pub struct PublicShareStatus {
    pub active: bool,
    pub created_at: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct CreatedPublicShare {
    pub token: String,
    pub path: String,
    pub created_at: i64,
}

#[derive(Debug, Serialize)]
pub struct PublicSharedRecord {
    pub id: String,
    #[serde(rename = "type")]
    pub item_type: String,
    pub title: String,
    pub properties: Value,
    pub content: Value,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Serialize)]
pub struct PublicSharedItemResponse {
    pub id: String,
    #[serde(rename = "type")]
    pub item_type: String,
    pub title: String,
    pub properties: Value,
    pub content: Value,
    pub created_at: i64,
    pub updated_at: i64,
    pub records: Vec<PublicSharedRecord>,
}

#[derive(Debug, Clone, FromRow)]
pub struct AttachmentRow {
    pub id: String,
    pub owner_id: String,
    pub item_id: Option<String>,
    pub filename: String,
    pub mime_type: String,
    pub size_bytes: i64,
    pub storage_path: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct AttachmentMeta {
    pub id: String,
    pub owner_id: String,
    pub item_id: Option<String>,
    pub filename: String,
    pub mime_type: String,
    pub size_bytes: i64,
    pub url: String,
    pub created_at: i64,
}

impl From<AttachmentRow> for AttachmentMeta {
    fn from(r: AttachmentRow) -> Self {
        let url = format!("/api/v1/attachments/{}", r.id);
        Self {
            id: r.id,
            owner_id: r.owner_id,
            item_id: r.item_id,
            filename: r.filename,
            mime_type: r.mime_type,
            size_bytes: r.size_bytes,
            url,
            created_at: r.created_at,
        }
    }
}
