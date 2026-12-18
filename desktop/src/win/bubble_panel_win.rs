use crate::core::sync::{
    filter_bubble_panel_items, filter_bubble_tasks, BubblePanelItem, BubbleTaskPanelItem,
};
use crate::win::bubble_win::get_work_area;
use crate::win::theme::{
    create_modern_pill_button, draw_round_rect, handle_modern_draw_item, set_modern_button_role,
    style_modern_edit, ButtonRole, CtrlBounds,
};
use crate::win::tray::{
    WM_APP_BUBBLE_CLOSE_ALL_NOTES, WM_APP_BUBBLE_CLOSE_NOTE, WM_APP_BUBBLE_HIDE_PANEL,
    WM_APP_BUBBLE_NEW_STICKY, WM_APP_BUBBLE_OPEN_NOTE, WM_APP_BUBBLE_PANEL_LAYOUT_CHANGED,
    WM_APP_BUBBLE_TOGGLE_TASK, WM_APP_SWITCH_WORKSPACE, WM_APP_TOGGLE_NOTE_STICKY,
};
use crate::win::{
    apply_font, apply_window_opacity, create_title_font, create_ui_font, draw_resize_grip,
    edge_resize_hit_test, enable_dark_chrome, get_hwnd_text, handle_min_track_info, set_hwnd_text,
    utf16, COLOR_ACCENT_CONTRAST, COLOR_ACCENT_SOFT, COLOR_BG, COLOR_BORDER, COLOR_DANGER,
    COLOR_DANGER_BG, COLOR_MUTED, COLOR_STICKY_EDITOR_BG, COLOR_SURFACE, COLOR_SURFACE_2,
    COLOR_SURFACE_HOVER, COLOR_TEXT,
};
use std::sync::Once;
use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreatePen, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint, FillRect,
    IntersectClipRect, InvalidateRect, LineTo, MoveToEx, RestoreDC, SaveDC, SelectObject,
    SetBkColor, SetBkMode, SetTextColor, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_SINGLELINE,
    DT_VCENTER, HBRUSH, HDC, HFONT, OPAQUE, PAINTSTRUCT, PS_SOLID, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetClientRect, GetWindowLongPtrW, GetWindowRect, LoadCursorW,
    MoveWindow, PostMessageW, RegisterClassExW, SendMessageW, SetForegroundWindow,
    SetWindowLongPtrW, ShowWindow, EN_CHANGE, ES_AUTOHSCROLL, GWLP_USERDATA, HTCAPTION, IDC_ARROW,
    SW_HIDE, SW_SHOW, WM_CLOSE, WM_COMMAND, WM_CTLCOLOREDIT, WM_DESTROY, WM_DRAWITEM,
    WM_EXITSIZEMOVE, WM_GETMINMAXINFO, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCHITTEST,
    WM_PAINT, WM_SIZE, WNDCLASSEXW, WS_CHILD, WS_CLIPCHILDREN, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_POPUP, WS_TABSTOP, WS_THICKFRAME, WS_VISIBLE,
};

static REGISTER_PANEL: Once = Once::new();
const PANEL_CLASS: &str = "NoteCraftBubbleNotesPanel";

const BTN_SWITCH_WS: usize = 701;
const BTN_NEW_STICKY: usize = 702;
const BTN_HIDE: usize = 703;
const BTN_SCOPE: usize = 704;
const BTN_CLOSE_ALL: usize = 705;
const EDIT_SEARCH: usize = 706;
const BTN_TAB_NOTES: usize = 707;
const BTN_TAB_TASKS: usize = 708;
const BTN_OPACITY: usize = 709;

const LIST_TOP: i32 = 112;
const FOOTER_H: i32 = 36;
const ROW_H: i32 = 46;
const ROW_GAP: i32 = 6;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BubbleTaskTogglePayload {
    pub item_id: String,
    pub task_index: usize,
    pub checked: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PanelTab {
    Notes,
    Tasks,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RowClickZone {
    Main,
    Action,
    Pin,
    Close,
}

struct PanelState {
    tray_hwnd: HWND,
    active_ws_id: Option<String>,
    active_ws_title: String,
    tab: PanelTab,
    scope_all_ws: bool,
    show_completed_tasks: bool,
    opacity_pct: u8,
    all_entries: Vec<BubblePanelItem>,
    filtered_entries: Vec<BubblePanelItem>,
    all_tasks: Vec<BubbleTaskPanelItem>,
    filtered_tasks: Vec<BubbleTaskPanelItem>,
    scroll_y: i32,
    max_scroll: i32,
    hovered_row: Option<usize>,
    edit_search: HWND,
    btn_switch_ws: HWND,
    btn_new_sticky: HWND,
    btn_opacity: HWND,
    btn_hide: HWND,
    btn_tab_notes: HWND,
    btn_tab_tasks: HWND,
    btn_scope: HWND,
    btn_close_all: HWND,
    bg_brush: HBRUSH,
    surface_brush: HBRUSH,
    edit_brush: HBRUSH,
    font_title: HFONT,
    font_ui: HFONT,
    font_small: HFONT,
}

impl Drop for PanelState {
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
            if !self.font_small.is_null() {
                DeleteObject(self.font_small);
            }
        }
    }
}

