use crate::win::tray::{
    WM_APP_BUBBLE_CLICK_MANAGE, WM_APP_BUBBLE_CLICK_NOTE, WM_APP_BUBBLE_CLOSE_ALL_NOTES,
    WM_APP_BUBBLE_CLOSE_NOTE, WM_APP_BUBBLE_CONTEXT, WM_APP_BUBBLE_MOVED,
};
use crate::win::{create_title_font, create_ui_font, utf16};
use std::sync::Once;
use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, DrawTextW, SelectObject,
    SetBkMode, SetTextColor, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    BLENDFUNCTION, DIB_RGB_COLORS, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_SINGLELINE,
    DT_VCENTER, HFONT, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetCursorPos, GetWindowLongPtrW,
    GetWindowRect, LoadCursorW, PostMessageW, RegisterClassExW, SetWindowLongPtrW, SetWindowPos,
    ShowWindow, SystemParametersInfoW, UpdateLayeredWindow, GWLP_USERDATA, HTCLIENT, HWND_TOPMOST,
    IDC_HAND, SPI_GETWORKAREA, SWP_NOACTIVATE, SWP_NOSIZE, SW_HIDE, SW_SHOW, SW_SHOWNOACTIVATE,
    ULW_ALPHA, WM_CAPTURECHANGED, WM_DESTROY, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_NCHITTEST, WM_RBUTTONUP, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_EX_TRANSPARENT, WS_POPUP,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BubbleEntry {
    pub item_id: String,
    pub title: String,
    pub workspace_title: String,
    pub is_expanded: bool,
    pub dirty: bool,
}

static REGISTER_BUBBLE: Once = Once::new();
static REGISTER_OVERLAY_HELPER: Once = Once::new();
const BUBBLE_CLASS: &str = "NoteCraftBubbleDock";
const OVERLAY_HELPER_CLASS: &str = "NoteCraftBubbleDragOverlay";
const DOCK_W: i32 = 264;
const SINGLE_DOCK_H: i32 = 76;
const BUBBLE_DIAM: i32 = 48;
const FRONT_TOP: i32 = 8;
const MAX_STACK_ENTRIES: usize = 8;
const STACK_STEP_X: f32 = 3.0;
const STACK_STEP_Y: f32 = 5.0;
const DRAG_THRESHOLD_PX_SQ: i32 = 36;
const CLOSE_TARGET_W: i32 = 136;
const CLOSE_TARGET_H: i32 = 92;
const GHOST_SIZE: i32 = 54;
const HTTRANSPARENT_VAL: LRESULT = -1;

struct BubbleState {
    tray_hwnd: HWND,
    anchor_y: i32,
    anchor_left: bool,
    entries: Vec<BubbleEntry>,
    hovered: bool,
    dragging: bool,
    drag_moved: bool,
    drag_start_cursor: POINT,
    drag_start_y: i32,
    inside_close_target: bool,
    close_target_hwnd: HWND,
    drag_ghost_hwnd: HWND,
    font_mono: HFONT,
    font_tip: HFONT,
    font_badge: HFONT,
}

impl Drop for BubbleState {
    fn drop(&mut self) {
        unsafe {
            if !self.close_target_hwnd.is_null() {
                DestroyWindow(self.close_target_hwnd);
                self.close_target_hwnd = std::ptr::null_mut();
            }
            if !self.drag_ghost_hwnd.is_null() {
                DestroyWindow(self.drag_ghost_hwnd);
                self.drag_ghost_hwnd = std::ptr::null_mut();
            }
            if !self.font_mono.is_null() {
                DeleteObject(self.font_mono);
            }
            if !self.font_tip.is_null() {
                DeleteObject(self.font_tip);
            }
            if !self.font_badge.is_null() {
                DeleteObject(self.font_badge);
            }
        }
    }
}

