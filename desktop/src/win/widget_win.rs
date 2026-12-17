use crate::core::config::WidgetConfig;
use crate::win::tray::{
    WM_APP_HIDE_WIDGET, WM_APP_SWITCH_WORKSPACE, WM_APP_TOGGLE_WIDGET_TOP,
    WM_APP_WIDGET_ACTION, WM_APP_WIDGET_MOVED,
};
use crate::win::{
    apply_font, create_title_font, create_ui_font, enable_dark_chrome, set_always_on_top,
    set_hwnd_text, utf16, COLOR_ACCENT_SOFT, COLOR_BG, COLOR_BORDER, COLOR_MUTED, COLOR_SURFACE,
    COLOR_TEXT, COLOR_WARN,
};
use std::sync::Once;
use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreatePen, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint, FillRect,
    InvalidateRect, LineTo, MoveToEx, SelectObject, SetBkMode, SetTextColor, DT_LEFT,
    DT_SINGLELINE, DT_VCENTER, HBRUSH, HFONT, PAINTSTRUCT, PS_SOLID, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, GetClientRect, GetWindowLongPtrW, GetWindowRect, LoadCursorW,
    PostMessageW, RegisterClassExW, SetWindowLongPtrW, SetWindowPos, ShowWindow, BS_PUSHBUTTON,
    DefWindowProcW, GWLP_USERDATA, HTCAPTION, IDC_ARROW, SWP_NOACTIVATE, SWP_NOZORDER,
    SW_SHOW, WM_COMMAND,
    WM_CTLCOLORBTN, WM_DESTROY, WM_EXITSIZEMOVE, WM_NCHITTEST, WM_PAINT, WNDCLASSEXW,
    WS_CHILD, WS_CLIPCHILDREN, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
};

static REGISTER_WIDGET: Once = Once::new();
const WIDGET_CLASS: &str = "NoteCraftDesktopWidget";

pub const ACTION_NEW_NOTE: usize = 101;
pub const ACTION_TODAY: usize = 102;
pub const ACTION_STICKY_PAD: usize = 103;
pub const ACTION_SEARCH: usize = 104;
pub const ACTION_LOCK_ALL: usize = 105;
const BTN_PIN: usize = 201;
const BTN_HIDE: usize = 202;
const BTN_SWITCH_WS: usize = 203;

struct WidgetState {
    tray_hwnd: HWND,
    always_on_top: bool,
    locked_count: usize,
    total_locked_configured: usize,
    username: String,
    active_ws_title: String,
    active_ws_locked: bool,
    actions: Vec<String>,
    action_buttons: Vec<(usize, HWND)>,
    btn_pin: HWND,
    btn_switch_ws: HWND,
    bg_brush: HBRUSH,
    surface_brush: HBRUSH,
    font_title: HFONT,
    font_ui: HFONT,
}

impl Drop for WidgetState {
    fn drop(&mut self) {
        unsafe {
            if !self.bg_brush.is_null() {
                DeleteObject(self.bg_brush);
            }
            if !self.surface_brush.is_null() {
                DeleteObject(self.surface_brush);
            }
            if !self.font_title.is_null() {
                DeleteObject(self.font_title);
            }
            if !self.font_ui.is_null() {
                DeleteObject(self.font_ui);
            }
        }
    }
}

