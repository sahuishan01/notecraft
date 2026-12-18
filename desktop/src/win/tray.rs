use crate::core::config::{
    config_file_path, load_config_from, remove_sticky_layout, save_config_to, set_note_compacted,
    track_opened_note, upsert_sticky_layout, DesktopConfig, StickyWindowConfig,
};
use crate::core::models::{
    AppUpdateCheck, DesktopError, Item, WorkspaceLockStatus,
};
use crate::core::sync::{
    build_bubble_panel_items, build_bubble_tasks, list_workspaces, resolve_active_workspace,
    root_workspace_for_item, workspace_is_locked, BubblePanelItem, BubbleTaskPanelItem,
    DesktopApiClient,
};
use crate::win::autostart::{is_autostart_enabled, set_autostart};
use crate::win::bubble_panel_win::{
    create_bubble_panel, update_bubble_panel, BubbleTaskTogglePayload,
};
use crate::win::bubble_win::{create_bubble_dock, get_work_area, update_bubble_dock, BubbleEntry};
use crate::win::dialogs::{
    prompt_create_workspace, prompt_customize_widget, prompt_login, prompt_pick_note,
    prompt_select_workspace, prompt_workspace_unlock, PickNoteResult, WorkspaceSelectAction,
};
use crate::win::http::WinHttpTransport;
use crate::win::sticky_win::{
    compact_and_close_sticky, create_sticky_window, set_sticky_status, sync_remote_item,
    wipe_and_close_sticky, StickySavePayload,
};
use crate::win::updater::download_and_launch_installer;
use crate::win::vault::{clear_vault_session, load_vault_session, save_vault_session, VaultSession};
use crate::win::widget_win::{
    create_or_show_widget, update_widget, WidgetLayoutUpdate, ACTION_LOCK_ALL, ACTION_NEW_NOTE,
    ACTION_SEARCH, ACTION_STICKY_PAD, ACTION_TODAY,
};
use crate::win::{
    copy_utf16_into, open_url_in_browser, today_local_iso, trim_working_set, utf16,
};
use std::collections::HashMap;
use std::sync::Once;
use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT,
};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NIN_BALLOONUSERCLICK, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    DispatchMessageW, GetCursorPos, GetMessageW, GetWindowLongPtrW, KillTimer, LoadIconW,
    MessageBoxW, PostMessageW, PostQuitMessage, RegisterClassExW, SetForegroundWindow,
    SetTimer, SetWindowLongPtrW, TrackPopupMenu, TranslateMessage, GWLP_USERDATA, IDYES,
    IDI_APPLICATION, MB_ICONINFORMATION, MB_YESNO, MF_CHECKED, MF_POPUP, MF_SEPARATOR,
    MF_STRING, MF_UNCHECKED, MSG, TPM_BOTTOMALIGN, TPM_RIGHTBUTTON, WM_CREATE, WM_DESTROY,
    WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_RBUTTONUP, WM_TIMER, WNDCLASSEXW,
};

pub const WM_APP_TRAY: u32 = 0x8001;
pub const WM_APP_JOB_DONE: u32 = 0x8002;
pub const WM_APP_WIDGET_ACTION: u32 = 0x8003;
pub const WM_APP_TOGGLE_WIDGET_TOP: u32 = 0x8004;
pub const WM_APP_HIDE_WIDGET: u32 = 0x8005;
pub const WM_APP_WIDGET_LAYOUT_CHANGED: u32 = 0x8006;
pub const WM_APP_SAVE_STICKY: u32 = 0x8007;
pub const WM_APP_STICKY_CLOSED: u32 = 0x8008;
pub const WM_APP_STICKY_LAYOUT_CHANGED: u32 = 0x8009;
pub const WM_APP_RELOCK_WORKSPACE_FROM_STICKY: u32 = 0x800A;
pub const WM_APP_SWITCH_WORKSPACE: u32 = 0x800B;
pub const WM_APP_WIDGET_COMPACT: u32 = 0x800C;
pub const WM_APP_STICKY_COMPACT: u32 = 0x800D;
pub const WM_APP_BUBBLE_CLICK_HUB: u32 = 0x800E;
pub const WM_APP_BUBBLE_CLICK_NOTE: u32 = 0x800F;
pub const WM_APP_BUBBLE_CLOSE_NOTE: u32 = 0x8010;
pub const WM_APP_BUBBLE_CONTEXT: u32 = 0x8011;
pub const WM_APP_BUBBLE_MOVED: u32 = 0x8012;
pub const WM_APP_BUBBLE_HIDE_DOCK: u32 = 0x8013;
pub const WM_APP_BUBBLE_CLICK_MANAGE: u32 = 0x8014;
pub const WM_APP_BUBBLE_OPEN_NOTE: u32 = 0x8015;
pub const WM_APP_BUBBLE_NEW_STICKY: u32 = 0x8016;
pub const WM_APP_BUBBLE_CLOSE_ALL_NOTES: u32 = 0x8017;
pub const WM_APP_BUBBLE_HIDE_PANEL: u32 = 0x8018;
pub const WM_APP_TOGGLE_NOTE_STICKY: u32 = 0x8019;
pub const WM_APP_BUBBLE_TOGGLE_TASK: u32 = 0x801A;
pub const WM_APP_BUBBLE_PANEL_LAYOUT_CHANGED: u32 = 0x801B;

const WM_HOTKEY_MSG: u32 = 0x0312;
const HOTKEY_NEW_STICKY: i32 = 1;
const HOTKEY_TOGGLE_PANEL: i32 = 2;
const HOTKEY_LOCK_ALL: i32 = 3;

const TIMER_REFRESH: usize = 10;
const TIMER_OTA_STARTUP: usize = 11;

const MENU_SHOW_WIDGET: usize = 4001;
const MENU_WIDGET_TOP: usize = 4002;
const MENU_OPEN_BROWSER: usize = 4003;
const MENU_NEW_STICKY: usize = 4004;
const MENU_PICK_STICKY: usize = 4005;
const MENU_TODAY_STICKY: usize = 4006;
const MENU_LOCK_ALL: usize = 4007;
const MENU_AUTOSTART: usize = 4008;
const MENU_CUSTOMIZE_WIDGET: usize = 4009;
const MENU_CHECK_UPDATES: usize = 4010;
const MENU_SIGN_IN_OUT: usize = 4011;
const MENU_EXIT: usize = 4012;
const MENU_NEW_WORKSPACE: usize = 4013;
const MENU_TOGGLE_BUBBLES: usize = 4014;
const MENU_TOGGLE_HOTKEYS: usize = 4015;
const MENU_WS_BASE: usize = 5000;
const MENU_WS_RELOCK_BASE: usize = 6000;

static REGISTER_TRAY: Once = Once::new();
const TRAY_CLASS: &str = "NoteCraftTrayHost";

enum JobResult {
    AuthVerified(Vec<Item>, Vec<WorkspaceLockStatus>),
    Unauthorized,
    Refreshed(Result<(Vec<Item>, Vec<WorkspaceLockStatus>), DesktopError>),
    StickySaved(String, Result<Item, DesktopError>),
    StickyToggled(String, Result<Item, DesktopError>),
    TaskToggled(String, Result<Item, DesktopError>),
    StickyCreated(Result<Item, DesktopError>, bool),
    DailyReady(Result<(Item, Vec<Item>), DesktopError>),
    WorkspaceRelocked(Result<(), DesktopError>),
    UpdateChecked(bool, Result<AppUpdateCheck, DesktopError>),
    UpdateLaunched(Result<(), DesktopError>),
}

struct TrayState {
    config: DesktopConfig,
    session: Option<VaultSession>,
    items: Vec<Item>,
    locks: Vec<WorkspaceLockStatus>,
    widget_hwnd: HWND,
    bubble_hwnd: HWND,
    bubble_panel_hwnd: HWND,
    sticky_hwnds: HashMap<String, HWND>,
    sticky_restored_once: bool,
    pending_update: Option<AppUpdateCheck>,
    menu_workspace_ids: Vec<String>,
    menu_relock_ws_ids: Vec<String>,
}

impl TrayState {
    fn server_url(&self) -> &str {
        self.session
            .as_ref()
            .map(|s| s.server_url.as_str())
            .unwrap_or(&self.config.server_url)
    }

    fn username(&self) -> &str {
        self.session
            .as_ref()
            .map(|s| s.username.as_str())
            .unwrap_or("")
    }

    fn token(&self) -> Option<&str> {
        self.session.as_ref().map(|s| s.token.as_str())
    }

    fn save_config(&self) {
        let _ = save_config_to(&config_file_path(), &self.config);
    }

    fn lock_counts(&self) -> (usize, usize) {
        let total = self.locks.iter().filter(|l| l.is_locked).count();
        let locked_now = self
            .locks
            .iter()
            .filter(|l| l.is_locked && !l.is_unlocked)
            .count();
        (locked_now, total)
    }

