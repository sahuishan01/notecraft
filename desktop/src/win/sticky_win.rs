use crate::core::config::StickyWindowConfig;
use crate::core::markdown::{
    parse_markdown_text, render_tiptap_to_md_blocks, toggle_task_in_plain_markdown, MdBlock,
};
use crate::core::models::Item;
use crate::core::tiptap::{inspect_tiptap_doc, StickyContentMode};
use crate::win::md_view::{paint_markdown_canvas, MdFontSet, TaskHitRect};
use crate::win::theme::{
    create_modern_pill_button, draw_round_rect, handle_modern_draw_item, set_modern_button_role,
    style_modern_edit, ButtonRole, CtrlBounds,
};
use crate::win::tray::{
    WM_APP_BUBBLE_CLICK_MANAGE, WM_APP_RELOCK_WORKSPACE_FROM_STICKY, WM_APP_SAVE_STICKY,
    WM_APP_STICKY_CLOSED, WM_APP_STICKY_COMPACT, WM_APP_STICKY_LAYOUT_CHANGED,
    WM_APP_TOGGLE_NOTE_STICKY,
};
use crate::win::{
    apply_font, apply_window_opacity, create_title_font, create_ui_font, draw_resize_grip,
    edge_resize_hit_test, enable_dark_chrome, get_hwnd_text, handle_min_track_info,
    open_url_in_browser, set_always_on_top, set_hwnd_text, utf16, COLOR_ACCENT_SOFT, COLOR_BG,
    COLOR_BORDER, COLOR_MUTED, COLOR_STICKY_EDITOR_BG, COLOR_SURFACE, COLOR_TEXT, COLOR_WARN,
};
use std::sync::Once;
use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreatePen, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint, FillRect,
    InvalidateRect, LineTo, MoveToEx, SelectObject, SetBkColor, SetBkMode, SetTextColor,
    DT_END_ELLIPSIS, DT_LEFT, DT_SINGLELINE, DT_VCENTER, DT_WORDBREAK, HBRUSH, HFONT, OPAQUE,
    PAINTSTRUCT, PS_SOLID, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::EM_EMPTYUNDOBUFFER;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetWindowLongPtrW,
    GetWindowRect, KillTimer, LoadCursorW, MoveWindow, PostMessageW, RegisterClassExW,
    SendMessageW, SetTimer, SetWindowLongPtrW, ShowWindow, CS_DBLCLKS, EN_CHANGE, ES_AUTOVSCROLL,
    ES_MULTILINE, ES_READONLY, ES_WANTRETURN, GWLP_USERDATA, HTCAPTION, IDC_ARROW, SW_HIDE,
    SW_SHOW, WM_CLOSE, WM_COMMAND, WM_CTLCOLOREDIT, WM_DESTROY, WM_DRAWITEM, WM_EXITSIZEMOVE,
    WM_GETMINMAXINFO, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_MOUSEWHEEL, WM_NCHITTEST, WM_PAINT,
    WM_SIZE, WM_TIMER, WNDCLASSEXW, WS_CHILD, WS_CLIPCHILDREN, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_POPUP, WS_THICKFRAME, WS_VISIBLE, WS_VSCROLL,
};

static REGISTER_STICKY: Once = Once::new();
const STICKY_CLASS: &str = "NoteCraftStickyPadWindow";

const BTN_PIN: usize = 301;
const BTN_LOCK: usize = 302;
const BTN_WEB: usize = 303;
const BTN_BUBBLE: usize = 304;
const BTN_CLOSE: usize = 305;
const EDIT_BODY: usize = 306;
const BTN_MODE: usize = 307;
const BTN_STICKY: usize = 308;
const BTN_OPACITY: usize = 309;
const BTN_COMPACT: usize = 310;
const BTN_BROWSE: usize = 311;
const TIMER_DEBOUNCE_SYNC: usize = 1;

pub struct StickySavePayload {
    pub item_id: String,
    pub plain_text: String,
}

struct StickyState {
    item_id: String,
    workspace_id: Option<String>,
    workspace_title: Option<String>,
    title: String,
    server_url: String,
    tray_hwnd: HWND,
    always_on_top: bool,
    is_sticky: bool,
    opacity_pct: u8,
    compact_chrome: bool,
    read_only_rich: bool,
    preview_mode: bool,
    status_text: String,
    rich_banner: Option<String>,
    md_blocks: Vec<MdBlock>,
    scroll_y: i32,
    max_scroll: i32,
    task_hits: Vec<TaskHitRect>,
    dirty: bool,
    wiped: bool,
    compacting: bool,
    suppress_change: bool,
    edit_hwnd: HWND,
    btn_mode: HWND,
    btn_sticky: HWND,
    btn_opacity: HWND,
    btn_compact: HWND,
    btn_pin: HWND,
    btn_lock: HWND,
    btn_web: HWND,
    btn_bubble: HWND,
    btn_close: HWND,
    btn_browse: HWND,
    bg_brush: HBRUSH,
    surface_brush: HBRUSH,
    edit_brush: HBRUSH,
    font_title: HFONT,
    font_ui: HFONT,
    font_body: HFONT,
    md_fonts: MdFontSet,
}