fn ensure_overlay_helper_class(hinst: HINSTANCE) {
    REGISTER_OVERLAY_HELPER.call_once(|| {
        let cls = utf16(OVERLAY_HELPER_CLASS);
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(DefWindowProcW),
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

fn ensure_bubble_class(hinst: HINSTANCE) {
    REGISTER_BUBBLE.call_once(|| {
        let cls = utf16(BUBBLE_CLASS);
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(bubble_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: std::ptr::null_mut(),
            hCursor: unsafe { LoadCursorW(std::ptr::null_mut(), IDC_HAND) },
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

pub fn get_work_area() -> RECT {
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: 1280,
        bottom: 720,
    };
    unsafe {
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut rc as *mut RECT as *mut _, 0);
    }
    rc
}

fn bubble_monogram(title: &str) -> String {
    let words: Vec<&str> = title.split_whitespace().filter(|w| !w.is_empty()).collect();
    match words.as_slice() {
        [a, b, ..] => {
            let c1 = a.chars().next().unwrap_or('N');
            let c2 = b.chars().next().unwrap_or(' ');
            format!("{}{}", c1.to_ascii_uppercase(), c2.to_ascii_uppercase())
                .trim()
                .to_string()
        }
        [a] => {
            let mut it = a.chars();
            let c1 = it.next().unwrap_or('N').to_ascii_uppercase();
            if let Some(c2) = it.next() {
                format!("{c1}{}", c2.to_ascii_uppercase())
            } else {
                c1.to_string()
            }
        }
        _ => "NT".to_string(),
    }
}

pub fn create_bubble_dock(
    tray_hwnd: HWND,
    anchor_y: i32,
    anchor_left: bool,
    visible: bool,
    entries: Vec<BubbleEntry>,
) -> HWND {
    unsafe {
        let hinst = GetModuleHandleW(std::ptr::null());
        ensure_bubble_class(hinst);
        let work = get_work_area();
        let trimmed: Vec<BubbleEntry> = entries.into_iter().take(MAX_STACK_ENTRIES).collect();
        let clamped_y = clamp_anchor_y(anchor_y, &work);
        let x = dock_x(&work, anchor_left);

        let cls = utf16(BUBBLE_CLASS);
        let title = utf16("NoteCraft Bubbles");
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_LAYERED,
            cls.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            x,
            clamped_y,
            DOCK_W,
            SINGLE_DOCK_H,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinst,
            std::ptr::null(),
        );

        let state = Box::new(BubbleState {
            tray_hwnd,
            anchor_y: clamped_y,
            anchor_left,
            entries: trimmed,
            hovered: false,
            dragging: false,
            drag_moved: false,
            drag_start_cursor: POINT { x: 0, y: 0 },
            drag_start_y: clamped_y,
            inside_close_target: false,
            close_target_hwnd: std::ptr::null_mut(),
            drag_ghost_hwnd: std::ptr::null_mut(),
            font_mono: create_title_font(-15),
            font_tip: create_ui_font(-13, true, false),
            font_badge: create_ui_font(-11, true, false),
        });
        let ptr = Box::into_raw(state);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, ptr as isize);

        if visible && !(*ptr).entries.is_empty() {
            render_bubble_dock(hwnd, &*ptr);
            ShowWindow(hwnd, SW_SHOW);
        } else {
            ShowWindow(hwnd, SW_HIDE);
        }
        hwnd
    }
}

/// # Safety
/// `hwnd` must be null or a valid `NoteCraftBubbleDock` handle owned by this thread.
pub unsafe fn update_bubble_dock(
    hwnd: HWND,
    visible: bool,
    anchor_left: bool,
    entries: Vec<BubbleEntry>,
) {
    if hwnd.is_null() {
        return;
    }
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut BubbleState;
    if ptr.is_null() {
        return;
    }
    let st = &mut *ptr;
    st.anchor_left = anchor_left;
    st.entries = entries.into_iter().take(MAX_STACK_ENTRIES).collect();

    if !visible || st.entries.is_empty() {
        st.hovered = false;
        ShowWindow(hwnd, SW_HIDE);
        return;
    }

    let work = get_work_area();
    let clamped_y = clamp_anchor_y(st.anchor_y, &work);
    st.anchor_y = clamped_y;
    let x = dock_x(&work, st.anchor_left);

    SetWindowPos(
        hwnd,
        HWND_TOPMOST,
        x,
        clamped_y,
        DOCK_W,
        SINGLE_DOCK_H,
        SWP_NOACTIVATE,
    );
    ShowWindow(hwnd, SW_SHOW);
    render_bubble_dock(hwnd, st);
}

fn clamp_anchor_y(anchor_y: i32, work: &RECT) -> i32 {
    anchor_y.clamp(
        work.top + 12,
        (work.bottom - SINGLE_DOCK_H - 12).max(work.top + 12),
    )
}

fn dock_x(work: &RECT, anchor_left: bool) -> i32 {
    if anchor_left {
        work.left + 6
    } else {
        work.right - DOCK_W - 6
    }
}

fn circle_origin_x(anchor_left: bool) -> i32 {
    if anchor_left {
        8
    } else {
        DOCK_W - BUBBLE_DIAM - 8
    }
}

fn pill_x_bounds(circle_x: i32, anchor_left: bool) -> (i32, i32) {
    if anchor_left {
        (circle_x + BUBBLE_DIAM + 10, DOCK_W - 8)
    } else {
        (8, circle_x - 10)
    }
}

fn badge_center(circle_x: i32, anchor_left: bool) -> (f32, f32) {
    let center_x = (circle_x as f32) + (BUBBLE_DIAM as f32) * 0.5;
    let bx = if anchor_left {
        center_x + 15.5
    } else {
        center_x - 15.5
    };
    (bx, (FRONT_TOP as f32) + 6.5)
}

unsafe fn draw_hover_pill(
    mem_dc: windows_sys::Win32::Graphics::Gdi::HDC,
    pixels: &mut [u8],
    size: (i32, i32),
    cy_top: i32,
    anchor_left: bool,
    font_tip: HFONT,
    label: &str,
) {
    let circle_x = circle_origin_x(anchor_left);
    let (pill_left, pill_right) = pill_x_bounds(circle_x, anchor_left);
    let pill_top = cy_top + 7;
    let pill_bottom = cy_top + BUBBLE_DIAM - 7;
    fill_rect_rgb(
        pixels,
        size,
        RECT {
            left: pill_left,
            top: pill_top,
            right: pill_right,
            bottom: pill_bottom,
        },
        [0x2D, 0x33, 0x30],
    );
    let old_tf = SelectObject(mem_dc, font_tip as _);
    SetTextColor(mem_dc, crate::win::COLOR_TEXT);
    let mut tip_rc = RECT {
        left: pill_left + 12,
        top: pill_top,
        right: pill_right - 10,
        bottom: pill_bottom,
    };
    let tip_w = utf16(label);
    DrawTextW(
        mem_dc,
        tip_w.as_ptr(),
        -1,
        &mut tip_rc,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );
    SelectObject(mem_dc, old_tf);
}

unsafe fn render_bubble_dock(hwnd: HWND, st: &BubbleState) {
    let Some(top_entry) = st.entries.first() else {
        return;
    };
    let w = DOCK_W;
    let h = SINGLE_DOCK_H;

    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        },
        bmiColors: [std::mem::zeroed()],
    };

    let mem_dc = CreateCompatibleDC(std::ptr::null_mut());
    let mut bits_ptr: *mut core::ffi::c_void = std::ptr::null_mut();
    let dib = CreateDIBSection(
        mem_dc,
        &bmi,
        DIB_RGB_COLORS,
        &mut bits_ptr,
        std::ptr::null_mut(),
        0,
    );
    if dib.is_null() || bits_ptr.is_null() {
        DeleteDC(mem_dc);
        return;
    }

    let old_bmp = SelectObject(mem_dc, dib as _);
    let pixels = std::slice::from_raw_parts_mut(bits_ptr as *mut u8, (w * h * 4) as usize);

    for px in pixels.as_chunks_mut::<4>().0 {
        px[0] = 0x26; // B (#242926)
        px[1] = 0x29; // G
        px[2] = 0x24; // R
        px[3] = 0xFF;
    }

    SetBkMode(mem_dc, TRANSPARENT as i32);

    let circle_x = circle_origin_x(st.anchor_left);
    let stack_count = st.entries.len();
    let peek_layers = stack_count.saturating_sub(1).min(2);

    if top_entry.is_expanded {
        fill_rect_rgb(
            pixels,
            (w, h),
            RECT {
                left: circle_x,
                top: FRONT_TOP,
                right: circle_x + BUBBLE_DIAM,
                bottom: FRONT_TOP + BUBBLE_DIAM,
            },
            [0x84, 0xAC, 0x97],
        );
    }

    let old_f = SelectObject(mem_dc, st.font_mono as _);
    SetTextColor(
        mem_dc,
        if top_entry.is_expanded {
            crate::win::COLOR_ACCENT_CONTRAST
        } else {
            crate::win::COLOR_TEXT
        },
    );
    let mut mono_rc = RECT {
        left: circle_x,
        top: FRONT_TOP,
        right: circle_x + BUBBLE_DIAM,
        bottom: FRONT_TOP + BUBBLE_DIAM,
    };
    let mono_w = utf16(&bubble_monogram(&top_entry.title));
    DrawTextW(
        mem_dc,
        mono_w.as_ptr(),
        -1,
        &mut mono_rc,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );
    SelectObject(mem_dc, old_f);

    let (badge_cx, badge_cy) = badge_center(circle_x, st.anchor_left);
    if stack_count > 1 {
        let bx = badge_cx.round() as i32;
        let by = badge_cy.round() as i32;
        fill_rect_rgb(
            pixels,
            (w, h),
            RECT {
                left: bx - 9,
                top: by - 9,
                right: bx + 9,
                bottom: by + 9,
            },
            if top_entry.is_expanded {
                [0x24, 0x29, 0x26]
            } else {
                [0x84, 0xAC, 0x97]
            },
        );
        let old_bf = SelectObject(mem_dc, st.font_badge as _);
        SetTextColor(
            mem_dc,
            if top_entry.is_expanded {
                crate::win::COLOR_TEXT
            } else {
                crate::win::COLOR_ACCENT_CONTRAST
            },
        );
        let mut badge_rc = RECT {
            left: bx - 9,
            top: by - 9,
            right: bx + 9,
            bottom: by + 9,
        };
        let badge_w = utf16(&stack_count.to_string());
        DrawTextW(
            mem_dc,
            badge_w.as_ptr(),
            -1,
            &mut badge_rc,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        SelectObject(mem_dc, old_bf);
    }

    if st.hovered && !st.dragging {
        let tip_label = if stack_count > 1 {
            format!("{} (+{} more) · Click to view", top_entry.title, stack_count - 1)
        } else if top_entry.workspace_title.is_empty() {
            top_entry.title.clone()
        } else {
            format!("{} · {}", top_entry.title, top_entry.workspace_title)
        };
        draw_hover_pill(
            mem_dc,
            pixels,
            (w, h),
            FRONT_TOP,
            st.anchor_left,
            st.font_tip,
            &tip_label,
        );
    }

    let center_x = (circle_x as f32) + (BUBBLE_DIAM as f32) * 0.5;
    let center_y = (FRONT_TOP as f32) + (BUBBLE_DIAM as f32) * 0.5;
    let radius = (BUBBLE_DIAM as f32) * 0.5 - 2.0;
    let inward_sign = if st.anchor_left { 1.0_f32 } else { -1.0_f32 };
    let (pill_left, pill_right) = pill_x_bounds(circle_x, st.anchor_left);
    let badge_r = 9.0_f32;

    for y in 0..h {
        for x in 0..w {
            let pidx = ((y * w + x) * 4) as usize;
            let orig_b = pixels[pidx];
            let orig_g = pixels[pidx + 1];
            let orig_r = pixels[pidx + 2];

            let mut out_a: f32 = 0.0;
            let mut out_r: f32 = orig_r as f32;
            let mut out_g: f32 = orig_g as f32;
            let mut out_b: f32 = orig_b as f32;

            let dx = (x as f32) - center_x;
            let dy = (y as f32) - center_y;
            let dist = (dx * dx + dy * dy).sqrt();
            let badge_d = (((x as f32) - badge_cx).powi(2) + ((y as f32) - badge_cy).powi(2)).sqrt();

            if stack_count > 1 && badge_d <= badge_r + 1.0 {
                if badge_d <= badge_r - 1.5 {
                    out_a = 255.0;
                } else {
                    out_r = 0x1D as f32;
                    out_g = 0x21 as f32;
                    out_b = 0x1F as f32;
                    out_a = 255.0;
                }
            } else if stack_count == 1
                && (top_entry.is_expanded || top_entry.dirty)
                && badge_d <= 5.5
            {
                let (dr, dg, db) = if top_entry.dirty {
                    (0xD4_u8, 0xA3_u8, 0x59_u8)
                } else {
                    (0x84_u8, 0xAC_u8, 0x97_u8)
                };
                if badge_d <= 4.0 {
                    out_r = dr as f32;
                    out_g = dg as f32;
                    out_b = db as f32;
                } else {
                    out_r = 0x1D as f32;
                    out_g = 0x21 as f32;
                    out_b = 0x1F as f32;
                }
                out_a = 255.0;
            } else if dist <= radius + 0.5 {
                if dist <= radius - 1.5 {
                    out_a = 248.0;
                } else {
                    let (br, bg, bb) = if st.hovered || top_entry.is_expanded {
                        (0x84_u8, 0xAC_u8, 0x97_u8)
                    } else {
                        (0x55_u8, 0x62_u8, 0x5B_u8)
                    };
                    let blend = 1.0 - (dist - (radius - 1.5)).max(0.0) / 2.0;
                    out_r = br as f32;
                    out_g = bg as f32;
                    out_b = bb as f32;
                    out_a = (250.0 * blend.clamp(0.0, 1.0)).max(90.0);
                }
            } else {
                let mut hit_peek = false;
                for layer in 1..=peek_layers {
                    let lf = layer as f32;
                    let pcx = center_x + inward_sign * lf * STACK_STEP_X;
                    let pcy = center_y + lf * STACK_STEP_Y;
                    let pr = radius - lf * 1.1;
                    let pd = (((x as f32) - pcx).powi(2) + ((y as f32) - pcy).powi(2)).sqrt();
                    if pd <= pr - 1.2 {
                        let (fr, fg, fb) = if layer == 1 {
                            (0x2D_u8, 0x33_u8, 0x30_u8)
                        } else {
                            (0x22_u8, 0x26_u8, 0x24_u8)
                        };
                        out_r = fr as f32;
                        out_g = fg as f32;
                        out_b = fb as f32;
                        out_a = 242.0;
                        hit_peek = true;
                        break;
                    } else if pd <= pr + 0.6 {
                        let (rr, rg, rb) = if layer == 1 {
                            (0x5A_u8, 0x67_u8, 0x61_u8)
                        } else {
                            (0x43_u8, 0x4C_u8, 0x47_u8)
                        };
                        out_r = rr as f32;
                        out_g = rg as f32;
                        out_b = rb as f32;
                        out_a = 245.0;
                        hit_peek = true;
                        break;
                    } else if pd <= pr + 2.8 {
                        let sh = 1.0 - (pd - (pr + 0.6)) / 2.2;
                        out_r = 10.0;
                        out_g = 12.0;
                        out_b = 11.0;
                        out_a = (72.0 * sh.clamp(0.0, 1.0)).max(0.0);
                        hit_peek = true;
                        break;
                    }
                }
                if !hit_peek && dist <= radius + 3.5 {
                    let sh = 1.0 - (dist - (radius + 0.5)) / 3.0;
                    out_r = 10.0;
                    out_g = 12.0;
                    out_b = 11.0;
                    out_a = (80.0 * sh.clamp(0.0, 1.0)).max(0.0);
                }
            }

            if out_a == 0.0
                && st.hovered
                && !st.dragging
                && x >= pill_left
                && x <= pill_right
            {
                let pill_top = FRONT_TOP + 7;
                let pill_bottom = FRONT_TOP + BUBBLE_DIAM - 7;
                if y >= pill_top && y <= pill_bottom {
                    let on_border =
                        x == pill_left || x == pill_right || y == pill_top || y == pill_bottom;
                    if on_border {
                        out_r = 0x49 as f32;
                        out_g = 0x53 as f32;
                        out_b = 0x4E as f32;
                    }
                    out_a = 245.0;
                }
            }

            let a_u8 = out_a.clamp(0.0, 255.0) as u8;
            let scale = (a_u8 as f32) / 255.0;
            pixels[pidx] = (out_b * scale).clamp(0.0, 255.0) as u8;
            pixels[pidx + 1] = (out_g * scale).clamp(0.0, 255.0) as u8;
            pixels[pidx + 2] = (out_r * scale).clamp(0.0, 255.0) as u8;
            pixels[pidx + 3] = a_u8;
        }
    }

    let work = get_work_area();
    let dst_pt = POINT {
        x: dock_x(&work, st.anchor_left),
        y: st.anchor_y,
    };
    let src_pt = POINT { x: 0, y: 0 };
    let wnd_size = SIZE { cx: w, cy: h };
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };

    UpdateLayeredWindow(
        hwnd,
        std::ptr::null_mut(),
        &dst_pt,
        &wnd_size,
        mem_dc,
        &src_pt,
        0,
        &blend,
        ULW_ALPHA,
    );

    SelectObject(mem_dc, old_bmp);
    DeleteObject(dib as _);
    DeleteDC(mem_dc);
}

fn fill_rect_rgb(pixels: &mut [u8], size: (i32, i32), rect: RECT, rgb: [u8; 3]) {
    let (w, h) = size;
    for y in rect.top.max(0)..rect.bottom.min(h) {
        for x in rect.left.max(0)..rect.right.min(w) {
            let pidx = ((y * w + x) * 4) as usize;
            pixels[pidx] = rgb[2];
            pixels[pidx + 1] = rgb[1];
            pixels[pidx + 2] = rgb[0];
        }
    }
}

fn hit_test_bubble(st: &BubbleState, local_x: i32, local_y: i32) -> bool {
    if st.entries.is_empty() {
        return false;
    }
    let circle_x = circle_origin_x(st.anchor_left);
    let extra_bottom = if st.entries.len() > 1 { 12 } else { 4 };
    local_x >= circle_x - 6
        && local_x <= circle_x + BUBBLE_DIAM + 6
        && local_y >= FRONT_TOP - 4
        && local_y <= FRONT_TOP + BUBBLE_DIAM + extra_bottom
}

fn close_target_center(work: &RECT) -> (i32, i32) {
    ((work.left + work.right) / 2, work.bottom - 64)
}

unsafe fn create_helper_layered_window(w: i32, h: i32) -> HWND {
    let hinst = GetModuleHandleW(std::ptr::null());
    ensure_overlay_helper_class(hinst);
    let cls = utf16(OVERLAY_HELPER_CLASS);
    let title = utf16("NoteCraft Overlay Helper");
    CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_TRANSPARENT,
        cls.as_ptr(),
        title.as_ptr(),
        WS_POPUP,
        0,
        0,
        w,
        h,
        std::ptr::null_mut(),
        std::ptr::null_mut(),
        hinst,
        std::ptr::null(),
    )
}

