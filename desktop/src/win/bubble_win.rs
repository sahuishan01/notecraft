use crate::win::tray::{
    WM_APP_BUBBLE_CLICK_HUB, WM_APP_BUBBLE_CLICK_NOTE, WM_APP_BUBBLE_CLOSE_NOTE,
    WM_APP_BUBBLE_CONTEXT, WM_APP_BUBBLE_HIDE_DOCK, WM_APP_BUBBLE_MOVED,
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
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetCursorPos, GetWindowLongPtrW, LoadCursorW,
    PostMessageW, RegisterClassExW, SetWindowLongPtrW, SetWindowPos, ShowWindow,
    SystemParametersInfoW, UpdateLayeredWindow, GWLP_USERDATA, HWND_TOPMOST, IDC_HAND,
    SPI_GETWORKAREA, SWP_NOACTIVATE, SWP_NOSIZE, SW_HIDE, SW_SHOW, SW_SHOWNOACTIVATE, ULW_ALPHA,
    WM_CAPTURECHANGED, WM_DESTROY, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_RBUTTONUP,
    WNDCLASSEXW, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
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
const DOCK_W: i32 = 256;
const BUBBLE_DIAM: i32 = 48;
const BUBBLE_PITCH: i32 = 58;
const MAX_NOTE_BUBBLES: usize = 6;
const CLOSE_TARGET_W: i32 = 124;
const CLOSE_TARGET_H: i32 = 92;
const GHOST_SIZE: i32 = 54;

struct BubbleState {
    tray_hwnd: HWND,
    anchor_y: i32,
    locked_count: usize,
    widget_visible: bool,
    entries: Vec<BubbleEntry>,
    hovered_slot: Option<usize>, // 0..entries.len()-1 = note bubbles, entries.len() = hub bubble
    hovered_close: Option<usize>,
    close_slot_down: Option<usize>,
    dragging: bool,
    drag_moved: bool,
    drag_start_cursor: POINT,
    drag_start_y: i32,
    drag_slot: Option<usize>,
    inside_close_target: bool,
    close_target_hwnd: HWND,
    drag_ghost_hwnd: HWND,
    font_mono: HFONT,
    font_tip: HFONT,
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

fn dock_height(entry_count: usize) -> i32 {
    let total_circles = entry_count.min(MAX_NOTE_BUBBLES) + 1;
    (total_circles as i32) * BUBBLE_PITCH + 12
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
    locked_count: usize,
    widget_visible: bool,
    entries: Vec<BubbleEntry>,
) -> HWND {
    unsafe {
        let hinst = GetModuleHandleW(std::ptr::null());
        ensure_bubble_class(hinst);
        let work = get_work_area();
        let trimmed: Vec<BubbleEntry> = entries.into_iter().take(MAX_NOTE_BUBBLES).collect();
        let h = dock_height(trimmed.len());
        let clamped_y = anchor_y.clamp(work.top + 12, (work.bottom - h - 12).max(work.top + 12));
        let x = work.right - DOCK_W - 6;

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
            h,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinst,
            std::ptr::null(),
        );

        let state = Box::new(BubbleState {
            tray_hwnd,
            anchor_y: clamped_y,
            locked_count,
            widget_visible,
            entries: trimmed,
            hovered_slot: None,
            hovered_close: None,
            close_slot_down: None,
            dragging: false,
            drag_moved: false,
            drag_start_cursor: POINT { x: 0, y: 0 },
            drag_start_y: clamped_y,
            drag_slot: None,
            inside_close_target: false,
            close_target_hwnd: std::ptr::null_mut(),
            drag_ghost_hwnd: std::ptr::null_mut(),
            font_mono: create_title_font(-15),
            font_tip: create_ui_font(-13, true, false),
        });
        let ptr = Box::into_raw(state);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, ptr as isize);

        render_bubble_dock(hwnd, &*ptr);
        ShowWindow(hwnd, SW_SHOW);
        hwnd
    }
}

