pub mod autostart;
pub mod bubble_panel_win;
pub mod bubble_win;
pub mod dialogs;
pub mod http;
pub mod md_view;
pub mod sticky_win;
pub mod theme;
pub mod tray;
pub mod updater;
pub mod vault;
pub mod widget_win;

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use windows_sys::Win32::Foundation::{
    GetLastError, CloseHandle, BOOL, ERROR_ALREADY_EXISTS, HANDLE, HWND, LPARAM, RECT, WPARAM,
    TRUE,
};
use windows_sys::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWCP_ROUND, DWMWA_USE_IMMERSIVE_DARK_MODE,
    DWMWA_WINDOW_CORNER_PREFERENCE,
};
use windows_sys::Win32::Graphics::Gdi::{
    CreateFontW, CreatePen, DeleteObject, LineTo, MoveToEx, SelectObject, CLEARTYPE_QUALITY,
    DEFAULT_CHARSET, DEFAULT_PITCH, FF_SWISS, FW_BOLD, FW_NORMAL, FW_SEMIBOLD, HDC, HFONT,
    PS_SOLID,
};
use windows_sys::Win32::System::ProcessStatus::K32EmptyWorkingSet;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::Threading::{CreateMutexW, GetCurrentProcess};
use windows_sys::Win32::Foundation::SYSTEMTIME;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW, MessageBoxW, SendMessageW,
    SetLayeredWindowAttributes, SetWindowLongPtrW, SetWindowPos, SetWindowTextW, GWL_EXSTYLE,
    HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT,
    HWND_NOTOPMOST, HWND_TOPMOST, LWA_ALPHA, MB_ICONERROR, MB_OK, MINMAXINFO, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SW_SHOWNORMAL, WM_SETFONT, WS_EX_LAYERED,
};

pub const COLOR_BG: u32 = rgb(0x1D, 0x21, 0x1F);
pub const COLOR_SURFACE: u32 = rgb(0x24, 0x29, 0x26);
pub const COLOR_SURFACE_2: u32 = rgb(0x2D, 0x33, 0x30);
pub const COLOR_SURFACE_HOVER: u32 = rgb(0x37, 0x3F, 0x3B);
pub const COLOR_EDIT_BG: u32 = rgb(0x2D, 0x33, 0x30);
pub const COLOR_STICKY_EDITOR_BG: u32 = rgb(0x19, 0x1D, 0x1B);
pub const COLOR_BORDER: u32 = rgb(0x38, 0x40, 0x3C);
pub const COLOR_BORDER_STRONG: u32 = rgb(0x49, 0x53, 0x4E);
pub const COLOR_ACCENT: u32 = rgb(0x84, 0xAC, 0x97);
pub const COLOR_ACCENT_HOVER: u32 = rgb(0x97, 0xBC, 0xA8);
pub const COLOR_ACCENT_SOFT: u32 = rgb(0x84, 0xAC, 0x97);
pub const COLOR_ACCENT_CONTRAST: u32 = rgb(0x16, 0x20, 0x1B);
pub const COLOR_TEXT: u32 = rgb(0xE8, 0xE6, 0xDF);
pub const COLOR_MUTED: u32 = rgb(0xA3, 0xAB, 0xA4);
pub const COLOR_DANGER: u32 = rgb(0xDC, 0x8A, 0x82);
pub const COLOR_DANGER_BG: u32 = rgb(0x35, 0x23, 0x22);
pub const COLOR_WARN: u32 = rgb(0xD4, 0xA3, 0x59);

pub const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

