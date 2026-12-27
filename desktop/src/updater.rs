use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DesktopUpdateStatus {
    pub current_version: String,
    pub latest_version: Option<String>,
    pub update_available: bool,
    pub release_url: Option<String>,
    pub download_url: Option<String>,
    pub asset_name: Option<String>,
    pub release_notes: Option<String>,
    pub state: String,
    pub error: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    html_url: String,
    body: Option<String>,
    assets: Vec<GithubAsset>,
}

#[derive(Debug, Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
}

pub struct DesktopUpdater {
    status: Arc<RwLock<DesktopUpdateStatus>>,
    http: reqwest::Client,
}

impl DesktopUpdater {
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .user_agent(concat!("NoteCraft-Desktop/", env!("CARGO_PKG_VERSION")))
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        Self {
            status: Arc::new(RwLock::new(DesktopUpdateStatus {
                current_version: env!("CARGO_PKG_VERSION").to_string(),
                latest_version: None,
                update_available: false,
                release_url: None,
                download_url: None,
                asset_name: None,
                release_notes: None,
                state: "idle".to_string(),
                error: None,
            })),
            http,
        }
    }

    pub async fn get_status(&self) -> DesktopUpdateStatus {
        self.status.read().await.clone()
    }

    pub async fn check_for_updates(&self) -> DesktopUpdateStatus {
        {
            let mut st = self.status.write().await;
            st.state = "checking".to_string();
            st.error = None;
        }

        let res = self
            .http
            .get("https://api.github.com/repos/sahuishan01/notecraft/releases?per_page=12")
            .send()
            .await;

        let releases: Vec<GithubRelease> = match res {
            Ok(r) if r.status().is_success() => match r.json().await {
                Ok(list) => list,
                Err(e) => return self.set_error(format!("Invalid release metadata: {e}")).await,
            },
            Ok(r) => {
                return self
                    .set_error(format!("Update check failed (HTTP {})", r.status()))
                    .await;
            }
            Err(e) => return self.set_error(format!("Network error: {e}")).await,
        };

        let latest = releases
            .into_iter()
            .filter(|r| !r.draft && !r.prerelease && r.tag_name.starts_with("desktop-v"))
            .max_by_key(|r| parse_semver(r.tag_name.trim_start_matches("desktop-v")));

        let Some(rel) = latest else {
            let mut st = self.status.write().await;
            st.state = "up_to_date".to_string();
            st.update_available = false;
            return st.clone();
        };

        let latest_ver_str = rel.tag_name.trim_start_matches("desktop-v").to_string();
        let current_tuple = parse_semver(env!("CARGO_PKG_VERSION"));
        let latest_tuple = parse_semver(&latest_ver_str);
        let available = latest_tuple > current_tuple;
        let matched_asset = select_platform_asset(&rel.assets);

        let mut st = self.status.write().await;
        st.latest_version = Some(latest_ver_str);
        st.update_available = available;
        st.release_url = Some(rel.html_url);
        st.download_url = matched_asset.as_ref().map(|a| a.browser_download_url.clone());
        st.asset_name = matched_asset.map(|a| a.name);
        st.release_notes = rel.body;
        st.state = if available {
            "available".to_string()
        } else {
            "up_to_date".to_string()
        };
        st.error = None;
        st.clone()
    }

    pub async fn install_update(&self, app: &tauri::AppHandle) -> Result<DesktopUpdateStatus, String> {
        let (download_url, asset_name) = {
            let st = self.status.read().await;
            if !st.update_available {
                return Err("No update is currently available.".to_string());
            }
            (
                st.download_url
                    .clone()
                    .ok_or_else(|| "No installer asset found for this platform.".to_string())?,
                st.asset_name
                    .clone()
                    .unwrap_or_else(|| "notecraft-update".to_string()),
            )
        };

        {
            let mut st = self.status.write().await;
            st.state = "downloading".to_string();
            st.error = None;
        }

        let resp = self
            .http
            .get(&download_url)
            .send()
            .await
            .map_err(|e| format!("Failed to download update: {e}"))?;

        if !resp.status().is_success() {
            let msg = format!("Download failed (HTTP {})", resp.status());
            let _ = self.set_error(msg.clone()).await;
            return Err(msg);
        }

        let bytes = resp
            .bytes()
            .await
            .map_err(|e| format!("Failed reading update payload: {e}"))?;

        let target_path = download_target_path(&asset_name);
        if let Some(parent) = target_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("Create download dir: {e}"))?;
        }
        std::fs::write(&target_path, &bytes).map_err(|e| format!("Save installer: {e}"))?;

        launch_installer(&target_path, app)?;

        let mut st = self.status.write().await;
        st.state = "ready".to_string();
        Ok(st.clone())
    }

    async fn set_error(&self, msg: String) -> DesktopUpdateStatus {
        let mut st = self.status.write().await;
        st.state = "error".to_string();
        st.error = Some(msg);
        st.clone()
    }
}

fn parse_semver(raw: &str) -> (u64, u64, u64) {
    let clean = raw.split(['-', '+']).next().unwrap_or(raw).trim();
    let mut parts = clean.split('.').filter_map(|p| p.parse::<u64>().ok());
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

fn select_platform_asset(assets: &[GithubAsset]) -> Option<GithubAsset> {
    let find_suffix = |suffix: &str| {
        assets
            .iter()
            .find(|a| a.name.ends_with(suffix))
            .map(|a| GithubAsset {
                name: a.name.clone(),
                browser_download_url: a.browser_download_url.clone(),
            })
    };

    #[cfg(target_os = "windows")]
    {
        return find_suffix("-setup.exe").or_else(|| find_suffix(".msi"));
    }
    #[cfg(target_os = "macos")]
    {
        return find_suffix("_universal.dmg").or_else(|| find_suffix(".dmg"));
    }
    #[cfg(target_os = "linux")]
    {
        return find_suffix(".AppImage")
            .or_else(|| find_suffix(".deb"))
            .or_else(|| find_suffix(".rpm"));
    }
    #[allow(unreachable_code)]
    None
}

fn download_target_path(asset_name: &str) -> PathBuf {
    std::env::temp_dir().join("notecraft-updates").join(asset_name)
}

fn launch_installer(path: &PathBuf, app: &tauri::AppHandle) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new(path)
            .spawn()
            .map_err(|e| format!("Failed to launch Windows installer: {e}"))?;
        app.exit(0);
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(path)
            .spawn()
            .map_err(|e| format!("Failed to open macOS disk image: {e}"))?;
        return Ok(());
    }
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755));
        if let Ok(appimage_path) = std::env::var("APPIMAGE") {
            let dest = PathBuf::from(&appimage_path);
            let backup = dest.with_extension("AppImage.old");
            let _ = std::fs::rename(&dest, &backup);
            if std::fs::copy(path, &dest).is_ok() {
                let _ = std::fs::set_permissions(&dest, std::fs::Permissions::from_mode(0o755));
                let _ = std::process::Command::new(&dest).spawn();
                app.exit(0);
                return Ok(());
            }
        }
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
        Ok(())
    }
}