/// # Safety
/// `hwnd` must be null or a valid `NoteCraftBubbleDock` handle owned by this thread.
pub unsafe fn update_bubble_dock(
    hwnd: HWND,
    visible: bool,
    locked_count: usize,
    widget_visible: bool,
    entries: Vec<BubbleEntry>,
) {
    if hwnd.is_null() {
        return;
    }
    if !visible {
        ShowWindow(hwnd, SW_HIDE);
        return;
    }
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut BubbleState;
    if ptr.is_null() {
        return;
    }
    let st = &mut *ptr;
    st.locked_count = locked_count;
    st.widget_visible = widget_visible;
    st.entries = entries.into_iter().take(MAX_NOTE_BUBBLES).collect();

    let work = get_work_area();
    let h = dock_height(st.entries.len());
    let clamped_y = st
        .anchor_y
        .clamp(work.top + 12, (work.bottom - h - 12).max(work.top + 12));
    st.anchor_y = clamped_y;
    let x = work.right - DOCK_W - 6;

    SetWindowPos(
        hwnd,
        HWND_TOPMOST,
        x,
        clamped_y,
        DOCK_W,
        h,
        SWP_NOACTIVATE,
    );
    ShowWindow(hwnd, SW_SHOW);
    render_bubble_dock(hwnd, st);
}

