use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StickyWindowConfig {
    pub item_id: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    #[serde(default = "default_true")]
    pub always_on_top: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WidgetConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub always_on_top: bool,
    #[serde(default = "default_widget_x")]
    pub x: i32,
    #[serde(default = "default_widget_y")]
    pub y: i32,
    #[serde(default = "default_widget_w")]
    pub width: i32,
    #[serde(default = "default_widget_h")]
    pub height: i32,
    #[serde(default = "default_widget_actions")]
    pub actions: Vec<String>,
}

impl Default for WidgetConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            always_on_top: false,
            x: default_widget_x(),
            y: default_widget_y(),
            width: default_widget_w(),
            height: default_widget_h(),
            actions: default_widget_actions(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DesktopConfig {
    #[serde(default = "default_server_url")]
    pub server_url: String,
    #[serde(default = "default_true")]
    pub autostart_on_boot: bool,
    #[serde(default = "default_true")]
    pub check_updates_on_start: bool,
    #[serde(default)]
    pub last_workspace_id: Option<String>,
    #[serde(default)]
    pub widget: WidgetConfig,
    #[serde(default)]
    pub stickies: Vec<StickyWindowConfig>,
}

impl Default for DesktopConfig {
    fn default() -> Self {
        Self {
            server_url: default_server_url(),
            autostart_on_boot: true,
            check_updates_on_start: true,
            last_workspace_id: None,
            widget: WidgetConfig::default(),
            stickies: Vec::new(),
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_server_url() -> String {
    "https://notes.algosculptor.com".to_string()
}

fn default_widget_x() -> i32 {
    48
}

fn default_widget_y() -> i32 {
    48
}

fn default_widget_w() -> i32 {
    284
}

fn default_widget_h() -> i32 {
    252
}

pub fn default_widget_actions() -> Vec<String> {
    vec![
        "new_note".to_string(),
        "today".to_string(),
        "sticky_pad".to_string(),
        "search".to_string(),
        "lock_all".to_string(),
    ]
}

pub fn app_data_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            return PathBuf::from(local).join("NoteCraft");
        }
        if let Ok(profile) = std::env::var("USERPROFILE") {
            return PathBuf::from(profile)
                .join("AppData")
                .join("Local")
                .join("NoteCraft");
        }
    }
    #[cfg(not(windows))]
    {
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
            return PathBuf::from(xdg).join("notecraft-desktop");
        }
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home).join(".config").join("notecraft-desktop");
        }
    }
    PathBuf::from(".notecraft-desktop")
}

pub fn config_file_path() -> PathBuf {
    app_data_dir().join("config.json")
}

pub fn vault_file_path() -> PathBuf {
    app_data_dir().join("vault.dpapi")
}

pub fn normalize_server_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err("Server URL cannot be empty".to_string());
    }
    if !(trimmed.starts_with("https://") || trimmed.starts_with("http://")) {
        return Err("Server URL must start with https:// (or http:// for localhost)".to_string());
    }
    let after_scheme = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .unwrap_or("");
    let host_part = after_scheme.split('/').next().unwrap_or("");
    if host_part.is_empty() || host_part.contains(' ') {
        return Err("Invalid host name in server URL".to_string());
    }
    if trimmed.starts_with("http://") {
        let host_only = host_part.split(':').next().unwrap_or("").to_ascii_lowercase();
        let is_loopback = host_only == "localhost" || host_only == "127.0.0.1" || host_only == "::1";
        if !is_loopback {
            return Err("Plain http:// is only allowed for localhost/loopback; use https://".to_string());
        }
    }
    Ok(trimmed.to_string())
}

pub fn load_config_from(path: &Path) -> DesktopConfig {
    match fs::read_to_string(path) {
        Ok(raw) => serde_json::from_str::<DesktopConfig>(&raw).unwrap_or_default(),
        Err(_) => DesktopConfig::default(),
    }
}

pub fn save_config_to(path: &Path, cfg: &DesktopConfig) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed to create config dir: {e}"))?;
    }
    let json = serde_json::to_string_pretty(cfg)
        .map_err(|e| format!("Failed to serialize desktop config: {e}"))?;
    fs::write(path, json).map_err(|e| format!("Failed to save desktop config: {e}"))
}

pub fn upsert_sticky_layout(cfg: &mut DesktopConfig, sticky: StickyWindowConfig) {
    if let Some(existing) = cfg.stickies.iter_mut().find(|s| s.item_id == sticky.item_id) {
        *existing = sticky;
    } else {
        cfg.stickies.push(sticky);
    }
}

pub fn remove_sticky_layout(cfg: &mut DesktopConfig, item_id: &str) {
    cfg.stickies.retain(|s| s.item_id != item_id);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_and_validates_server_urls() {
        assert_eq!(
            normalize_server_url("https://notes.algosculptor.com/").unwrap(),
            "https://notes.algosculptor.com"
        );
        assert_eq!(
            normalize_server_url("http://127.0.0.1:8090/").unwrap(),
            "http://127.0.0.1:8090"
        );
        assert!(normalize_server_url("http://notes.algosculptor.com").is_err());
        assert!(normalize_server_url("ftp://example.com").is_err());
    }

    #[test]
    fn round_trips_config_and_sticky_layouts() {
        let dir = std::env::temp_dir().join(format!(
            "notecraft_desktop_cfg_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let path = dir.join("config.json");

        let mut cfg = DesktopConfig::default();
        upsert_sticky_layout(
            &mut cfg,
            StickyWindowConfig {
                item_id: "note-1".into(),
                x: 100,
                y: 120,
                width: 300,
                height: 320,
                always_on_top: true,
            },
        );
        save_config_to(&path, &cfg).unwrap();

        let loaded = load_config_from(&path);
        assert_eq!(loaded, cfg);

        let mut updated = loaded;
        remove_sticky_layout(&mut updated, "note-1");
        assert!(updated.stickies.is_empty());

        let _ = fs::remove_dir_all(dir);
    }
}
