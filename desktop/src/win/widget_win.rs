use crate::core::config::WidgetConfig;
use crate::win::theme::{
    create_modern_button, create_modern_pill_button, draw_round_rect, handle_modern_draw_item,
    set_modern_button_role, ButtonRole, CtrlBounds,
};
use crate::win::tray::{
    WM_APP_HIDE_WIDGET, WM_APP_SWITCH_WORKSPACE, WM_APP_TOGGLE_WIDGET_TOP,
    WM_APP_WIDGET_ACTION, WM_APP_WIDGET_COMPACT, WM_APP_WIDGET_MOVED,
};
use crate::win::{
    create_title_font, create_ui_font, enable_dark_chrome, set_always_on_top, set_hwnd_text,
    utf16, COLOR_ACCENT_SOFT, COLOR_BG, COLOR_BORDER, COLOR_MUTED, COLOR_SURFACE,
    COLOR_SURFACE_2, COLOR_TEXT, COLOR_WARN,
};
use std::sync::Once;
use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreatePen, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint, FillRect,
    InvalidateRect, LineTo, MoveToEx, SelectObject, SetBkMode, SetTextColor, DT_END_ELLIPSIS,
    DT_LEFT, DT_SINGLELINE, DT_VCENTER, HBRUSH, HFONT, PAINTSTRUCT, PS_SOLID, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetWindowLongPtrW,
    GetWindowRect, LoadCursorW, PostMessageW, RegisterClassExW, SetWindowLongPtrW, SetWindowPos,
    ShowWindow, GWLP_USERDATA, HTCAPTION, IDC_ARROW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER,
    SW_SHOW, WM_COMMAND, WM_DESTROY, WM_DRAWITEM, WM_EXITSIZEMOVE, WM_NCHITTEST, WM_PAINT,
    WNDCLASSEXW, WS_CLIPCHILDREN, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

static REGISTER_WIDGET: Once = Once::new();
const WIDGET_CLASS: &str = "NoteCraftDesktopWidget";

