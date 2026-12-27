mod config;
mod sync;
mod updater;

use axum::http::header::{ACCEPT, AUTHORIZATION, CONTENT_TYPE, COOKIE};
use axum::http::{HeaderName, HeaderValue, Method};
use notecraft_server::build_router_with_attachments;
use notecraft_server::db::init_pool;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use sync::{DesktopSettings, DesktopSyncStatus, SyncEngine, UpdateDesktopSettingsInput};
use updater::{DesktopUpdateStatus, DesktopUpdater};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Manager, State, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tokio::net::TcpListener;
use tower_http::cors::{AllowOrigin, CorsLayer};

struct DesktopState {
    sync: Arc<SyncEngine>,
    updater: Arc<DesktopUpdater>,
    active_local_port: u16,
    local_api_url: String,
    _runtime: Arc<tokio::runtime::Runtime>,
}

#[tauri::command]
async fn get_local_api_url(state: State<'_, DesktopState>) -> Result<String, String> {
    Ok(state.local_api_url.clone())
}

#[tauri::command]
async fn get_or_create_desktop_session(
    state: State<'_, DesktopState>,
) -> Result<Option<String>, String> {
    let app_lock_enabled = state.sync.config.read().await.app_lock_enabled;
    if app_lock_enabled {
        return Ok(None);
    }

    let pool = &state.sync.pool;
    let existing_user: Option<(String,)> =
        sqlx::query_as("SELECT id FROM users ORDER BY created_at ASC LIMIT 1")
            .fetch_optional(pool)
            .await
            .map_err(|e| format!("failed to query local user: {e}"))?;

    let now_ms = chrono::Utc::now().timestamp_millis();
    let user_id = if let Some((id,)) = existing_user {
        id
    } else {
        let id = uuid::Uuid::new_v4().to_string();
        sqlx::query(
            "INSERT INTO users (id, username, password_hash, role, is_active, created_at) VALUES (?1, 'local', '', 'admin', 1, ?2)",
        )
        .bind(&id)
        .bind(now_ms)
        .execute(pool)
        .await
        .map_err(|e| format!("failed to create local user: {e}"))?;
        id
    };

    let mut raw_bytes = [0_u8; 32];
    rand_core::RngCore::fill_bytes(&mut rand_core::OsRng, &mut raw_bytes);
    let raw_token = hex::encode(raw_bytes);
    let mut hasher = <sha2::Sha256 as sha2::Digest>::new();
    sha2::Digest::update(&mut hasher, raw_token.as_bytes());
    let token_hash = hex::encode(sha2::Digest::finalize(hasher));
    let expires_at = now_ms + 30_i64 * 24 * 60 * 60 * 1000;

    sqlx::query(
        "INSERT INTO sessions (token_hash, user_id, expires_at, created_at) VALUES (?1, ?2, ?3, ?4)",
    )
    .bind(&token_hash)
    .bind(&user_id)
    .bind(expires_at)
    .bind(now_ms)
    .execute(pool)
    .await
    .map_err(|e| format!("failed to create local session: {e}"))?;

    Ok(Some(raw_token))
}

#[tauri::command]
async fn get_sync_status(state: State<'_, DesktopState>) -> Result<DesktopSyncStatus, String> {
    Ok(state.sync.get_status().await)
}

#[tauri::command]
async fn sync_now(state: State<'_, DesktopState>) -> Result<DesktopSyncStatus, String> {
    Ok(state.sync.sync_now().await)
}

#[tauri::command]
async fn get_desktop_settings(state: State<'_, DesktopState>) -> Result<DesktopSettings, String> {
    Ok(state.sync.get_settings(state.active_local_port).await)
}

#[tauri::command]
async fn update_desktop_settings(
    state: State<'_, DesktopState>,
    input: UpdateDesktopSettingsInput,
) -> Result<DesktopSettings, String> {
    state.sync.update_settings(state.active_local_port, input).await
}

