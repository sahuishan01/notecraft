use crate::core::config::{
    config_file_path, load_config_from, remove_sticky_layout, save_config_to, upsert_sticky_layout,
    DesktopConfig, StickyWindowConfig,
};
use crate::core::models::{
    AppUpdateCheck, CreateItemInput, DesktopError, Item, WorkspaceLockStatus,
};
use crate::core::sync::{root_workspace_for_item, DesktopApiClient};
use crate::win::autostart::{is_autostart_enabled, set_autostart};
use crate::win::dialogs::{
    prompt_customize_widget, prompt_login, prompt_pick_note, prompt_workspace_unlock,
    PickNoteResult,
};
use crate::win::http::WinHttpTransport;
use crate::win::sticky_win::{
    create_sticky_window, set_sticky_status, sync_remote_item, wipe_and_close_sticky,
    StickySavePayload,
};
use crate::win::updater::download_and_launch_installer;
use crate::win::vault::{clear_vault_session, load_vault_session, save_vault_session, VaultSession};
use crate::win::widget_win::{
    create_or_show_widget, update_widget, ACTION_LOCK_ALL, ACTION_NEW_NOTE, ACTION_SEARCH,
    ACTION_STICKY_PAD, ACTION_TODAY,
};
use crate::win::{
    copy_utf16_into, open_url_in_browser, trim_working_set, utf16,
};
use serde_json::json;
use std::collections::HashMap;
use std::sync::Once;
use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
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
pub const WM_APP_WIDGET_MOVED: u32 = 0x8006;
pub const WM_APP_SAVE_STICKY: u32 = 0x8007;
pub const WM_APP_STICKY_CLOSED: u32 = 0x8008;
pub const WM_APP_STICKY_LAYOUT_CHANGED: u32 = 0x8009;
pub const WM_APP_RELOCK_WORKSPACE_FROM_STICKY: u32 = 0x800A;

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
const MENU_WS_BASE: usize = 5000;

static REGISTER_TRAY: Once = Once::new();
const TRAY_CLASS: &str = "NoteCraftTrayHost";

enum JobResult {
    AuthVerified(Vec<Item>, Vec<WorkspaceLockStatus>),
    Unauthorized,
    Refreshed(Result<(Vec<Item>, Vec<WorkspaceLockStatus>), DesktopError>),
    StickySaved(String, Result<Item, DesktopError>),
    StickyCreated(Result<Item, DesktopError>, bool),
    WorkspaceUnlocked(String, Result<WorkspaceLockStatus, DesktopError>),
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
    sticky_hwnds: HashMap<String, HWND>,
    sticky_restored_once: bool,
    pending_update: Option<AppUpdateCheck>,
    menu_workspace_ids: Vec<String>,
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
            sticky_hwnds: HashMap::new(),
            sticky_restored_once: false,
            pending_update: None,
            menu_workspace_ids: Vec::new(),
        });
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(state) as isize);

        add_tray_icon(hwnd, hicon);
        SetTimer(hwnd, TIMER_REFRESH, 120_000, None);
        SetTimer(hwnd, TIMER_OTA_STARTUP, 4_000, None);

        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut TrayState;
        if !ptr.is_null() {
            let st = &mut *ptr;
            if st.config.widget.enabled {
                let (locked_now, total) = st.lock_counts();
                st.widget_hwnd =
                    create_or_show_widget(hwnd, &st.config.widget, st.username(), locked_now, total);
            }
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
    if let Some(&existing) = state.sticky_hwnds.get(&item.id) {
        if !existing.is_null() {
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::ShowWindow(
                    existing,
                    windows_sys::Win32::UI::WindowsAndMessaging::SW_RESTORE,
                );
                SetForegroundWindow(existing);
            }
            return;
        }
    }

    let ws_id = root_workspace_for_item(&state.items, &item.id);
    let offset = (state.sticky_hwnds.len() as i32) * 28;
    let layout = state
        .config
        .stickies
        .iter()
        .find(|s| s.item_id == item.id)
        .cloned()
        .unwrap_or(StickyWindowConfig {
            item_id: item.id.clone(),
            x: 360 + offset,
            y: 80 + offset,
            width: 340,
            height: 360,
            always_on_top: true,
        });
    upsert_sticky_layout(&mut state.config, layout.clone());
    state.save_config();

    let hwnd = create_sticky_window(tray_hwnd, state.server_url(), item, ws_id, &layout);
    state.sticky_hwnds.insert(item.id.clone(), hwnd);
}