unsafe fn update_close_target_window(st: &mut BubbleState, highlighted: bool) {
    if st.close_target_hwnd.is_null() {
        st.close_target_hwnd = create_helper_layered_window(CLOSE_TARGET_W, CLOSE_TARGET_H);
    }
    let hwnd = st.close_target_hwnd;
    if hwnd.is_null() {
        return;
    }

    let w = CLOSE_TARGET_W;
    let h = CLOSE_TARGET_H;
    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        },
        bmiColors: [std::mem::zeroed(); 1],
    };

    let mem_dc = CreateCompatibleDC(std::ptr::null_mut());
    let mut bits_ptr: *mut core::ffi::c_void = std::ptr::null_mut();
    let dib = CreateDIBSection(
        mem_dc,
        &bmi,
        DIB_RGB_COLORS,
        &mut bits_ptr,
        std::ptr::null_mut(),
        0,
    );
    if dib.is_null() || bits_ptr.is_null() {
        DeleteDC(mem_dc);
        return;
    }
    let old_bmp = SelectObject(mem_dc, dib as _);
    let pixels = std::slice::from_raw_parts_mut(bits_ptr as *mut u8, (w * h * 4) as usize);

    let circle_rgb = if highlighted {
        [0xDC, 0x8A, 0x82]
    } else {
        [0x35, 0x23, 0x22]
    };
    for px in pixels.as_chunks_mut::<4>().0 {
        px[0] = 0x1F;
        px[1] = 0x21;
        px[2] = 0x1D;
        px[3] = 0xFF;
    }
    let cx_box = (w - 52) / 2;
    fill_rect_rgb(
        pixels,
        (w, h),
        RECT {
            left: cx_box,
            top: 4,
            right: cx_box + 52,
            bottom: 56,
        },
        circle_rgb,
    );
    fill_rect_rgb(
        pixels,
        (w, h),
        RECT {
            left: 8,
            top: 64,
            right: w - 8,
            bottom: 86,
        },
        [0x24, 0x29, 0x26],
    );

    SetBkMode(mem_dc, TRANSPARENT as i32);
    let old_f = SelectObject(mem_dc, st.font_mono as _);
    SetTextColor(
        mem_dc,
        if highlighted {
            crate::win::COLOR_ACCENT_CONTRAST
        } else {
            crate::win::COLOR_DANGER
        },
    );
    let mut x_rc = RECT {
        left: cx_box,
        top: 4,
        right: cx_box + 52,
        bottom: 56,
    };
    let x_w = utf16("×");
    DrawTextW(
        mem_dc,
        x_w.as_ptr(),
        -1,
        &mut x_rc,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );

    SelectObject(mem_dc, st.font_tip as _);
    SetTextColor(
        mem_dc,
        if highlighted {
            crate::win::COLOR_DANGER
        } else {
            crate::win::COLOR_TEXT
        },
    );
    let mut lbl_rc = RECT {
        left: 10,
        top: 64,
        right: w - 10,
        bottom: 86,
    };
    let lbl_txt = if highlighted {
        "Release to Close".to_string()
    } else if st.entries.len() > 1 {
        format!("Close All ({})", st.entries.len())
    } else {
        "Drop to Close".to_string()
    };
    let lbl_w = utf16(&lbl_txt);
    DrawTextW(
        mem_dc,
        lbl_w.as_ptr(),
        -1,
        &mut lbl_rc,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );
    SelectObject(mem_dc, old_f);

    let center_x = (w as f32) * 0.5;
    let center_y = 30.0_f32;
    let radius = 24.0_f32;
    for y in 0..h {
        for x in 0..w {
            let pidx = ((y * w + x) * 4) as usize;
            let orig_b = pixels[pidx];
            let orig_g = pixels[pidx + 1];
            let orig_r = pixels[pidx + 2];
            let mut out_a = 0.0_f32;
            let mut out_r = orig_r as f32;
            let mut out_g = orig_g as f32;
            let mut out_b = orig_b as f32;

            let dx = (x as f32) - center_x;
            let dy = (y as f32) - center_y;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist <= radius + 2.5 {
                if dist <= radius - 1.5 {
                    out_a = 246.0;
                } else {
                    out_r = if highlighted { 0xE8 as f32 } else { 0xDC as f32 };
                    out_g = if highlighted { 0xE6 as f32 } else { 0x8A as f32 };
                    out_b = if highlighted { 0xDF as f32 } else { 0x82 as f32 };
                    out_a = 250.0;
                }
            } else if (64..=86).contains(&y) && (8..=w - 8).contains(&x) {
                let border = x == 8 || x == w - 8 || y == 64 || y == 86;
                if border {
                    out_r = if highlighted { 0xDC as f32 } else { 0x49 as f32 };
                    out_g = if highlighted { 0x8A as f32 } else { 0x53 as f32 };
                    out_b = if highlighted { 0x82 as f32 } else { 0x4E as f32 };
                }
                out_a = 238.0;
            }
            let a_u8 = out_a.clamp(0.0, 255.0) as u8;
            let scale = (a_u8 as f32) / 255.0;
            pixels[pidx] = (out_b * scale).clamp(0.0, 255.0) as u8;
            pixels[pidx + 1] = (out_g * scale).clamp(0.0, 255.0) as u8;
            pixels[pidx + 2] = (out_r * scale).clamp(0.0, 255.0) as u8;
            pixels[pidx + 3] = a_u8;
        }
    }

    let work = get_work_area();
    let (tcx, tcy) = close_target_center(&work);
    let dst_pt = POINT {
        x: tcx - w / 2,
        y: tcy - 30,
    };
    let src_pt = POINT { x: 0, y: 0 };
    let wnd_size = SIZE { cx: w, cy: h };
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    UpdateLayeredWindow(
        hwnd,
        std::ptr::null_mut(),
        &dst_pt,
        &wnd_size,
        mem_dc,
        &src_pt,
        0,
        &blend,
        ULW_ALPHA,
    );
    SelectObject(mem_dc, old_bmp);
    DeleteObject(dib as _);
    DeleteDC(mem_dc);
}

