mod config;
mod sync;

use notecraft_server::build_router_with_attachments;
use notecraft_server::db::init_pool;
use std::path::PathBuf;
use std::sync::Arc;
use sync::{DesktopSettings, DesktopSyncStatus, SyncEngine, UpdateDesktopSettingsInput};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Manager, State, WebviewUrl, WindowEvent};
use tokio::net::TcpListener;

struct DesktopState {
    sync: Arc<SyncEngine>,
    active_local_port: u16,
    _runtime: Arc<tokio::runtime::Runtime>,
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

pub fn run() {
    let runtime = Arc::new(
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("failed to build tokio runtime"),
    );

    tauri::Builder::default()
        .setup(move |app| {
            let app_data_dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| PathBuf::from("./data"));
            std::fs::create_dir_all(&app_data_dir)?;

            let db_path = app_data_dir.join("notecraft.db");
            let attachments_dir = app_data_dir.join("attachments");
            std::fs::create_dir_all(&attachments_dir)?;
            let config_path = app_data_dir.join("desktop-config.json");
            let cfg = config::DesktopConfig::load(&config_path);

            let db_url = format!("sqlite://{}?mode=rwc", db_path.to_string_lossy());
            let pool = runtime.block_on(init_pool(&db_url))?;

            let static_dir = resolve_frontend_dist(app.handle());
            let router = build_router_with_attachments(
                pool.clone(),
                static_dir.as_deref(),
                attachments_dir,
            );

            let listener = runtime.block_on(async {
                match TcpListener::bind(("127.0.0.1", cfg.local_port)).await {
                    Ok(l) => Ok(l),
                    Err(_) => TcpListener::bind(("127.0.0.1", 0)).await,
                }
            })?;
            let local_port = listener.local_addr()?.port();
            let local_api_url = format!("http://127.0.0.1:{local_port}");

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

            app.manage(DesktopState {
                sync: sync_engine.clone(),
                active_local_port: local_port,
                _runtime: runtime.clone(),
            });

            // Point the main window at the embedded loopback HTTP server
            if let Some(win) = app.get_webview_window("main") {
                if let Ok(url) = local_api_url.parse::<tauri::Url>() {
                    let _ = win.navigate(url);
                }
                let _ = WebviewUrl::External(local_api_url.parse().unwrap());
                if cfg.start_minimized {
                    let _ = win.hide();
                }
            }

            // System Tray
            let show_item = MenuItem::with_id(app, "show", "Open NoteCraft", true, None::<&str>)?;
            let sync_item = MenuItem::with_id(app, "sync", "Sync Now", true, None::<&str>)?;
            let api_item = MenuItem::with_id(
                app,
                "api_info",
                format!("Local API: {local_api_url}"),
                false,
                None::<&str>,
            )?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_item, &sync_item, &api_item, &quit_item])?;

            let tray_sync = sync_engine.clone();
            let rt_handle = runtime.handle().clone();
            let _tray = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip(format!("NoteCraft ({local_api_url})"))
                .on_menu_event(move |app, event| match event.id.as_ref() {
                    "show" => {
                        if let Some(win) = app.get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.set_focus();
                        }
                    }
                    "sync" => {
                        let s = tray_sync.clone();
                        rt_handle.spawn(async move {
                            s.sync_now().await;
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

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let _ = window.hide();
                api.prevent_close();
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_sync_status,
            sync_now,
            get_desktop_settings,
            update_desktop_settings,
            remote_login,
            remote_logout
        ])
        .run(tauri::generate_context!())
        .expect("error while running NoteCraft desktop application");
}