fn ensure_widget_class(hinst: HINSTANCE) {
    REGISTER_WIDGET.call_once(|| {
        let cls = utf16(WIDGET_CLASS);
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(widget_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: std::ptr::null_mut(),
            hCursor: unsafe { LoadCursorW(std::ptr::null_mut(), IDC_ARROW) },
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

fn action_meta(key: &str) -> Option<(usize, &'static str)> {
    match key {
        "new_note" => Some((ACTION_NEW_NOTE, "+ New Note (Web)")),
        "today" => Some((ACTION_TODAY, "Daily Note (Today)")),
        "sticky_pad" => Some((ACTION_STICKY_PAD, "Sticky Pad...")),
        "search" => Some((ACTION_SEARCH, "Search Notes (Web)")),
        "lock_all" => Some((ACTION_LOCK_ALL, "Lock All Workspaces")),
        _ => None,
    }
}

fn compute_widget_height(action_count: usize) -> i32 {
    let rows = action_count.max(1) as i32;
    74 + rows * 34 + 28
}

pub fn create_or_show_widget(
    tray_hwnd: HWND,
    cfg: &WidgetConfig,
    username: &str,
    active_ws_title: Option<&str>,
    active_ws_locked: bool,
    locked_count: usize,
    total_locked_configured: usize,
) -> HWND {
    unsafe {
        let hinst = GetModuleHandleW(std::ptr::null());
        ensure_widget_class(hinst);

        let ex_style = if cfg.always_on_top {
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST
        } else {
            WS_EX_TOOLWINDOW
        };
        let cls = utf16(WIDGET_CLASS);
        let title = utf16("NoteCraft Widget");
        let w = cfg.width.max(284);
        let h = compute_widget_height(cfg.actions.len());

        let hwnd = CreateWindowExW(
            ex_style,
            cls.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_CLIPCHILDREN,
            cfg.x,
            cfg.y,
            w,
            h,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinst,
            std::ptr::null(),
        );

        let bg_brush = CreateSolidBrush(COLOR_BG);
        let surface_brush = CreateSolidBrush(COLOR_SURFACE);
        let font_title = create_title_font(-14);
        let font_ui = create_ui_font(-13, false, false);

        let btn_cls = utf16("BUTTON");
        let pin_txt = utf16(if cfg.always_on_top { "Pinned" } else { "Pin" });
        let btn_pin = CreateWindowExW(
            0,
            btn_cls.as_ptr(),
            pin_txt.as_ptr(),
            WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON as u32,
            w - 92,
            6,
            56,
            22,
            hwnd,
            BTN_PIN as _,
            hinst,
            std::ptr::null(),
        );
        apply_font(btn_pin, font_ui);

        let hide_txt = utf16("x");
        let btn_hide = CreateWindowExW(
            0,
            btn_cls.as_ptr(),
            hide_txt.as_ptr(),
            WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON as u32,
            w - 30,
            6,
            22,
            22,
            hwnd,
            BTN_HIDE as _,
            hinst,
            std::ptr::null(),
        );
        apply_font(btn_hide, font_ui);

        let switch_txt = utf16("Switch");
        let btn_switch_ws = CreateWindowExW(
            0,
            btn_cls.as_ptr(),
            switch_txt.as_ptr(),
            WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON as u32,
            w - 72,
            40,
            58,
            22,
            hwnd,
            BTN_SWITCH_WS as _,
            hinst,
            std::ptr::null(),
        );
        apply_font(btn_switch_ws, font_ui);

        let state = Box::new(WidgetState {
            tray_hwnd,
            always_on_top: cfg.always_on_top,
            locked_count,
            total_locked_configured,
            username: username.to_string(),
            active_ws_title: active_ws_title.unwrap_or("No Workspace").to_string(),
            active_ws_locked,
            actions: cfg.actions.clone(),
            action_buttons: Vec::new(),
            btn_pin,
            btn_switch_ws,
            bg_brush,
            surface_brush,
            font_title,
            font_ui,
        });
        let ptr = Box::into_raw(state);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, ptr as isize);

        rebuild_action_buttons(hwnd, &mut *ptr);
        enable_dark_chrome(hwnd, true);
        set_always_on_top(hwnd, cfg.always_on_top);
        ShowWindow(hwnd, SW_SHOW);
        InvalidateRect(hwnd, std::ptr::null(), 1);
        hwnd
    }
}

/// # Safety
/// `hwnd` must be either null or a valid `NoteCraftDesktopWidget` handle owned by this thread.
pub unsafe fn update_widget(
    hwnd: HWND,
    cfg: &WidgetConfig,
    username: &str,
    active_ws_title: Option<&str>,
    active_ws_locked: bool,
    locked_count: usize,
    total_locked_configured: usize,
) {
    if hwnd.is_null() {
        return;
    }
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut WidgetState;
    if ptr.is_null() {
        return;
    }
    let state = &mut *ptr;
    state.always_on_top = cfg.always_on_top;
    state.locked_count = locked_count;
    state.total_locked_configured = total_locked_configured;
    state.username = username.to_string();
    state.active_ws_title = active_ws_title.unwrap_or("No Workspace").to_string();
    state.active_ws_locked = active_ws_locked;
    set_hwnd_text(
        state.btn_pin,
        if cfg.always_on_top { "Pinned" } else { "Pin" },
    );
    set_always_on_top(hwnd, cfg.always_on_top);

    if state.actions != cfg.actions {
        state.actions = cfg.actions.clone();
        let w = cfg.width.max(284);
        let h = compute_widget_height(cfg.actions.len());
        SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            0,
            0,
            w,
            h,
            windows_sys::Win32::UI::WindowsAndMessaging::SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
        let _ = state.btn_switch_ws;
        rebuild_action_buttons(hwnd, state);
    }
    InvalidateRect(hwnd, std::ptr::null(), 1);
}

unsafe fn rebuild_action_buttons(hwnd: HWND, state: &mut WidgetState) {
    for (_, b) in state.action_buttons.drain(..) {
        if !b.is_null() {
            DestroyWindow(b);
        }
    }
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    GetClientRect(hwnd, &mut rc);
    let w = (rc.right - rc.left).max(260);
    let btn_cls = utf16("BUTTON");
    let mut y = 74;
    for act in &state.actions {
        if let Some((cmd_id, label)) = action_meta(act) {
            let txt = utf16(label);
            let btn = CreateWindowExW(
                0,
                btn_cls.as_ptr(),
                txt.as_ptr(),
                WS_CHILD | WS_VISIBLE | BS_PUSHBUTTON as u32,
                14,
                y,
                w - 28,
                28,
                hwnd,
                cmd_id as _,
                std::ptr::null_mut(),
                std::ptr::null(),
            );
            apply_font(btn, state.font_ui);
            state.action_buttons.push((cmd_id, btn));
            y += 34;
        }
    }
}

unsafe extern "system" fn widget_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut WidgetState;

    match msg {
        WM_NCHITTEST => {
            let res = DefWindowProcW(hwnd, msg, wparam, lparam);
            if res == windows_sys::Win32::UI::WindowsAndMessaging::HTCLIENT as isize {
                let mut wr = RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                GetWindowRect(hwnd, &mut wr);
                let y = ((lparam >> 16) as i16) as i32 - wr.top;
                let x = ((lparam & 0xFFFF) as i16) as i32 - wr.left;
                let width = wr.right - wr.left;
                if y < 36 && x < width - 98 {
                    return HTCAPTION as isize;
                }
            }
            return res;
        }
        WM_EXITSIZEMOVE => {
            if !ptr.is_null() {
                let state = &*ptr;
                let mut wr = RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                GetWindowRect(hwnd, &mut wr);
                PostMessageW(
                    state.tray_hwnd,
                    WM_APP_WIDGET_MOVED,
                    wr.left as usize,
                    wr.top as isize,
                );
            }
            return 0;
        }
        WM_COMMAND => {
            if !ptr.is_null() {
                let state = &*ptr;
                let cmd = wparam & 0xFFFF;
                match cmd {
                    BTN_PIN => {
                        PostMessageW(state.tray_hwnd, WM_APP_TOGGLE_WIDGET_TOP, 0, 0);
                        return 0;
                    }
                    BTN_HIDE => {
                        PostMessageW(state.tray_hwnd, WM_APP_HIDE_WIDGET, 0, 0);
                        return 0;
                    }
                    BTN_SWITCH_WS => {
                        PostMessageW(state.tray_hwnd, WM_APP_SWITCH_WORKSPACE, 0, 0);
                        return 0;
                    }
                    ACTION_NEW_NOTE | ACTION_TODAY | ACTION_STICKY_PAD | ACTION_SEARCH
                    | ACTION_LOCK_ALL => {
                        PostMessageW(state.tray_hwnd, WM_APP_WIDGET_ACTION, cmd, 0);
                        return 0;
                    }
                    _ => {}
                }
            }
        }
        WM_CTLCOLORBTN => {
            if !ptr.is_null() {
                let state = &*ptr;
                return state.surface_brush as isize;
            }
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            if !ptr.is_null() {
                let state = &*ptr;
                let mut rc = RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                GetClientRect(hwnd, &mut rc);
                FillRect(hdc, &rc, state.bg_brush);

                let header_rc = RECT {
                    left: 0,
                    top: 0,
                    right: rc.right,
                    bottom: 35,
                };
                FillRect(hdc, &header_rc, state.surface_brush);

                let border_pen = CreatePen(PS_SOLID, 1, COLOR_BORDER);
                let old_pen = SelectObject(hdc, border_pen as _);
                MoveToEx(hdc, 0, 35, std::ptr::null_mut());
                LineTo(hdc, rc.right, 35);
                MoveToEx(hdc, 0, 0, std::ptr::null_mut());
                LineTo(hdc, rc.right - 1, 0);
                LineTo(hdc, rc.right - 1, rc.bottom - 1);
                LineTo(hdc, 0, rc.bottom - 1);
                LineTo(hdc, 0, 0);
                SelectObject(hdc, old_pen);
                DeleteObject(border_pen as _);

                SetBkMode(hdc, TRANSPARENT as i32);
                let old_font = SelectObject(hdc, state.font_title as _);
                SetTextColor(hdc, COLOR_TEXT);
                let mut title_rc = RECT {
                    left: 14,
                    top: 2,
                    right: rc.right - 100,
                    bottom: 34,
                };
                let title_w = utf16("NoteCraft");
                DrawTextW(
                    hdc,
                    title_w.as_ptr(),
                    -1,
                    &mut title_rc,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );

                SelectObject(hdc, state.font_ui as _);
                let ws_label = if state.active_ws_locked {
                    format!("WS: {} [Locked]", state.active_ws_title)
                } else {
                    format!("WS: {}", state.active_ws_title)
                };
                SetTextColor(
                    hdc,
                    if state.active_ws_locked {
                        COLOR_WARN
                    } else {
                        COLOR_ACCENT_SOFT
                    },
                );
                let mut ws_rc = RECT {
                    left: 14,
                    top: 40,
                    right: rc.right - 78,
                    bottom: 62,
                };
                let ws_w = utf16(&ws_label);
                DrawTextW(
                    hdc,
                    ws_w.as_ptr(),
                    -1,
                    &mut ws_rc,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );

                let status_str = if state.username.is_empty() {
                    "Not signed in".to_string()
                } else if state.total_locked_configured == 0 {
                    format!("@{} · Ready", state.username)
                } else if state.locked_count == 0 {
                    format!("@{} · All Unlocked", state.username)
                } else {
                    format!("@{} · {} Locked", state.username, state.locked_count)
                };
                SetTextColor(
                    hdc,
                    if state.locked_count > 0 {
                        COLOR_ACCENT_SOFT
                    } else {
                        COLOR_MUTED
                    },
                );
                let mut status_rc = RECT {
                    left: 14,
                    top: rc.bottom - 24,
                    right: rc.right - 14,
                    bottom: rc.bottom - 4,
                };
                let status_w = utf16(&status_str);
                DrawTextW(
                    hdc,
                    status_w.as_ptr(),
                    -1,
                    &mut status_rc,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );
                SelectObject(hdc, old_font);
            }
            EndPaint(hwnd, &ps);
            return 0;
        }
        WM_DESTROY => {
            if !ptr.is_null() {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                drop(Box::from_raw(ptr));
            }
            return 0;
        }
        _ => {}
    }

    DefWindowProcW(hwnd, msg, wparam, lparam)
}