impl Drop for StickyState {
    fn drop(&mut self) {
        unsafe {
            if !self.bg_brush.is_null() {
                DeleteObject(self.bg_brush);
            }
            if !self.surface_brush.is_null() {
                DeleteObject(self.surface_brush);
            }
            if !self.edit_brush.is_null() {
                DeleteObject(self.edit_brush);
            }
            if !self.font_title.is_null() {
                DeleteObject(self.font_title);
            }
            if !self.font_ui.is_null() {
                DeleteObject(self.font_ui);
            }
            if !self.font_body.is_null() {
                DeleteObject(self.font_body);
            }
        }
    }
}

fn ensure_sticky_class(hinst: HINSTANCE) {
    REGISTER_STICKY.call_once(|| {
        let cls = utf16(STICKY_CLASS);
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_DBLCLKS,
            lpfnWndProc: Some(sticky_wnd_proc),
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

fn extract_display_content(item: &Item) -> (String, bool, Option<String>) {
    match inspect_tiptap_doc(&item.content) {
        StickyContentMode::EditablePlain { text } => (text, false, None),
        StickyContentMode::ReadOnlyRichPreview {
            preview_text,
            reason,
        } => (preview_text, true, Some(reason)),
    }
}

fn to_crlf(s: &str) -> String {
    s.replace("\r\n", "\n").replace('\n', "\r\n")
}

pub fn create_sticky_window(
    tray_hwnd: HWND,
    server_url: &str,
    item: &Item,
    workspace_id: Option<String>,
    workspace_title: Option<String>,
    layout: &StickyWindowConfig,
) -> HWND {
    unsafe {
        let hinst = GetModuleHandleW(std::ptr::null());
        ensure_sticky_class(hinst);

        let ex_style = if layout.always_on_top {
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST
        } else {
            WS_EX_TOOLWINDOW
        };
        let cls = utf16(STICKY_CLASS);
        let title_str = if item.title.trim().is_empty() {
            "Untitled Note"
        } else {
            &item.title
        };
        let title_w = utf16(title_str);

        let hwnd = CreateWindowExW(
            ex_style,
            cls.as_ptr(),
            title_w.as_ptr(),
            WS_POPUP | WS_THICKFRAME | WS_CLIPCHILDREN,
            layout.x,
            layout.y,
            layout.width.max(260),
            layout.height.max(200),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinst,
            std::ptr::null(),
        );

        let bg_brush = CreateSolidBrush(COLOR_BG);
        let surface_brush = CreateSolidBrush(COLOR_SURFACE);
        let edit_brush = CreateSolidBrush(COLOR_STICKY_EDITOR_BG);
        let font_title = create_title_font(-14);
        let font_ui = create_ui_font(-12, true, false);
        let font_body = create_ui_font(-15, false, false);

        let (display_text, read_only_rich, rich_banner) = extract_display_content(item);
        let mut md_blocks = render_tiptap_to_md_blocks(&item.content);
        if md_blocks.is_empty() && !display_text.trim().is_empty() {
            md_blocks = parse_markdown_text(&display_text);
        }
        let initial_preview = read_only_rich || !display_text.trim().is_empty();

        let btn_mode = if read_only_rich {
            std::ptr::null_mut()
        } else {
            create_modern_pill_button(
                hwnd,
                BTN_MODE,
                if initial_preview { "Edit" } else { "View" },
                CtrlBounds {
                    x: 0,
                    y: 8,
                    w: 42,
                    h: 24,
                },
                font_ui,
                ButtonRole::Pill {
                    active: initial_preview,
                },
                COLOR_SURFACE,
            )
        };

        let is_sticky = item
            .properties
            .get("sticky")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let opacity_pct = layout.opacity_pct.clamp(55, 100);

        let btn_sticky = create_modern_pill_button(
            hwnd,
            BTN_STICKY,
            if is_sticky { "★" } else { "☆" },
            CtrlBounds {
                x: 0,
                y: 8,
                w: 24,
                h: 24,
            },
            font_ui,
            ButtonRole::Pill { active: is_sticky },
            COLOR_SURFACE,
        );

        let btn_opacity = create_modern_pill_button(
            hwnd,
            BTN_OPACITY,
            &format!("{opacity_pct}%"),
            CtrlBounds {
                x: 0,
                y: 8,
                w: 36,
                h: 24,
            },
            font_ui,
            ButtonRole::Pill {
                active: opacity_pct < 100,
            },
            COLOR_SURFACE,
        );

        let btn_compact = create_modern_pill_button(
            hwnd,
            BTN_COMPACT,
            if layout.compact_chrome { "▪" } else { "▫" },
            CtrlBounds {
                x: 0,
                y: 8,
                w: 22,
                h: 24,
            },
            font_ui,
            ButtonRole::Pill {
                active: layout.compact_chrome,
            },
            COLOR_SURFACE,
        );

        let btn_pin = create_modern_pill_button(
            hwnd,
            BTN_PIN,
            if layout.always_on_top { "Top" } else { "Pin" },
            CtrlBounds {
                x: 0,
                y: 8,
                w: 34,
                h: 24,
            },
            font_ui,
            ButtonRole::Pill {
                active: layout.always_on_top,
            },
            COLOR_SURFACE,
        );

        let btn_lock = if workspace_id.is_some() {
            create_modern_pill_button(
                hwnd,
                BTN_LOCK,
                "Lock",
                CtrlBounds {
                    x: 0,
                    y: 8,
                    w: 38,
                    h: 24,
                },
                font_ui,
                ButtonRole::Danger,
                COLOR_SURFACE,
            )
        } else {
            std::ptr::null_mut()
        };

        let btn_web = create_modern_pill_button(
            hwnd,
            BTN_WEB,
            "Web",
            CtrlBounds {
                x: 0,
                y: 8,
                w: 36,
                h: 24,
            },
            font_ui,
            ButtonRole::Secondary,
            COLOR_SURFACE,
        );

        let btn_bubble = create_modern_pill_button(
            hwnd,
            BTN_BUBBLE,
            "o",
            CtrlBounds {
                x: 0,
                y: 8,
                w: 24,
                h: 24,
            },
            font_ui,
            ButtonRole::Subtle,
            COLOR_SURFACE,
        );

        let btn_close = create_modern_pill_button(
            hwnd,
            BTN_CLOSE,
            "x",
            CtrlBounds {
                x: 0,
                y: 8,
                w: 24,
                h: 24,
            },
            font_ui,
            ButtonRole::Subtle,
            COLOR_SURFACE,
        );

        let btn_browse = create_modern_pill_button(
            hwnd,
            BTN_BROWSE,
            "Browse",
            CtrlBounds {
                x: 0,
                y: 42,
                w: 56,
                h: 20,
            },
            font_ui,
            ButtonRole::Secondary,
            COLOR_BG,
        );

        let edit_style = (WS_CHILD
            | WS_VISIBLE
            | WS_VSCROLL
            | ES_MULTILINE as u32
            | ES_AUTOVSCROLL as u32
            | ES_WANTRETURN as u32)
            | if read_only_rich {
                ES_READONLY as u32
            } else {
                0
            };

        let edit_cls = utf16("EDIT");
        let crlf_text = utf16(&to_crlf(&display_text));
        let edit_hwnd = CreateWindowExW(
            0,
            edit_cls.as_ptr(),
            crlf_text.as_ptr(),
            edit_style,
            14,
            66,
            260,
            160,
            hwnd,
            EDIT_BODY as _,
            hinst,
            std::ptr::null(),
        );
        apply_font(edit_hwnd, font_body);
        style_modern_edit(edit_hwnd, 10);

        let prefix = workspace_title
            .as_deref()
            .filter(|t| !t.trim().is_empty())
            .map(|t| format!("[{t}] · "))
            .unwrap_or_default();
        let state = Box::new(StickyState {
            item_id: item.id.clone(),
            workspace_id,
            workspace_title,
            title: title_str.to_string(),
            server_url: server_url.trim_end_matches('/').to_string(),
            tray_hwnd,
            always_on_top: layout.always_on_top,
            is_sticky,
            opacity_pct,
            compact_chrome: layout.compact_chrome,
            read_only_rich,
            preview_mode: initial_preview,
            status_text: if read_only_rich {
                format!("{prefix}Safe Markdown view")
            } else {
                format!("{prefix}Synced")
            },
            rich_banner,
            md_blocks,
            scroll_y: 0,
            max_scroll: 0,
            task_hits: Vec::new(),
            dirty: false,
            wiped: false,
            compacting: false,
            suppress_change: false,
            edit_hwnd,
            btn_mode,
            btn_sticky,
            btn_opacity,
            btn_compact,
            btn_pin,
            btn_lock,
            btn_web,
            btn_bubble,
            btn_close,
            btn_browse,
            bg_brush,
            surface_brush,
            edit_brush,
            font_title,
            font_ui,
            font_body,
            md_fonts: MdFontSet::new(),
        });
        let ptr = Box::into_raw(state);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, ptr as isize);

        ShowWindow(
            edit_hwnd,
            if initial_preview { SW_HIDE } else { SW_SHOW },
        );
        layout_sticky_children(hwnd, &*ptr);
        enable_dark_chrome(hwnd, true);
        apply_window_opacity(hwnd, opacity_pct);
        set_always_on_top(hwnd, layout.always_on_top);
        ShowWindow(hwnd, SW_SHOW);
        InvalidateRect(hwnd, std::ptr::null(), 1);
        hwnd
    }
}

/// # Safety
/// `hwnd` must be null or a valid `NoteCraftStickyPadWindow` handle owned by this thread.
pub unsafe fn sync_remote_item(hwnd: HWND, item: &Item) {
    if hwnd.is_null() {
        return;
    }
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut StickyState;
    if ptr.is_null() {
        return;
    }
    let state = &mut *ptr;
    if state.wiped || state.dirty {
        return;
    }
    state.title = if item.title.trim().is_empty() {
        "Untitled Note".to_string()
    } else {
        item.title.clone()
    };
    let next_sticky = item
        .properties
        .get("sticky")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    if state.is_sticky != next_sticky {
        state.is_sticky = next_sticky;
        set_hwnd_text(state.btn_sticky, if next_sticky { "★" } else { "☆" });
        set_modern_button_role(state.btn_sticky, ButtonRole::Pill { active: next_sticky });
    }
    let (display_text, read_only_rich, rich_banner) = extract_display_content(item);
    let mut next_blocks = render_tiptap_to_md_blocks(&item.content);
    if next_blocks.is_empty() && !display_text.trim().is_empty() {
        next_blocks = parse_markdown_text(&display_text);
    }
    state.md_blocks = next_blocks;
    if state.read_only_rich == read_only_rich {
        state.rich_banner = rich_banner;
        let current = get_hwnd_text(state.edit_hwnd).replace("\r\n", "\n");
        if current != display_text {
            state.suppress_change = true;
            set_hwnd_text(state.edit_hwnd, &to_crlf(&display_text));
            state.suppress_change = false;
        }
    }
    InvalidateRect(hwnd, std::ptr::null(), 1);
}

/// # Safety
/// `hwnd` must be null or a valid `NoteCraftStickyPadWindow` handle owned by this thread.
pub unsafe fn set_sticky_status(hwnd: HWND, status: &str, clear_dirty: bool) {
    if hwnd.is_null() {
        return;
    }
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut StickyState;
    if ptr.is_null() {
        return;
    }
    let state = &mut *ptr;
    if clear_dirty {
        state.dirty = false;
    }
    let prefix = state
        .workspace_title
        .as_deref()
        .filter(|t| !t.trim().is_empty())
        .map(|t| format!("[{t}] · "))
        .unwrap_or_default();
    state.status_text = format!("{prefix}{status}");
    InvalidateRect(hwnd, std::ptr::null(), 1);
}

/// Immediately clears in-memory editor buffers and destroys the sticky window when locked/relocked.
///
/// # Safety
/// `hwnd` must be null or a valid `NoteCraftStickyPadWindow` handle owned by this thread.
pub unsafe fn wipe_and_close_sticky(hwnd: HWND) {
    if hwnd.is_null() {
        return;
    }
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut StickyState;
    if !ptr.is_null() {
        let state = &mut *ptr;
        state.wiped = true;
        state.dirty = false;
        state.md_blocks.clear();
        state.task_hits.clear();
        KillTimer(hwnd, TIMER_DEBOUNCE_SYNC);
        if !state.edit_hwnd.is_null() {
            set_hwnd_text(state.edit_hwnd, "");
            SendMessageW(state.edit_hwnd, EM_EMPTYUNDOBUFFER, 0, 0);
        }
    }
    DestroyWindow(hwnd);
}

/// Flushes unsaved edits and closes a sticky window while marking it compacted onto the bubble dock.
///
/// # Safety
/// `hwnd` must be null or a valid `NoteCraftStickyPadWindow` handle owned by this thread.
pub unsafe fn compact_and_close_sticky(hwnd: HWND) {
    if hwnd.is_null() {
        return;
    }
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut StickyState;
    if !ptr.is_null() {
        let state = &mut *ptr;
        state.compacting = true;
        flush_pending_save(hwnd, state);
    }
    DestroyWindow(hwnd);
}

fn sticky_header_height(compact: bool) -> i32 {
    if compact { 32 } else { 40 }
}

fn sticky_body_top(state: &StickyState) -> i32 {
    if state.compact_chrome {
        if state.read_only_rich { 64 } else { 40 }
    } else if state.read_only_rich {
        84
    } else {
        66
    }
}

fn sticky_right_reserved(state: &StickyState) -> i32 {
    let mut r = 214; // close + bubble + compact + opacity + pin + sticky
    if state.compact_chrome {
        r += 54; // browse pill inline in compact mode
    } else {
        r += 40; // web
        if !state.btn_lock.is_null() {
            r += 42;
        }
    }
    if !state.btn_mode.is_null() {
        r += 44;
    }
    r
}

unsafe fn layout_sticky_children(hwnd: HWND, state: &StickyState) {
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    GetClientRect(hwnd, &mut rc);
    let w = (rc.right - rc.left).max(260);
    let h = (rc.bottom - rc.top).max(180);
    let btn_y = if state.compact_chrome { 5 } else { 8 };
    let btn_h = if state.compact_chrome { 22 } else { 24 };

    let mut x = w - 30;
    MoveWindow(state.btn_close, x, btn_y, 24, btn_h, 1);
    x -= 28;
    MoveWindow(state.btn_bubble, x, btn_y, 24, btn_h, 1);
    if state.compact_chrome {
        ShowWindow(state.btn_web, SW_HIDE);
        if !state.btn_lock.is_null() {
            ShowWindow(state.btn_lock, SW_HIDE);
        }
        x -= 54;
        MoveWindow(state.btn_browse, x, btn_y, 50, btn_h, 1);
    } else {
        ShowWindow(state.btn_web, SW_SHOW);
        x -= 40;
        MoveWindow(state.btn_web, x, btn_y, 36, btn_h, 1);
        if !state.btn_lock.is_null() {
            ShowWindow(state.btn_lock, SW_SHOW);
            x -= 42;
            MoveWindow(state.btn_lock, x, btn_y, 38, btn_h, 1);
        }
        MoveWindow(state.btn_browse, (w - 68).max(14), 42, 56, 20, 1);
    }
    x -= 26;
    MoveWindow(state.btn_compact, x, btn_y, 22, btn_h, 1);
    x -= 40;
    MoveWindow(state.btn_opacity, x, btn_y, 36, btn_h, 1);
    x -= 38;
    MoveWindow(state.btn_pin, x, btn_y, 34, btn_h, 1);
    x -= 28;
    MoveWindow(state.btn_sticky, x, btn_y, 24, btn_h, 1);
    if !state.btn_mode.is_null() {
        x -= 44;
        MoveWindow(state.btn_mode, x, btn_y, 40, btn_h, 1);
    }

    let body_top = sticky_body_top(state);
    MoveWindow(
        state.edit_hwnd,
        14,
        body_top,
        (w - 28).max(80),
        (h - body_top - 14).max(60),
        1,
    );
}

unsafe fn emit_layout_update(hwnd: HWND, state: &StickyState) {
    let mut wr = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    GetWindowRect(hwnd, &mut wr);
    let layout = StickyWindowConfig {
        item_id: state.item_id.clone(),
        x: wr.left,
        y: wr.top,
        width: wr.right - wr.left,
        height: wr.bottom - wr.top,
        always_on_top: state.always_on_top,
        opacity_pct: state.opacity_pct,
        compact_chrome: state.compact_chrome,
    };
    PostMessageW(
        state.tray_hwnd,
        WM_APP_STICKY_LAYOUT_CHANGED,
        0,
        Box::into_raw(Box::new(layout)) as isize,
    );
}

unsafe fn flush_pending_save(hwnd: HWND, state: &mut StickyState) {
    if state.wiped || state.read_only_rich || !state.dirty {
        return;
    }
    KillTimer(hwnd, TIMER_DEBOUNCE_SYNC);
    let plain_text = get_hwnd_text(state.edit_hwnd).replace("\r\n", "\n");
    let prefix = state
        .workspace_title
        .as_deref()
        .filter(|t| !t.trim().is_empty())
        .map(|t| format!("[{t}] · "))
        .unwrap_or_default();
    state.status_text = format!("{prefix}Syncing...");
    InvalidateRect(hwnd, std::ptr::null(), 1);
    let payload = Box::new(StickySavePayload {
        item_id: state.item_id.clone(),
        plain_text,
    });
    PostMessageW(
        state.tray_hwnd,
        WM_APP_SAVE_STICKY,
        0,
        Box::into_raw(payload) as isize,
    );
}

unsafe extern "system" fn sticky_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut StickyState;

    match msg {
        WM_DRAWITEM => {
            if let Some(res) = handle_modern_draw_item(lparam) {
                return res;
            }
        }
        WM_GETMINMAXINFO => {
            handle_min_track_info(lparam, 260, 200);
            return 0;
        }
        WM_NCHITTEST => {
            let x_screen = (lparam & 0xFFFF) as i16 as i32;
            let y_screen = ((lparam >> 16) as i16) as i32;
            let mut wr = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            GetWindowRect(hwnd, &mut wr);
            if let Some(hit) = edge_resize_hit_test(&wr, x_screen, y_screen) {
                return hit;
            }
            let res = DefWindowProcW(hwnd, msg, wparam, lparam);
            if res == windows_sys::Win32::UI::WindowsAndMessaging::HTCLIENT as isize && !ptr.is_null() {
                let state = &*ptr;
                let y = y_screen - wr.top;
                let x = x_screen - wr.left;
                let right_reserved = sticky_right_reserved(state);
                if y < sticky_header_height(state.compact_chrome) && x < (wr.right - wr.left) - right_reserved {
                    return HTCAPTION as isize;
                }
            }
            return res;
        }
        WM_SIZE => {
            if !ptr.is_null() {
                layout_sticky_children(hwnd, &*ptr);
                InvalidateRect(hwnd, std::ptr::null(), 1);
            }
            return 0;
        }
        WM_EXITSIZEMOVE => {
            if !ptr.is_null() {
                emit_layout_update(hwnd, &*ptr);
            }
            return 0;
        }
        WM_TIMER => {
            if wparam == TIMER_DEBOUNCE_SYNC && !ptr.is_null() {
                let state = &mut *ptr;
                flush_pending_save(hwnd, state);
                return 0;
            }
        }
        WM_COMMAND => {
            if !ptr.is_null() {
                let state = &mut *ptr;
                let id = wparam & 0xFFFF;
                let code = ((wparam >> 16) & 0xFFFF) as u32;
                if id == EDIT_BODY && code == EN_CHANGE && !state.suppress_change && !state.read_only_rich && !state.wiped {
                    state.dirty = true;
                    let prefix = state
                        .workspace_title
                        .as_deref()
                        .filter(|t| !t.trim().is_empty())
                        .map(|t| format!("[{t}] · "))
                        .unwrap_or_default();
                    state.status_text = format!("{prefix}Editing...");
                    SetTimer(hwnd, TIMER_DEBOUNCE_SYNC, 1500, None);
                    InvalidateRect(hwnd, std::ptr::null(), 1);
                    return 0;
                }
                match id {
                    BTN_MODE => {
                        if !state.read_only_rich && !state.wiped {
                            switch_sticky_mode(hwnd, state, !state.preview_mode);
                        }
                        return 0;
                    }
                    BTN_STICKY => {
                        let next_sticky = !state.is_sticky;
                        state.is_sticky = next_sticky;
                        set_hwnd_text(state.btn_sticky, if next_sticky { "★" } else { "☆" });
                        set_modern_button_role(
                            state.btn_sticky,
                            ButtonRole::Pill { active: next_sticky },
                        );
                        PostMessageW(
                            state.tray_hwnd,
                            WM_APP_TOGGLE_NOTE_STICKY,
                            if next_sticky { 1 } else { 0 },
                            Box::into_raw(Box::new(state.item_id.clone())) as isize,
                        );
                        return 0;
                    }
                    BTN_OPACITY => {
                        state.opacity_pct = match state.opacity_pct {
                            100 => 85,
                            85 => 70,
                            _ => 100,
                        };
                        apply_window_opacity(hwnd, state.opacity_pct);
                        set_hwnd_text(state.btn_opacity, &format!("{}%", state.opacity_pct));
                        set_modern_button_role(
                            state.btn_opacity,
                            ButtonRole::Pill {
                                active: state.opacity_pct < 100,
                            },
                        );
                        emit_layout_update(hwnd, state);
                        return 0;
                    }
                    BTN_COMPACT => {
                        state.compact_chrome = !state.compact_chrome;
                        set_hwnd_text(
                            state.btn_compact,
                            if state.compact_chrome { "▪" } else { "▫" },
                        );
                        set_modern_button_role(
                            state.btn_compact,
                            ButtonRole::Pill {
                                active: state.compact_chrome,
                            },
                        );
                        layout_sticky_children(hwnd, state);
                        emit_layout_update(hwnd, state);
                        InvalidateRect(hwnd, std::ptr::null(), 1);
                        return 0;
                    }
                    BTN_PIN => {
                        state.always_on_top = !state.always_on_top;
                        set_hwnd_text(
                            state.btn_pin,
                            if state.always_on_top { "Top" } else { "Pin" },
                        );
                        set_modern_button_role(
                            state.btn_pin,
                            ButtonRole::Pill {
                                active: state.always_on_top,
                            },
                        );
                        set_always_on_top(hwnd, state.always_on_top);
                        emit_layout_update(hwnd, state);
                        return 0;
                    }
                    BTN_LOCK => {
                        if let Some(ref ws_id) = state.workspace_id {
                            PostMessageW(
                                state.tray_hwnd,
                                WM_APP_RELOCK_WORKSPACE_FROM_STICKY,
                                0,
                                Box::into_raw(Box::new(ws_id.clone())) as isize,
                            );
                        }
                        return 0;
                    }
                    BTN_WEB => {
                        let url = format!("{}/?item={}", state.server_url, state.item_id);
                        open_url_in_browser(&url);
                        return 0;
                    }
                    BTN_BUBBLE => {
                        state.compacting = true;
                        PostMessageW(
                            state.tray_hwnd,
                            WM_APP_STICKY_COMPACT,
                            0,
                            Box::into_raw(Box::new(state.item_id.clone())) as isize,
                        );
                        return 0;
                    }
                    BTN_CLOSE => {
                        flush_pending_save(hwnd, state);
                        DestroyWindow(hwnd);
                        return 0;
                    }
                    BTN_BROWSE => {
                        PostMessageW(state.tray_hwnd, WM_APP_BUBBLE_CLICK_MANAGE, 0, 0);
                        return 0;
                    }
                    _ => {}
                }
            }
        }
        WM_CLOSE => {
            if !ptr.is_null() {
                let state = &mut *ptr;
                flush_pending_save(hwnd, state);
            }
            DestroyWindow(hwnd);
            return 0;
        }
        WM_MOUSEWHEEL => {
            if !ptr.is_null() {
                let state = &mut *ptr;
                if state.preview_mode && !state.wiped {
                    let delta = ((wparam >> 16) as i16) as i32;
                    state.scroll_y = (state.scroll_y - delta / 3).clamp(0, state.max_scroll);
                    InvalidateRect(hwnd, std::ptr::null(), 1);
                }
            }
            return 0;
        }
        WM_LBUTTONUP => {
            if !ptr.is_null() {
                let state = &mut *ptr;
                if state.preview_mode && !state.read_only_rich && !state.wiped {
                    let lx = (lparam & 0xFFFF) as i16 as i32;
                    let ly = ((lparam >> 16) & 0xFFFF) as i16 as i32;
                    if let Some(hit) = state
                        .task_hits
                        .iter()
                        .find(|h| (h.rect.left..=h.rect.right).contains(&lx) && (h.rect.top..=h.rect.bottom).contains(&ly))
                        .copied()
                    {
                        let raw = get_hwnd_text(state.edit_hwnd).replace("\r\n", "\n");
                        if let Some(updated) = toggle_task_in_plain_markdown(&raw, hit.task_ordinal) {
                            state.suppress_change = true;
                            set_hwnd_text(state.edit_hwnd, &to_crlf(&updated));
                            state.suppress_change = false;
                            state.md_blocks = parse_markdown_text(&updated);
                            state.dirty = true;
                            let prefix = state
                                .workspace_title
                                .as_deref()
                                .filter(|t| !t.trim().is_empty())
                                .map(|t| format!("[{t}] · "))
                                .unwrap_or_default();
                            state.status_text = format!("{prefix}Editing...");
                            SetTimer(hwnd, TIMER_DEBOUNCE_SYNC, 1500, None);
                            InvalidateRect(hwnd, std::ptr::null(), 1);
                        }
                        return 0;
                    }
                }
            }
        }
        WM_LBUTTONDBLCLK => {
            if !ptr.is_null() {
                let state = &mut *ptr;
                if state.preview_mode && !state.read_only_rich && !state.wiped {
                    switch_sticky_mode(hwnd, state, false);
                    return 0;
                }
            }
        }
        WM_CTLCOLOREDIT => {
            if !ptr.is_null() {
                let state = &*ptr;
                let hdc = wparam as windows_sys::Win32::Graphics::Gdi::HDC;
                SetTextColor(hdc, COLOR_TEXT);
                SetBkColor(hdc, COLOR_STICKY_EDITOR_BG);
                SetBkMode(hdc, OPAQUE as i32);
                return state.edit_brush as isize;
            }
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            if !ptr.is_null() {
                let state = &mut *ptr;
                let mut rc = RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                GetClientRect(hwnd, &mut rc);
                FillRect(hdc, &rc, state.bg_brush);

                let hdr_h = sticky_header_height(state.compact_chrome);
                let header = RECT {
                    left: 0,
                    top: 0,
                    right: rc.right,
                    bottom: hdr_h,
                };
                FillRect(hdc, &header, state.surface_brush);

                let pen = CreatePen(PS_SOLID, 1, COLOR_BORDER);
                let old_pen = SelectObject(hdc, pen as _);
                MoveToEx(hdc, 0, hdr_h, std::ptr::null_mut());
                LineTo(hdc, rc.right, hdr_h);
                MoveToEx(hdc, 0, 0, std::ptr::null_mut());
                LineTo(hdc, rc.right - 1, 0);
                LineTo(hdc, rc.right - 1, rc.bottom - 1);
                LineTo(hdc, 0, rc.bottom - 1);
                LineTo(hdc, 0, 0);
                SelectObject(hdc, old_pen);
                DeleteObject(pen as _);

                let body_top = sticky_body_top(state);
                let editor_box = RECT {
                    left: 11,
                    top: body_top - 3,
                    right: rc.right - 11,
                    bottom: rc.bottom - 11,
                };
                draw_round_rect(hdc, &editor_box, COLOR_STICKY_EDITOR_BG, COLOR_BORDER, 8);
                if state.preview_mode && !state.wiped {
                    let (content_h, hits) = paint_markdown_canvas(
                        hdc,
                        &editor_box,
                        state.scroll_y,
                        &state.md_blocks,
                        &state.md_fonts,
                    );
                    let view_h = (editor_box.bottom - editor_box.top).max(1);
                    state.max_scroll = (content_h - view_h).max(0);
                    if state.scroll_y > state.max_scroll {
                        state.scroll_y = state.max_scroll;
                    }
                    state.task_hits = hits;
                }

                SetBkMode(hdc, TRANSPARENT as i32);
                let old_font = SelectObject(hdc, state.font_title as _);
                SetTextColor(hdc, COLOR_TEXT);
                let right_reserved = sticky_right_reserved(state);
                let mut title_rc = RECT {
                    left: 14,
                    top: 2,
                    right: (rc.right - right_reserved).max(40),
                    bottom: hdr_h - 1,
                };
                let title_w = utf16(&state.title);
                DrawTextW(
                    hdc,
                    title_w.as_ptr(),
                    -1,
                    &mut title_rc,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                );

                SelectObject(hdc, state.font_ui as _);
                if state.read_only_rich {
                    SetTextColor(hdc, COLOR_WARN);
                    let banner = state
                        .rich_banner
                        .as_deref()
                        .unwrap_or("Rich formatting preview — open in browser to edit.");
                    let top = hdr_h + 4;
                    let mut b_rc = RECT {
                        left: 14,
                        top,
                        right: (rc.right - if state.compact_chrome { 14 } else { 76 }).max(40),
                        bottom: body_top - 4,
                    };
                    let b_w = utf16(banner);
                    DrawTextW(hdc, b_w.as_ptr(), -1, &mut b_rc, DT_LEFT | DT_WORDBREAK);
                } else if !state.compact_chrome {
                    SetTextColor(
                        hdc,
                        if state.dirty { COLOR_ACCENT_SOFT } else { COLOR_MUTED },
                    );
                    let mut st_rc = RECT {
                        left: 14,
                        top: 42,
                        right: (rc.right - 76).max(40),
                        bottom: 62,
                    };
                    let st_w = utf16(&state.status_text);
                    DrawTextW(
                        hdc,
                        st_w.as_ptr(),
                        -1,
                        &mut st_rc,
                        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                    );
                }
                SelectObject(hdc, old_font);
                draw_resize_grip(hdc, &rc);
            }
            EndPaint(hwnd, &ps);
            return 0;
        }
        WM_DESTROY => {
            if !ptr.is_null() {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                let boxed = Box::from_raw(ptr);
                PostMessageW(
                    boxed.tray_hwnd,
                    WM_APP_STICKY_CLOSED,
                    if boxed.wiped {
                        1
                    } else if boxed.compacting {
                        2
                    } else {
                        0
                    },
                    Box::into_raw(Box::new(boxed.item_id.clone())) as isize,
                );
                drop(boxed);
            }
            return 0;
        }
        _ => {}
    }

    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe fn switch_sticky_mode(hwnd: HWND, state: &mut StickyState, preview: bool) {
    state.preview_mode = preview;
    state.scroll_y = 0;
    if preview {
        let plain = get_hwnd_text(state.edit_hwnd).replace("\r\n", "\n");
        state.md_blocks = parse_markdown_text(&plain);
        ShowWindow(state.edit_hwnd, SW_HIDE);
    } else {
        ShowWindow(state.edit_hwnd, SW_SHOW);
        SetFocus(state.edit_hwnd);
    }
    if !state.btn_mode.is_null() {
        set_hwnd_text(state.btn_mode, if preview { "Edit" } else { "View" });
        set_modern_button_role(state.btn_mode, ButtonRole::Pill { active: preview });
    }
    InvalidateRect(hwnd, std::ptr::null(), 1);
}
