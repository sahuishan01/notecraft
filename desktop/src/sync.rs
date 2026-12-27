use crate::config::DesktopConfig;
use serde::{Deserialize, Serialize};
use sqlx::{Row, SqlitePool};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::{Mutex, RwLock};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DesktopSyncStatus {
    pub local_api_url: String,
    pub db_path: String,
    pub remote_url: String,
    pub remote_authenticated: bool,
    pub remote_username: Option<String>,
    pub state: String,
    pub last_synced_at: Option<i64>,
    pub last_error: Option<String>,
    pub pending_changes: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DesktopSettings {
    pub local_port: u16,
    pub active_local_port: u16,
    pub remote_url: String,
    pub sync_interval_secs: u64,
    pub auto_sync: bool,
    pub auto_update: bool,
    pub app_lock_enabled: bool,
    pub start_minimized: bool,
    pub show_bubble_on_start: bool,
    pub db_path: String,
    pub restart_required: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateDesktopSettingsInput {
    pub local_port: u16,
    pub remote_url: String,
    pub sync_interval_secs: u64,
    pub auto_sync: bool,
    #[serde(default = "default_true")]
    pub auto_update: bool,
    #[serde(default)]
    pub app_lock_enabled: bool,
    pub start_minimized: bool,
    #[serde(default)]
    pub show_bubble_on_start: bool,
}

#[derive(Clone)]
pub struct SyncEngine {
    pub pool: SqlitePool,
    pub config_path: PathBuf,
    pub config: Arc<RwLock<DesktopConfig>>,
    pub status: Arc<RwLock<DesktopSyncStatus>>,
    pub sync_lock: Arc<Mutex<()>>,
    http: reqwest::Client,
}

#[derive(Debug, Deserialize)]
struct RemoteAuthMe {
    authenticated: bool,
    user: Option<RemoteUser>,
}

#[derive(Debug, Deserialize)]
struct RemoteUser {
    id: String,
    username: String,
}

#[derive(Debug, Deserialize)]
struct RemoteItem {
    id: String,
    #[serde(rename = "type")]
    item_type: String,
    title: String,
    parent_id: Option<String>,
    #[serde(default)]
    properties: serde_json::Value,
    #[serde(default)]
    content: serde_json::Value,
    #[serde(default)]
    search_text: String,
    #[serde(default)]
    sort_order: i64,
    #[serde(default)]
    is_archived: bool,
    created_at: i64,
    updated_at: i64,
}

#[derive(Debug, Deserialize)]
struct RemotePluginState {
    plugin_id: String,
    enabled: bool,
    #[serde(default)]
    settings: serde_json::Value,
    updated_at: i64,
}

impl SyncEngine {
    pub fn new(
        pool: SqlitePool,
        config_path: PathBuf,
        db_path: String,
        local_api_url: String,
    ) -> Self {
        let cfg = DesktopConfig::load(&config_path);
        let initial_state = if cfg.remote_session_cookie.is_some() {
            "idle"
        } else {
            "auth_required"
        };
        let status = DesktopSyncStatus {
            local_api_url,
            db_path,
            remote_url: cfg.remote_url.clone(),
            remote_authenticated: cfg.remote_session_cookie.is_some(),
            remote_username: cfg.remote_username.clone(),
            state: initial_state.to_string(),
            last_synced_at: cfg.last_synced_at,
            last_error: None,
            pending_changes: 0,
        };
        let http = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(20))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        Self {
            pool,
            config_path,
            config: Arc::new(RwLock::new(cfg)),
            status: Arc::new(RwLock::new(status)),
            sync_lock: Arc::new(Mutex::new(())),
            http,
        }
    }

    pub async fn get_status(&self) -> DesktopSyncStatus {
        self.status.read().await.clone()
    }

    pub async fn get_settings(&self, active_local_port: u16) -> DesktopSettings {
        let cfg = self.config.read().await.clone();
        let st = self.status.read().await.clone();
        DesktopSettings {
            local_port: cfg.local_port,
            active_local_port,
            remote_url: cfg.remote_url,
            sync_interval_secs: cfg.sync_interval_secs,
            auto_sync: cfg.auto_sync,
            auto_update: cfg.auto_update,
            app_lock_enabled: cfg.app_lock_enabled,
            start_minimized: cfg.start_minimized,
            show_bubble_on_start: cfg.show_bubble_on_start,
            db_path: st.db_path,
            restart_required: cfg.local_port != active_local_port,
        }
    }

    pub async fn update_settings(
        &self,
        active_local_port: u16,
        input: UpdateDesktopSettingsInput,
    ) -> Result<DesktopSettings, String> {
        if input.local_port != 0 && input.local_port < 1024 {
            return Err("Local port must be 0 (auto) or between 1024 and 65535.".to_string());
        }
        let remote = input.remote_url.trim().trim_end_matches('/').to_string();
        if !remote.starts_with("http://") && !remote.starts_with("https://") {
            return Err("Remote URL must start with http:// or https://".to_string());
        }
        let interval = input.sync_interval_secs.clamp(5, 3600);

        {
            let mut cfg = self.config.write().await;
            let remote_changed = cfg.remote_url != remote;
            cfg.local_port = input.local_port;
            cfg.remote_url = remote.clone();
            cfg.sync_interval_secs = interval;
            cfg.auto_sync = input.auto_sync;
            cfg.auto_update = input.auto_update;
            cfg.app_lock_enabled = input.app_lock_enabled;
            cfg.start_minimized = input.start_minimized;
            cfg.show_bubble_on_start = input.show_bubble_on_start;
            if remote_changed {
                cfg.remote_session_cookie = None;
                cfg.remote_username = None;
            }
            cfg.save(&self.config_path)?;
        }

        {
            let mut st = self.status.write().await;
            if st.remote_url != remote {
                st.remote_url = remote;
                st.remote_authenticated = false;
                st.remote_username = None;
                st.state = "auth_required".to_string();
            }
        }

        Ok(self.get_settings(active_local_port).await)
    }

    pub async fn login_remote(
        &self,
        remote_url: String,
        username: String,
        password: String,
    ) -> Result<DesktopSyncStatus, String> {
        let base = remote_url.trim().trim_end_matches('/').to_string();
        if !base.starts_with("http://") && !base.starts_with("https://") {
            return Err("Remote URL must start with http:// or https://".to_string());
        }

        let resp = self
            .http
            .post(format!("{base}/api/v1/auth/login"))
            .json(&serde_json::json!({
                "username": username,
                "password": password
            }))
            .send()
            .await
            .map_err(|e| format!("Network error connecting to {base}: {e}"))?;

        if !resp.status().is_success() {
            let code = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(format!("Remote login failed ({code}): {body}"));
        }

        let cookie = resp
            .headers()
            .get_all(reqwest::header::SET_COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .find_map(|raw| {
                raw.split(';')
                    .next()
                    .map(str::trim)
                    .filter(|kv| kv.starts_with("notecraft_session="))
                    .map(ToString::to_string)
            })
            .ok_or_else(|| "Remote server did not return a session cookie".to_string())?;

        {
            let mut cfg = self.config.write().await;
            cfg.remote_url = base.clone();
            cfg.remote_username = Some(username.clone());
            cfg.remote_session_cookie = Some(cookie);
            cfg.save(&self.config_path)?;
        }

        {
            let mut st = self.status.write().await;
            st.remote_url = base;
            st.remote_username = Some(username);
            st.remote_authenticated = true;
            st.last_error = None;
        }

        Ok(self.sync_now().await)
    }

    pub async fn logout_remote(&self) -> Result<DesktopSyncStatus, String> {
        {
            let mut cfg = self.config.write().await;
            cfg.remote_session_cookie = None;
            cfg.remote_username = None;
            cfg.save(&self.config_path)?;
        }
        let mut st = self.status.write().await;
        st.remote_authenticated = false;
        st.remote_username = None;
        st.state = "auth_required".to_string();
        st.last_error = None;
        Ok(st.clone())
    }

    pub async fn sync_now(&self) -> DesktopSyncStatus {
        let _guard = self.sync_lock.lock().await;
        let cfg = self.config.read().await.clone();
        let Some(cookie) = cfg.remote_session_cookie.clone() else {
            let mut st = self.status.write().await;
            st.remote_authenticated = false;
            st.state = "auth_required".to_string();
            return st.clone();
        };

        {
            let mut st = self.status.write().await;
            st.state = "syncing".to_string();
            st.last_error = None;
        }

        match self.run_sync_round(&cfg.remote_url, &cookie).await {
            Ok((synced_at, username)) => {
                {
                    let mut c = self.config.write().await;
                    c.last_synced_at = Some(synced_at);
                    c.remote_username = Some(username.clone());
                    let _ = c.save(&self.config_path);
                }
                let mut st = self.status.write().await;
                st.remote_authenticated = true;
                st.remote_username = Some(username);
                st.state = "synced".to_string();
                st.last_synced_at = Some(synced_at);
                st.last_error = None;
                st.pending_changes = 0;
                st.clone()
            }
            Err(SyncError::AuthRequired(msg)) => {
                {
                    let mut c = self.config.write().await;
                    c.remote_session_cookie = None;
                    let _ = c.save(&self.config_path);
                }
                let mut st = self.status.write().await;
                st.remote_authenticated = false;
                st.state = "auth_required".to_string();
                st.last_error = Some(msg);
                st.clone()
            }
            Err(SyncError::Transient(msg)) => {
                let mut st = self.status.write().await;
                st.state = "offline".to_string();
                st.last_error = Some(msg);
                st.clone()
            }
        }
    }

    async fn run_sync_round(
        &self,
        remote_url: &str,
        cookie: &str,
    ) -> Result<(i64, String), SyncError> {
        let base = remote_url.trim_end_matches('/');
        let me_resp = self
            .http
            .get(format!("{base}/api/v1/auth/me"))
            .header(reqwest::header::COOKIE, cookie)
            .send()
            .await
            .map_err(|e| SyncError::Transient(format!("Remote unreachable: {e}")))?;

        if !me_resp.status().is_success() {
            return Err(SyncError::Transient(format!(
                "Remote /auth/me returned {}",
                me_resp.status()
            )));
        }
        let me: RemoteAuthMe = me_resp
            .json()
            .await
            .map_err(|e| SyncError::Transient(format!("Invalid /auth/me payload: {e}")))?;

        let remote_user = match me {
            RemoteAuthMe {
                authenticated: true,
                user: Some(u),
            } => u,
            _ => {
                return Err(SyncError::AuthRequired(
                    "Remote session expired. Sign in again to resume sync.".to_string(),
                ))
            }
        };

        let owner_id = self.ensure_local_owner(&remote_user.id, &remote_user.username).await?;

        let items_resp = self
            .http
            .get(format!("{base}/api/v1/items?include_archived=true"))
            .header(reqwest::header::COOKIE, cookie)
            .send()
            .await
            .map_err(|e| SyncError::Transient(format!("Failed to fetch remote items: {e}")))?;

        if items_resp.status() == reqwest::StatusCode::UNAUTHORIZED {
            return Err(SyncError::AuthRequired(
                "Remote session unauthorized. Sign in again.".to_string(),
            ));
        }
        if !items_resp.status().is_success() {
            return Err(SyncError::Transient(format!(
                "Remote /items returned {}",
                items_resp.status()
            )));
        }

        let remote_items: Vec<RemoteItem> = items_resp
            .json()
            .await
            .map_err(|e| SyncError::Transient(format!("Invalid remote items JSON: {e}")))?;

        let local_rows = sqlx::query(
            "SELECT id, type, title, parent_id, properties_json, content_json, search_text, sort_order, is_archived, created_at, updated_at FROM items",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| SyncError::Transient(format!("Local SQLite read failed: {e}")))?;

        let mut local_by_id: HashMap<String, (i64, String, String, Option<String>, String, String, String, i64, i64, i64)> =
            HashMap::with_capacity(local_rows.len());
        for row in local_rows {
            let id: String = row.get("id");
            local_by_id.insert(
                id,
                (
                    row.get("updated_at"),
                    row.get("type"),
                    row.get("title"),
                    row.get("parent_id"),
                    row.get("properties_json"),
                    row.get("content_json"),
                    row.get("search_text"),
                    row.get("sort_order"),
                    row.get("is_archived"),
                    row.get("created_at"),
                ),
            );
        }

        let mut remote_seen = HashMap::with_capacity(remote_items.len());
        let mut pending_parents: Vec<(String, Option<String>)> = Vec::new();
        for item in &remote_items {
            remote_seen.insert(item.id.clone(), item.updated_at);
        }

        // Pass 1: upsert all items with parent_id = NULL first so parent rows exist before FK assignment
        for item in &remote_items {
            let local_updated = local_by_id.get(&item.id).map(|v| v.0);
            if local_updated.is_none_or(|lu| item.updated_at >= lu) {
                let props = serde_json::to_string(&item.properties).unwrap_or_else(|_| "{}".to_string());
                let content = serde_json::to_string(&item.content).unwrap_or_else(|_| "{}".to_string());
                sqlx::query(
                    r#"
                    INSERT INTO items (id, type, title, parent_id, properties_json, content_json, search_text, sort_order, is_archived, created_at, updated_at, owner_id)
                    VALUES (?1, ?2, ?3, NULL, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                    ON CONFLICT(id) DO UPDATE SET
                        type = excluded.type,
                        title = excluded.title,
                        properties_json = excluded.properties_json,
                        content_json = excluded.content_json,
                        search_text = excluded.search_text,
                        sort_order = excluded.sort_order,
                        is_archived = excluded.is_archived,
                        updated_at = excluded.updated_at
                    "#,
                )
                .bind(&item.id)
                .bind(&item.item_type)
                .bind(&item.title)
                .bind(&props)
                .bind(&content)
                .bind(&item.search_text)
                .bind(item.sort_order)
                .bind(if item.is_archived { 1_i64 } else { 0_i64 })
                .bind(item.created_at)
                .bind(item.updated_at)
                .bind(&owner_id)
                .execute(&self.pool)
                .await
                .map_err(|e| SyncError::Transient(format!("SQLite upsert failed: {e}")))?;

                let safe_parent = item
                    .parent_id
                    .as_ref()
                    .filter(|pid| remote_seen.contains_key(*pid) || local_by_id.contains_key(*pid))
                    .cloned();
                pending_parents.push((item.id.clone(), safe_parent));

                let _ = sqlx::query("DELETE FROM items_fts WHERE item_id = ?1")
                    .bind(&item.id)
                    .execute(&self.pool)
                    .await;
                let _ = sqlx::query("INSERT INTO items_fts (item_id, title, search_text) VALUES (?1, ?2, ?3)")
                    .bind(&item.id)
                    .bind(&item.title)
                    .bind(&item.search_text)
                    .execute(&self.pool)
                    .await;
            } else if let Some(local) = local_by_id.get(&item.id) {
                // Local item is newer than remote -> push update to remote
                let props: serde_json::Value = serde_json::from_str(&local.4).unwrap_or_default();
                let content: serde_json::Value = serde_json::from_str(&local.5).unwrap_or_default();
                let _ = self
                    .http
                    .patch(format!("{base}/api/v1/items/{}", item.id))
                    .header(reqwest::header::COOKIE, cookie)
                    .json(&serde_json::json!({
                        "title": local.2,
                        "parent_id": local.3,
                        "properties": props,
                        "content": content,
                        "search_text": local.6,
                        "sort_order": local.7,
                        "is_archived": local.8 != 0,
                    }))
                    .send()
                    .await;
            }
        }

        // Pass 2: assign parent_id now that all parent rows exist
        for (id, parent_id) in pending_parents {
            sqlx::query("UPDATE items SET parent_id = ?1 WHERE id = ?2")
                .bind(&parent_id)
                .bind(&id)
                .execute(&self.pool)
                .await
                .map_err(|e| SyncError::Transient(format!("SQLite parent update failed: {e}")))?;
        }

        // Push local-only items created offline to remote
        for (id, local) in &local_by_id {
            if !remote_seen.contains_key(id) {
                let props: serde_json::Value = serde_json::from_str(&local.4).unwrap_or_default();
                let content: serde_json::Value = serde_json::from_str(&local.5).unwrap_or_default();
                let _ = self
                    .http
                    .post(format!("{base}/api/v1/items"))
                    .header(reqwest::header::COOKIE, cookie)
                    .json(&serde_json::json!({
                        "id": id,
                        "type": local.1,
                        "title": local.2,
                        "parent_id": local.3,
                        "properties": props,
                        "content": content,
                        "search_text": local.6,
                        "sort_order": local.7,
                    }))
                    .send()
                    .await;
            }
        }

        // Pull plugin states
        if let Ok(plugins_resp) = self
            .http
            .get(format!("{base}/api/v1/plugins"))
            .header(reqwest::header::COOKIE, cookie)
            .send()
            .await
        {
            if let Ok(plugins) = plugins_resp.json::<Vec<RemotePluginState>>().await {
                for p in plugins {
                    let settings = serde_json::to_string(&p.settings).unwrap_or_else(|_| "{}".to_string());
                    let _ = sqlx::query(
                        r#"
                        INSERT INTO plugin_state (plugin_id, enabled, settings_json, updated_at)
                        VALUES (?1, ?2, ?3, ?4)
                        ON CONFLICT(plugin_id) DO UPDATE SET
                            enabled = excluded.enabled,
                            settings_json = excluded.settings_json,
                            updated_at = excluded.updated_at
                        "#,
                    )
                    .bind(&p.plugin_id)
                    .bind(if p.enabled { 1_i64 } else { 0_i64 })
                    .bind(&settings)
                    .bind(p.updated_at)
                    .execute(&self.pool)
                    .await;
                }
            }
        }

        Ok((chrono::Utc::now().timestamp(), remote_user.username))
    }

    async fn ensure_local_owner(
        &self,
        remote_id: &str,
        remote_username: &str,
    ) -> Result<String, SyncError> {
        let existing = sqlx::query("SELECT id FROM users ORDER BY created_at ASC LIMIT 1")
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| SyncError::Transient(format!("SQLite users query failed: {e}")))?;
        if let Some(row) = existing {
            return Ok(row.get("id"));
        }

        let now = chrono::Utc::now().timestamp();
        sqlx::query(
            "INSERT INTO users (id, username, password_hash, role, is_active, created_at) VALUES (?1, ?2, '', 'admin', 1, ?3)",
        )
        .bind(remote_id)
        .bind(remote_username)
        .bind(now)
        .execute(&self.pool)
        .await
        .map_err(|e| SyncError::Transient(format!("SQLite create local owner failed: {e}")))?;

        Ok(remote_id.to_string())
    }
}

enum SyncError {
    AuthRequired(String),
    Transient(String),
}

fn default_true() -> bool {
    true
}