unsafe fn update_drag_ghost_window(st: &mut BubbleState, cur: POINT, highlighted: bool) {
    if st.drag_ghost_hwnd.is_null() {
        st.drag_ghost_hwnd = create_helper_layered_window(GHOST_SIZE, GHOST_SIZE);
    }
    let hwnd = st.drag_ghost_hwnd;
    if hwnd.is_null() {
        return;
    }

    let w = GHOST_SIZE;
    let h = GHOST_SIZE;
    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        },
        bmiColors: [std::mem::zeroed(); 1],
    };
    let mem_dc = CreateCompatibleDC(std::ptr::null_mut());
    let mut bits_ptr: *mut core::ffi::c_void = std::ptr::null_mut();
    let dib = CreateDIBSection(
        mem_dc,
        &bmi,
        DIB_RGB_COLORS,
        &mut bits_ptr,
        std::ptr::null_mut(),
        0,
    );
    if dib.is_null() || bits_ptr.is_null() {
        DeleteDC(mem_dc);
        return;
    }
    let old_bmp = SelectObject(mem_dc, dib as _);
    let pixels = std::slice::from_raw_parts_mut(bits_ptr as *mut u8, (w * h * 4) as usize);

    for px in pixels.as_chunks_mut::<4>().0 {
        px[0] = 0x26;
        px[1] = 0x29;
        px[2] = 0x24;
        px[3] = 0xFF;
    }
    SetBkMode(mem_dc, TRANSPARENT as i32);
    let old_f = SelectObject(mem_dc, st.font_mono as _);
    SetTextColor(
        mem_dc,
        if highlighted {
            crate::win::COLOR_DANGER
        } else {
            crate::win::COLOR_ACCENT
        },
    );
    let label = st
        .entries
        .first()
        .map(|e| bubble_monogram(&e.title))
        .unwrap_or_else(|| "NT".to_string());
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: w,
        bottom: h,
    };
    let lw = utf16(&label);
    DrawTextW(
        mem_dc,
        lw.as_ptr(),
        -1,
        &mut rc,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );
    SelectObject(mem_dc, old_f);

    let center = (w as f32) * 0.5;
    let radius = (BUBBLE_DIAM as f32) * 0.5 - 2.0;
    for y in 0..h {
        for x in 0..w {
            let pidx = ((y * w + x) * 4) as usize;
            let orig_b = pixels[pidx];
            let orig_g = pixels[pidx + 1];
            let orig_r = pixels[pidx + 2];
            let mut out_a = 0.0_f32;
            let mut out_r = orig_r as f32;
            let mut out_g = orig_g as f32;
            let mut out_b = orig_b as f32;
            let dx = (x as f32) - center;
            let dy = (y as f32) - center;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist <= radius + 2.0 {
                if dist <= radius - 1.5 {
                    out_a = 235.0;
                } else {
                    out_r = if highlighted { 0xDC as f32 } else { 0x84 as f32 };
                    out_g = if highlighted { 0x8A as f32 } else { 0xAC as f32 };
                    out_b = if highlighted { 0x82 as f32 } else { 0x97 as f32 };
                    out_a = 248.0;
                }
            }
            let a_u8 = out_a.clamp(0.0, 255.0) as u8;
            let scale = (a_u8 as f32) / 255.0;
            pixels[pidx] = (out_b * scale).clamp(0.0, 255.0) as u8;
            pixels[pidx + 1] = (out_g * scale).clamp(0.0, 255.0) as u8;
            pixels[pidx + 2] = (out_r * scale).clamp(0.0, 255.0) as u8;
            pixels[pidx + 3] = a_u8;
        }
    }

    let dst_pt = POINT {
        x: cur.x - w / 2,
        y: cur.y - h / 2,
    };
    let src_pt = POINT { x: 0, y: 0 };
    let wnd_size = SIZE { cx: w, cy: h };
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    UpdateLayeredWindow(
        hwnd,
        std::ptr::null_mut(),
        &dst_pt,
        &wnd_size,
        mem_dc,
        &src_pt,
        0,
        &blend,
        ULW_ALPHA,
    );
    SelectObject(mem_dc, old_bmp);
    DeleteObject(dib as _);
    DeleteDC(mem_dc);
}

