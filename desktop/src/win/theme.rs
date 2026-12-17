use crate::win::{
    apply_font, get_hwnd_text, utf16, COLOR_ACCENT, COLOR_ACCENT_CONTRAST, COLOR_ACCENT_HOVER,
    COLOR_BG, COLOR_BORDER, COLOR_BORDER_STRONG, COLOR_DANGER, COLOR_DANGER_BG, COLOR_MUTED,
    COLOR_SURFACE_2, COLOR_SURFACE_HOVER, COLOR_TEXT,
};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreatePen, CreateSolidBrush, DeleteObject, DrawTextW, FillRect, InvalidateRect, LineTo,
    MoveToEx, RoundRect, SelectObject, SetBkMode, SetTextColor, DT_CENTER, DT_END_ELLIPSIS,
    DT_LEFT, DT_SINGLELINE, DT_VCENTER, HBRUSH, HDC, HFONT, PS_SOLID, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_sys::Win32::UI::Controls::{
    DRAWITEMSTRUCT, EM_SETMARGINS, MEASUREITEMSTRUCT, ODS_SELECTED, ODT_BUTTON, ODT_LISTBOX,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, CreateWindowExW, GetWindowLongPtrW, SendMessageW, SetWindowLongPtrW,
    BS_OWNERDRAW, EC_LEFTMARGIN, EC_RIGHTMARGIN, GWLP_USERDATA, GWLP_WNDPROC, LB_GETTEXT,
    LB_GETTEXTLEN, WM_DESTROY, WM_MOUSEMOVE, WNDPROC, WS_CHILD, WS_TABSTOP, WS_VISIBLE,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonRole {
    Primary,
    Secondary,
    Pill { active: bool },
    Subtle,
    Danger,
}

#[derive(Clone, Copy)]
pub struct CtrlBounds {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

struct ModernBtnState {
    role: ButtonRole,
    parent_bg: u32,
    radius: i32,
    is_checkbox: bool,
    checked: bool,
    hovered: bool,
    orig_proc: WNDPROC,
}

pub fn create_modern_button(
    parent: HWND,
    id: usize,
    text: &str,
    b: CtrlBounds,
    font: HFONT,
    role: ButtonRole,
    parent_bg: u32,
) -> HWND {
    create_owner_btn_inner(parent, id, text, b, font, role, parent_bg, 8, false, false)
}

pub fn create_modern_pill_button(
    parent: HWND,
    id: usize,
    text: &str,
    b: CtrlBounds,
    font: HFONT,
    role: ButtonRole,
    parent_bg: u32,
) -> HWND {
    create_owner_btn_inner(parent, id, text, b, font, role, parent_bg, 6, false, false)
}

pub fn create_modern_checkbox(
    parent: HWND,
    id: usize,
    text: &str,
    b: CtrlBounds,
    font: HFONT,
    checked: bool,
    parent_bg: u32,
) -> HWND {
    create_owner_btn_inner(
        parent,
        id,
        text,
        b,
        font,
        ButtonRole::Subtle,
        parent_bg,
        6,
        true,
        checked,
    )
}

#[allow(clippy::too_many_arguments)]
fn create_owner_btn_inner(
    parent: HWND,
    id: usize,
    text: &str,
    b: CtrlBounds,
    font: HFONT,
    role: ButtonRole,
    parent_bg: u32,
    radius: i32,
    is_checkbox: bool,
    checked: bool,
) -> HWND {
    let cls = utf16("BUTTON");
    let txt = utf16(text);
    unsafe {
        let hwnd = CreateWindowExW(
            0,
            cls.as_ptr(),
            txt.as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW as u32,
            b.x,
            b.y,
            b.w,
            b.h,
            parent,
            id as _,
            std::ptr::null_mut(),
            std::ptr::null(),
        );
        apply_font(hwnd, font);
        let orig_proc_raw = GetWindowLongPtrW(hwnd, GWLP_WNDPROC);
        let orig_proc: WNDPROC = if orig_proc_raw != 0 {
            Some(std::mem::transmute::<
                isize,
                unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
            >(orig_proc_raw))
        } else {
            None
        };
        let state = Box::new(ModernBtnState {
            role,
            parent_bg,
            radius,
            is_checkbox,
            checked,
            hovered: false,
            orig_proc,
        });
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(state) as isize);
        SetWindowLongPtrW(hwnd, GWLP_WNDPROC, btn_hover_proc as *const () as isize);
        hwnd
    }
}

/// # Safety
/// `hwnd` must be a valid modern button/checkbox created by `theme::create_modern_*`.
pub unsafe fn set_modern_button_role(hwnd: HWND, role: ButtonRole) {
    if hwnd.is_null() {
        return;
    }
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut ModernBtnState;
    if !ptr.is_null() {
        (*ptr).role = role;
        InvalidateRect(hwnd, std::ptr::null(), 0);
    }
}

/// # Safety
/// `hwnd` must be a valid modern checkbox created by `theme::create_modern_checkbox`.
pub unsafe fn toggle_modern_checkbox(hwnd: HWND) -> bool {
    if hwnd.is_null() {
        return false;
    }
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut ModernBtnState;
    if ptr.is_null() {
        return false;
    }
    let next = !(*ptr).checked;
    (*ptr).checked = next;
    InvalidateRect(hwnd, std::ptr::null(), 0);
    next
}

/// # Safety
/// `hwnd` must be a valid modern checkbox created by `theme::create_modern_checkbox`.
pub unsafe fn is_modern_checkbox_checked(hwnd: HWND) -> bool {
    if hwnd.is_null() {
        return false;
    }
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut ModernBtnState;
    if ptr.is_null() {
        return false;
    }
    (*ptr).checked
}

unsafe extern "system" fn btn_hover_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut ModernBtnState;
    let orig = if !ptr.is_null() { (*ptr).orig_proc } else { None };

    match msg {
        WM_MOUSEMOVE => {
            if !ptr.is_null() && !(*ptr).hovered {
                (*ptr).hovered = true;
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut tme);
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
        }
        windows_sys::Win32::UI::Controls::WM_MOUSELEAVE => {
            if !ptr.is_null() && (*ptr).hovered {
                (*ptr).hovered = false;
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
        }
        WM_DESTROY if !ptr.is_null() => {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            if let Some(prev) = orig {
                SetWindowLongPtrW(hwnd, GWLP_WNDPROC, prev as *const () as isize);
            }
            let res = CallWindowProcW(orig, hwnd, msg, wparam, lparam);
            drop(Box::from_raw(ptr));
            return res;
        }
        _ => {}
    }

    CallWindowProcW(orig, hwnd, msg, wparam, lparam)
}

/// # Safety
/// `lparam` must point to a valid Win32 `DRAWITEMSTRUCT`.
pub unsafe fn handle_modern_draw_item(lparam: LPARAM) -> Option<LRESULT> {
    if lparam == 0 {
        return None;
    }
    let dis = &*(lparam as *const DRAWITEMSTRUCT);
    if dis.CtlType == ODT_BUTTON {
        let ptr = GetWindowLongPtrW(dis.hwndItem, GWLP_USERDATA) as *const ModernBtnState;
        if ptr.is_null() {
            return None;
        }
        let st = &*ptr;
        let label = get_hwnd_text(dis.hwndItem);
        let pressed = (dis.itemState & ODS_SELECTED) != 0;

        let parent_brush = CreateSolidBrush(st.parent_bg);
        FillRect(dis.hDC, &dis.rcItem, parent_brush);
        DeleteObject(parent_brush as _);

        SetBkMode(dis.hDC, TRANSPARENT as i32);

        if st.is_checkbox {
            draw_checkbox_control(dis.hDC, &dis.rcItem, st.checked, st.hovered, &label);
            return Some(1);
        }

        let (fill, border, text_col) = match st.role {
            ButtonRole::Primary => {
                let bg = if pressed || st.hovered {
                    COLOR_ACCENT_HOVER
                } else {
                    COLOR_ACCENT
                };
                (bg, bg, COLOR_ACCENT_CONTRAST)
            }
            ButtonRole::Secondary => (
                if pressed || st.hovered {
                    COLOR_SURFACE_HOVER
                } else {
                    COLOR_SURFACE_2
                },
                if st.hovered { COLOR_ACCENT } else { COLOR_BORDER_STRONG },
                COLOR_TEXT,
            ),
            ButtonRole::Pill { active } => {
                if active {
                    let bg = if st.hovered {
                        COLOR_ACCENT_HOVER
                    } else {
                        COLOR_ACCENT
                    };
                    (bg, bg, COLOR_ACCENT_CONTRAST)
                } else {
                    (
                        if st.hovered {
                            COLOR_SURFACE_HOVER
                        } else {
                            COLOR_SURFACE_2
                        },
                        COLOR_BORDER,
                        if st.hovered { COLOR_TEXT } else { COLOR_MUTED },
                    )
                }
            }
            ButtonRole::Subtle => (
                if pressed || st.hovered {
                    COLOR_SURFACE_2
                } else {
                    st.parent_bg
                },
                if st.hovered { COLOR_BORDER_STRONG } else { st.parent_bg },
                if st.hovered { COLOR_TEXT } else { COLOR_MUTED },
            ),
            ButtonRole::Danger => (
                if st.hovered {
                    crate::win::rgb(0x46, 0x2D, 0x2B)
                } else {
                    COLOR_DANGER_BG
                },
                crate::win::rgb(0x5E, 0x3A, 0x37),
                COLOR_DANGER,
            ),
        };

        draw_round_rect(dis.hDC, &dis.rcItem, fill, border, st.radius);
        SetTextColor(dis.hDC, text_col);
        let mut txt_rc = dis.rcItem;
        if pressed {
            txt_rc.top += 1;
            txt_rc.bottom += 1;
        }
        let wide = utf16(&label);
        DrawTextW(
            dis.hDC,
            wide.as_ptr(),
            -1,
            &mut txt_rc,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        return Some(1);
    }

    if dis.CtlType == ODT_LISTBOX {
        draw_modern_listbox_item(dis);
        return Some(1);
    }

    None
}

unsafe fn draw_checkbox_control(
    hdc: HDC,
    rc: &RECT,
    checked: bool,
    hovered: bool,
    label: &str,
) {
    let cy = (rc.top + rc.bottom) / 2;
    let box_rc = RECT {
        left: rc.left + 2,
        top: cy - 8,
        right: rc.left + 18,
        bottom: cy + 8,
    };
    let fill = if checked {
        COLOR_ACCENT
    } else if hovered {
        COLOR_SURFACE_HOVER
    } else {
        COLOR_SURFACE_2
    };
    let border = if checked || hovered {
        COLOR_ACCENT
    } else {
        COLOR_BORDER_STRONG
    };
    draw_round_rect(hdc, &box_rc, fill, border, 4);

    if checked {
        let pen = CreatePen(PS_SOLID, 2, COLOR_ACCENT_CONTRAST);
        let old_pen = SelectObject(hdc, pen as _);
        MoveToEx(hdc, box_rc.left + 4, box_rc.top + 8, std::ptr::null_mut());
        LineTo(hdc, box_rc.left + 7, box_rc.top + 11);
        LineTo(hdc, box_rc.left + 13, box_rc.top + 5);
        SelectObject(hdc, old_pen);
        DeleteObject(pen as _);
    }

    SetTextColor(hdc, COLOR_TEXT);
    let mut txt_rc = RECT {
        left: rc.left + 26,
        top: rc.top,
        right: rc.right - 4,
        bottom: rc.bottom,
    };
    let wide = utf16(label);
    DrawTextW(
        hdc,
        wide.as_ptr(),
        -1,
        &mut txt_rc,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );
}

unsafe fn draw_modern_listbox_item(dis: &DRAWITEMSTRUCT) {
    let bg_brush = CreateSolidBrush(COLOR_SURFACE_2);
    FillRect(dis.hDC, &dis.rcItem, bg_brush);
    DeleteObject(bg_brush as _);

    if dis.itemID == u32::MAX {
        return;
    }

    let len = SendMessageW(dis.hwndItem, LB_GETTEXTLEN, dis.itemID as usize, 0);
    if len <= 0 {
        return;
    }
    let mut buf = vec![0_u16; (len + 1) as usize];
    SendMessageW(dis.hwndItem, LB_GETTEXT, dis.itemID as usize, buf.as_mut_ptr() as LPARAM);
    let text = String::from_utf16_lossy(&buf[..len as usize]);

    let selected = (dis.itemState & ODS_SELECTED) != 0;
    if selected {
        let pill_rc = RECT {
            left: dis.rcItem.left + 3,
            top: dis.rcItem.top + 2,
            right: dis.rcItem.right - 3,
            bottom: dis.rcItem.bottom - 2,
        };
        draw_round_rect(dis.hDC, &pill_rc, COLOR_ACCENT, COLOR_ACCENT, 6);
        SetTextColor(dis.hDC, COLOR_ACCENT_CONTRAST);
    } else {
        SetTextColor(dis.hDC, COLOR_TEXT);
    }

    SetBkMode(dis.hDC, TRANSPARENT as i32);
    let mut txt_rc = RECT {
        left: dis.rcItem.left + 10,
        top: dis.rcItem.top,
        right: dis.rcItem.right - 10,
        bottom: dis.rcItem.bottom,
    };
    let wide = utf16(&text);
    DrawTextW(
        dis.hDC,
        wide.as_ptr(),
        -1,
        &mut txt_rc,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );
}

/// # Safety
/// `lparam` must point to a valid Win32 `MEASUREITEMSTRUCT`.
pub unsafe fn handle_modern_measure_item(lparam: LPARAM, row_height: u32) -> Option<LRESULT> {
    if lparam == 0 {
        return None;
    }
    let mis = &mut *(lparam as *mut MEASUREITEMSTRUCT);
    if mis.CtlType == ODT_LISTBOX {
        mis.itemHeight = row_height;
        return Some(1);
    }
    None
}

/// # Safety
/// `hdc` must be a valid GDI device context.
pub unsafe fn draw_round_rect(hdc: HDC, rc: &RECT, fill: u32, border: u32, radius: i32) {
    let brush: HBRUSH = CreateSolidBrush(fill);
    let pen = CreatePen(PS_SOLID, 1, border);
    let old_brush = SelectObject(hdc, brush as _);
    let old_pen = SelectObject(hdc, pen as _);
    RoundRect(hdc, rc.left, rc.top, rc.right, rc.bottom, radius, radius);
    SelectObject(hdc, old_brush);
    SelectObject(hdc, old_pen);
    DeleteObject(brush as _);
    DeleteObject(pen as _);
}

/// # Safety
/// `hwnd` must be a valid EDIT window handle.
pub unsafe fn style_modern_edit(hwnd: HWND, margin_px: u16) {
    if hwnd.is_null() {
        return;
    }
    let packed = ((margin_px as usize) << 16) | (margin_px as usize);
    SendMessageW(
        hwnd,
        EM_SETMARGINS,
        (EC_LEFTMARGIN | EC_RIGHTMARGIN) as usize,
        packed as isize,
    );
    apply_dark_theme(hwnd, "DarkMode_Explorer");
}

/// # Safety
/// `hwnd` must be a valid Win32 control handle.
pub unsafe fn apply_dark_theme(hwnd: HWND, theme_name: &str) {
    if hwnd.is_null() {
        return;
    }
    let dll = utf16("uxtheme.dll");
    let hmod = LoadLibraryW(dll.as_ptr());
    if hmod.is_null() {
        return;
    }
    if let Some(addr) = GetProcAddress(hmod, c"SetWindowTheme".as_ptr().cast()) {
        type SetWindowThemeFn = unsafe extern "system" fn(
            HWND,
            windows_sys::core::PCWSTR,
            windows_sys::core::PCWSTR,
        ) -> i32;
        let func: SetWindowThemeFn = std::mem::transmute(addr);
        let sub = utf16(theme_name);
        let _ = func(hwnd, sub.as_ptr(), std::ptr::null());
    }
}

/// # Safety
/// Always safe; returns `true` only if HWND valid.
pub fn init_bg_color() -> u32 {
    COLOR_BG
}