pub fn utf16(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

pub fn copy_utf16_into(dst: &mut [u16], s: &str) {
    dst.fill(0);
    let max_chars = dst.len().saturating_sub(1);
    for (slot, ch) in dst.iter_mut().take(max_chars).zip(s.encode_utf16()) {
        *slot = ch;
    }
}

/// # Safety
/// `hwnd` must be a valid Win32 window/control handle belonging to the current thread.
pub unsafe fn get_hwnd_text(hwnd: HWND) -> String {
    let len = GetWindowTextLengthW(hwnd);
    if len <= 0 {
        return String::new();
    }
    let mut buf = vec![0_u16; (len + 1) as usize];
    let copied = GetWindowTextW(hwnd, buf.as_mut_ptr(), len + 1);
    if copied <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..copied as usize])
}

/// # Safety
/// `hwnd` must be a valid Win32 window/control handle.
pub unsafe fn set_hwnd_text(hwnd: HWND, text: &str) {
    let wide = utf16(text);
    SetWindowTextW(hwnd, wide.as_ptr());
}

/// # Safety
/// `hwnd` and `font` must be valid GDI/Win32 handles when non-null.
pub unsafe fn apply_font(hwnd: HWND, font: HFONT) {
    if !hwnd.is_null() && !font.is_null() {
        SendMessageW(hwnd, WM_SETFONT, font as WPARAM, 1 as LPARAM);
    }
}

pub fn create_ui_font(height: i32, bold: bool, mono: bool) -> HFONT {
    create_styled_font(height, bold, false, false, mono)
}

pub fn create_styled_font(
    height: i32,
    bold: bool,
    italic: bool,
    strike: bool,
    mono: bool,
) -> HFONT {
    let face = if mono { "Consolas" } else { "Segoe UI" };
    let face_w = utf16(face);
    let weight = if bold { FW_SEMIBOLD } else { FW_NORMAL };
    unsafe {
        CreateFontW(
            height,
            0,
            0,
            0,
            weight as i32,
            if italic { 1 } else { 0 },
            0,
            if strike { 1 } else { 0 },
            DEFAULT_CHARSET as u32,
            0,
            0,
            CLEARTYPE_QUALITY as u32,
            (DEFAULT_PITCH | FF_SWISS) as u32,
            face_w.as_ptr(),
        )
    }
}

pub fn create_title_font(height: i32) -> HFONT {
    let face_w = utf16("Segoe UI");
    unsafe {
        CreateFontW(
            height,
            0,
            0,
            0,
            FW_BOLD as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            0,
            0,
            CLEARTYPE_QUALITY as u32,
            (DEFAULT_PITCH | FF_SWISS) as u32,
            face_w.as_ptr(),
        )
    }
}

/// # Safety
/// `hwnd` must be a valid top-level Win32 window handle.
pub unsafe fn enable_dark_chrome(hwnd: HWND, round_corners: bool) {
    let dark: BOOL = TRUE;
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
        &dark as *const BOOL as *const core::ffi::c_void,
        std::mem::size_of::<BOOL>() as u32,
    );
    if round_corners {
        let pref = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            &pref as *const i32 as *const core::ffi::c_void,
            std::mem::size_of::<i32>() as u32,
        );
    }
}

/// # Safety
/// `hwnd` must be a valid top-level Win32 window handle.
pub unsafe fn set_always_on_top(hwnd: HWND, topmost: bool) {
    let insert_after = if topmost { HWND_TOPMOST } else { HWND_NOTOPMOST };
    SetWindowPos(
        hwnd,
        insert_after,
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
    );
}

pub fn trim_working_set() {
    unsafe {
        let _ = K32EmptyWorkingSet(GetCurrentProcess());
    }
}

pub fn open_url_in_browser(url: &str) {
    let Some(safe) = crate::core::markdown::sanitize_external_url(url) else {
        return;
    };
    let op = utf16("open");
    let target = utf16(&safe);
    unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        );
    }
}

pub fn show_fatal_error(msg: &str) {
    let title = utf16("NoteCraft Desktop Error");
    let text = utf16(msg);
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}

pub struct InstanceGuard(HANDLE);

impl Drop for InstanceGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