    fn active_ws_info(&self) -> (Option<String>, Option<String>, bool) {
        match resolve_active_workspace(
            &self.items,
            &self.locks,
            self.config.last_workspace_id.as_deref(),
        ) {
            Some(ws) => {
                let title = if ws.title.trim().is_empty() {
                    "Untitled Workspace".to_string()
                } else {
                    ws.title.clone()
                };
                let locked = workspace_is_locked(&self.locks, &ws.id);
                (Some(ws.id.clone()), Some(title), locked)
            }
            None => (None, None, false),
        }
    }

    fn build_bubble_entries(&self) -> Vec<BubbleEntry> {
        let mut ordered_ids: Vec<String> = Vec::new();
        for id in &self.config.opened_note_ids {
            if !ordered_ids.iter().any(|x| x == id) {
                ordered_ids.push(id.clone());
            }
        }
        for id in &self.config.compacted_note_ids {
            if !ordered_ids.iter().any(|x| x == id) {
                ordered_ids.push(id.clone());
            }
        }
        for id in self.sticky_hwnds.keys() {
            if !ordered_ids.iter().any(|x| x == id) {
                ordered_ids.push(id.clone());
            }
        }

        let mut entries = Vec::new();
        for id in ordered_ids {
            let Some(item) = self
                .items
                .iter()
                .find(|i| i.id == id && !i.is_archived && i.item_type != "workspace" && i.item_type != "folder")
            else {
                continue;
            };
            let ws_id = root_workspace_for_item(&self.items, &item.id);
            if let Some(ref wid) = ws_id {
                if workspace_is_locked(&self.locks, wid) {
                    continue;
                }
            }
            let ws_title = ws_id
                .as_deref()
                .and_then(|wid| self.items.iter().find(|i| i.id == wid))
                .map(|w| w.title.trim().to_string())
                .filter(|t| !t.is_empty())
                .unwrap_or_else(|| "Workspace".to_string());
            entries.push(BubbleEntry {
                item_id: item.id.clone(),
                title: if item.title.trim().is_empty() {
                    "Untitled Note".to_string()
                } else {
                    item.title.clone()
                },
                workspace_title: ws_title,
                is_expanded: self.sticky_hwnds.contains_key(&item.id),
                dirty: false,
            });
            if entries.len() >= 6 {
                break;
            }
        }
        entries
    }

    fn build_bubble_panel_entries(&self) -> Vec<BubblePanelItem> {
        let open_window_ids: Vec<String> = self.sticky_hwnds.keys().cloned().collect();
        let mut bubble_ids: Vec<String> = self.config.opened_note_ids.clone();
        for id in &self.config.compacted_note_ids {
            if !bubble_ids.iter().any(|x| x == id) {
                bubble_ids.push(id.clone());
            }
        }
        build_bubble_panel_items(&self.items, &self.locks, &open_window_ids, &bubble_ids)
    }

    fn build_bubble_task_entries(&self) -> Vec<BubbleTaskPanelItem> {
        build_bubble_tasks(&self.items, &self.locks)
    }
}

unsafe fn sync_global_hotkeys(hwnd: HWND, enabled: bool) {
    let _ = UnregisterHotKey(hwnd, HOTKEY_NEW_STICKY);
    let _ = UnregisterHotKey(hwnd, HOTKEY_TOGGLE_PANEL);
    let _ = UnregisterHotKey(hwnd, HOTKEY_LOCK_ALL);
    if enabled {
        let mods = MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT;
        let _ = RegisterHotKey(hwnd, HOTKEY_NEW_STICKY, mods, 'N' as u32);
        let _ = RegisterHotKey(hwnd, HOTKEY_TOGGLE_PANEL, mods, 'B' as u32);
        let _ = RegisterHotKey(hwnd, HOTKEY_LOCK_ALL, mods, 'L' as u32);
    }
}

unsafe fn close_bubble_panel(state: &mut TrayState) {
    if !state.bubble_panel_hwnd.is_null() {
        DestroyWindow(state.bubble_panel_hwnd);
        state.bubble_panel_hwnd = std::ptr::null_mut();
    }
}

unsafe fn sync_bubble_dock(tray_hwnd: HWND, state: &mut TrayState) {
    let entries = state.build_bubble_entries();
    let (locked_now, _) = state.lock_counts();
    let widget_visible = !state.widget_hwnd.is_null();
    let anchor_left = state.config.bubble_anchor_side == "left";

    if !state.bubble_panel_hwnd.is_null() {
        if state.session.is_none() || !state.config.bubbles_enabled {
            close_bubble_panel(state);
        } else {
            let (ws_id, ws_title, _) = state.active_ws_info();
            let panel_entries = state.build_bubble_panel_entries();
            let task_entries = state.build_bubble_task_entries();
            update_bubble_panel(
                state.bubble_panel_hwnd,
                ws_id,
                ws_title.unwrap_or_else(|| "Workspace".to_string()),
                panel_entries,
                task_entries,
            );
        }
    }
    let panel_visible = !state.bubble_panel_hwnd.is_null();

    if state.config.bubbles_enabled {
        if state.bubble_hwnd.is_null() {
            state.bubble_hwnd = create_bubble_dock(
                tray_hwnd,
                state.config.bubble_anchor_y,
                anchor_left,
                locked_now,
                widget_visible,
                panel_visible,
                entries,
            );
        } else {
            update_bubble_dock(
                state.bubble_hwnd,
                true,
                anchor_left,
                locked_now,
                widget_visible,
                panel_visible,
                entries,
            );
        }
    } else if !state.bubble_hwnd.is_null() {
        update_bubble_dock(
            state.bubble_hwnd,
            false,
            anchor_left,
            locked_now,
            widget_visible,
            false,
            Vec::new(),
        );
    }
}

fn sync_active_workspace_selection(state: &mut TrayState) {
    if let Some(ws) = resolve_active_workspace(
        &state.items,
        &state.locks,
        state.config.last_workspace_id.as_deref(),
    ) {
        if state.config.last_workspace_id.as_deref() != Some(ws.id.as_str()) {
            state.config.last_workspace_id = Some(ws.id.clone());
            state.save_config();
        }
    }
}

fn ensure_tray_class(hinst: HINSTANCE) {
    REGISTER_TRAY.call_once(|| {
        let cls = utf16(TRAY_CLASS);
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(tray_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: std::ptr::null_mut(),
            hCursor: std::ptr::null_mut(),
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: cls.as_ptr(),
            hIconSm: std::ptr::null_mut(),
        };
        unsafe {
            RegisterClassExW(&wc);
        }
    });
}

pub fn run_tray_loop() -> Result<(), String> {
    unsafe {
        let hinst = GetModuleHandleW(std::ptr::null());
        ensure_tray_class(hinst);
        let cls = utf16(TRAY_CLASS);
        let title = utf16("NoteCraft Tray Host");
        let hwnd = CreateWindowExW(
            0,
            cls.as_ptr(),
            title.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinst,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            return Err("Failed creating NoteCraft tray window".into());
        }

        let mut cfg = load_config_from(&config_file_path());
        if is_autostart_enabled() != cfg.autostart_on_boot {
            cfg.autostart_on_boot = is_autostart_enabled();
        }
        let session = load_vault_session();

        let mut hicon = LoadIconW(hinst, 1 as _);
        if hicon.is_null() {
            hicon = LoadIconW(std::ptr::null_mut(), IDI_APPLICATION);
        }

        let state = Box::new(TrayState {
            config: cfg,
            session,
            items: Vec::new(),
            locks: Vec::new(),
            widget_hwnd: std::ptr::null_mut(),
            bubble_hwnd: std::ptr::null_mut(),
            bubble_panel_hwnd: std::ptr::null_mut(),
            sticky_hwnds: HashMap::new(),
            sticky_restored_once: false,
            pending_update: None,
            menu_workspace_ids: Vec::new(),
            menu_relock_ws_ids: Vec::new(),
        });
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(state) as isize);

        add_tray_icon(hwnd, hicon);
        SetTimer(hwnd, TIMER_REFRESH, 120_000, None);
        SetTimer(hwnd, TIMER_OTA_STARTUP, 4_000, None);

        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut TrayState;
        if !ptr.is_null() {
            let st = &mut *ptr;
            sync_global_hotkeys(hwnd, st.config.hotkeys_enabled);
            if st.config.widget.enabled {
                let (locked_now, total) = st.lock_counts();
                let (_, ws_title, ws_locked) = st.active_ws_info();
                st.widget_hwnd = create_or_show_widget(
                    hwnd,
                    &st.config.widget,
                    st.username(),
                    ws_title.as_deref(),
                    ws_locked,
                    locked_now,
                    total,
                );
            }
            sync_bubble_dock(hwnd, st);
            if st.session.is_some() {
                spawn_auth_verify_and_load(hwnd, st);
            } else {
                show_tray_balloon(
                    hwnd,
                    "NoteCraft Ready",
                    "Click the tray icon or right-click to sign in and pin sticky notes.",
                );
                trim_working_set();
            }
        }

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        Ok(())
    }
}

unsafe fn add_tray_icon(hwnd: HWND, hicon: windows_sys::Win32::UI::WindowsAndMessaging::HICON) {
    let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = 1;
    nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    nid.uCallbackMessage = WM_APP_TRAY;
    nid.hIcon = hicon;
    copy_utf16_into(&mut nid.szTip, "NoteCraft Desktop Companion");
    Shell_NotifyIconW(NIM_ADD, &nid);
}