#[tauri::command]
async fn remote_login(
    state: State<'_, DesktopState>,
    remote_url: String,
    username: String,
    password: String,
) -> Result<DesktopSyncStatus, String> {
    state.sync.login_remote(remote_url, username, password).await
}

#[tauri::command]
async fn remote_logout(state: State<'_, DesktopState>) -> Result<DesktopSyncStatus, String> {
    state.sync.logout_remote().await
}

#[tauri::command]
async fn get_update_status(state: State<'_, DesktopState>) -> Result<DesktopUpdateStatus, String> {
    Ok(state.updater.get_status().await)
}

#[tauri::command]
async fn check_desktop_updates(
    state: State<'_, DesktopState>,
) -> Result<DesktopUpdateStatus, String> {
    Ok(state.updater.check_for_updates().await)
}

#[tauri::command]
async fn install_desktop_update(
    app: tauri::AppHandle,
    state: State<'_, DesktopState>,
) -> Result<DesktopUpdateStatus, String> {
    state.updater.install_update(&app).await
}

#[tauri::command]
async fn pop_out_note(
    app: tauri::AppHandle,
    item_id: String,
    title: Option<String>,
) -> Result<(), String> {
    let safe_id: String = item_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(36)
        .collect();
    let label = format!("note-{safe_id}");
    if let Some(existing) = app.get_webview_window(&label) {
        let _ = existing.show();
        let _ = existing.set_focus();
        return Ok(());
    }
    let window_title = title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("NoteCraft Sticky Note")
        .to_string();
    let url = WebviewUrl::App(format!("index.html?popout={safe_id}").into());
    WebviewWindowBuilder::new(&app, label, url)
        .title(window_title)
        .inner_size(440.0, 560.0)
        .min_inner_size(320.0, 360.0)
        .always_on_top(true)
        .resizable(true)
        .build()
        .map_err(|e| format!("failed to open floating note: {e}"))?;
    Ok(())
}

#[tauri::command]
async fn toggle_floating_bubble(app: tauri::AppHandle) -> Result<bool, String> {
    if let Some(existing) = app.get_webview_window("bubble") {
        let visible = existing.is_visible().unwrap_or(false);
        if visible {
            let _ = existing.hide();
            return Ok(false);
        }
        let _ = existing.show();
        let _ = existing.set_focus();
        return Ok(true);
    }

    let url = WebviewUrl::App("index.html?bubble=1".into());
    WebviewWindowBuilder::new(&app, "bubble", url)
        .title("NoteCraft Bubble")
        .inner_size(360.0, 480.0)
        .min_inner_size(280.0, 320.0)
        .always_on_top(true)
        .decorations(false)
        .resizable(true)
        .build()
        .map_err(|e| format!("failed to open floating bubble: {e}"))?;
    Ok(true)
}

fn resolve_frontend_dist(app: &tauri::AppHandle) -> Option<String> {
    if let Ok(res_dir) = app.path().resource_dir() {
        let candidate = res_dir.join("dist");
        if candidate.join("index.html").exists() {
            return Some(candidate.to_string_lossy().to_string());
        }
        if res_dir.join("index.html").exists() {
            return Some(res_dir.to_string_lossy().to_string());
        }
    }
    let dev_dist = PathBuf::from("../web/dist");
    if dev_dist.join("index.html").exists() {
        return Some(dev_dist.to_string_lossy().to_string());
    }
    None
}

fn log_line(log_path: &std::path::Path, msg: &str) {
    if let Some(parent) = log_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(log_path) {
        let ts = chrono::Utc::now().to_rfc3339();
        let _ = writeln!(f, "[{ts}] {msg}");
    }
}

