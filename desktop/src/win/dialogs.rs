use crate::core::config::normalize_server_url;
use crate::core::models::Item;
use crate::win::{
    apply_font, create_title_font, create_ui_font, enable_dark_chrome, get_hwnd_text,
    set_hwnd_text, utf16, COLOR_BG, COLOR_EDIT_BG, COLOR_SURFACE, COLOR_TEXT,
};
use std::sync::Once;
use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateSolidBrush, DeleteObject, SetBkColor, SetBkMode, SetTextColor, HBRUSH, HDC, HFONT,
    OPAQUE, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::BST_CHECKED;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    GetClientRect, GetMessageW, GetSystemMetrics, GetWindowLongPtrW, LoadCursorW,
    MessageBoxW, RegisterClassExW, SendMessageW, SetForegroundWindow,
    SetWindowLongPtrW, ShowWindow, TranslateMessage, BM_GETCHECK, BM_SETCHECK,
    BS_AUTOCHECKBOX, BS_DEFPUSHBUTTON,
    BS_PUSHBUTTON, ES_AUTOHSCROLL, ES_PASSWORD, GWLP_USERDATA, IDC_ARROW, LBS_NOTIFY,
    LBN_DBLCLK, LB_ADDSTRING, LB_GETCURSEL, MB_ICONWARNING, MB_OK, MSG, SM_CXSCREEN,
    SM_CYSCREEN, SW_SHOW, WM_CLOSE, WM_COMMAND, WM_CREATE, WM_CTLCOLORBTN, WM_CTLCOLORDLG,
    WM_CTLCOLOREDIT, WM_CTLCOLORLISTBOX, WM_CTLCOLORSTATIC, WM_DESTROY, WNDCLASSEXW,
    WS_BORDER, WS_CAPTION, WS_CHILD, WS_CLIPCHILDREN, WS_EX_DLGMODALFRAME, WS_EX_TOPMOST,
    WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};

pub struct LoginPromptResult {
    pub server_url: String,
    pub username: String,
    pub password: String,
}

pub enum PickNoteResult {
    NewNote(String),
    ExistingNote(String),
}

static REGISTER_DLG: Once = Once::new();
const DLG_CLASS: &str = "NoteCraftDarkDialog";

struct DialogColors {
    bg_brush: HBRUSH,
    edit_brush: HBRUSH,
    font_ui: HFONT,
    font_title: HFONT,
}

impl DialogColors {
    fn new() -> Self {
        Self {
            bg_brush: unsafe { CreateSolidBrush(COLOR_BG) },
            edit_brush: unsafe { CreateSolidBrush(COLOR_EDIT_BG) },
            font_ui: create_ui_font(-14, false, false),
            font_title: create_title_font(-16),
        }
    }
}

impl Drop for DialogColors {
    fn drop(&mut self) {
        unsafe {
            if !self.bg_brush.is_null() {
                DeleteObject(self.bg_brush);
            }
            if !self.edit_brush.is_null() {
                DeleteObject(self.edit_brush);
            }
            if !self.font_ui.is_null() {
                DeleteObject(self.font_ui);
            }
            if !self.font_title.is_null() {
                DeleteObject(self.font_title);
            }
        }
    }
}

#[derive(Default)]
struct LoginState {
    edit_url: HWND,
    edit_user: HWND,
    edit_pass: HWND,
    accepted: bool,
    done: bool,
    result: Option<LoginPromptResult>,
}

struct UnlockState {
    edit_pass: HWND,
    chk_recovery: HWND,
    accepted: bool,
    done: bool,
    password: String,
    recovery: bool,
}

struct PickNoteState {
    edit_new: HWND,
    listbox: HWND,
    item_ids: Vec<String>,
    done: bool,
    result: Option<PickNoteResult>,
}

struct CustomizeWidgetState {
    checks: Vec<(String, HWND)>,
    done: bool,
    result: Option<Vec<String>>,
}