unsafe fn remove_tray_icon(hwnd: HWND) {
    let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = 1;
    Shell_NotifyIconW(NIM_DELETE, &nid);
}

unsafe fn show_tray_balloon(hwnd: HWND, title: &str, body: &str) {
    let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = 1;
    nid.uFlags = NIF_INFO;
    nid.dwInfoFlags = NIIF_INFO;
    nid.Anonymous.uTimeout = 5000;
    copy_utf16_into(&mut nid.szInfoTitle, title);
    copy_utf16_into(&mut nid.szInfo, body);
    Shell_NotifyIconW(NIM_MODIFY, &nid);
}

fn spawn_job(tray_hwnd: HWND, work: impl FnOnce() -> JobResult + Send + 'static) {
    let hwnd_val = tray_hwnd as usize;
    std::thread::spawn(move || {
        let outcome = work();
        unsafe {
            PostMessageW(
                hwnd_val as HWND,
                WM_APP_JOB_DONE,
                0,
                Box::into_raw(Box::new(outcome)) as isize,
            );
        }
    });
}

fn spawn_auth_verify_and_load(tray_hwnd: HWND, state: &TrayState) {
    let Some(sess) = state.session.clone() else {
        return;
    };
    spawn_job(tray_hwnd, move || {
        let transport = WinHttpTransport;
        let client = DesktopApiClient::new(&sess.server_url, Some(&sess.token), &transport);
        match client.me() {
            Ok(me) if me.authenticated => {
                let items = client.list_items().unwrap_or_default();
                let locks = client.list_workspace_locks().unwrap_or_default();
                JobResult::AuthVerified(items, locks)
            }
            Ok(_) | Err(DesktopError::Unauthorized) => JobResult::Unauthorized,
            Err(err) => JobResult::Refreshed(Err(err)),
        }
    });
}

fn spawn_refresh(tray_hwnd: HWND, state: &TrayState) {
    let Some(sess) = state.session.clone() else {
        return;
    };
    spawn_job(tray_hwnd, move || {
        let transport = WinHttpTransport;
        let client = DesktopApiClient::new(&sess.server_url, Some(&sess.token), &transport);
        match client.list_items() {
            Ok(items) => {
                let locks = client.list_workspace_locks().unwrap_or_default();
                JobResult::Refreshed(Ok((items, locks)))
            }
            Err(err) => JobResult::Refreshed(Err(err)),
        }
    });
}

fn ensure_logged_in(tray_hwnd: HWND, state: &mut TrayState) -> bool {
    if state.session.is_some() {
        return true;
    }
    let Some(creds) = prompt_login(state.widget_hwnd, state.server_url()) else {
        return false;
    };
    let transport = WinHttpTransport;
    let mut client = DesktopApiClient::new(&creds.server_url, None, &transport);
    match client.login(&creds.username, &creds.password) {
        Ok(user) => {
            if let Some(tok) = user.token {
                let session = VaultSession {
                    server_url: creds.server_url.clone(),
                    username: user.username,
                    token: tok,
                };
                if let Err(err) = save_vault_session(&session) {
                    unsafe { show_tray_balloon(tray_hwnd, "Vault Warning", &err) };
                }
                state.config.server_url = creds.server_url;
                state.save_config();
                state.session = Some(session);
                spawn_refresh(tray_hwnd, state);
                return true;
            }
            false
        }
        Err(err) => {
            unsafe { show_tray_balloon(tray_hwnd, "Sign In Failed", &err.to_string()) };
            false
        }
    }
}

fn open_or_focus_sticky(tray_hwnd: HWND, state: &mut TrayState, item: &Item) {
    open_or_focus_sticky_with_dock(tray_hwnd, state, item, false);
}

fn open_or_focus_sticky_with_dock(
    tray_hwnd: HWND,
    state: &mut TrayState,
    item: &Item,
    dock_beside_bubble: bool,
) {
    track_opened_note(&mut state.config, &item.id);
    set_note_compacted(&mut state.config, &item.id, false);

    if let Some(&existing) = state.sticky_hwnds.get(&item.id) {
        if !existing.is_null() {
            state.save_config();
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::ShowWindow(
                    existing,
                    windows_sys::Win32::UI::WindowsAndMessaging::SW_RESTORE,
                );
                SetForegroundWindow(existing);
                sync_bubble_dock(tray_hwnd, state);
            }
            return;
        }
    }

    let ws_id = root_workspace_for_item(&state.items, &item.id);
    let ws_title = ws_id.as_ref().and_then(|id| {
        state
            .items
            .iter()
            .find(|i| &i.id == id)
            .map(|w| w.title.clone())
    });
    let offset = (state.sticky_hwnds.len() as i32) * 28;
    let work = get_work_area();
    let anchor_left = state.config.bubble_anchor_side == "left";
    let mut layout = state
        .config
        .stickies
        .iter()
        .find(|s| s.item_id == item.id)
        .cloned()
        .unwrap_or_else(|| {
            let w = 380;
            let h = 380;
            if dock_beside_bubble {
                StickyWindowConfig {
                    item_id: item.id.clone(),
                    x: if anchor_left {
                        (work.left + 74).min((work.right - w - 12).max(work.left + 12))
                    } else {
                        (work.right - w - 74).max(work.left + 12)
                    },
                    y: state
                        .config
                        .bubble_anchor_y
                        .clamp(work.top + 12, (work.bottom - h - 12).max(work.top + 12)),
                    width: w,
                    height: h,
                    always_on_top: true,
                    opacity_pct: 100,
                    compact_chrome: false,
                }
            } else {
                StickyWindowConfig {
                    item_id: item.id.clone(),
                    x: (360 + offset).clamp(work.left + 12, (work.right - w - 74).max(work.left + 12)),
                    y: (80 + offset).clamp(work.top + 12, (work.bottom - h - 12).max(work.top + 12)),
                    width: w,
                    height: h,
                    always_on_top: true,
                    opacity_pct: 100,
                    compact_chrome: false,
                }
            }
        });
    if dock_beside_bubble {
        layout.x = if anchor_left {
            (work.left + 74).min((work.right - layout.width - 12).max(work.left + 12))
        } else {
            (work.right - layout.width - 74).max(work.left + 12)
        };
        layout.y = state
            .config
            .bubble_anchor_y
            .clamp(work.top + 12, (work.bottom - layout.height - 12).max(work.top + 12));
    }
    upsert_sticky_layout(&mut state.config, layout.clone());
    state.save_config();

    let hwnd = create_sticky_window(tray_hwnd, state.server_url(), item, ws_id, ws_title, &layout);
    state.sticky_hwnds.insert(item.id.clone(), hwnd);
    unsafe { sync_bubble_dock(tray_hwnd, state) };
}

unsafe fn open_note_from_bubble(tray_hwnd: HWND, state: &mut TrayState, item_id: &str) {
    if !ensure_logged_in(tray_hwnd, state) {
        return;
    }
    if let Some(ws_id) = root_workspace_for_item(&state.items, item_id) {
        if workspace_is_locked(&state.locks, &ws_id)
            && !unlock_workspace_interactive(tray_hwnd, state, &ws_id)
        {
            return;
        }
    }
    if let Some(item) = state.items.iter().find(|i| i.id == item_id).cloned() {
        open_or_focus_sticky_with_dock(tray_hwnd, state, &item, true);
    }
}

unsafe fn compact_sticky_to_bubble(tray_hwnd: HWND, state: &mut TrayState, item_id: &str) {
    set_note_compacted(&mut state.config, item_id, true);
    track_opened_note(&mut state.config, item_id);
    state.config.bubbles_enabled = true;
    state.save_config();
    if let Some(shwnd) = state.sticky_hwnds.remove(item_id) {
        if !shwnd.is_null() {
            compact_and_close_sticky(shwnd);
        }
    }
    sync_bubble_dock(tray_hwnd, state);
}

fn unlock_workspace_interactive(
    tray_hwnd: HWND,
    state: &mut TrayState,
    ws_id: &str,
) -> bool {
    let Some(lock) = state.locks.iter().find(|l| l.workspace_id == ws_id).cloned() else {
        return true;
    };
    if !lock.is_locked || lock.is_unlocked {
        return true;
    }
    let Some((password, recovery)) =
        prompt_workspace_unlock(state.widget_hwnd, &lock.title, lock.is_owner)
    else {
        return false;
    };
    let Some(sess) = state.session.clone() else {
        return false;
    };
    let transport = WinHttpTransport;
    let client = DesktopApiClient::new(&sess.server_url, Some(&sess.token), &transport);
    match client.unlock_workspace(ws_id, &password, recovery) {
        Ok(status) => {
            if let Some(slot) = state.locks.iter_mut().find(|l| l.workspace_id == ws_id) {
                *slot = status;
            }
            spawn_refresh(tray_hwnd, state);
            true
        }
        Err(err) => {
            unsafe {
                show_tray_balloon(tray_hwnd, "Unlock Failed", &err.to_string());
            }
            false
        }
    }
}