fn ensure_panel_class(hinst: HINSTANCE) {
    REGISTER_PANEL.call_once(|| {
        let cls = utf16(PANEL_CLASS);
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(panel_wnd_proc),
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

#[allow(clippy::too_many_arguments)]
pub fn create_bubble_panel(
    tray_hwnd: HWND,
    anchor_y: i32,
    anchor_left: bool,
    width: i32,
    height: i32,
    active_ws_id: Option<String>,
    active_ws_title: String,
    entries: Vec<BubblePanelItem>,
    tasks: Vec<BubbleTaskPanelItem>,
) -> HWND {
    unsafe {
        let hinst = GetModuleHandleW(std::ptr::null());
        ensure_panel_class(hinst);
        let work = get_work_area();
        let w = width.clamp(280, (work.right - work.left - 80).max(320));
        let h = height.clamp(280, (work.bottom - work.top - 40).max(320));
        let x = if anchor_left {
            (work.left + 74).min((work.right - w - 12).max(work.left + 12))
        } else {
            (work.right - w - 74).max(work.left + 12)
        };
        let y = anchor_y.clamp(work.top + 12, (work.bottom - h - 12).max(work.top + 12));

        let cls = utf16(PANEL_CLASS);
        let title = utf16("NoteCraft Bubble Notes");
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            cls.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_THICKFRAME | WS_CLIPCHILDREN,
            x,
            y,
            w,
            h,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinst,
            std::ptr::null(),
        );

        let bg_brush = CreateSolidBrush(COLOR_BG);
        let surface_brush = CreateSolidBrush(COLOR_SURFACE);
        let edit_brush = CreateSolidBrush(COLOR_STICKY_EDITOR_BG);
        let font_title = create_title_font(-14);
        let font_ui = create_ui_font(-13, false, false);
        let font_small = create_ui_font(-12, true, false);

        let btn_switch_ws = create_modern_pill_button(
            hwnd,
            BTN_SWITCH_WS,
            "WS",
            CtrlBounds { x: w - 202, y: 8, w: 34, h: 24 },
            font_small,
            ButtonRole::Secondary,
            COLOR_SURFACE,
        );
        let btn_new_sticky = create_modern_pill_button(
            hwnd,
            BTN_NEW_STICKY,
            "+ Sticky",
            CtrlBounds { x: w - 162, y: 8, w: 70, h: 24 },
            font_small,
            ButtonRole::Primary,
            COLOR_SURFACE,
        );
        let btn_opacity = create_modern_pill_button(
            hwnd,
            BTN_OPACITY,
            "100%",
            CtrlBounds { x: w - 86, y: 8, w: 42, h: 24 },
            font_small,
            ButtonRole::Pill { active: false },
            COLOR_SURFACE,
        );
        let btn_hide = create_modern_pill_button(
            hwnd,
            BTN_HIDE,
            "●",
            CtrlBounds { x: w - 38, y: 8, w: 26, h: 24 },
            font_small,
            ButtonRole::Subtle,
            COLOR_SURFACE,
        );

        let btn_tab_notes = create_modern_pill_button(
            hwnd,
            BTN_TAB_NOTES,
            "Notes",
            CtrlBounds { x: 12, y: 46, w: 96, h: 24 },
            font_small,
            ButtonRole::Pill { active: true },
            COLOR_BG,
        );
        let open_task_cnt = tasks.iter().filter(|t| !t.checked).count();
        let tasks_lbl = if open_task_cnt > 0 {
            format!("Tasks ({open_task_cnt})")
        } else {
            "Tasks".to_string()
        };
        let btn_tab_tasks = create_modern_pill_button(
            hwnd,
            BTN_TAB_TASKS,
            &tasks_lbl,
            CtrlBounds { x: 114, y: 46, w: 96, h: 24 },
            font_small,
            ButtonRole::Pill { active: false },
            COLOR_BG,
        );

        let edit_cls = utf16("EDIT");
        let empty = utf16("");
        let edit_search = CreateWindowExW(
            0,
            edit_cls.as_ptr(),
            empty.as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL as u32,
            14,
            80,
            w - 94,
            22,
            hwnd,
            EDIT_SEARCH as _,
            hinst,
            std::ptr::null(),
        );
        apply_font(edit_search, font_ui);
        style_modern_edit(edit_search, 8);
        let cue = utf16("Filter notes, folders, or tasks...");
        let em_setcuebanner: u32 = 0x1501;
        SendMessageW(edit_search, em_setcuebanner, 1, cue.as_ptr() as isize);

        let btn_scope = create_modern_pill_button(
            hwnd,
            BTN_SCOPE,
            "All WS",
            CtrlBounds { x: w - 74, y: 78, w: 60, h: 26 },
            font_small,
            ButtonRole::Pill { active: true },
            COLOR_BG,
        );

        let btn_close_all = create_modern_pill_button(
            hwnd,
            BTN_CLOSE_ALL,
            "Close All",
            CtrlBounds { x: w - 102, y: h - 30, w: 78, h: 22 },
            font_small,
            ButtonRole::Danger,
            COLOR_BG,
        );

        let mut state = Box::new(PanelState {
            tray_hwnd,
            active_ws_id,
            active_ws_title,
            tab: PanelTab::Notes,
            scope_all_ws: true,
            show_completed_tasks: false,
            opacity_pct: 100,
            all_entries: entries,
            filtered_entries: Vec::new(),
            all_tasks: tasks,
            filtered_tasks: Vec::new(),
            scroll_y: 0,
            max_scroll: 0,
            hovered_row: None,
            edit_search,
            btn_switch_ws,
            btn_new_sticky,
            btn_opacity,
            btn_hide,
            btn_tab_notes,
            btn_tab_tasks,
            btn_scope,
            btn_close_all,
            bg_brush,
            surface_brush,
            edit_brush,
            font_title,
            font_ui,
            font_small,
        });
        recompute_filtered(&mut state);

        let ptr = Box::into_raw(state);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, ptr as isize);
        layout_panel_children(hwnd, &*ptr);
        enable_dark_chrome(hwnd, true);
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        SetFocus((*ptr).edit_search);
        InvalidateRect(hwnd, std::ptr::null(), 1);
        hwnd
    }
}

/// # Safety
/// `hwnd` must be null or a valid `NoteCraftBubbleNotesPanel` handle owned by this thread.
pub unsafe fn focus_bubble_panel_search(hwnd: HWND) {
    if hwnd.is_null() {
        return;
    }
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PanelState;
    if ptr.is_null() {
        return;
    }
    SetForegroundWindow(hwnd);
    SetFocus((*ptr).edit_search);
}

/// # Safety
/// `hwnd` must be null or a valid `NoteCraftBubbleNotesPanel` handle owned by this thread.
pub unsafe fn update_bubble_panel(
    hwnd: HWND,
    active_ws_id: Option<String>,
    active_ws_title: String,
    entries: Vec<BubblePanelItem>,
    tasks: Vec<BubbleTaskPanelItem>,
) {
    if hwnd.is_null() {
        return;
    }
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PanelState;
    if ptr.is_null() {
        return;
    }
    let st = &mut *ptr;
    st.active_ws_id = active_ws_id;
    st.active_ws_title = active_ws_title;
    st.all_entries = entries;
    st.all_tasks = tasks;
    let open_task_cnt = st.all_tasks.iter().filter(|t| !t.checked).count();
    let tasks_lbl = if open_task_cnt > 0 {
        format!("Tasks ({open_task_cnt})")
    } else {
        "Tasks".to_string()
    };
    set_hwnd_text(st.btn_tab_tasks, &tasks_lbl);
    recompute_filtered(st);
    InvalidateRect(hwnd, std::ptr::null(), 1);
}

unsafe fn recompute_filtered(st: &mut PanelState) {
    let query = get_hwnd_text(st.edit_search);
    let ws_filter = if st.scope_all_ws {
        None
    } else {
        st.active_ws_id.as_deref()
    };
    st.filtered_entries = filter_bubble_panel_items(&st.all_entries, &query, ws_filter);
    st.filtered_tasks = filter_bubble_tasks(
        &st.all_tasks,
        &query,
        ws_filter,
        st.show_completed_tasks,
    );
    st.hovered_row = None;
}

unsafe fn sync_tab_buttons(st: &PanelState) {
    set_modern_button_role(
        st.btn_tab_notes,
        ButtonRole::Pill {
            active: st.tab == PanelTab::Notes,
        },
    );
    set_modern_button_role(
        st.btn_tab_tasks,
        ButtonRole::Pill {
            active: st.tab == PanelTab::Tasks,
        },
    );
    match st.tab {
        PanelTab::Notes => {
            set_hwnd_text(
                st.btn_scope,
                if st.scope_all_ws { "All WS" } else { "Active" },
            );
            ShowWindow(st.btn_close_all, SW_SHOW);
        }
        PanelTab::Tasks => {
            set_hwnd_text(
                st.btn_scope,
                if st.show_completed_tasks { "All" } else { "Open" },
            );
            ShowWindow(st.btn_close_all, SW_HIDE);
        }
    }
}

unsafe fn layout_panel_children(hwnd: HWND, st: &PanelState) {
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    GetClientRect(hwnd, &mut rc);
    let w = (rc.right - rc.left).max(260);
    let h = (rc.bottom - rc.top).max(240);

    MoveWindow(st.btn_hide, w - 38, 8, 26, 24, 1);
    MoveWindow(st.btn_opacity, w - 86, 8, 42, 24, 1);
    MoveWindow(st.btn_new_sticky, w - 160, 8, 68, 24, 1);
    MoveWindow(st.btn_switch_ws, w - 200, 8, 34, 24, 1);

    let tab_w = ((w - 30) / 2).max(80);
    MoveWindow(st.btn_tab_notes, 12, 46, tab_w, 24, 1);
    MoveWindow(st.btn_tab_tasks, 18 + tab_w, 46, tab_w, 24, 1);

    MoveWindow(st.edit_search, 16, 81, (w - 98).max(100), 20, 1);
    MoveWindow(st.btn_scope, w - 74, 78, 60, 26, 1);
    MoveWindow(st.btn_close_all, w - 102, h - 30, 78, 22, 1);
}

fn note_row_close_rect(row_rc: &RECT) -> RECT {
    RECT {
        left: row_rc.right - 34,
        top: row_rc.top + 11,
        right: row_rc.right - 10,
        bottom: row_rc.bottom - 11,
    }
}

fn note_row_action_rect(row_rc: &RECT, has_close: bool) -> RECT {
    let right = if has_close {
        row_rc.right - 40
    } else {
        row_rc.right - 10
    };
    RECT {
        left: right - 54,
        top: row_rc.top + 11,
        right,
        bottom: row_rc.bottom - 11,
    }
}

fn note_row_pin_rect(row_rc: &RECT, has_close: bool) -> RECT {
    let right = if has_close {
        row_rc.right - 100
    } else {
        row_rc.right - 70
    };
    RECT {
        left: right - 24,
        top: row_rc.top + 11,
        right,
        bottom: row_rc.bottom - 11,
    }
}

fn task_row_check_rect(row_rc: &RECT) -> RECT {
    RECT {
        left: row_rc.left + 8,
        top: row_rc.top + 10,
        right: row_rc.left + 34,
        bottom: row_rc.bottom - 10,
    }
}

fn point_in_rect(rc: &RECT, x: i32, y: i32) -> bool {
    x >= rc.left && x <= rc.right && y >= rc.top && y <= rc.bottom
}

fn hit_test_row(st: &PanelState, rc: &RECT, lx: i32, ly: i32) -> Option<(usize, RowClickZone)> {
    let list_bottom = rc.bottom - FOOTER_H;
    if lx < 12 || lx > rc.right - 12 || ly < LIST_TOP || ly > list_bottom {
        return None;
    }
    let rel_y = ly - LIST_TOP + st.scroll_y;
    if rel_y < 0 {
        return None;
    }
    let idx = (rel_y / (ROW_H + ROW_GAP)) as usize;
    let within_row = rel_y % (ROW_H + ROW_GAP);
    let len = match st.tab {
        PanelTab::Notes => st.filtered_entries.len(),
        PanelTab::Tasks => st.filtered_tasks.len(),
    };
    if within_row > ROW_H || idx >= len {
        return None;
    }
    let top = LIST_TOP + (idx as i32) * (ROW_H + ROW_GAP) - st.scroll_y;
    let row_rc = RECT {
        left: 12,
        top,
        right: rc.right - 12,
        bottom: top + ROW_H,
    };
    let zone = match st.tab {
        PanelTab::Notes => {
            let has_close = st
                .filtered_entries
                .get(idx)
                .is_some_and(|e| e.is_active_in_bubble());
            if has_close && point_in_rect(&note_row_close_rect(&row_rc), lx, ly) {
                RowClickZone::Close
            } else if point_in_rect(&note_row_action_rect(&row_rc, has_close), lx, ly) {
                RowClickZone::Action
            } else if point_in_rect(&note_row_pin_rect(&row_rc, has_close), lx, ly) {
                RowClickZone::Pin
            } else {
                RowClickZone::Main
            }
        }
        PanelTab::Tasks => {
            if point_in_rect(&task_row_check_rect(&row_rc), lx, ly) {
                RowClickZone::Action
            } else {
                RowClickZone::Main
            }
        }
    };
    Some((idx, zone))
}

unsafe extern "system" fn panel_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PanelState;

    match msg {
        WM_DRAWITEM => {
            if let Some(res) = handle_modern_draw_item(lparam) {
                return res;
            }
        }
        WM_GETMINMAXINFO => {
            handle_min_track_info(lparam, 280, 280);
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
            if res == windows_sys::Win32::UI::WindowsAndMessaging::HTCLIENT as isize {
                let y = y_screen - wr.top;
                let x = x_screen - wr.left;
                let width = wr.right - wr.left;
                if y < 40 && x < width - 208 {
                    return HTCAPTION as isize;
                }
            }
            return res;
        }
        WM_SIZE => {
            if !ptr.is_null() {
                layout_panel_children(hwnd, &*ptr);
                InvalidateRect(hwnd, std::ptr::null(), 1);
            }
            return 0;
        }
        WM_EXITSIZEMOVE => {
            if !ptr.is_null() {
                let st = &*ptr;
                let mut wr = RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                GetWindowRect(hwnd, &mut wr);
                let w = (wr.right - wr.left).max(280);
                let h = (wr.bottom - wr.top).max(280);
                PostMessageW(st.tray_hwnd, WM_APP_BUBBLE_PANEL_LAYOUT_CHANGED, w as usize, h as isize);
            }
            return 0;
        }
        WM_CTLCOLOREDIT => {
            if !ptr.is_null() {
                let st = &*ptr;
                let hdc = wparam as HDC;
                SetTextColor(hdc, COLOR_TEXT);
                SetBkColor(hdc, COLOR_STICKY_EDITOR_BG);
                SetBkMode(hdc, OPAQUE as i32);
                return st.edit_brush as isize;
            }
        }
        WM_COMMAND => {
            if !ptr.is_null() {
                let st = &mut *ptr;
                let id = wparam & 0xFFFF;
                let code = ((wparam >> 16) & 0xFFFF) as u32;
                if id == EDIT_SEARCH && code == EN_CHANGE {
                    st.scroll_y = 0;
                    recompute_filtered(st);
                    InvalidateRect(hwnd, std::ptr::null(), 1);
                    return 0;
                }
                match id {
                    BTN_SWITCH_WS => {
                        PostMessageW(st.tray_hwnd, WM_APP_SWITCH_WORKSPACE, 0, 0);
                        return 0;
                    }
                    BTN_NEW_STICKY => {
                        PostMessageW(st.tray_hwnd, WM_APP_BUBBLE_NEW_STICKY, 0, 0);
                        return 0;
                    }
                    BTN_OPACITY => {
                        st.opacity_pct = match st.opacity_pct {
                            100 => 85,
                            85 => 70,
                            _ => 100,
                        };
                        apply_window_opacity(hwnd, st.opacity_pct);
                        set_hwnd_text(st.btn_opacity, &format!("{}%", st.opacity_pct));
                        set_modern_button_role(
                            st.btn_opacity,
                            ButtonRole::Pill {
                                active: st.opacity_pct < 100,
                            },
                        );
                        return 0;
                    }
                    BTN_HIDE => {
                        PostMessageW(st.tray_hwnd, WM_APP_BUBBLE_HIDE_PANEL, 0, 0);
                        return 0;
                    }
                    BTN_TAB_NOTES => {
                        st.tab = PanelTab::Notes;
                        st.scroll_y = 0;
                        sync_tab_buttons(st);
                        recompute_filtered(st);
                        InvalidateRect(hwnd, std::ptr::null(), 1);
                        return 0;
                    }
                    BTN_TAB_TASKS => {
                        st.tab = PanelTab::Tasks;
                        st.scroll_y = 0;
                        sync_tab_buttons(st);
                        recompute_filtered(st);
                        InvalidateRect(hwnd, std::ptr::null(), 1);
                        return 0;
                    }
                    BTN_SCOPE => {
                        st.scroll_y = 0;
                        match st.tab {
                            PanelTab::Notes => st.scope_all_ws = !st.scope_all_ws,
                            PanelTab::Tasks => st.show_completed_tasks = !st.show_completed_tasks,
                        }
                        sync_tab_buttons(st);
                        recompute_filtered(st);
                        InvalidateRect(hwnd, std::ptr::null(), 1);
                        return 0;
                    }
                    BTN_CLOSE_ALL => {
                        PostMessageW(st.tray_hwnd, WM_APP_BUBBLE_CLOSE_ALL_NOTES, 0, 0);
                        return 0;
                    }
                    _ => {}
                }
            }
        }
        WM_MOUSEWHEEL => {
            if !ptr.is_null() {
                let st = &mut *ptr;
                let delta = ((wparam >> 16) as i16) as i32;
                st.scroll_y = (st.scroll_y - delta / 3).clamp(0, st.max_scroll);
                InvalidateRect(hwnd, std::ptr::null(), 1);
            }
            return 0;
        }
        WM_MOUSEMOVE => {
            if !ptr.is_null() {
                let st = &mut *ptr;
                let lx = (lparam & 0xFFFF) as i16 as i32;
                let ly = ((lparam >> 16) & 0xFFFF) as i16 as i32;
                let mut rc = RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                GetClientRect(hwnd, &mut rc);
                let next_hover = hit_test_row(st, &rc, lx, ly).map(|(i, _)| i);
                if next_hover != st.hovered_row {
                    st.hovered_row = next_hover;
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    TrackMouseEvent(&mut tme);
                    InvalidateRect(hwnd, std::ptr::null(), 1);
                }
            }
            return 0;
        }
        windows_sys::Win32::UI::Controls::WM_MOUSELEAVE => {
            if !ptr.is_null() {
                let st = &mut *ptr;
                if st.hovered_row.is_some() {
                    st.hovered_row = None;
                    InvalidateRect(hwnd, std::ptr::null(), 1);
                }
            }
            return 0;
        }
        WM_LBUTTONUP => {
            if !ptr.is_null() {
                let st = &*ptr;
                let lx = (lparam & 0xFFFF) as i16 as i32;
                let ly = ((lparam >> 16) & 0xFFFF) as i16 as i32;
                let mut rc = RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                GetClientRect(hwnd, &mut rc);
                if let Some((idx, zone)) = hit_test_row(st, &rc, lx, ly) {
                    match st.tab {
                        PanelTab::Notes => {
                            if let Some(entry) = st.filtered_entries.get(idx) {
                                let id = entry.item_id.clone();
                                match zone {
                                    RowClickZone::Pin => {
                                        PostMessageW(
                                            st.tray_hwnd,
                                            WM_APP_TOGGLE_NOTE_STICKY,
                                            if entry.is_sticky { 0 } else { 1 },
                                            Box::into_raw(Box::new(id)) as isize,
                                        );
                                    }
                                    RowClickZone::Close if entry.is_active_in_bubble() => {
                                        PostMessageW(
                                            st.tray_hwnd,
                                            WM_APP_BUBBLE_CLOSE_NOTE,
                                            0,
                                            Box::into_raw(Box::new(id)) as isize,
                                        );
                                    }
                                    RowClickZone::Action | RowClickZone::Main | RowClickZone::Close => {
                                        PostMessageW(
                                            st.tray_hwnd,
                                            WM_APP_BUBBLE_OPEN_NOTE,
                                            0,
                                            Box::into_raw(Box::new(id)) as isize,
                                        );
                                    }
                                }
                            }
                        }
                        PanelTab::Tasks => {
                            if let Some(task) = st.filtered_tasks.get(idx) {
                                match zone {
                                    RowClickZone::Action if !task.read_only => {
                                        let payload = Box::new(BubbleTaskTogglePayload {
                                            item_id: task.item_id.clone(),
                                            task_index: task.task_index,
                                            checked: !task.checked,
                                        });
                                        PostMessageW(
                                            st.tray_hwnd,
                                            WM_APP_BUBBLE_TOGGLE_TASK,
                                            0,
                                            Box::into_raw(payload) as isize,
                                        );
                                    }
                                    _ => {
                                        let id = task.item_id.clone();
                                        PostMessageW(
                                            st.tray_hwnd,
                                            WM_APP_BUBBLE_OPEN_NOTE,
                                            0,
                                            Box::into_raw(Box::new(id)) as isize,
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
            }
            return 0;
        }
        WM_CLOSE => {
            if !ptr.is_null() {
                let st = &*ptr;
                PostMessageW(st.tray_hwnd, WM_APP_BUBBLE_HIDE_PANEL, 0, 0);
            }
            return 0;
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            if !ptr.is_null() {
                let st = &mut *ptr;
                let mut rc = RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                GetClientRect(hwnd, &mut rc);
                FillRect(hdc, &rc, st.bg_brush);

                let header = RECT {
                    left: 0,
                    top: 0,
                    right: rc.right,
                    bottom: 40,
                };
                FillRect(hdc, &header, st.surface_brush);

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

                let search_frame = RECT {
                    left: 12,
                    top: 77,
                    right: rc.right - 80,
                    bottom: 105,
                };
                draw_round_rect(hdc, &search_frame, COLOR_STICKY_EDITOR_BG, COLOR_BORDER, 7);

                SetBkMode(hdc, TRANSPARENT as i32);
                let old_f = SelectObject(hdc, st.font_title as _);
                SetTextColor(hdc, COLOR_TEXT);
                let mut title_rc = RECT {
                    left: 14,
                    top: 2,
                    right: (rc.right - 208).max(40),
                    bottom: 39,
                };
                let title_str = format!("Bubble · {}", st.active_ws_title);
                let title_w = utf16(&title_str);
                DrawTextW(
                    hdc,
                    title_w.as_ptr(),
                    -1,
                    &mut title_rc,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                );

                let list_bottom = rc.bottom - FOOTER_H;
                let view_h = (list_bottom - LIST_TOP).max(1);
                let item_len = match st.tab {
                    PanelTab::Notes => st.filtered_entries.len(),
                    PanelTab::Tasks => st.filtered_tasks.len(),
                };
                let total_h = (item_len as i32) * (ROW_H + ROW_GAP);
                st.max_scroll = (total_h - view_h).max(0);
                if st.scroll_y > st.max_scroll {
                    st.scroll_y = st.max_scroll;
                }

                if item_len == 0 {
                    SelectObject(hdc, st.font_ui as _);
                    SetTextColor(hdc, COLOR_MUTED);
                    let mut empty_rc = RECT {
                        left: 16,
                        top: LIST_TOP + 12,
                        right: rc.right - 16,
                        bottom: list_bottom - 12,
                    };
                    let empty_lbl = match st.tab {
                        PanelTab::Notes => "No unlocked notes match filter.",
                        PanelTab::Tasks => "No tasks match filter.",
                    };
                    let empty_w = utf16(empty_lbl);
                    DrawTextW(hdc, empty_w.as_ptr(), -1, &mut empty_rc, DT_LEFT | DT_SINGLELINE);
                } else {
                    let saved = SaveDC(hdc);
                    IntersectClipRect(hdc, 10, LIST_TOP, rc.right - 10, list_bottom);
                    match st.tab {
                        PanelTab::Notes => {
                            for (idx, entry) in st.filtered_entries.iter().enumerate() {
                                let top = LIST_TOP + (idx as i32) * (ROW_H + ROW_GAP) - st.scroll_y;
                                let bottom = top + ROW_H;
                                if bottom < LIST_TOP || top > list_bottom {
                                    continue;
                                }
                                let row_rc = RECT {
                                    left: 12,
                                    top,
                                    right: rc.right - 12,
                                    bottom,
                                };
                                let bg = if st.hovered_row == Some(idx) {
                                    COLOR_SURFACE_HOVER
                                } else {
                                    COLOR_SURFACE
                                };
                                let border = if entry.is_active_in_bubble() {
                                    COLOR_ACCENT_SOFT
                                } else {
                                    COLOR_BORDER
                                };
                                draw_round_rect(hdc, &row_rc, bg, border, 8);

                                let has_close = entry.is_active_in_bubble();
                                let pin_rc = note_row_pin_rect(&row_rc, has_close);
                                let (pin_bg, pin_fg, pin_lbl) = if entry.is_sticky {
                                    (COLOR_ACCENT_SOFT, COLOR_ACCENT_CONTRAST, "★")
                                } else {
                                    (COLOR_SURFACE_2, COLOR_MUTED, "☆")
                                };
                                draw_round_rect(hdc, &pin_rc, pin_bg, pin_bg, 6);
                                SelectObject(hdc, st.font_small as _);
                                SetTextColor(hdc, pin_fg);
                                let mut pin_txt = pin_rc;
                                DrawTextW(
                                    hdc,
                                    utf16(pin_lbl).as_ptr(),
                                    -1,
                                    &mut pin_txt,
                                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                                );

                                let act_rc = note_row_action_rect(&row_rc, has_close);
                                let act_lbl = if entry.is_open_window {
                                    "Show"
                                } else {
                                    "Open"
                                };
                                draw_round_rect(
                                    hdc,
                                    &act_rc,
                                    COLOR_ACCENT_SOFT,
                                    COLOR_ACCENT_SOFT,
                                    6,
                                );

                                SetTextColor(hdc, COLOR_ACCENT_CONTRAST);
                                let mut act_txt_rc = act_rc;
                                DrawTextW(
                                    hdc,
                                    utf16(act_lbl).as_ptr(),
                                    -1,
                                    &mut act_txt_rc,
                                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                                );

                                if has_close {
                                    let close_rc = note_row_close_rect(&row_rc);
                                    draw_round_rect(
                                        hdc,
                                        &close_rc,
                                        COLOR_DANGER_BG,
                                        COLOR_DANGER_BG,
                                        6,
                                    );
                                    SetTextColor(hdc, COLOR_DANGER);
                                    let mut close_txt = close_rc;
                                    DrawTextW(
                                        hdc,
                                        utf16("×").as_ptr(),
                                        -1,
                                        &mut close_txt,
                                        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                                    );
                                }

                                SelectObject(hdc, st.font_ui as _);
                                SetTextColor(hdc, COLOR_TEXT);
                                let mut t_rc = RECT {
                                    left: row_rc.left + 10,
                                    top: row_rc.top + 5,
                                    right: pin_rc.left - 8,
                                    bottom: row_rc.top + 24,
                                };
                                DrawTextW(
                                    hdc,
                                    utf16(&entry.title).as_ptr(),
                                    -1,
                                    &mut t_rc,
                                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                                );

                                SelectObject(hdc, st.font_small as _);
                                SetTextColor(
                                    hdc,
                                    if entry.is_active_in_bubble() {
                                        COLOR_ACCENT_SOFT
                                    } else {
                                        COLOR_MUTED
                                    },
                                );
                                let status = if entry.is_open_window {
                                    " · Open"
                                } else if entry.is_in_bubble {
                                    " · Bubble"
                                } else {
                                    ""
                                };
                                let subtitle = if entry.search_text.is_empty() {
                                    format!("{}{}", entry.location_label, status)
                                } else {
                                    format!("{}{} — {}", entry.location_label, status, entry.search_text)
                                };
                                let mut sub_rc = RECT {
                                    left: row_rc.left + 10,
                                    top: row_rc.top + 24,
                                    right: pin_rc.left - 8,
                                    bottom: row_rc.bottom - 4,
                                };
                                DrawTextW(
                                    hdc,
                                    utf16(&subtitle).as_ptr(),
                                    -1,
                                    &mut sub_rc,
                                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                                );
                            }
                        }
                        PanelTab::Tasks => {
                            for (idx, task) in st.filtered_tasks.iter().enumerate() {
                                let top = LIST_TOP + (idx as i32) * (ROW_H + ROW_GAP) - st.scroll_y;
                                let bottom = top + ROW_H;
                                if bottom < LIST_TOP || top > list_bottom {
                                    continue;
                                }
                                let row_rc = RECT {
                                    left: 12,
                                    top,
                                    right: rc.right - 12,
                                    bottom,
                                };
                                let bg = if st.hovered_row == Some(idx) {
                                    COLOR_SURFACE_HOVER
                                } else {
                                    COLOR_SURFACE
                                };
                                draw_round_rect(hdc, &row_rc, bg, COLOR_BORDER, 8);

                                let chk_rc = task_row_check_rect(&row_rc);
                                let (cbg, cfg, clbl) = if task.checked {
                                    (COLOR_SURFACE_2, COLOR_ACCENT_SOFT, "☑")
                                } else {
                                    (COLOR_ACCENT_SOFT, COLOR_ACCENT_CONTRAST, "☐")
                                };
                                draw_round_rect(hdc, &chk_rc, cbg, cbg, 6);
                                SelectObject(hdc, st.font_small as _);
                                SetTextColor(hdc, cfg);
                                let mut ctxt = chk_rc;
                                DrawTextW(
                                    hdc,
                                    utf16(clbl).as_ptr(),
                                    -1,
                                    &mut ctxt,
                                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                                );

                                SelectObject(hdc, st.font_ui as _);
                                SetTextColor(
                                    hdc,
                                    if task.checked { COLOR_MUTED } else { COLOR_TEXT },
                                );
                                let mut t_rc = RECT {
                                    left: chk_rc.right + 10,
                                    top: row_rc.top + 5,
                                    right: row_rc.right - 10,
                                    bottom: row_rc.top + 24,
                                };
                                DrawTextW(
                                    hdc,
                                    utf16(&task.text).as_ptr(),
                                    -1,
                                    &mut t_rc,
                                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                                );

                                SelectObject(hdc, st.font_small as _);
                                SetTextColor(hdc, COLOR_ACCENT_SOFT);
                                let mut sub_rc = RECT {
                                    left: chk_rc.right + 10,
                                    top: row_rc.top + 24,
                                    right: row_rc.right - 10,
                                    bottom: row_rc.bottom - 4,
                                };
                                let ro = if task.read_only { " (Read-only)" } else { "" };
                                DrawTextW(
                                    hdc,
                                    utf16(&format!("{} · {}{}", task.note_title, task.workspace_title, ro)).as_ptr(),
                                    -1,
                                    &mut sub_rc,
                                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                                );
                            }
                        }
                    }
                    RestoreDC(hdc, saved);
                }

                let footer_rc = RECT {
                    left: 1,
                    top: list_bottom,
                    right: rc.right - 1,
                    bottom: rc.bottom - 1,
                };
                FillRect(hdc, &footer_rc, st.bg_brush);

                SelectObject(hdc, st.font_small as _);
                SetTextColor(hdc, COLOR_MUTED);
                let summary = match st.tab {
                    PanelTab::Notes => {
                        let open_cnt = st.all_entries.iter().filter(|e| e.is_active_in_bubble()).count();
                        format!("{open_cnt} open · {} notes", st.filtered_entries.len())
                    }
                    PanelTab::Tasks => {
                        let open_cnt = st.all_tasks.iter().filter(|t| !t.checked).count();
                        format!("{open_cnt} open · {} shown", st.filtered_tasks.len())
                    }
                };
                let mut sum_rc = RECT {
                    left: 14,
                    top: rc.bottom - 30,
                    right: rc.right - 110,
                    bottom: rc.bottom - 6,
                };
                DrawTextW(
                    hdc,
                    utf16(&summary).as_ptr(),
                    -1,
                    &mut sum_rc,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                );

                SelectObject(hdc, old_f);
                draw_resize_grip(hdc, &rc);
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