fn handle_sticky_picker(tray_hwnd: HWND, state: &mut TrayState) {
    if !ensure_logged_in(tray_hwnd, state) {
        return;
    }
    let notes: Vec<&Item> = state
        .items
        .iter()
        .filter(|i| i.item_type == "note")
        .collect();
    match prompt_pick_note(state.widget_hwnd, &notes) {
        Some(PickNoteResult::ExistingNote(id)) => {
            if let Some(item) = state.items.iter().find(|i| i.id == id).cloned() {
                open_or_focus_sticky(tray_hwnd, state, &item);
            }
        }
        Some(PickNoteResult::NewNote(title)) => {
            create_note_and_open_sticky(tray_hwnd, state, title, None, true);
        }
        None => {}
    }
}

fn create_note_and_open_sticky(
    tray_hwnd: HWND,
    state: &TrayState,
    title: String,
    tag: Option<String>,
    open_sticky: bool,
) {
    let Some(sess) = state.session.clone() else {
        return;
    };
    let parent_id = state
        .config
        .last_workspace_id
        .clone()
        .filter(|ws| !state.locks.iter().any(|l| &l.workspace_id == ws && l.is_locked && !l.is_unlocked));
    spawn_job(tray_hwnd, move || {
        let transport = WinHttpTransport;
        let client = DesktopApiClient::new(&sess.server_url, Some(&sess.token), &transport);
        let props = tag.map(|t| json!({ "manual_tags": [t] }));
        let res = client.create_item(&CreateItemInput {
            item_type: "note".into(),
            title,
            parent_id,
            properties: props,
            content: Some(json!({ "type": "doc", "content": [{ "type": "paragraph" }] })),
        });
        JobResult::StickyCreated(res, open_sticky)
    });
}