unsafe fn render_bubble_dock(hwnd: HWND, st: &BubbleState) {
    let h = dock_height(st.entries.len());
    let w = DOCK_W;

    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h, // top-down DIB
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
    let dib = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits_ptr, std::ptr::null_mut(), 0);
    if dib.is_null() || bits_ptr.is_null() {
        DeleteDC(mem_dc);
        return;
    }

    let old_bmp = SelectObject(mem_dc, dib as _);
    let total_pixels = (w * h) as usize;
    let pixels = std::slice::from_raw_parts_mut(bits_ptr as *mut u8, total_pixels * 4);

    // Pre-fill opaque dark slate #242926 so GDI ClearType renders cleanly against interior surfaces.
    for px in pixels.as_chunks_mut::<4>().0 {
        px[0] = 0x26; // B
        px[1] = 0x29; // G
        px[2] = 0x24; // R
        px[3] = 0xFF;
    }

    SetBkMode(mem_dc, TRANSPARENT as i32);

    let circle_x = w - BUBBLE_DIAM - 6;
    let note_count = st.entries.len();

    // Draw note bubble monograms + optional hover tooltip label
    for (idx, entry) in st.entries.iter().enumerate() {
        let cy_top = 6 + (idx as i32) * BUBBLE_PITCH;
        let old_f = SelectObject(mem_dc, st.font_mono as _);
        SetTextColor(
            mem_dc,
            if entry.is_expanded {
                crate::win::COLOR_ACCENT_CONTRAST
            } else {
                crate::win::COLOR_TEXT
            },
        );
        // When expanded, fill text box background with sage green before GDI text draw
        if entry.is_expanded {
            fill_rect_rgb(
                pixels,
                (w, h),
                RECT {
                    left: circle_x,
                    top: cy_top,
                    right: circle_x + BUBBLE_DIAM,
                    bottom: cy_top + BUBBLE_DIAM,
                },
                [0x84, 0xAC, 0x97],
            );
        }
        let mut mono_rc = RECT {
            left: circle_x,
            top: cy_top,
            right: circle_x + BUBBLE_DIAM,
            bottom: cy_top + BUBBLE_DIAM,
        };
        let mono_w = utf16(&bubble_monogram(&entry.title));
        DrawTextW(
            mem_dc,
            mono_w.as_ptr(),
            -1,
            &mut mono_rc,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        SelectObject(mem_dc, old_f);

        if st.hovered_slot == Some(idx) {
            let pill_left = 8;
            let pill_right = circle_x - 10;
            let pill_top = cy_top + 7;
            let pill_bottom = cy_top + BUBBLE_DIAM - 7;
            let close_hot = st.hovered_close == Some(idx);
            fill_rect_rgb(
                pixels,
                (w, h),
                RECT {
                    left: pill_left,
                    top: pill_top,
                    right: pill_right,
                    bottom: pill_bottom,
                },
                [0x2D, 0x33, 0x30],
            );
            fill_rect_rgb(
                pixels,
                (w, h),
                RECT {
                    left: pill_left + 4,
                    top: pill_top + 6,
                    right: pill_left + 26,
                    bottom: pill_bottom - 6,
                },
                if close_hot {
                    [0xDC, 0x8A, 0x82]
                } else {
                    [0x35, 0x23, 0x22]
                },
            );
            let old_tf = SelectObject(mem_dc, st.font_tip as _);
            SetTextColor(
                mem_dc,
                if close_hot {
                    crate::win::COLOR_ACCENT_CONTRAST
                } else {
                    crate::win::COLOR_DANGER
                },
            );
            let mut close_rc = RECT {
                left: pill_left + 4,
                top: pill_top + 5,
                right: pill_left + 26,
                bottom: pill_bottom - 5,
            };
            let close_w = utf16("×");
            DrawTextW(
                mem_dc,
                close_w.as_ptr(),
                -1,
                &mut close_rc,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );

            SetTextColor(mem_dc, crate::win::COLOR_TEXT);
            let tip_label = if entry.workspace_title.is_empty() {
                entry.title.clone()
            } else {
                format!("{} · {}", entry.title, entry.workspace_title)
            };
            let mut tip_rc = RECT {
                left: pill_left + 32,
                top: pill_top,
                right: pill_right - 10,
                bottom: pill_bottom,
            };
            let tip_w = utf16(&tip_label);
            DrawTextW(
                mem_dc,
                tip_w.as_ptr(),
                -1,
                &mut tip_rc,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
            SelectObject(mem_dc, old_tf);
        }
    }

    // Draw master NoteCraft Hub bubble at bottom of stack
    let hub_idx = note_count;
    let hub_top = 6 + (hub_idx as i32) * BUBBLE_PITCH;
    fill_rect_rgb(
        pixels,
        (w, h),
        RECT {
            left: circle_x,
            top: hub_top,
            right: circle_x + BUBBLE_DIAM,
            bottom: hub_top + BUBBLE_DIAM,
        },
        if st.widget_visible {
            [0x84, 0xAC, 0x97]
        } else {
            [0x24, 0x29, 0x26]
        },
    );
    let old_hf = SelectObject(mem_dc, st.font_mono as _);
    SetTextColor(
        mem_dc,
        if st.widget_visible {
            crate::win::COLOR_ACCENT_CONTRAST
        } else {
            crate::win::COLOR_ACCENT
        },
    );
    let mut hub_rc = RECT {
        left: circle_x,
        top: hub_top,
        right: circle_x + BUBBLE_DIAM,
        bottom: hub_top + BUBBLE_DIAM,
    };
    let hub_txt = utf16("N");
    DrawTextW(
        mem_dc,
        hub_txt.as_ptr(),
        -1,
        &mut hub_rc,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );
    SelectObject(mem_dc, old_hf);

    if st.hovered_slot == Some(hub_idx) {
        let pill_left = 8;
        let pill_right = circle_x - 10;
        let pill_top = hub_top + 7;
        let pill_bottom = hub_top + BUBBLE_DIAM - 7;
        let close_hot = st.hovered_close == Some(hub_idx);
        fill_rect_rgb(
            pixels,
            (w, h),
            RECT {
                left: pill_left,
                top: pill_top,
                right: pill_right,
                bottom: pill_bottom,
            },
            [0x2D, 0x33, 0x30],
        );
        fill_rect_rgb(
            pixels,
            (w, h),
            RECT {
                left: pill_left + 4,
                top: pill_top + 6,
                right: pill_left + 26,
                bottom: pill_bottom - 6,
            },
            if close_hot {
                [0xDC, 0x8A, 0x82]
            } else {
                [0x35, 0x23, 0x22]
            },
        );
        let old_tf = SelectObject(mem_dc, st.font_tip as _);
        SetTextColor(
            mem_dc,
            if close_hot {
                crate::win::COLOR_ACCENT_CONTRAST
            } else {
                crate::win::COLOR_DANGER
            },
        );
        let mut close_rc = RECT {
            left: pill_left + 4,
            top: pill_top + 5,
            right: pill_left + 26,
            bottom: pill_bottom - 5,
        };
        let close_w = utf16("×");
        DrawTextW(
            mem_dc,
            close_w.as_ptr(),
            -1,
            &mut close_rc,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );

        SetTextColor(mem_dc, crate::win::COLOR_TEXT);
        let label = if st.widget_visible {
            "NoteCraft · Hide Widget"
        } else {
            "NoteCraft · Open Widget"
        };
        let mut tip_rc = RECT {
            left: pill_left + 32,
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

    // Apply smooth SDF alpha mask, rings, status dots, and soft shadows per pixel
    let center_x = (circle_x as f32) + (BUBBLE_DIAM as f32) * 0.5;
    let radius = (BUBBLE_DIAM as f32) * 0.5 - 2.0;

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

            // Check each circle slot (note bubbles + hub bubble)
            let slot_idx = ((y - 6).max(0) / BUBBLE_PITCH) as usize;
            if slot_idx <= note_count {
                let cy_top = 6 + (slot_idx as i32) * BUBBLE_PITCH;
                let center_y = (cy_top as f32) + (BUBBLE_DIAM as f32) * 0.5;
                let dx = (x as f32) - center_x;
                let dy = (y as f32) - center_y;
                let dist = (dx * dx + dy * dy).sqrt();
                let is_hovered = st.hovered_slot == Some(slot_idx);
                let is_hub = slot_idx == note_count;

                if dist <= radius + 3.5 {
                    if dist <= radius - 1.5 {
                        out_a = 248.0;
                    } else if dist <= radius + 0.5 {
                        // Crisp 2px border ring: sage #84AC97 when hovered/active, #49534E muted otherwise
                        let (br, bg, bb) = if is_hub && st.locked_count > 0 {
                            (0xDC_u8, 0x8A_u8, 0x82_u8)
                        } else if is_hovered || is_hub || st.entries.get(slot_idx).is_some_and(|e| e.is_expanded) {
                            (0x84, 0xAC, 0x97)
                        } else {
                            (0x49, 0x53, 0x4E)
                        };
                        let blend = 1.0 - (dist - (radius - 1.5)).max(0.0) / 2.0;
                        out_r = br as f32;
                        out_g = bg as f32;
                        out_b = bb as f32;
                        out_a = (250.0 * blend.clamp(0.0, 1.0)).max(85.0);
                    } else {
                        // Soft outer drop shadow
                        let sh = 1.0 - (dist - (radius + 0.5)) / 3.0;
                        out_r = 10.0;
                        out_g = 12.0;
                        out_b = 11.0;
                        out_a = (80.0 * sh.clamp(0.0, 1.0)).max(0.0);
                    }
                }

                // Small status indicator badge on top-right of circle
                let dot_dx = (x as f32) - (center_x + radius * 0.68);
                let dot_dy = (y as f32) - (center_y - radius * 0.68);
                let dot_d = (dot_dx * dot_dx + dot_dy * dot_dy).sqrt();
                let show_dot = if is_hub {
                    st.locked_count > 0 || !st.entries.is_empty()
                } else {
                    st.entries.get(slot_idx).is_some_and(|e| e.dirty || e.is_expanded)
                };
                if show_dot && dot_d <= 5.5 {
                    let (dr, dg, db) = if is_hub && st.locked_count > 0 {
                        (0xDC_u8, 0x8A_u8, 0x82_u8)
                    } else if !is_hub && st.entries.get(slot_idx).is_some_and(|e| e.dirty) {
                        (0xD4_u8, 0xA3_u8, 0x59_u8)
                    } else {
                        (0x84_u8, 0xAC_u8, 0x97_u8)
                    };
                    if dot_d <= 4.0 {
                        out_r = dr as f32;
                        out_g = dg as f32;
                        out_b = db as f32;
                        out_a = 255.0;
                    } else {
                        out_r = 0x1D as f32;
                        out_g = 0x21 as f32;
                        out_b = 0x1F as f32;
                        out_a = 255.0;
                    }
                }

                // Hover tooltip pill mask on left of hovered circle
                if is_hovered && x >= 8 && x <= circle_x - 10 {
                    let pill_top = cy_top + 7;
                    let pill_bottom = cy_top + BUBBLE_DIAM - 7;
                    if y >= pill_top && y <= pill_bottom {
                        let on_border = x == 8 || x == circle_x - 10 || y == pill_top || y == pill_bottom;
                        if on_border {
                            out_r = 0x49 as f32;
                            out_g = 0x53 as f32;
                            out_b = 0x4E as f32;
                        }
                        out_a = 245.0;
                    }
                }
            }

            let a_u8 = out_a.clamp(0.0, 255.0) as u8;
            let scale = (a_u8 as f32) / 255.0;
            pixels[pidx] = ((out_b * scale).clamp(0.0, 255.0)) as u8;
            pixels[pidx + 1] = ((out_g * scale).clamp(0.0, 255.0)) as u8;
            pixels[pidx + 2] = ((out_r * scale).clamp(0.0, 255.0)) as u8;
            pixels[pidx + 3] = a_u8;
        }
    }

    let work = get_work_area();
    let dst_pt = POINT {
        x: work.right - DOCK_W - 6,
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

fn hit_test_circle(st: &BubbleState, local_x: i32, local_y: i32) -> Option<usize> {
    let circle_x = DOCK_W - BUBBLE_DIAM - 6;
    if local_x < circle_x - 4 || local_x > circle_x + BUBBLE_DIAM + 4 {
        return None;
    }
    let idx = ((local_y - 6) / BUBBLE_PITCH).max(0) as usize;
    if idx <= st.entries.len() {
        Some(idx)
    } else {
        None
    }
}

fn hit_test_close_badge(st: &BubbleState, local_x: i32, local_y: i32) -> Option<usize> {
    let hovered = st.hovered_slot?;
    let cy_top = 6 + (hovered as i32) * BUBBLE_PITCH;
    let pill_top = cy_top + 7;
    let pill_bottom = cy_top + BUBBLE_DIAM - 7;
    if (10..=36).contains(&local_x) && (pill_top..=pill_bottom).contains(&local_y) {
        Some(hovered)
    } else {
        None
    }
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
    let dib = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits_ptr, std::ptr::null_mut(), 0);
    if dib.is_null() || bits_ptr.is_null() {
        DeleteDC(mem_dc);
        return;
    }
    let old_bmp = SelectObject(mem_dc, dib as _);
    let pixels = std::slice::from_raw_parts_mut(bits_ptr as *mut u8, (w * h * 4) as usize);

    let circle_rgb = if highlighted { [0xDC, 0x8A, 0x82] } else { [0x35, 0x23, 0x22] };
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
    DrawTextW(mem_dc, x_w.as_ptr(), -1, &mut x_rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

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
    let lbl_w = utf16(if highlighted { "Release to Close" } else { "Drop to Close" });
    DrawTextW(mem_dc, lbl_w.as_ptr(), -1, &mut lbl_rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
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
    UpdateLayeredWindow(hwnd, std::ptr::null_mut(), &dst_pt, &wnd_size, mem_dc, &src_pt, 0, &blend, ULW_ALPHA);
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
    let dib = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits_ptr, std::ptr::null_mut(), 0);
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
    let label = match st.drag_slot {
        Some(idx) if idx < st.entries.len() => bubble_monogram(&st.entries[idx].title),
        _ => "N".to_string(),
    };
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: w,
        bottom: h,
    };
    let lw = utf16(&label);
    DrawTextW(mem_dc, lw.as_ptr(), -1, &mut rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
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
    UpdateLayeredWindow(hwnd, std::ptr::null_mut(), &dst_pt, &wnd_size, mem_dc, &src_pt, 0, &blend, ULW_ALPHA);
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

unsafe fn post_close_for_slot(st: &BubbleState, idx: usize) {
    if idx < st.entries.len() {
        let id = st.entries[idx].item_id.clone();
        PostMessageW(
            st.tray_hwnd,
            WM_APP_BUBBLE_CLOSE_NOTE,
            0,
            Box::into_raw(Box::new(id)) as isize,
        );
    } else if idx == st.entries.len() {
        PostMessageW(st.tray_hwnd, WM_APP_BUBBLE_HIDE_DOCK, 0, 0);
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
                    if dx.abs() > 6 || dy.abs() > 6 {
                        st.drag_moved = true;
                        let work = get_work_area();
                        if dx.abs() <= 28 {
                            let h = dock_height(st.entries.len());
                            st.anchor_y = (st.drag_start_y + dy)
                                .clamp(work.top + 12, (work.bottom - h - 12).max(work.top + 12));
                            let x = work.right - DOCK_W - 6;
                            SetWindowPos(hwnd, HWND_TOPMOST, x, st.anchor_y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
                        }
                        let (tcx, tcy) = close_target_center(&work);
                        let dist = (((cur.x - tcx).pow(2) + (cur.y - tcy).pow(2)) as f32).sqrt();
                        st.inside_close_target = dist <= 54.0;
                        update_close_target_window(st, st.inside_close_target);
                        if dx.abs() > 14 {
                            update_drag_ghost_window(st, cur, st.inside_close_target);
                        } else if !st.drag_ghost_hwnd.is_null() {
                            ShowWindow(st.drag_ghost_hwnd, SW_HIDE);
                        }
                    }
                    return 0;
                }

                let next_close = hit_test_close_badge(st, lx, ly);
                let next_slot = if next_close.is_some() {
                    st.hovered_slot
                } else {
                    hit_test_circle(st, lx, ly)
                };
                if next_slot != st.hovered_slot || next_close != st.hovered_close {
                    st.hovered_slot = next_slot;
                    st.hovered_close = next_close;
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    TrackMouseEvent(&mut tme);
                    render_bubble_dock(hwnd, st);
                }
            }
            return 0;
        }
        windows_sys::Win32::UI::Controls::WM_MOUSELEAVE => {
            if !ptr.is_null() {
                let st = &mut *ptr;
                if st.hovered_slot.is_some() || st.hovered_close.is_some() {
                    st.hovered_slot = None;
                    st.hovered_close = None;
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
                if let Some(cidx) = hit_test_close_badge(st, lx, ly) {
                    st.close_slot_down = Some(cidx);
                    st.dragging = false;
                    return 0;
                }
                st.close_slot_down = None;
                st.drag_slot = hit_test_circle(st, lx, ly);
                st.dragging = st.drag_slot.is_some();
                st.drag_moved = false;
                st.inside_close_target = false;
                GetCursorPos(&mut st.drag_start_cursor);
                st.drag_start_y = st.anchor_y;
                if st.dragging {
                    SetCapture(hwnd);
                }
            }
            return 0;
        }
        WM_LBUTTONUP => {
            if !ptr.is_null() {
                let st = &mut *ptr;
                let lx = (lparam & 0xFFFF) as i16 as i32;
                let ly = ((lparam >> 16) & 0xFFFF) as i16 as i32;
                if let Some(cidx) = st.close_slot_down.take() {
                    if hit_test_close_badge(st, lx, ly) == Some(cidx) {
                        post_close_for_slot(st, cidx);
                    }
                    return 0;
                }
                if st.dragging {
                    ReleaseCapture();
                }
                let was_dragging = st.dragging;
                let did_move = st.drag_moved;
                let was_inside_close = st.inside_close_target;
                let slot = st.drag_slot.take();
                st.dragging = false;
                st.drag_moved = false;
                hide_drag_overlays(st);

                if was_dragging && did_move {
                    if was_inside_close {
                        if let Some(idx) = slot {
                            post_close_for_slot(st, idx);
                        }
                    } else {
                        PostMessageW(st.tray_hwnd, WM_APP_BUBBLE_MOVED, 0, st.anchor_y as isize);
                    }
                    return 0;
                }
                if let Some(idx) = slot {
                    if idx == st.entries.len() {
                        PostMessageW(st.tray_hwnd, WM_APP_BUBBLE_CLICK_HUB, 0, 0);
                    } else if let Some(entry) = st.entries.get(idx) {
                        PostMessageW(
                            st.tray_hwnd,
                            WM_APP_BUBBLE_CLICK_NOTE,
                            0,
                            Box::into_raw(Box::new(entry.item_id.clone())) as isize,
                        );
                    }
                }
            }
            return 0;
        }
        WM_CAPTURECHANGED => {
            if !ptr.is_null() {
                let st = &mut *ptr;
                st.dragging = false;
                st.drag_moved = false;
                hide_drag_overlays(st);
            }
            return 0;
        }
        WM_RBUTTONUP => {
            if !ptr.is_null() {
                let st = &*ptr;
                let lx = (lparam & 0xFFFF) as i16 as i32;
                let ly = ((lparam >> 16) & 0xFFFF) as i16 as i32;
                if let Some(idx) = hit_test_circle(st, lx, ly) {
                    if idx < st.entries.len() {
                        let id = st.entries[idx].item_id.clone();
                        PostMessageW(
                            st.tray_hwnd,
                            WM_APP_BUBBLE_CLOSE_NOTE,
                            0,
                            Box::into_raw(Box::new(id)) as isize,
                        );
                    } else {
                        PostMessageW(st.tray_hwnd, WM_APP_BUBBLE_CONTEXT, 0, 0);
                    }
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