pub fn run() {
    let fallback_log = std::env::temp_dir().join("notecraft-desktop.log");
    let log_target = Arc::new(Mutex::new(fallback_log.clone()));
    let panic_log = log_target.clone();
    std::panic::set_hook(Box::new(move |info| {
        let path = panic_log
            .lock()
            .map(|g| g.clone())
            .unwrap_or_else(|_| std::env::temp_dir().join("notecraft-desktop.log"));
        log_line(&path, &format!("PANIC: {info}"));
    }));

    log_line(&fallback_log, "NoteCraft Desktop starting...");

    let runtime = Arc::new(
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("failed to build tokio runtime"),
    );

    let setup_log = log_target.clone();
    let app_result = tauri::Builder::default()
        .setup(move |app| {
            let app_data_dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| PathBuf::from("./data"));
            std::fs::create_dir_all(&app_data_dir)?;
            let log_path = app_data_dir.join("notecraft-desktop.log");
            if let Ok(mut g) = setup_log.lock() {
                *g = log_path.clone();
            }
            log_line(
                &log_path,
                &format!(
                    "setup() v{} app_data_dir={}",
                    env!("CARGO_PKG_VERSION"),
                    app_data_dir.display()
                ),
            );

            let db_path = app_data_dir.join("notecraft.db");
            let attachments_dir = app_data_dir.join("attachments");
            std::fs::create_dir_all(&attachments_dir)?;
            let config_path = app_data_dir.join("desktop-config.json");
            let cfg = config::DesktopConfig::load(&config_path);

            let db_url = format!("sqlite://{}?mode=rwc", db_path.to_string_lossy());
            log_line(&log_path, &format!("init_pool({db_url})"));
            let pool = runtime.block_on(init_pool(&db_url)).map_err(|e| {
                log_line(&log_path, &format!("init_pool failed: {e}"));
                e
            })?;

            let static_dir = resolve_frontend_dist(app.handle());
            log_line(&log_path, &format!("static_dir={static_dir:?}"));
            let cors = CorsLayer::new()
                .allow_origin(AllowOrigin::predicate(|origin: &HeaderValue, _| {
                    let s = origin.to_str().unwrap_or("");
                    s.starts_with("http://tauri.localhost")
                        || s.starts_with("https://tauri.localhost")
                        || s.starts_with("tauri://")
                        || s.starts_with("http://127.0.0.1")
                        || s.starts_with("http://localhost")
                }))
                .allow_methods([
                    Method::GET,
                    Method::POST,
                    Method::PUT,
                    Method::PATCH,
                    Method::DELETE,
                    Method::OPTIONS,
                ])
                .allow_headers([
                    AUTHORIZATION,
                    CONTENT_TYPE,
                    ACCEPT,
                    COOKIE,
                    HeaderName::from_static("x-client-mode"),
                    HeaderName::from_static("x-file-name"),
                    HeaderName::from_static("x-item-id"),
                ])
                .allow_credentials(true);

            let router = build_router_with_attachments(
                pool.clone(),
                static_dir.as_deref(),
                attachments_dir,
            )
            .layer(cors);

            let listener = runtime.block_on(async {
                match TcpListener::bind(("127.0.0.1", cfg.local_port)).await {
                    Ok(l) => Ok(l),
                    Err(_) => TcpListener::bind(("127.0.0.1", 0)).await,
                }
            })?;
            let local_port = listener.local_addr()?.port();
            let local_api_url = format!("http://127.0.0.1:{local_port}");
            log_line(&log_path, &format!("loopback server bound at {local_api_url}"));

            runtime.spawn(async move {
                let _ = axum::serve(listener, router).await;
            });

            let sync_engine = Arc::new(SyncEngine::new(
                pool,
                config_path,
                db_path.to_string_lossy().to_string(),
                local_api_url.clone(),
            ));

            // Background periodic sync respecting auto_sync & sync_interval_secs
            let bg_sync = sync_engine.clone();
            runtime.spawn(async move {
                loop {
                    let (auto_sync, interval_secs) = {
                        let c = bg_sync.config.read().await;
                        (c.auto_sync, c.sync_interval_secs.clamp(5, 3600))
                    };
                    if auto_sync {
                        bg_sync.sync_now().await;
                    }
                    tokio::time::sleep(std::time::Duration::from_secs(interval_secs)).await;
                }
            });

            let updater = Arc::new(DesktopUpdater::new());
            let bg_updater = updater.clone();
            let bg_updater_sync = sync_engine.clone();
            let bg_app = app.handle().clone();
            runtime.spawn(async move {
                tokio::time::sleep(std::time::Duration::from_secs(10)).await;
                loop {
                    let st = bg_updater.check_for_updates().await;
                    let auto_update = bg_updater_sync.config.read().await.auto_update;
                    if auto_update && st.update_available {
                        let _ = bg_updater.install_update(&bg_app).await;
                    }
                    tokio::time::sleep(std::time::Duration::from_secs(6 * 3600)).await;
                }
            });

            app.manage(DesktopState {
                sync: sync_engine.clone(),
                updater: updater.clone(),
                active_local_port: local_port,
                local_api_url: local_api_url.clone(),
                _runtime: runtime.clone(),
            });

            if let Some(win) = app.get_webview_window("main") {
                if cfg.start_minimized {
                    let _ = win.hide();
                }
            }

            if cfg.show_bubble_on_start {
                let app_handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    let _ = toggle_floating_bubble(app_handle).await;
                });
            }

            // System Tray
            let show_item = MenuItem::with_id(app, "show", "Open NoteCraft", true, None::<&str>)?;
            let bubble_item = MenuItem::with_id(
                app,
                "bubble",
                "Toggle Floating Bubble",
                true,
                None::<&str>,
            )?;
            let sync_item = MenuItem::with_id(app, "sync", "Sync Now", true, None::<&str>)?;
            let update_item = MenuItem::with_id(
                app,
                "check_updates",
                "Check for Updates",
                true,
                None::<&str>,
            )?;
            let api_item = MenuItem::with_id(
                app,
                "api_info",
                format!("Local API: {local_api_url}"),
                false,
                None::<&str>,
            )?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(
                app,
                &[
                    &show_item,
                    &bubble_item,
                    &sync_item,
                    &update_item,
                    &api_item,
                    &quit_item,
                ],
            )?;

            let tray_sync = sync_engine.clone();
            let tray_updater = updater.clone();
            let rt_handle = runtime.handle().clone();
            let mut tray_builder = TrayIconBuilder::new().menu(&menu);
            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            let _tray = tray_builder
                .tooltip(format!("NoteCraft ({local_api_url})"))
                .on_menu_event(move |app, event| match event.id.as_ref() {
                    "show" => {
                        if let Some(win) = app.get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.set_focus();
                        }
                    }
                    "bubble" => {
                        let app_handle = app.clone();
                        rt_handle.spawn(async move {
                            let _ = toggle_floating_bubble(app_handle).await;
                        });
                    }
                    "sync" => {
                        let s = tray_sync.clone();
                        rt_handle.spawn(async move {
                            s.sync_now().await;
                        });
                    }
                    "check_updates" => {
                        let u = tray_updater.clone();
                        let app_handle = app.clone();
                        rt_handle.spawn(async move {
                            let st = u.check_for_updates().await;
                            if st.update_available {
                                if let Some(win) = app_handle.get_webview_window("main") {
                                    let _ = win.show();
                                    let _ = win.set_focus();
                                }
                            }
                        });
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        if let Some(win) = tray.app_handle().get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.set_focus();
                        }
                    }
                })
                .build(app)?;

            log_line(&log_path, "setup() completed successfully");
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" || window.label() == "bubble" {
                    let _ = window.hide();
                    api.prevent_close();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_local_api_url,
            get_or_create_desktop_session,
            get_sync_status,
            sync_now,
            get_desktop_settings,
            update_desktop_settings,
            remote_login,
            remote_logout,
            pop_out_note,
            toggle_floating_bubble,
            get_update_status,
            check_desktop_updates,
            install_desktop_update
        ])
        .run(tauri::generate_context!());

    if let Err(err) = app_result {
        let path = log_target
            .lock()
            .map(|g| g.clone())
            .unwrap_or(fallback_log);
        log_line(&path, &format!("FATAL run() error: {err}"));
        panic!("error while running NoteCraft desktop application: {err}");
    }
}