fn create_workspace_interactive(tray_hwnd: HWND, state: &mut TrayState) -> Option<String> {
    if !ensure_logged_in(tray_hwnd, state) {
        return None;
    }
    let title = prompt_create_workspace(state.widget_hwnd)?;
    let sess = state.session.clone()?;
    let transport = WinHttpTransport;
    let client = DesktopApiClient::new(&sess.server_url, Some(&sess.token), &transport);
    match client.create_workspace(&title) {
        Ok(ws) => {
            let ws_id = ws.id.clone();
            state.items.push(ws);
            state.config.last_workspace_id = Some(ws_id.clone());
            state.save_config();
            unsafe { refresh_widget_and_stickies(tray_hwnd, state) };
            Some(ws_id)
        }
        Err(err) => {
            unsafe {
                show_tray_balloon(tray_hwnd, "Workspace Create Failed", &err.to_string());
            }
            None
        }
    }
}

fn ensure_target_workspace_unlocked(
    tray_hwnd: HWND,
    state: &mut TrayState,
    override_ws_id: Option<&str>,
) -> Option<String> {
    if !ensure_logged_in(tray_hwnd, state) {
        return None;
    }
    let ws_id = if let Some(explicit) = override_ws_id {
        explicit.to_string()
    } else if let Some(ws) = resolve_active_workspace(
        &state.items,
        &state.locks,
        state.config.last_workspace_id.as_deref(),
    ) {
        ws.id.clone()
    } else {
        return create_workspace_interactive(tray_hwnd, state);
    };

    if state.config.last_workspace_id.as_deref() != Some(ws_id.as_str()) {
        state.config.last_workspace_id = Some(ws_id.clone());
        state.save_config();
    }
    if workspace_is_locked(&state.locks, &ws_id) && !unlock_workspace_interactive(tray_hwnd, state, &ws_id) {
        return None;
    }
    unsafe { refresh_widget_and_stickies(tray_hwnd, state) };
    Some(ws_id)
}

fn handle_switch_workspace(tray_hwnd: HWND, state: &mut TrayState) {
    if !ensure_logged_in(tray_hwnd, state) {
        return;
    }
    let workspaces = list_workspaces(&state.items);
    if workspaces.is_empty() {
        let _ = create_workspace_interactive(tray_hwnd, state);
        return;
    }
    let action = prompt_select_workspace(
        state.widget_hwnd,
        &workspaces,
        &state.locks,
        state.config.last_workspace_id.as_deref(),
    );
    match action {
        Some(WorkspaceSelectAction::SelectWorkspace(ws_id)) => {
            state.config.last_workspace_id = Some(ws_id.clone());
            state.save_config();
            if workspace_is_locked(&state.locks, &ws_id) {
                let _ = unlock_workspace_interactive(tray_hwnd, state, &ws_id);
            }
            unsafe { refresh_widget_and_stickies(tray_hwnd, state) };
        }
        Some(WorkspaceSelectAction::CreateNewWorkspace) => {
            let _ = create_workspace_interactive(tray_hwnd, state);
        }
        None => {}
    }
}

fn handle_sticky_picker(tray_hwnd: HWND, state: &mut TrayState) {
    if !ensure_logged_in(tray_hwnd, state) {
        return;
    }
    if list_workspaces(&state.items).is_empty() && create_workspace_interactive(tray_hwnd, state).is_none() {
        return;
    }

    loop {
        let workspaces = list_workspaces(&state.items);
        let active_id = state.config.last_workspace_id.clone().or_else(|| {
            resolve_active_workspace(&state.items, &state.locks, None).map(|w| w.id.clone())
        });
        match prompt_pick_note(
            state.widget_hwnd,
            &state.items,
            &workspaces,
            &state.locks,
            active_id.as_deref(),
        ) {
            Some(PickNoteResult::CreateWorkspaceRequested) => {
                if create_workspace_interactive(tray_hwnd, state).is_none() {
                    break;
                }
            }
            Some(PickNoteResult::ExistingNote { workspace_id, item_id }) => {
                state.config.last_workspace_id = Some(workspace_id);
                state.save_config();
                unsafe { refresh_widget_and_stickies(tray_hwnd, state) };
                if let Some(item) = state.items.iter().find(|i| i.id == item_id).cloned() {
                    open_or_focus_sticky(tray_hwnd, state, &item);
                }
                break;
            }
            Some(PickNoteResult::NewNote { workspace_id, title }) => {
                if ensure_target_workspace_unlocked(tray_hwnd, state, Some(&workspace_id)).is_some()
                {
                    create_note_in_selected_workspace_and_open_sticky(
                        tray_hwnd,
                        state,
                        workspace_id,
                        title,
                    );
                }
                break;
            }
            None => break,
        }
    }
}

fn create_note_in_selected_workspace_and_open_sticky(
    tray_hwnd: HWND,
    state: &TrayState,
    workspace_id: String,
    title: String,
) {
    let Some(sess) = state.session.clone() else {
        return;
    };
    spawn_job(tray_hwnd, move || {
        let transport = WinHttpTransport;
        let client = DesktopApiClient::new(&sess.server_url, Some(&sess.token), &transport);
        let res = client.create_note_in_workspace(&workspace_id, &title, &[]);
        JobResult::StickyCreated(res, true)
    });
}

fn handle_today_action(tray_hwnd: HWND, state: &mut TrayState) {
    let Some(ws_id) = ensure_target_workspace_unlocked(tray_hwnd, state, None) else {
        return;
    };
    let Some(sess) = state.session.clone() else {
        return;
    };
    let items_snapshot = state.items.clone();
    let date_str = today_local_iso();
    spawn_job(tray_hwnd, move || {
        let transport = WinHttpTransport;
        let client = DesktopApiClient::new(&sess.server_url, Some(&sess.token), &transport);
        JobResult::DailyReady(client.ensure_daily_note_in_workspace(&items_snapshot, &ws_id, &date_str))
    });
}

unsafe fn wipe_stickies_for_workspace(state: &mut TrayState, target_ws_id: Option<&str>) {
    let mut to_wipe = Vec::new();
    for item_id in state.sticky_hwnds.keys() {
        let ws = root_workspace_for_item(&state.items, item_id);
        let matches = match (target_ws_id, ws.as_deref()) {
            (Some(target), Some(item_ws)) => target == item_ws,
            (None, Some(item_ws)) => state
                .locks
                .iter()
                .any(|l| l.workspace_id == item_ws && l.is_locked),
            _ => false,
        };
        if matches {
            to_wipe.push(item_id.clone());
        }
    }
    for id in to_wipe {
        if let Some(hwnd) = state.sticky_hwnds.remove(&id) {
            wipe_and_close_sticky(hwnd);
        }
    }
}

unsafe fn refresh_widget_and_stickies(tray_hwnd: HWND, state: &mut TrayState) {
    sync_active_workspace_selection(state);
    let (locked_now, total) = state.lock_counts();
    let (_, ws_title, ws_locked) = state.active_ws_info();
    if !state.widget_hwnd.is_null() {
        update_widget(
            state.widget_hwnd,
            &state.config.widget,
            state.username(),
            ws_title.as_deref(),
            ws_locked,
            locked_now,
            total,
        );
    }

    // Wipe any open sticky windows belonging to locked workspaces immediately
    let mut locked_stickies = Vec::new();
    for item_id in state.sticky_hwnds.keys() {
        if let Some(ws_id) = root_workspace_for_item(&state.items, item_id) {
            if state
                .locks
                .iter()
                .any(|l| l.workspace_id == ws_id && l.is_locked && !l.is_unlocked)
            {
                locked_stickies.push(item_id.clone());
            }
        }
    }
    if !locked_stickies.is_empty() {
        for id in locked_stickies {
            if let Some(hwnd) = state.sticky_hwnds.remove(&id) {
                wipe_and_close_sticky(hwnd);
            }
        }
        show_tray_balloon(
            tray_hwnd,
            "Workspace Locked",
            "Sticky notes inside locked workspaces were cleared from memory.",
        );
    }

    for (item_id, &hwnd) in &state.sticky_hwnds {
        if let Some(item) = state.items.iter().find(|i| &i.id == item_id) {
            sync_remote_item(hwnd, item);
        }
    }

    if !state.sticky_restored_once {
        state.sticky_restored_once = true;
        let saved = state.config.stickies.clone();
        for layout in saved {
            if state
                .config
                .compacted_note_ids
                .iter()
                .any(|id| id == &layout.item_id)
            {
                continue;
            }
            if let Some(item) = state.items.iter().find(|i| i.id == layout.item_id).cloned() {
                if let Some(ws_id) = root_workspace_for_item(&state.items, &item.id) {
                    if workspace_is_locked(&state.locks, &ws_id) {
                        continue;
                    }
                }
                open_or_focus_sticky(tray_hwnd, state, &item);
            }
        }
        trim_working_set();
    }
    sync_bubble_dock(tray_hwnd, state);
}

