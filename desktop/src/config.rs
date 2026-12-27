use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct DesktopConfig {
    pub remote_url: String,
    pub remote_username: Option<String>,
    pub remote_session_cookie: Option<String>,
    pub local_port: u16,
    pub sync_interval_secs: u64,
    pub auto_sync: bool,
    pub auto_update: bool,
    pub app_lock_enabled: bool,
    pub start_minimized: bool,
    pub show_bubble_on_start: bool,
    pub last_synced_at: Option<i64>,
}

impl Default for DesktopConfig {
    fn default() -> Self {
        Self {
            remote_url: "https://notes.algosculptor.com".to_string(),
            remote_username: None,
            remote_session_cookie: None,
            local_port: 18150,
            sync_interval_secs: 30,
            auto_sync: true,
            auto_update: true,
            app_lock_enabled: false,
            start_minimized: false,
            show_bubble_on_start: false,
            last_synced_at: None,
        }
    }
}

impl DesktopConfig {
    pub fn load(path: &Path) -> Self {
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("create config dir: {e}"))?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| format!("serialize config: {e}"))?;
        fs::write(path, json).map_err(|e| format!("write config: {e}"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let perms = fs::Permissions::from_mode(0o600);
            let _ = fs::set_permissions(path, perms);
        }
        Ok(())
    }
}