unsafe fn hide_drag_overlays(st: &mut BubbleState) {
    if !st.close_target_hwnd.is_null() {
        ShowWindow(st.close_target_hwnd, SW_HIDE);
    }
    if !st.drag_ghost_hwnd.is_null() {
        ShowWindow(st.drag_ghost_hwnd, SW_HIDE);
    }
    st.inside_close_target = false;
}

unsafe fn post_close_bubble_stack(st: &BubbleState) {
    if st.entries.len() > 1 {
        PostMessageW(st.tray_hwnd, WM_APP_BUBBLE_CLOSE_ALL_NOTES, 0, 0);
    } else if let Some(top) = st.entries.first() {
        let id = top.item_id.clone();
        PostMessageW(
            st.tray_hwnd,
            WM_APP_BUBBLE_CLOSE_NOTE,
            0,
            Box::into_raw(Box::new(id)) as isize,
        );
    }
}

unsafe extern "system" fn bubble_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut BubbleState;

    match msg {
        WM_NCHITTEST => {
            if !ptr.is_null() {
                let st = &*ptr;
                if st.dragging {
                    return HTCLIENT as LRESULT;
                }
                let mut wr = RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                GetWindowRect(hwnd, &mut wr);
                let sx = (lparam & 0xFFFF) as i16 as i32;
                let sy = ((lparam >> 16) & 0xFFFF) as i16 as i32;
                if !hit_test_bubble(st, sx - wr.left, sy - wr.top) {
                    return HTTRANSPARENT_VAL;
                }
            }
            return HTCLIENT as LRESULT;
        }
        WM_MOUSEMOVE => {
            if !ptr.is_null() {
                let st = &mut *ptr;
                let lx = (lparam & 0xFFFF) as i16 as i32;
                let ly = ((lparam >> 16) & 0xFFFF) as i16 as i32;

                if st.dragging {
                    let mut cur = POINT { x: 0, y: 0 };
                    GetCursorPos(&mut cur);
                    let dx = cur.x - st.drag_start_cursor.x;
                    let dy = cur.y - st.drag_start_cursor.y;
                    if dx * dx + dy * dy > DRAG_THRESHOLD_PX_SQ {
                        let first_drag_move = !st.drag_moved;
                        st.drag_moved = true;
                        st.hovered = false;
                        if first_drag_move {
                            render_bubble_dock(hwnd, st);
                        }
                        let work = get_work_area();
                        let next_y = clamp_anchor_y(st.drag_start_y + dy, &work);
                        st.anchor_y = next_y;

                        let (tcx, tcy) = close_target_center(&work);
                        let dist = (((cur.x - tcx).pow(2) + (cur.y - tcy).pow(2)) as f32).sqrt();
                        st.inside_close_target = dist <= 56.0;
                        update_close_target_window(st, st.inside_close_target);

                        if dx.abs() <= 28 && !st.inside_close_target {
                            let x = dock_x(&work, st.anchor_left);
                            SetWindowPos(
                                hwnd,
                                HWND_TOPMOST,
                                x,
                                st.anchor_y,
                                0,
                                0,
                                SWP_NOSIZE | SWP_NOACTIVATE,
                            );
                            if !st.drag_ghost_hwnd.is_null() {
                                ShowWindow(st.drag_ghost_hwnd, SW_HIDE);
                            }
                        } else {
                            update_drag_ghost_window(st, cur, st.inside_close_target);
                        }
                    }
                    return 0;
                }

                let next_hover = hit_test_bubble(st, lx, ly);
                if next_hover != st.hovered {
                    st.hovered = next_hover;
                    if next_hover {
                        let mut tme = TRACKMOUSEEVENT {
                            cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                            dwFlags: TME_LEAVE,
                            hwndTrack: hwnd,
                            dwHoverTime: 0,
                        };
                        TrackMouseEvent(&mut tme);
                    }
                    render_bubble_dock(hwnd, st);
                }
            }
            return 0;
        }
        windows_sys::Win32::UI::Controls::WM_MOUSELEAVE => {
            if !ptr.is_null() {
                let st = &mut *ptr;
                if st.hovered {
                    st.hovered = false;
                    render_bubble_dock(hwnd, st);
                }
            }
            return 0;
        }
        WM_LBUTTONDOWN => {
            if !ptr.is_null() {
                let st = &mut *ptr;
                let lx = (lparam & 0xFFFF) as i16 as i32;
                let ly = ((lparam >> 16) & 0xFFFF) as i16 as i32;
                if hit_test_bubble(st, lx, ly) {
                    st.dragging = true;
                    st.drag_moved = false;
                    st.inside_close_target = false;
                    GetCursorPos(&mut st.drag_start_cursor);
                    st.drag_start_y = st.anchor_y;
                    SetCapture(hwnd);
                }
            }
            return 0;
        }
        WM_LBUTTONUP => {
            if !ptr.is_null() {
                let st = &mut *ptr;
                let mut cur = POINT { x: 0, y: 0 };
                GetCursorPos(&mut cur);
                let dx = cur.x - st.drag_start_cursor.x;
                let dy = cur.y - st.drag_start_cursor.y;

                // Snapshot drag state BEFORE ReleaseCapture(), which synchronously dispatches WM_CAPTURECHANGED.
                let was_dragging = st.dragging;
                let was_inside_close = st.inside_close_target;
                let did_move = st.drag_moved || (dx * dx + dy * dy > DRAG_THRESHOLD_PX_SQ);
                st.dragging = false;
                st.drag_moved = false;
                st.inside_close_target = false;
                hide_drag_overlays(st);
                if was_dragging {
                    ReleaseCapture();
                }

                if was_dragging && did_move {
                    if was_inside_close {
                        post_close_bubble_stack(st);
                    } else {
                        let work = get_work_area();
                        st.anchor_y = clamp_anchor_y(st.drag_start_y + dy, &work);
                        st.anchor_left = cur.x < (work.left + work.right) / 2;
                        let x = dock_x(&work, st.anchor_left);
                        SetWindowPos(
                            hwnd,
                            HWND_TOPMOST,
                            x,
                            st.anchor_y,
                            0,
                            0,
                            SWP_NOSIZE | SWP_NOACTIVATE,
                        );
                        render_bubble_dock(hwnd, st);
                        PostMessageW(
                            st.tray_hwnd,
                            WM_APP_BUBBLE_MOVED,
                            if st.anchor_left { 1 } else { 0 },
                            st.anchor_y as isize,
                        );
                    }
                    return 0;
                }

                if was_dragging {
                    if st.entries.len() > 1 {
                        PostMessageW(st.tray_hwnd, WM_APP_BUBBLE_CLICK_MANAGE, 0, 0);
                    } else if let Some(top) = st.entries.first() {
                        PostMessageW(
                            st.tray_hwnd,
                            WM_APP_BUBBLE_CLICK_NOTE,
                            0,
                            Box::into_raw(Box::new(top.item_id.clone())) as isize,
                        );
                    }
                }
            }
            return 0;
        }
        WM_CAPTURECHANGED => {
            if !ptr.is_null() {
                let st = &mut *ptr;
                if st.dragging {
                    st.dragging = false;
                    st.drag_moved = false;
                    hide_drag_overlays(st);
                }
            }
            return 0;
        }
        WM_RBUTTONUP => {
            if !ptr.is_null() {
                let st = &*ptr;
                let lx = (lparam & 0xFFFF) as i16 as i32;
                let ly = ((lparam >> 16) & 0xFFFF) as i16 as i32;
                if hit_test_bubble(st, lx, ly) {
                    PostMessageW(st.tray_hwnd, WM_APP_BUBBLE_CONTEXT, 0, 0);
                }
            }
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