unsafe fn show_tray_context_menu(hwnd: HWND, state: &mut TrayState) {
    let menu = CreatePopupMenu();
    let authed = state.session.is_some();

    let header_txt = if authed {
        format!("Signed in as @{}", state.username())
    } else {
        "Sign in to NoteCraft...".to_string()
    };
    AppendMenuW(menu, MF_STRING, MENU_SIGN_IN_OUT, utf16(&header_txt).as_ptr());
    AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());

    AppendMenuW(
        menu,
        MF_STRING | if !state.widget_hwnd.is_null() { MF_CHECKED } else { MF_UNCHECKED },
        MENU_SHOW_WIDGET,
        utf16("Show Desktop Widget").as_ptr(),
    );
    AppendMenuW(
        menu,
        MF_STRING | if state.config.bubbles_enabled { MF_CHECKED } else { MF_UNCHECKED },
        MENU_TOGGLE_BUBBLES,
        utf16("Show Edge Bubble Dock").as_ptr(),
    );
    AppendMenuW(
        menu,
        MF_STRING | if state.config.widget.always_on_top { MF_CHECKED } else { MF_UNCHECKED },
        MENU_WIDGET_TOP,
        utf16("Widget Always on Top").as_ptr(),
    );
    AppendMenuW(
        menu,
        MF_STRING,
        MENU_CUSTOMIZE_WIDGET,
        utf16("Customize Widget Actions...").as_ptr(),
    );
    AppendMenuW(
        menu,
        MF_STRING,
        MENU_OPEN_BROWSER,
        utf16("Open in Browser").as_ptr(),
    );
    AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());

    let (_, active_ws_title, _) = state.active_ws_info();
    let new_sticky_label = match active_ws_title {
        Some(ref t) => format!("New Sticky Note (in {t})"),
        None => "New Sticky Note...".to_string(),
    };
    AppendMenuW(
        menu,
        MF_STRING,
        MENU_NEW_STICKY,
        utf16(&new_sticky_label).as_ptr(),
    );
    AppendMenuW(
        menu,
        MF_STRING,
        MENU_PICK_STICKY,
        utf16("Pin Existing Note as Sticky...").as_ptr(),
    );
    AppendMenuW(
        menu,
        MF_STRING,
        MENU_TODAY_STICKY,
        utf16("Daily Note (Today)").as_ptr(),
    );

    state.menu_workspace_ids.clear();
    state.menu_relock_ws_ids.clear();
    let ws_sub = CreatePopupMenu();
    for (idx, ws) in list_workspaces(&state.items).iter().enumerate() {
        state.menu_workspace_ids.push(ws.id.clone());
        let is_selected = state.config.last_workspace_id.as_deref() == Some(ws.id.as_str());
        let lock_opt = state.locks.iter().find(|l| l.workspace_id == ws.id);
        let ws_name = if ws.title.trim().is_empty() {
            "Untitled Workspace"
        } else {
            &ws.title
        };
        let label = match lock_opt {
            Some(l) if l.is_locked && !l.is_unlocked => {
                format!("{ws_name} [Locked — Unlock & Use]")
            }
            Some(l) if l.is_locked && l.is_unlocked => format!("{ws_name} (Unlocked)"),
            _ => ws_name.to_string(),
        };
        AppendMenuW(
            ws_sub,
            MF_STRING | if is_selected { MF_CHECKED } else { MF_UNCHECKED },
            MENU_WS_BASE + idx,
            utf16(&label).as_ptr(),
        );
    }
    if !state.menu_workspace_ids.is_empty() {
        AppendMenuW(ws_sub, MF_SEPARATOR, 0, std::ptr::null());
    }
    for l in state.locks.iter().filter(|l| l.is_locked && l.is_unlocked) {
        let relock_idx = state.menu_relock_ws_ids.len();
        state.menu_relock_ws_ids.push(l.workspace_id.clone());
        AppendMenuW(
            ws_sub,
            MF_STRING,
            MENU_WS_RELOCK_BASE + relock_idx,
            utf16(&format!("Relock {}", l.title)).as_ptr(),
        );
    }
    AppendMenuW(
        ws_sub,
        MF_STRING,
        MENU_NEW_WORKSPACE,
        utf16("+ New Workspace...").as_ptr(),
    );
    AppendMenuW(
        menu,
        MF_POPUP,
        ws_sub as usize,
        utf16("Active Workspace & Locks").as_ptr(),
    );

    AppendMenuW(
        menu,
        MF_STRING,
        MENU_LOCK_ALL,
        utf16("Lock All Workspaces Now").as_ptr(),
    );
    AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());

    AppendMenuW(
        menu,
        MF_STRING | if state.config.autostart_on_boot { MF_CHECKED } else { MF_UNCHECKED },
        MENU_AUTOSTART,
        utf16("Start on Windows Boot").as_ptr(),
    );
    AppendMenuW(
        menu,
        MF_STRING | if state.config.hotkeys_enabled { MF_CHECKED } else { MF_UNCHECKED },
        MENU_TOGGLE_HOTKEYS,
        utf16("Global Hotkeys (Ctrl+Shift+N/B/L)").as_ptr(),
    );
    AppendMenuW(
        menu,
        MF_STRING,
        MENU_CHECK_UPDATES,
        utf16("Check for Updates...").as_ptr(),
    );
    if authed {
        AppendMenuW(
            menu,
            MF_STRING,
            MENU_SIGN_IN_OUT,
            utf16("Sign Out").as_ptr(),
        );
    }
    AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
    AppendMenuW(
        menu,
        MF_STRING,
        MENU_EXIT,
        utf16("Exit NoteCraft").as_ptr(),
    );

    let mut pt = POINT { x: 0, y: 0 };
    GetCursorPos(&mut pt);
    SetForegroundWindow(hwnd);
    let selected = TrackPopupMenu(
        menu,
        TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | windows_sys::Win32::UI::WindowsAndMessaging::TPM_RETURNCMD,
        pt.x,
        pt.y,
        0,
        hwnd,
        std::ptr::null(),
    );
    DestroyMenu(menu);

    if selected > 0 {
        handle_menu_command(hwnd, state, selected as usize);
    }
}

unsafe fn handle_menu_command(hwnd: HWND, state: &mut TrayState, cmd: usize) {
    if cmd >= MENU_WS_BASE && cmd < MENU_WS_BASE + state.menu_workspace_ids.len() {
        let ws_id = state.menu_workspace_ids[cmd - MENU_WS_BASE].clone();
        state.config.last_workspace_id = Some(ws_id.clone());
        state.save_config();
        if workspace_is_locked(&state.locks, &ws_id) {
            let _ = unlock_workspace_interactive(hwnd, state, &ws_id);
        }
        refresh_widget_and_stickies(hwnd, state);
        return;
    }
    if cmd >= MENU_WS_RELOCK_BASE && cmd < MENU_WS_RELOCK_BASE + state.menu_relock_ws_ids.len() {
        let ws_id = state.menu_relock_ws_ids[cmd - MENU_WS_RELOCK_BASE].clone();
        trigger_relock(hwnd, state, Some(ws_id));
        return;
    }

    match cmd {
        MENU_NEW_WORKSPACE => {
            let _ = create_workspace_interactive(hwnd, state);
        }
        MENU_SHOW_WIDGET => {
            toggle_widget_visibility(hwnd, state);
        }
        MENU_TOGGLE_BUBBLES => {
            state.config.bubbles_enabled = !state.config.bubbles_enabled;
            state.save_config();
            sync_bubble_dock(hwnd, state);
        }
        MENU_TOGGLE_HOTKEYS => {
            state.config.hotkeys_enabled = !state.config.hotkeys_enabled;
            state.save_config();
            sync_global_hotkeys(hwnd, state.config.hotkeys_enabled);
        }
        MENU_WIDGET_TOP => {
            toggle_widget_topmost(state);
        }
        MENU_CUSTOMIZE_WIDGET => {
            if let Some(new_actions) = prompt_customize_widget(state.widget_hwnd, &state.config.widget.actions) {
                state.config.widget.actions = new_actions;
                state.save_config();
                refresh_widget_and_stickies(hwnd, state);
            }
        }
        MENU_OPEN_BROWSER => {
            let (ws_id, _, _) = state.active_ws_info();
            if let Some(ws) = ws_id {
                open_url_in_browser(&format!("{}/?workspace={}", state.server_url(), ws));
            } else {
                open_url_in_browser(state.server_url());
            }
        }
        MENU_NEW_STICKY => {
            if let Some(ws_id) = ensure_target_workspace_unlocked(hwnd, state, None) {
                create_note_in_selected_workspace_and_open_sticky(
                    hwnd,
                    state,
                    ws_id,
                    "Quick Sticky".to_string(),
                );
            }
        }
        MENU_PICK_STICKY => {
            handle_sticky_picker(hwnd, state);
        }
        MENU_TODAY_STICKY => {
            handle_today_action(hwnd, state);
        }
        MENU_LOCK_ALL => {
            trigger_relock(hwnd, state, None);
        }
        MENU_AUTOSTART => {
            let next = !state.config.autostart_on_boot;
            match set_autostart(next) {
                Ok(()) => {
                    state.config.autostart_on_boot = next;
                    state.save_config();
                    show_tray_balloon(
                        hwnd,
                        "Startup Setting Updated",
                        if next {
                            "NoteCraft will start automatically when Windows boots."
                        } else {
                            "Removed NoteCraft from Windows startup."
                        },
                    );
                }
                Err(err) => show_tray_balloon(hwnd, "Autostart Error", &err),
            }
        }
        MENU_CHECK_UPDATES => {
            trigger_update_check(hwnd, state, true);
        }
        MENU_SIGN_IN_OUT => {
            if state.session.is_some() {
                wipe_stickies_for_workspace(state, None);
                for (_, shwnd) in state.sticky_hwnds.drain() {
                    wipe_and_close_sticky(shwnd);
                }
                clear_vault_session();
                state.session = None;
                state.items.clear();
                state.locks.clear();
                refresh_widget_and_stickies(hwnd, state);
                trim_working_set();
            } else {
                ensure_logged_in(hwnd, state);
            }
        }
        MENU_EXIT => {
            for (_, shwnd) in state.sticky_hwnds.drain() {
                wipe_and_close_sticky(shwnd);
            }
            if !state.widget_hwnd.is_null() {
                DestroyWindow(state.widget_hwnd);
                state.widget_hwnd = std::ptr::null_mut();
            }
            if !state.bubble_hwnd.is_null() {
                DestroyWindow(state.bubble_hwnd);
                state.bubble_hwnd = std::ptr::null_mut();
            }
            close_bubble_panel(state);
            DestroyWindow(hwnd);
        }
        _ => {}
    }
}