enum ModalKind {
    Login(LoginState),
    Unlock(UnlockState),
    PickNote(PickNoteState),
    CustomizeWidget(CustomizeWidgetState),
}

struct ModalHost {
    colors: DialogColors,
    kind: ModalKind,
}

fn ensure_dlg_class(hinst: HINSTANCE) {
    REGISTER_DLG.call_once(|| {
        let cls = utf16(DLG_CLASS);
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(dlg_wnd_proc),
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

fn spawn_centered_modal(owner: HWND, title: &str, width: i32, height: i32, host: &mut ModalHost) -> HWND {
    unsafe {
        let hinst = GetModuleHandleW(std::ptr::null());
        ensure_dlg_class(hinst);
        let sw = GetSystemMetrics(SM_CXSCREEN);
        let sh = GetSystemMetrics(SM_CYSCREEN);
        let x = ((sw - width) / 2).max(20);
        let y = ((sh - height) / 2).max(20);
        let cls_w = utf16(DLG_CLASS);
        let title_w = utf16(title);
        let hwnd = CreateWindowExW(
            WS_EX_DLGMODALFRAME | WS_EX_TOPMOST,
            cls_w.as_ptr(),
            title_w.as_ptr(),
            WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN,
            x,
            y,
            width,
            height,
            owner,
            std::ptr::null_mut(),
            hinst,
            std::ptr::null(),
        );
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, host as *mut ModalHost as isize);
        enable_dark_chrome(hwnd, true);
        hwnd
    }
}

fn run_modal_loop(owner: HWND, dlg: HWND, done_fn: impl Fn(&ModalHost) -> bool) {
    unsafe {
        if !owner.is_null() {
            EnableWindow(owner, 0);
        }
        ShowWindow(dlg, SW_SHOW);
        SetForegroundWindow(dlg);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            if windows_sys::Win32::UI::WindowsAndMessaging::IsDialogMessageW(dlg, &msg) == 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let ptr = GetWindowLongPtrW(dlg, GWLP_USERDATA) as *const ModalHost;
            if ptr.is_null() || done_fn(&*ptr) {
                break;
            }
        }

        if !owner.is_null() {
            EnableWindow(owner, 1);
            SetForegroundWindow(owner);
        }
        DestroyWindow(dlg);
    }
}

#[derive(Clone, Copy)]
struct Bounds {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

fn create_label(parent: HWND, text: &str, b: Bounds, font: HFONT) -> HWND {
    let cls = utf16("STATIC");
    let txt = utf16(text);
    let hwnd = unsafe {
        CreateWindowExW(
            0,
            cls.as_ptr(),
            txt.as_ptr(),
            WS_CHILD | WS_VISIBLE,
            b.x,
            b.y,
            b.w,
            b.h,
            parent,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null(),
        )
    };
    unsafe { apply_font(hwnd, font) };
    hwnd
}

fn create_edit(
    parent: HWND,
    initial: &str,
    b: Bounds,
    extra_style: u32,
    font: HFONT,
) -> HWND {
    let cls = utf16("EDIT");
    let txt = utf16(initial);
    let hwnd = unsafe {
        CreateWindowExW(
            0,
            cls.as_ptr(),
            txt.as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP | ES_AUTOHSCROLL as u32 | extra_style,
            b.x,
            b.y,
            b.w,
            b.h,
            parent,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null(),
        )
    };
    unsafe { apply_font(hwnd, font) };
    hwnd
}

fn create_btn(
    parent: HWND,
    id: usize,
    text: &str,
    b: Bounds,
    default_btn: bool,
    font: HFONT,
) -> HWND {
    let cls = utf16("BUTTON");
    let txt = utf16(text);
    let style = if default_btn {
        BS_DEFPUSHBUTTON as u32
    } else {
        BS_PUSHBUTTON as u32
    };
    let hwnd = unsafe {
        CreateWindowExW(
            0,
            cls.as_ptr(),
            txt.as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | style,
            b.x,
            b.y,
            b.w,
            b.h,
            parent,
            id as _,
            std::ptr::null_mut(),
            std::ptr::null(),
        )
    };
    unsafe { apply_font(hwnd, font) };
    hwnd
}

const ID_OK: usize = 1;
const ID_CANCEL: usize = 2;
const ID_CREATE_NEW: usize = 1001;
const ID_PICK_LIST: usize = 1002;

pub fn prompt_login(owner: HWND, default_url: &str) -> Option<LoginPromptResult> {
    let mut host = ModalHost {
        colors: DialogColors::new(),
        kind: ModalKind::Login(LoginState::default()),
    };
    let dlg = spawn_centered_modal(owner, "NoteCraft — Sign In", 400, 300, &mut host);
    let f = host.colors.font_ui;
    let ft = host.colors.font_title;
    create_label(dlg, "Connect NoteCraft Desktop", Bounds { x: 18, y: 14, w: 340, h: 24 }, ft);
    create_label(dlg, "Server HTTPS URL", Bounds { x: 18, y: 48, w: 340, h: 18 }, f);
    let edit_url = create_edit(dlg, default_url, Bounds { x: 18, y: 68, w: 346, h: 26 }, 0, f);
    create_label(dlg, "Username", Bounds { x: 18, y: 104, w: 340, h: 18 }, f);
    let edit_user = create_edit(dlg, "", Bounds { x: 18, y: 124, w: 346, h: 26 }, 0, f);
    create_label(dlg, "Password", Bounds { x: 18, y: 160, w: 340, h: 18 }, f);
    let edit_pass = create_edit(dlg, "", Bounds { x: 18, y: 180, w: 346, h: 26 }, ES_PASSWORD as u32, f);
    create_btn(dlg, ID_CANCEL, "Cancel", Bounds { x: 174, y: 222, w: 90, h: 28 }, false, f);
    create_btn(dlg, ID_OK, "Sign In", Bounds { x: 274, y: 222, w: 90, h: 28 }, true, f);

    if let ModalKind::Login(ref mut s) = host.kind {
        s.edit_url = edit_url;
        s.edit_user = edit_user;
        s.edit_pass = edit_pass;
    }

    unsafe {
        SetFocus(edit_user);
    }
    run_modal_loop(owner, dlg, |h| match &h.kind {
        ModalKind::Login(s) => s.done,
        _ => true,
    });

    match host.kind {
        ModalKind::Login(mut s) if s.accepted => s.result.take(),
        _ => None,
    }
}

pub fn prompt_workspace_unlock(
    owner: HWND,
    workspace_title: &str,
    allow_recovery: bool,
) -> Option<(String, bool)> {
    let mut host = ModalHost {
        colors: DialogColors::new(),
        kind: ModalKind::Unlock(UnlockState {
            edit_pass: std::ptr::null_mut(),
            chk_recovery: std::ptr::null_mut(),
            accepted: false,
            done: false,
            password: String::new(),
            recovery: false,
        }),
    };
    let dlg = spawn_centered_modal(owner, "Unlock Workspace", 390, 235, &mut host);
    let f = host.colors.font_ui;
    let ft = host.colors.font_title;
    create_label(dlg, &format!("Unlock: {workspace_title}"), Bounds { x: 18, y: 14, w: 340, h: 24 }, ft);
    create_label(dlg, "Workspace Password", Bounds { x: 18, y: 50, w: 340, h: 18 }, f);
    let edit_pass = create_edit(dlg, "", Bounds { x: 18, y: 72, w: 336, h: 26 }, ES_PASSWORD as u32, f);

    let chk_recovery = if allow_recovery {
        let cls = utf16("BUTTON");
        let txt = utf16("Recover using owner account login password");
        let chk = unsafe {
            CreateWindowExW(
                0,
                cls.as_ptr(),
                txt.as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_AUTOCHECKBOX as u32,
                18,
                108,
                336,
                22,
                dlg,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
            )
        };
        unsafe { apply_font(chk, f) };
        chk
    } else {
        std::ptr::null_mut()
    };

    create_btn(dlg, ID_CANCEL, "Cancel", Bounds { x: 164, y: 152, w: 90, h: 28 }, false, f);
    create_btn(dlg, ID_OK, "Unlock", Bounds { x: 264, y: 152, w: 90, h: 28 }, true, f);

    if let ModalKind::Unlock(ref mut s) = host.kind {
        s.edit_pass = edit_pass;
        s.chk_recovery = chk_recovery;
    }

    unsafe {
        SetFocus(edit_pass);
    }
    run_modal_loop(owner, dlg, |h| match &h.kind {
        ModalKind::Unlock(s) => s.done,
        _ => true,
    });

    match host.kind {
        ModalKind::Unlock(s) if s.accepted => Some((s.password, s.recovery)),
        _ => None,
    }
}

pub fn prompt_pick_note(owner: HWND, notes: &[&Item]) -> Option<PickNoteResult> {
    let ids: Vec<String> = notes.iter().map(|n| n.id.clone()).collect();
    let mut host = ModalHost {
        colors: DialogColors::new(),
        kind: ModalKind::PickNote(PickNoteState {
            edit_new: std::ptr::null_mut(),
            listbox: std::ptr::null_mut(),
            item_ids: ids,
            done: false,
            result: None,
        }),
    };
    let dlg = spawn_centered_modal(owner, "Pin Note as Sticky Pad", 420, 380, &mut host);
    let f = host.colors.font_ui;
    let ft = host.colors.font_title;
    create_label(dlg, "Create New Sticky or Pin Existing Note", Bounds { x: 16, y: 12, w: 370, h: 22 }, ft);
    create_label(dlg, "New Note Title", Bounds { x: 16, y: 42, w: 240, h: 18 }, f);
    let edit_new = create_edit(dlg, "Quick Sticky", Bounds { x: 16, y: 62, w: 250, h: 26 }, 0, f);
    create_btn(dlg, ID_CREATE_NEW, "Create & Pin", Bounds { x: 274, y: 61, w: 114, h: 28 }, false, f);

    create_label(dlg, "Or pick an existing unlocked note:", Bounds { x: 16, y: 100, w: 360, h: 18 }, f);
    let lb_cls = utf16("LISTBOX");
    let listbox = unsafe {
        CreateWindowExW(
            0,
            lb_cls.as_ptr(),
            std::ptr::null(),
            WS_CHILD | WS_VISIBLE | WS_BORDER | WS_VSCROLL | WS_TABSTOP | LBS_NOTIFY as u32,
            16,
            122,
            372,
            170,
            dlg,
            ID_PICK_LIST as _,
            std::ptr::null_mut(),
            std::ptr::null(),
        )
    };
    unsafe { apply_font(listbox, f) };
    for note in notes {
        let label = utf16(if note.title.trim().is_empty() {
            "Untitled Note"
        } else {
            &note.title
        });
        unsafe {
            SendMessageW(listbox, LB_ADDSTRING, 0, label.as_ptr() as LPARAM);
        }
    }

    create_btn(dlg, ID_CANCEL, "Cancel", Bounds { x: 198, y: 304, w: 90, h: 28 }, false, f);
    create_btn(dlg, ID_OK, "Pin Selected", Bounds { x: 296, y: 304, w: 92, h: 28 }, true, f);

    if let ModalKind::PickNote(ref mut s) = host.kind {
        s.edit_new = edit_new;
        s.listbox = listbox;
    }

    run_modal_loop(owner, dlg, |h| match &h.kind {
        ModalKind::PickNote(s) => s.done,
        _ => true,
    });

    match host.kind {
        ModalKind::PickNote(mut s) => s.result.take(),
        _ => None,
    }
}

pub fn prompt_customize_widget(owner: HWND, current_actions: &[String]) -> Option<Vec<String>> {
    let options = [
        ("new_note", "New Note (Browser)"),
        ("today", "Daily Note (Today Sticky)"),
        ("sticky_pad", "Sticky Pad Picker"),
        ("search", "Search Workspace (Browser)"),
        ("lock_all", "Lock All Workspaces"),
    ];

    let mut host = ModalHost {
        colors: DialogColors::new(),
        kind: ModalKind::CustomizeWidget(CustomizeWidgetState {
            checks: Vec::new(),
            done: false,
            result: None,
        }),
    };
    let dlg = spawn_centered_modal(owner, "Customize Desktop Widget", 340, 270, &mut host);
    let f = host.colors.font_ui;
    let ft = host.colors.font_title;
    create_label(dlg, "Widget Quick Actions", Bounds { x: 18, y: 14, w: 290, h: 22 }, ft);

    let cls = utf16("BUTTON");
    let mut created = Vec::new();
    for (idx, (id, label)) in options.iter().enumerate() {
        let txt = utf16(label);
        let y = 48 + (idx as i32) * 28;
        let chk = unsafe {
            CreateWindowExW(
                0,
                cls.as_ptr(),
                txt.as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_AUTOCHECKBOX as u32,
                18,
                y,
                290,
                22,
                dlg,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
            )
        };
        unsafe { apply_font(chk, f) };
        if current_actions.iter().any(|a| a == id) {
            unsafe {
                SendMessageW(chk, BM_SETCHECK, BST_CHECKED as WPARAM, 0);
            }
        }
        created.push(((*id).to_string(), chk));
    }

    create_btn(dlg, ID_CANCEL, "Cancel", Bounds { x: 122, y: 196, w: 90, h: 28 }, false, f);
    create_btn(dlg, ID_OK, "Save", Bounds { x: 220, y: 196, w: 90, h: 28 }, true, f);

    if let ModalKind::CustomizeWidget(ref mut s) = host.kind {
        s.checks = created;
    }

    run_modal_loop(owner, dlg, |h| match &h.kind {
        ModalKind::CustomizeWidget(s) => s.done,
        _ => true,
    });

    match host.kind {
        ModalKind::CustomizeWidget(mut s) => s.result.take(),
        _ => None,
    }
}

unsafe extern "system" fn dlg_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut ModalHost;
    if !ptr.is_null() {
        let host = &mut *ptr;
        match msg {
            WM_CTLCOLORDLG | WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
                let hdc = wparam as HDC;
                SetTextColor(hdc, COLOR_TEXT);
                SetBkColor(hdc, COLOR_BG);
                SetBkMode(hdc, TRANSPARENT as i32);
                return host.colors.bg_brush as isize;
            }
            WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
                let hdc = wparam as HDC;
                SetTextColor(hdc, COLOR_TEXT);
                SetBkColor(hdc, COLOR_EDIT_BG);
                SetBkMode(hdc, OPAQUE as i32);
                return host.colors.edit_brush as isize;
            }
            WM_CLOSE => {
                mark_cancelled(&mut host.kind);
                return 0;
            }
            WM_COMMAND => {
                let id = wparam & 0xFFFF;
                let code = ((wparam >> 16) & 0xFFFF) as u32;
                match &mut host.kind {
                    ModalKind::Login(s) => {
                        if id == ID_CANCEL {
                            s.accepted = false;
                            s.done = true;
                            return 0;
                        }
                        if id == ID_OK {
                            let url_raw = get_hwnd_text(s.edit_url);
                            let user = get_hwnd_text(s.edit_user).trim().to_string();
                            let pass = get_hwnd_text(s.edit_pass);
                            match normalize_server_url(&url_raw) {
                                Ok(norm_url) if !user.is_empty() && !pass.is_empty() => {
                                    s.result = Some(LoginPromptResult {
                                        server_url: norm_url,
                                        username: user,
                                        password: pass,
                                    });
                                    s.accepted = true;
                                    s.done = true;
                                }
                                Ok(_) => {
                                    let t = utf16("Missing Credentials");
                                    let m = utf16("Enter both username and password.");
                                    MessageBoxW(hwnd, m.as_ptr(), t.as_ptr(), MB_OK | MB_ICONWARNING);
                                }
                                Err(err) => {
                                    let t = utf16("Invalid Server URL");
                                    let m = utf16(&err);
                                    MessageBoxW(hwnd, m.as_ptr(), t.as_ptr(), MB_OK | MB_ICONWARNING);
                                }
                            }
                            return 0;
                        }
                    }
                    ModalKind::Unlock(s) => {
                        if id == ID_CANCEL {
                            s.accepted = false;
                            s.done = true;
                            return 0;
                        }
                        if id == ID_OK {
                            let pass = get_hwnd_text(s.edit_pass);
                            if pass.is_empty() {
                                let t = utf16("Password Required");
                                let m = utf16("Enter the workspace lock password (or owner account password if recovering).");
                                MessageBoxW(hwnd, m.as_ptr(), t.as_ptr(), MB_OK | MB_ICONWARNING);
                                return 0;
                            }
                            let rec = if !s.chk_recovery.is_null() {
                                SendMessageW(s.chk_recovery, BM_GETCHECK, 0, 0) as u32 == BST_CHECKED
                            } else {
                                false
                            };
                            set_hwnd_text(s.edit_pass, "");
                            s.password = pass;
                            s.recovery = rec;
                            s.accepted = true;
                            s.done = true;
                            return 0;
                        }
                    }
                    ModalKind::PickNote(s) => {
                        if id == ID_CANCEL {
                            s.result = None;
                            s.done = true;
                            return 0;
                        }
                        if id == ID_CREATE_NEW {
                            let title = get_hwnd_text(s.edit_new).trim().to_string();
                            s.result = Some(PickNoteResult::NewNote(if title.is_empty() {
                                "Quick Sticky".to_string()
                            } else {
                                title
                            }));
                            s.done = true;
                            return 0;
                        }
                        if id == ID_OK || (id == ID_PICK_LIST && code == LBN_DBLCLK) {
                            let idx = SendMessageW(s.listbox, LB_GETCURSEL, 0, 0);
                            if idx >= 0 && (idx as usize) < s.item_ids.len() {
                                s.result = Some(PickNoteResult::ExistingNote(
                                    s.item_ids[idx as usize].clone(),
                                ));
                                s.done = true;
                            }
                            return 0;
                        }
                    }
                    ModalKind::CustomizeWidget(s) => {
                        if id == ID_CANCEL {
                            s.result = None;
                            s.done = true;
                            return 0;
                        }
                        if id == ID_OK {
                            let mut selected = Vec::new();
                            for (act_id, chk) in &s.checks {
                                if SendMessageW(*chk, BM_GETCHECK, 0, 0) as u32 == BST_CHECKED {
                                    selected.push(act_id.clone());
                                }
                            }
                            if selected.is_empty() {
                                selected.push("new_note".to_string());
                            }
                            s.result = Some(selected);
                            s.done = true;
                            return 0;
                        }
                    }
                }
            }
            _ => {}
        }
    }

    let _ = (WM_CREATE, WM_DESTROY, GetClientRect, COLOR_SURFACE);
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

fn mark_cancelled(kind: &mut ModalKind) {
    match kind {
        ModalKind::Login(s) => {
            s.accepted = false;
            s.done = true;
        }
        ModalKind::Unlock(s) => {
            s.accepted = false;
            s.done = true;
        }
        ModalKind::PickNote(s) => {
            s.result = None;
            s.done = true;
        }
        ModalKind::CustomizeWidget(s) => {
            s.result = None;
            s.done = true;
        }
    }
}