fn handle_today_action(tray_hwnd: HWND, state: &mut TrayState) {
    if !ensure_logged_in(tray_hwnd, state) {
        return;
    }
    if let Some(existing) = state.items.iter().find(|i| {
        i.item_type == "note"
            && (i.title.contains("Daily") || i.properties.to_string().contains("daily"))
    }).cloned() {
        open_or_focus_sticky(tray_hwnd, state, &existing);
    } else {
        create_note_and_open_sticky(
            tray_hwnd,
            state,
            "Today Quick Note".to_string(),
            Some("daily".to_string()),
            true,
        );
    }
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
    let (locked_now, total) = state.lock_counts();
    if !state.widget_hwnd.is_null() {
        update_widget(
            state.widget_hwnd,
            &state.config.widget,
            state.username(),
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
            if let Some(item) = state.items.iter().find(|i| i.id == layout.item_id).cloned() {
                open_or_focus_sticky(tray_hwnd, state, &item);
            }
        }
        trim_working_set();
    }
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

    AppendMenuW(
        menu,
        MF_STRING,
        MENU_NEW_STICKY,
        utf16("New Sticky Note").as_ptr(),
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
    if !state.locks.is_empty() {
        let ws_sub = CreatePopupMenu();
        for (idx, lock) in state.locks.iter().enumerate() {
            state.menu_workspace_ids.push(lock.workspace_id.clone());
            let label = if !lock.is_locked {
                format!("{} (Unprotected)", lock.title)
            } else if lock.is_unlocked {
                format!("{} (Unlocked — Click to Relock)", lock.title)
            } else {
                format!("{} [Locked — Click to Unlock]", lock.title)
            };
            AppendMenuW(
                ws_sub,
                MF_STRING,
                MENU_WS_BASE + idx,
                utf16(&label).as_ptr(),
            );
        }
        AppendMenuW(
            menu,
            MF_POPUP,
            ws_sub as usize,
            utf16("Workspaces & Locks").as_ptr(),
        );
    }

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
        if let Some(lock) = state.locks.iter().find(|l| l.workspace_id == ws_id).cloned() {
            if lock.is_locked && !lock.is_unlocked {
                if let Some((password, recovery)) =
                    prompt_workspace_unlock(state.widget_hwnd, &lock.title, lock.is_owner)
                {
                    if let Some(sess) = state.session.clone() {
                        spawn_job(hwnd, move || {
                            let transport = WinHttpTransport;
                            let client =
                                DesktopApiClient::new(&sess.server_url, Some(&sess.token), &transport);
                            let res = client.unlock_workspace(&ws_id, &password, recovery);
                            JobResult::WorkspaceUnlocked(ws_id, res)
                        });
                    }
                }
            } else if lock.is_locked && lock.is_unlocked {
                trigger_relock(hwnd, state, Some(ws_id));
            } else {
                open_url_in_browser(&format!("{}/?item={}", state.server_url(), ws_id));
            }
        }
        return;
    }

    match cmd {
        MENU_SHOW_WIDGET => {
            toggle_widget_visibility(hwnd, state);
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
            open_url_in_browser(state.server_url());
        }
        MENU_NEW_STICKY => {
            if ensure_logged_in(hwnd, state) {
                create_note_and_open_sticky(
                    hwnd,
                    state,
                    "Quick Sticky".to_string(),
                    None,
                    true,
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
            DestroyWindow(hwnd);
        }
        _ => {}
    }
}

unsafe fn toggle_widget_visibility(tray_hwnd: HWND, state: &mut TrayState) {
    if state.widget_hwnd.is_null() {
        state.config.widget.enabled = true;
        let (locked_now, total) = state.lock_counts();
        state.widget_hwnd =
            create_or_show_widget(tray_hwnd, &state.config.widget, state.username(), locked_now, total);
        state.save_config();
    } else {
        DestroyWindow(state.widget_hwnd);
        state.widget_hwnd = std::ptr::null_mut();
        state.config.widget.enabled = false;
        state.save_config();
        trim_working_set();
    }
}

unsafe fn toggle_widget_topmost(state: &mut TrayState) {
    state.config.widget.always_on_top = !state.config.widget.always_on_top;
    state.save_config();
    let (locked_now, total) = state.lock_counts();
    if !state.widget_hwnd.is_null() {
        update_widget(
            state.widget_hwnd,
            &state.config.widget,
            state.username(),
            locked_now,
            total,
        );
    }
}

unsafe fn trigger_relock(hwnd: HWND, state: &mut TrayState, single_ws: Option<String>) {
    wipe_stickies_for_workspace(state, single_ws.as_deref());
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
                        open_url_in_browser(&format!("{}/?action=new-note", state.server_url()));
                    }
                    ACTION_TODAY => {
                        handle_today_action(hwnd, state);
                    }
                    ACTION_STICKY_PAD => {
                        handle_sticky_picker(hwnd, state);
                    }
                    ACTION_SEARCH => {
                        open_url_in_browser(&format!("{}/?action=search", state.server_url()));
                    }
                    ACTION_LOCK_ALL => {
                        trigger_relock(hwnd, state, None);
                    }
                    _ => {}
                }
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
                    trim_working_set();
                }
            }
            return 0;
        }
        WM_APP_WIDGET_MOVED => {
            if !ptr.is_null() {
                let state = &mut *ptr;
                state.config.widget.x = wparam as i32;
                state.config.widget.y = lparam as i32;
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
                if !wiped {
                    remove_sticky_layout(&mut state.config, &item_id);
                    state.save_config();
                }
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
                    JobResult::StickyCreated(Ok(created), open_sticky) => {
                        state.items.push(created.clone());
                        if open_sticky {
                            open_or_focus_sticky(hwnd, state, &created);
                        }
                    }
                    JobResult::StickyCreated(Err(err), _) => {
                        show_tray_balloon(hwnd, "Create Failed", &err.to_string());
                    }
                    JobResult::WorkspaceUnlocked(_ws_id, Ok(status)) => {
                        show_tray_balloon(
                            hwnd,
                            "Workspace Unlocked",
                            &format!("{} is now accessible on this desktop.", status.title),
                        );
                        spawn_refresh(hwnd, state);
                    }
                    JobResult::WorkspaceUnlocked(_, Err(err)) => {
                        show_tray_balloon(hwnd, "Unlock Failed", &err.to_string());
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