unsafe fn toggle_widget_visibility(tray_hwnd: HWND, state: &mut TrayState) {
    if state.widget_hwnd.is_null() {
        state.config.widget.enabled = true;
        let (locked_now, total) = state.lock_counts();
        let (_, ws_title, ws_locked) = state.active_ws_info();
        state.widget_hwnd = create_or_show_widget(
            tray_hwnd,
            &state.config.widget,
            state.username(),
            ws_title.as_deref(),
            ws_locked,
            locked_now,
            total,
        );
        state.save_config();
    } else {
        DestroyWindow(state.widget_hwnd);
        state.widget_hwnd = std::ptr::null_mut();
        state.config.widget.enabled = false;
        state.save_config();
        trim_working_set();
    }
    sync_bubble_dock(tray_hwnd, state);
}

unsafe fn toggle_widget_topmost(state: &mut TrayState) {
    state.config.widget.always_on_top = !state.config.widget.always_on_top;
    state.save_config();
    let (locked_now, total) = state.lock_counts();
    let (_, ws_title, ws_locked) = state.active_ws_info();
    if !state.widget_hwnd.is_null() {
        update_widget(
            state.widget_hwnd,
            &state.config.widget,
            state.username(),
            ws_title.as_deref(),
            ws_locked,
            locked_now,
            total,
        );
    }
}

unsafe fn trigger_relock(hwnd: HWND, state: &mut TrayState, single_ws: Option<String>) {
    wipe_stickies_for_workspace(state, single_ws.as_deref());
    for l in &mut state.locks {
        let matches = match single_ws.as_deref() {
            Some(target) => l.workspace_id == target,
            None => l.is_locked,
        };
        if matches {
            l.is_unlocked = false;
        }
    }
    refresh_widget_and_stickies(hwnd, state);
    let Some(sess) = state.session.clone() else {
        return;
    };
    spawn_job(hwnd, move || {
        let transport = WinHttpTransport;
        let client = DesktopApiClient::new(&sess.server_url, Some(&sess.token), &transport);
        let res = match single_ws {
            Some(ref ws) => client.relock_workspace(ws),
            None => client.relock_all_workspaces(),
        };
        JobResult::WorkspaceRelocked(res)
    });
}

fn trigger_update_check(hwnd: HWND, state: &TrayState, manual: bool) {
    let base_url = state.server_url().to_string();
    let token = state.token().map(|s| s.to_string());
    spawn_job(hwnd, move || {
        let transport = WinHttpTransport;
        let client = DesktopApiClient::new(&base_url, token.as_deref(), &transport);
        JobResult::UpdateChecked(manual, client.check_windows_update())
    });
}

unsafe fn prompt_and_install_update(hwnd: HWND, state: &mut TrayState, upd: AppUpdateCheck) {
    let msg = format!(
        "NoteCraft Desktop v{} is available.\n\n{}\n\nDownload, verify SHA-256, and install now?",
        upd.latest_version_name,
        if upd.release_notes.trim().is_empty() {
            "Click Yes to install silently."
        } else {
            upd.release_notes.trim()
        }
    );
    let rc = MessageBoxW(
        state.widget_hwnd,
        utf16(&msg).as_ptr(),
        utf16("NoteCraft Update Available").as_ptr(),
        MB_YESNO | MB_ICONINFORMATION,
    );
    if rc == IDYES {
        let base_url = state.server_url().to_string();
        let token = state.token().map(|s| s.to_string());
        spawn_job(hwnd, move || {
            JobResult::UpdateLaunched(download_and_launch_installer(
                &base_url,
                token.as_deref(),
                &upd,
            ))
        });
    }
}