pub fn acquire_single_instance() -> Option<InstanceGuard> {
    let name = utf16("Local\\NoteCraftDesktopSingleton");
    unsafe {
        let handle = CreateMutexW(std::ptr::null(), 1, name.as_ptr());
        if handle.is_null() {
            return Some(InstanceGuard(std::ptr::null_mut()));
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            CloseHandle(handle);
            return None;
        }
        Some(InstanceGuard(handle))
    }
}

pub fn today_local_iso() -> String {
    unsafe {
        let mut st: SYSTEMTIME = std::mem::zeroed();
        GetLocalTime(&mut st);
        format!("{:04}-{:02}-{:02}", st.wYear, st.wMonth, st.wDay)
    }
}

pub fn edge_resize_hit_test(wr: &RECT, x_screen: i32, y_screen: i32) -> Option<isize> {
    const BORDER: i32 = 6;
    const CORNER: i32 = 14;
    let near_left = x_screen < wr.left + BORDER;
    let near_right = x_screen >= wr.right - BORDER;
    let near_top = y_screen < wr.top + BORDER;
    let near_bottom = y_screen >= wr.bottom - BORDER;

    if x_screen < wr.left + CORNER && y_screen < wr.top + CORNER {
        return Some(HTTOPLEFT as isize);
    }
    if x_screen >= wr.right - CORNER && y_screen < wr.top + CORNER {
        return Some(HTTOPRIGHT as isize);
    }
    if x_screen < wr.left + CORNER && y_screen >= wr.bottom - CORNER {
        return Some(HTBOTTOMLEFT as isize);
    }
    if x_screen >= wr.right - CORNER && y_screen >= wr.bottom - CORNER {
        return Some(HTBOTTOMRIGHT as isize);
    }
    if near_left {
        return Some(HTLEFT as isize);
    }
    if near_right {
        return Some(HTRIGHT as isize);
    }
    if near_top {
        return Some(HTTOP as isize);
    }
    if near_bottom {
        return Some(HTBOTTOM as isize);
    }
    None
}

/// # Safety
/// `lparam` must be a valid `MINMAXINFO*` from a `WM_GETMINMAXINFO` message.
pub unsafe fn handle_min_track_info(lparam: LPARAM, min_w: i32, min_h: i32) {
    if lparam == 0 {
        return;
    }
    let mmi = &mut *(lparam as *mut MINMAXINFO);
    mmi.ptMinTrackSize.x = min_w;
    mmi.ptMinTrackSize.y = min_h;
}

/// # Safety
/// `hdc` must be a valid GDI device context for the target client `rc`.
pub unsafe fn draw_resize_grip(hdc: HDC, rc: &RECT) {
    let pen = CreatePen(PS_SOLID, 1, COLOR_ACCENT_SOFT);
    let old = SelectObject(hdc, pen as _);
    for off in [4, 7, 10] {
        MoveToEx(hdc, rc.right - off - 2, rc.bottom - 3, std::ptr::null_mut());
        LineTo(hdc, rc.right - 2, rc.bottom - off - 3);
    }
    SelectObject(hdc, old);
    DeleteObject(pen as _);
}

/// # Safety
/// `hwnd` must be a valid top-level Win32 window handle.
pub unsafe fn apply_window_opacity(hwnd: HWND, opacity_pct: u8) {
    let clamped = opacity_pct.clamp(55, 100);
    let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
    if clamped >= 100 {
        if (ex & (WS_EX_LAYERED as isize)) != 0 {
            SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex & !(WS_EX_LAYERED as isize));
        }
    } else {
        if (ex & (WS_EX_LAYERED as isize)) == 0 {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | (WS_EX_LAYERED as isize));
        }
        let alpha = ((clamped as u32 * 255) / 100).clamp(120, 255) as u8;
        SetLayeredWindowAttributes(hwnd, 0, alpha, LWA_ALPHA);
    }
}

pub fn run_app() -> Result<(), String> {
    let Some(_guard) = acquire_single_instance() else {
        return Ok(());
    };
    tray::run_tray_loop()
}