pub const ACTION_NEW_NOTE: usize = 101;
pub const ACTION_TODAY: usize = 102;
pub const ACTION_STICKY_PAD: usize = 103;
pub const ACTION_SEARCH: usize = 104;
pub const ACTION_LOCK_ALL: usize = 105;
const BTN_PIN: usize = 201;
const BTN_BUBBLE: usize = 202;
const BTN_HIDE: usize = 203;
const BTN_SWITCH_WS: usize = 204;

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
    bg_brush: HBRUSH,
    surface_brush: HBRUSH,
    font_title: HFONT,
    font_ui: HFONT,
    font_small: HFONT,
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
            if !self.font_small.is_null() {
                DeleteObject(self.font_small);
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

fn action_meta(key: &str) -> Option<(usize, &'static str, ButtonRole)> {
    match key {
        "new_note" => Some((ACTION_NEW_NOTE, "+ New Note (Web)", ButtonRole::Primary)),
        "today" => Some((ACTION_TODAY, "Daily Note (Today)", ButtonRole::Secondary)),
        "sticky_pad" => Some((ACTION_STICKY_PAD, "Sticky Pad...", ButtonRole::Secondary)),
        "search" => Some((ACTION_SEARCH, "Search Notes (Web)", ButtonRole::Secondary)),
        "lock_all" => Some((ACTION_LOCK_ALL, "Lock All Workspaces", ButtonRole::Danger)),
        _ => None,
    }
}

fn compute_widget_height(action_count: usize) -> i32 {
    let rows = action_count.max(1) as i32;
    88 + rows * 38 + 32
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
        let w = cfg.width.max(304);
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
        let font_title = create_title_font(-15);
        let font_ui = create_ui_font(-13, true, false);
        let font_small = create_ui_font(-12, true, false);

        let btn_pin = create_modern_pill_button(
            hwnd,
            BTN_PIN,
            if cfg.always_on_top { "Top" } else { "Pin" },
            CtrlBounds {
                x: w - 120,
                y: 8,
                w: 44,
                h: 24,
            },
            font_small,
            ButtonRole::Pill {
                active: cfg.always_on_top,
            },
            COLOR_SURFACE,
        );

        let _btn_bubble = create_modern_pill_button(
            hwnd,
            BTN_BUBBLE,
            "o",
            CtrlBounds {
                x: w - 70,
                y: 8,
                w: 28,
                h: 24,
            },
            font_small,
            ButtonRole::Subtle,
            COLOR_SURFACE,
        );

        let _btn_hide = create_modern_pill_button(
            hwnd,
            BTN_HIDE,
            "x",
            CtrlBounds {
                x: w - 36,
                y: 8,
                w: 26,
                h: 24,
            },
            font_small,
            ButtonRole::Subtle,
            COLOR_SURFACE,
        );

        let _btn_switch_ws = create_modern_pill_button(
            hwnd,
            BTN_SWITCH_WS,
            "Switch",
            CtrlBounds {
                x: w - 78,
                y: 49,
                w: 64,
                h: 24,
            },
            font_small,
            ButtonRole::Secondary,
            COLOR_BG,
        );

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
            bg_brush,
            surface_brush,
            font_title,
            font_ui,
            font_small,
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
        if cfg.always_on_top { "Top" } else { "Pin" },
    );
    set_modern_button_role(
        state.btn_pin,
        ButtonRole::Pill {
            active: cfg.always_on_top,
        },
    );
    set_always_on_top(hwnd, cfg.always_on_top);

    if state.actions != cfg.actions {
        state.actions = cfg.actions.clone();
        let w = cfg.width.max(304);
        let h = compute_widget_height(cfg.actions.len());
        SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            0,
            0,
            w,
            h,
            SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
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
    let w = (rc.right - rc.left).max(280);
    let mut y = 88;
    for act in &state.actions {
        if let Some((cmd_id, label, role)) = action_meta(act) {
            let btn = create_modern_button(
                hwnd,
                cmd_id,
                label,
                CtrlBounds {
                    x: 14,
                    y,
                    w: w - 28,
                    h: 32,
                },
                state.font_ui,
                role,
                COLOR_BG,
            );
            state.action_buttons.push((cmd_id, btn));
            y += 38;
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
        WM_DRAWITEM => {
            if let Some(res) = handle_modern_draw_item(lparam) {
                return res;
            }
        }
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
                if y < 40 && x < width - 126 {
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
                    BTN_BUBBLE => {
                        PostMessageW(state.tray_hwnd, WM_APP_WIDGET_COMPACT, 0, 0);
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
                    bottom: 40,
                };
                FillRect(hdc, &header_rc, state.surface_brush);

                let border_pen = CreatePen(PS_SOLID, 1, COLOR_BORDER);
                let old_pen = SelectObject(hdc, border_pen as _);
                MoveToEx(hdc, 0, 40, std::ptr::null_mut());
                LineTo(hdc, rc.right, 40);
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
                    right: rc.right - 128,
                    bottom: 39,
                };
                let title_w = utf16("NoteCraft");
                DrawTextW(
                    hdc,
                    title_w.as_ptr(),
                    -1,
                    &mut title_rc,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );

                // Rounded workspace badge chip
                let ws_box = RECT {
                    left: 14,
                    top: 47,
                    right: rc.right - 84,
                    bottom: 75,
                };
                draw_round_rect(hdc, &ws_box, COLOR_SURFACE_2, COLOR_BORDER, 7);

                SelectObject(hdc, state.font_small as _);
                let ws_label = if state.active_ws_locked {
                    format!("{} [Locked]", state.active_ws_title)
                } else {
                    state.active_ws_title.clone()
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
                    left: 24,
                    top: 47,
                    right: rc.right - 92,
                    bottom: 75,
                };
                let ws_w = utf16(&ws_label);
                DrawTextW(
                    hdc,
                    ws_w.as_ptr(),
                    -1,
                    &mut ws_rc,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                );

                let status_str = if state.username.is_empty() {
                    "Not signed in".to_string()
                } else if state.total_locked_configured == 0 {
                    format!("@{} · Connected", state.username)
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
                    top: rc.bottom - 26,
                    right: rc.right - 14,
                    bottom: rc.bottom - 6,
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