unsafe fn toggle_bubble_panel(hwnd: HWND, state: &mut TrayState) {
    if state.bubble_panel_hwnd.is_null() {
        if ensure_logged_in(hwnd, state) {
            let (ws_id, ws_title, _) = state.active_ws_info();
            let panel_entries = state.build_bubble_panel_entries();
            let task_entries = state.build_bubble_task_entries();
            let anchor_left = state.config.bubble_anchor_side == "left";
            state.bubble_panel_hwnd = create_bubble_panel(
                hwnd,
                state.config.bubble_anchor_y,
                anchor_left,
                state.config.bubble_panel_width,
                state.config.bubble_panel_height,
                ws_id,
                ws_title.unwrap_or_else(|| "Workspace".to_string()),
                panel_entries,
                task_entries,
            );
        }
    } else {
        close_bubble_panel(state);
        trim_working_set();
    }
    sync_bubble_dock(hwnd, state);
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut TrayState;

    match msg {
        WM_APP_TRAY => {
            if !ptr.is_null() {
                let state = &mut *ptr;
                let event = (lparam as u32) & 0xFFFF;
                match event {
                    WM_LBUTTONUP | WM_LBUTTONDBLCLK => {
                        if state.session.is_none() {
                            ensure_logged_in(hwnd, state);
                        } else {
                            toggle_widget_visibility(hwnd, state);
                        }
                        return 0;
                    }
                    WM_RBUTTONUP => {
                        show_tray_context_menu(hwnd, state);
                        return 0;
                    }
                    NIN_BALLOONUSERCLICK => {
                        if let Some(upd) = state.pending_update.clone() {
                            prompt_and_install_update(hwnd, state, upd);
                        } else if state.widget_hwnd.is_null() {
                            toggle_widget_visibility(hwnd, state);
                        }
                        return 0;
                    }
                    _ => {}
                }
            }
        }
        WM_TIMER => {
            if !ptr.is_null() {
                let state = &mut *ptr;
                if wparam == TIMER_REFRESH && state.session.is_some() {
                    spawn_refresh(hwnd, state);
                } else if wparam == TIMER_OTA_STARTUP {
                    KillTimer(hwnd, TIMER_OTA_STARTUP);
                    if state.config.check_updates_on_start {
                        trigger_update_check(hwnd, state, false);
                    }
                }
            }
            return 0;
        }
        WM_APP_WIDGET_ACTION => {
            if !ptr.is_null() {
                let state = &mut *ptr;
                match wparam {
                    ACTION_NEW_NOTE => {
                        if let Some(ws_id) = ensure_target_workspace_unlocked(hwnd, state, None) {
                            open_url_in_browser(&format!(
                                "{}/?workspace={}&action=new-note",
                                state.server_url(),
                                ws_id
                            ));
                        }
                    }
                    ACTION_TODAY => {
                        handle_today_action(hwnd, state);
                    }
                    ACTION_STICKY_PAD => {
                        handle_sticky_picker(hwnd, state);
                    }
                    ACTION_SEARCH => {
                        let (ws_id, _, _) = state.active_ws_info();
                        if let Some(ws) = ws_id {
                            open_url_in_browser(&format!(
                                "{}/?workspace={}&action=search",
                                state.server_url(),
                                ws
                            ));
                        } else {
                            open_url_in_browser(&format!("{}/?action=search", state.server_url()));
                        }
                    }
                    ACTION_LOCK_ALL => {
                        trigger_relock(hwnd, state, None);
                    }
                    _ => {}
                }
            }
            return 0;
        }
        WM_APP_SWITCH_WORKSPACE => {
            if !ptr.is_null() {
                handle_switch_workspace(hwnd, &mut *ptr);
            }
            return 0;
        }
        WM_APP_TOGGLE_WIDGET_TOP => {
            if !ptr.is_null() {
                toggle_widget_topmost(&mut *ptr);
            }
            return 0;
        }
        WM_APP_HIDE_WIDGET => {
            if !ptr.is_null() {
                let state = &mut *ptr;
                if !state.widget_hwnd.is_null() {
                    DestroyWindow(state.widget_hwnd);
                    state.widget_hwnd = std::ptr::null_mut();
                    state.config.widget.enabled = false;
                    state.save_config();
                    sync_bubble_dock(hwnd, state);
                    trim_working_set();
                }
            }
            return 0;
        }
        WM_APP_WIDGET_COMPACT => {
            if !ptr.is_null() {
                let state = &mut *ptr;
                if !state.widget_hwnd.is_null() {
                    DestroyWindow(state.widget_hwnd);
                    state.widget_hwnd = std::ptr::null_mut();
                    state.config.widget.enabled = false;
                }
                state.config.bubbles_enabled = true;
                state.save_config();
                sync_bubble_dock(hwnd, state);
                trim_working_set();
            }
            return 0;
        }
        WM_APP_STICKY_COMPACT => {
            if !ptr.is_null() && lparam != 0 {
                let state = &mut *ptr;
                let item_id = *Box::from_raw(lparam as *mut String);
                compact_sticky_to_bubble(hwnd, state, &item_id);
            }
            return 0;
        }
        WM_APP_BUBBLE_CLICK_HUB => {
            if !ptr.is_null() {
                let state = &mut *ptr;
                toggle_widget_visibility(hwnd, state);
            }
            return 0;
        }
        WM_APP_BUBBLE_CLICK_NOTE => {
            if !ptr.is_null() && lparam != 0 {
                let state = &mut *ptr;
                let item_id = *Box::from_raw(lparam as *mut String);
                if state.sticky_hwnds.contains_key(&item_id) {
                    compact_sticky_to_bubble(hwnd, state, &item_id);
                } else {
                    open_note_from_bubble(hwnd, state, &item_id);
                }
            }
            return 0;
        }
        WM_APP_BUBBLE_OPEN_NOTE => {
            if !ptr.is_null() && lparam != 0 {
                let state = &mut *ptr;
                let item_id = *Box::from_raw(lparam as *mut String);
                open_note_from_bubble(hwnd, state, &item_id);
            }
            return 0;
        }
        WM_APP_BUBBLE_CLICK_MANAGE => {
            if !ptr.is_null() {
                toggle_bubble_panel(hwnd, &mut *ptr);
            }
            return 0;
        }
        WM_APP_BUBBLE_HIDE_PANEL => {
            if !ptr.is_null() {
                let state = &mut *ptr;
                close_bubble_panel(state);
                sync_bubble_dock(hwnd, state);
                trim_working_set();
            }
            return 0;
        }
        WM_APP_BUBBLE_NEW_STICKY => {
            if !ptr.is_null() {
                let state = &mut *ptr;
                if let Some(ws_id) = ensure_target_workspace_unlocked(hwnd, state, None) {
                    create_note_in_selected_workspace_and_open_sticky(
                        hwnd,
                        state,
                        ws_id,
                        "Quick Sticky".to_string(),
                    );
                }
            }
            return 0;
        }
        WM_APP_BUBBLE_CLOSE_ALL_NOTES => {
            if !ptr.is_null() {
                let state = &mut *ptr;
                for (_, shwnd) in state.sticky_hwnds.drain() {
                    if !shwnd.is_null() {
                        DestroyWindow(shwnd);
                    }
                }
                state.config.stickies.clear();
                state.config.compacted_note_ids.clear();
                state.config.opened_note_ids.clear();
                state.save_config();
                sync_bubble_dock(hwnd, state);
                trim_working_set();
            }
            return 0;
        }
        WM_APP_BUBBLE_CLOSE_NOTE => {
            if !ptr.is_null() && lparam != 0 {
                let state = &mut *ptr;
                let item_id = *Box::from_raw(lparam as *mut String);
                if let Some(shwnd) = state.sticky_hwnds.remove(&item_id) {
                    if !shwnd.is_null() {
                        DestroyWindow(shwnd);
                    }
                }
                remove_sticky_layout(&mut state.config, &item_id);
                set_note_compacted(&mut state.config, &item_id, false);
                state.config.opened_note_ids.retain(|id| id != &item_id);
                state.save_config();
                sync_bubble_dock(hwnd, state);
                trim_working_set();
            }
            return 0;
        }
        WM_APP_BUBBLE_CONTEXT => {
            if !ptr.is_null() {
                show_tray_context_menu(hwnd, &mut *ptr);
            }
            return 0;
        }
        WM_APP_BUBBLE_MOVED => {
            if !ptr.is_null() {
                let state = &mut *ptr;
                let anchor_left = wparam == 1;
                let new_side = if anchor_left { "left" } else { "right" };
                let side_changed = state.config.bubble_anchor_side != new_side;
                state.config.bubble_anchor_side = new_side.to_string();
                state.config.bubble_anchor_y = lparam as i32;
                state.save_config();
                if side_changed && !state.bubble_panel_hwnd.is_null() {
                    close_bubble_panel(state);
                    let (ws_id, ws_title, _) = state.active_ws_info();
                    let panel_entries = state.build_bubble_panel_entries();
                    let task_entries = state.build_bubble_task_entries();
                    state.bubble_panel_hwnd = create_bubble_panel(
                        hwnd,
                        state.config.bubble_anchor_y,
                        anchor_left,
                        state.config.bubble_panel_width,
                        state.config.bubble_panel_height,
                        ws_id,
                        ws_title.unwrap_or_else(|| "Workspace".to_string()),
                        panel_entries,
                        task_entries,
                    );
                    sync_bubble_dock(hwnd, state);
                }
            }
            return 0;
        }
        WM_APP_BUBBLE_PANEL_LAYOUT_CHANGED => {
            if !ptr.is_null() {
                let state = &mut *ptr;
                state.config.bubble_panel_width = (wparam as i32).max(280);
                state.config.bubble_panel_height = (lparam as i32).max(280);
                state.save_config();
            }
            return 0;
        }
        WM_APP_TOGGLE_NOTE_STICKY => {
            if !ptr.is_null() && lparam != 0 {
                let state = &mut *ptr;
                let item_id = *Box::from_raw(lparam as *mut String);
                let next_sticky = wparam != 0;
                if let (Some(sess), Some(item)) = (
                    state.session.clone(),
                    state.items.iter().find(|i| i.id == item_id).cloned(),
                ) {
                    if let Some(slot) = state.items.iter_mut().find(|i| i.id == item_id) {
                        if !slot.properties.is_object() {
                            slot.properties = serde_json::json!({});
                        }
                        if let Some(map) = slot.properties.as_object_mut() {
                            map.insert("sticky".to_string(), serde_json::Value::Bool(next_sticky));
                        }
                    }
                    if let Some(&shwnd) = state.sticky_hwnds.get(&item_id) {
                        if let Some(updated_local) = state.items.iter().find(|i| i.id == item_id) {
                            sync_remote_item(shwnd, updated_local);
                        }
                    }
                    sync_bubble_dock(hwnd, state);
                    let id = item_id.clone();
                    spawn_job(hwnd, move || {
                        let transport = WinHttpTransport;
                        let client =
                            DesktopApiClient::new(&sess.server_url, Some(&sess.token), &transport);
                        JobResult::StickyToggled(id, client.set_note_sticky(&item, next_sticky))
                    });
                }
            }
            return 0;
        }
        WM_APP_BUBBLE_TOGGLE_TASK => {
            if !ptr.is_null() && lparam != 0 {
                let state = &mut *ptr;
                let payload = Box::from_raw(lparam as *mut BubbleTaskTogglePayload);
                if let (Some(sess), Some(item)) = (
                    state.session.clone(),
                    state.items.iter().find(|i| i.id == payload.item_id).cloned(),
                ) {
                    let id = payload.item_id.clone();
                    let idx = payload.task_index;
                    let checked = payload.checked;
                    if let Some((doc, search_text)) = crate::core::tiptap::toggle_task_in_tiptap_doc(
                        &item.content,
                        idx,
                        Some(checked),
                    ) {
                        if let Some(slot) = state.items.iter_mut().find(|i| i.id == id) {
                            slot.content = doc;
                            slot.search_text = search_text;
                        }
                        if let Some(&shwnd) = state.sticky_hwnds.get(&id) {
                            if let Some(updated_local) = state.items.iter().find(|i| i.id == id) {
                                sync_remote_item(shwnd, updated_local);
                            }
                        }
                        sync_bubble_dock(hwnd, state);
                    }
                    spawn_job(hwnd, move || {
                        let transport = WinHttpTransport;
                        let client =
                            DesktopApiClient::new(&sess.server_url, Some(&sess.token), &transport);
                        JobResult::TaskToggled(id, client.toggle_item_task(&item, idx, Some(checked)))
                    });
                }
            }
            return 0;
        }
        WM_HOTKEY_MSG => {
            if !ptr.is_null() {
                let state = &mut *ptr;
                match wparam as i32 {
                    HOTKEY_NEW_STICKY => {
                        if let Some(ws_id) = ensure_target_workspace_unlocked(hwnd, state, None) {
                            create_note_in_selected_workspace_and_open_sticky(
                                hwnd,
                                state,
                                ws_id,
                                "Quick Sticky".to_string(),
                            );
                        }
                    }
                    HOTKEY_TOGGLE_PANEL => {
                        if !state.config.bubbles_enabled {
                            state.config.bubbles_enabled = true;
                            state.save_config();
                        }
                        toggle_bubble_panel(hwnd, state);
                    }
                    HOTKEY_LOCK_ALL => {
                        trigger_relock(hwnd, state, None);
                    }
                    _ => {}
                }
            }
            return 0;
        }
        WM_APP_BUBBLE_HIDE_DOCK => {
            if !ptr.is_null() {
                let state = &mut *ptr;
                close_bubble_panel(state);
                state.config.bubbles_enabled = false;
                state.save_config();
                sync_bubble_dock(hwnd, state);
                trim_working_set();
            }
            return 0;
        }
        WM_APP_WIDGET_LAYOUT_CHANGED => {
            if !ptr.is_null() && lparam != 0 {
                let state = &mut *ptr;
                let layout = *Box::from_raw(lparam as *mut WidgetLayoutUpdate);
                state.config.widget.x = layout.x;
                state.config.widget.y = layout.y;
                state.config.widget.width = layout.width;
                state.config.widget.height = layout.height;
                state.save_config();
            }
            return 0;
        }
        WM_APP_SAVE_STICKY => {
            if !ptr.is_null() && lparam != 0 {
                let state = &*ptr;
                let payload = Box::from_raw(lparam as *mut StickySavePayload);
                if let (Some(sess), Some(item)) = (
                    state.session.clone(),
                    state.items.iter().find(|i| i.id == payload.item_id).cloned(),
                ) {
                    let id = payload.item_id.clone();
                    let text = payload.plain_text;
                    spawn_job(hwnd, move || {
                        let transport = WinHttpTransport;
                        let client =
                            DesktopApiClient::new(&sess.server_url, Some(&sess.token), &transport);
                        JobResult::StickySaved(id, client.save_plain_note_text(&item, &text))
                    });
                }
            }
            return 0;
        }
        WM_APP_STICKY_LAYOUT_CHANGED => {
            if !ptr.is_null() && lparam != 0 {
                let state = &mut *ptr;
                let layout = *Box::from_raw(lparam as *mut StickyWindowConfig);
                upsert_sticky_layout(&mut state.config, layout);
                state.save_config();
            }
            return 0;
        }
        WM_APP_STICKY_CLOSED => {
            if !ptr.is_null() && lparam != 0 {
                let state = &mut *ptr;
                let item_id = *Box::from_raw(lparam as *mut String);
                state.sticky_hwnds.remove(&item_id);
                let wiped = wparam == 1;
                let compacted = wparam == 2;
                if !wiped && !compacted {
                    remove_sticky_layout(&mut state.config, &item_id);
                    set_note_compacted(&mut state.config, &item_id, false);
                    state.config.opened_note_ids.retain(|id| id != &item_id);
                    state.save_config();
                }
                sync_bubble_dock(hwnd, state);
                trim_working_set();
            }
            return 0;
        }
        WM_APP_RELOCK_WORKSPACE_FROM_STICKY => {
            if !ptr.is_null() && lparam != 0 {
                let state = &mut *ptr;
                let ws_id = *Box::from_raw(lparam as *mut String);
                trigger_relock(hwnd, state, Some(ws_id));
            }
            return 0;
        }
        WM_APP_JOB_DONE => {
            if !ptr.is_null() && lparam != 0 {
                let state = &mut *ptr;
                let job = *Box::from_raw(lparam as *mut JobResult);
                match job {
                    JobResult::AuthVerified(items, locks) => {
                        state.items = items;
                        state.locks = locks;
                        refresh_widget_and_stickies(hwnd, state);
                        trim_working_set();
                    }
                    JobResult::Unauthorized => {
                        clear_vault_session();
                        state.session = None;
                        state.items.clear();
                        state.locks.clear();
                        refresh_widget_and_stickies(hwnd, state);
                        ensure_logged_in(hwnd, state);
                    }
                    JobResult::Refreshed(Ok((items, locks))) => {
                        state.items = items;
                        state.locks = locks;
                        refresh_widget_and_stickies(hwnd, state);
                    }
                    JobResult::Refreshed(Err(DesktopError::Unauthorized)) => {
                        clear_vault_session();
                        state.session = None;
                        refresh_widget_and_stickies(hwnd, state);
                    }
                    JobResult::Refreshed(Err(_)) => {}
                    JobResult::StickySaved(id, Ok(updated)) => {
                        if let Some(slot) = state.items.iter_mut().find(|i| i.id == id) {
                            *slot = updated;
                        }
                        if let Some(&shwnd) = state.sticky_hwnds.get(&id) {
                            set_sticky_status(shwnd, "Saved", true);
                        }
                    }
                    JobResult::StickySaved(id, Err(DesktopError::Locked(_))) => {
                        if let Some(shwnd) = state.sticky_hwnds.remove(&id) {
                            wipe_and_close_sticky(shwnd);
                        }
                        sync_bubble_dock(hwnd, state);
                        show_tray_balloon(
                            hwnd,
                            "Workspace Locked",
                            "Note could not be saved because its workspace was locked.",
                        );
                        spawn_refresh(hwnd, state);
                    }
                    JobResult::StickySaved(id, Err(err)) => {
                        if let Some(&shwnd) = state.sticky_hwnds.get(&id) {
                            set_sticky_status(shwnd, &format!("Error: {err}"), false);
                        }
                    }
                    JobResult::StickyToggled(id, Ok(updated))
                    | JobResult::TaskToggled(id, Ok(updated)) => {
                        if let Some(slot) = state.items.iter_mut().find(|i| i.id == id) {
                            *slot = updated.clone();
                        }
                        if let Some(&shwnd) = state.sticky_hwnds.get(&id) {
                            sync_remote_item(shwnd, &updated);
                        }
                        sync_bubble_dock(hwnd, state);
                    }
                    JobResult::StickyToggled(id, Err(DesktopError::Locked(_)))
                    | JobResult::TaskToggled(id, Err(DesktopError::Locked(_))) => {
                        if let Some(shwnd) = state.sticky_hwnds.remove(&id) {
                            wipe_and_close_sticky(shwnd);
                        }
                        sync_bubble_dock(hwnd, state);
                        show_tray_balloon(
                            hwnd,
                            "Workspace Locked",
                            "Note could not be updated because its workspace is locked.",
                        );
                        spawn_refresh(hwnd, state);
                    }
                    JobResult::StickyToggled(_, Err(err))
                    | JobResult::TaskToggled(_, Err(err)) => {
                        show_tray_balloon(hwnd, "Update Failed", &err.to_string());
                        spawn_refresh(hwnd, state);
                    }
                    JobResult::StickyCreated(Ok(created), open_sticky) => {
                        state.items.push(created.clone());
                        if open_sticky {
                            open_or_focus_sticky(hwnd, state, &created);
                        }
                    }
                    JobResult::StickyCreated(Err(err), _) => {
                        show_tray_balloon(hwnd, "Create Failed", &err.to_string());
                    }
                    JobResult::DailyReady(Ok((note, created_items))) => {
                        for it in created_items {
                            if !state.items.iter().any(|existing| existing.id == it.id) {
                                state.items.push(it);
                            }
                        }
                        open_or_focus_sticky(hwnd, state, &note);
                    }
                    JobResult::DailyReady(Err(err)) => {
                        show_tray_balloon(hwnd, "Daily Note Failed", &err.to_string());
                    }
                    JobResult::WorkspaceRelocked(Ok(())) => {
                        show_tray_balloon(
                            hwnd,
                            "Workspace Relocked",
                            "Protected sticky pads were cleared from memory.",
                        );
                        spawn_refresh(hwnd, state);
                        trim_working_set();
                    }
                    JobResult::WorkspaceRelocked(Err(err)) => {
                        show_tray_balloon(hwnd, "Relock Failed", &err.to_string());
                    }
                    JobResult::UpdateChecked(manual, Ok(upd)) => {
                        if upd.update_available {
                            state.pending_update = Some(upd.clone());
                            if manual {
                                prompt_and_install_update(hwnd, state, upd);
                            } else {
                                show_tray_balloon(
                                    hwnd,
                                    &format!("NoteCraft v{} Available", upd.latest_version_name),
                                    "Click this notification to verify SHA-256 and install the update.",
                                );
                            }
                        } else if manual {
                            show_tray_balloon(
                                hwnd,
                                "Up to Date",
                                &format!("NoteCraft Desktop v{} is current.", env!("CARGO_PKG_VERSION")),
                            );
                        }
                    }
                    JobResult::UpdateChecked(manual, Err(err)) => {
                        if manual {
                            show_tray_balloon(hwnd, "Update Check Failed", &err.to_string());
                        }
                    }
                    JobResult::UpdateLaunched(Ok(())) => {
                        PostQuitMessage(0);
                    }
                    JobResult::UpdateLaunched(Err(err)) => {
                        show_tray_balloon(hwnd, "Update Install Failed", &err.to_string());
                    }
                }
            }
            return 0;
        }
        WM_DESTROY => {
            sync_global_hotkeys(hwnd, false);
            remove_tray_icon(hwnd);
            if !ptr.is_null() {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                drop(Box::from_raw(ptr));
            }
            PostQuitMessage(0);
            return 0;
        }
        _ => {}
    }

    let _ = WM_CREATE;
    DefWindowProcW(hwnd, msg, wparam, lparam)
}
