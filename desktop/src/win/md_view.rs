use crate::core::markdown::{MdBlock, MdSpan, MdSpanStyle};
use crate::win::theme::draw_round_rect;
use crate::win::{
    create_styled_font, create_ui_font, utf16, COLOR_ACCENT, COLOR_ACCENT_CONTRAST, COLOR_BORDER,
    COLOR_DANGER, COLOR_MUTED, COLOR_SURFACE, COLOR_SURFACE_2, COLOR_TEXT,
};
use windows_sys::Win32::Foundation::{RECT, SIZE};
use windows_sys::Win32::Graphics::Gdi::{
    CreatePen, CreateSolidBrush, DeleteObject, DrawTextW, FillRect, GetTextExtentPoint32W,
    IntersectClipRect, LineTo, MoveToEx, RestoreDC, SaveDC, SelectObject, SetBkMode,
    SetTextColor, DT_CENTER, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, HDC, HFONT,
    PS_SOLID, TRANSPARENT,
};

#[derive(Clone, Copy)]
pub struct TaskHitRect {
    pub rect: RECT,
    pub task_ordinal: usize,
}

pub struct MdFontSet {
    pub h1: HFONT,
    pub h2: HFONT,
    pub h3: HFONT,
    pub body: HFONT,
    pub bold: HFONT,
    pub italic: HFONT,
    pub bold_italic: HFONT,
    pub strike: HFONT,
    pub mono: HFONT,
    pub small_mono: HFONT,
}

impl MdFontSet {
    pub fn new() -> Self {
        Self {
            h1: create_ui_font(-20, true, false),
            h2: create_ui_font(-17, true, false),
            h3: create_ui_font(-15, true, false),
            body: create_ui_font(-14, false, false),
            bold: create_ui_font(-14, true, false),
            italic: create_styled_font(-14, false, true, false, false),
            bold_italic: create_styled_font(-14, true, true, false, false),
            strike: create_styled_font(-14, false, false, true, false),
            mono: create_ui_font(-13, false, true),
            small_mono: create_ui_font(-11, true, true),
        }
    }
}

impl Default for MdFontSet {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for MdFontSet {
    fn drop(&mut self) {
        unsafe {
            for f in [
                self.h1,
                self.h2,
                self.h3,
                self.body,
                self.bold,
                self.italic,
                self.bold_italic,
                self.strike,
                self.mono,
                self.small_mono,
            ] {
                if !f.is_null() {
                    DeleteObject(f as _);
                }
            }
        }
    }
}

/// Paints sandboxed `MdBlock` slices directly via Win32 GDI without HTML/JS/RTF evaluation.
/// Returns `(total_content_height, interactive_task_hit_rects)`.
///
/// # Safety
/// `hdc` must be a valid GDI device context matching `viewport`.
pub unsafe fn paint_markdown_canvas(
    hdc: HDC,
    viewport: &RECT,
    scroll_y: i32,
    blocks: &[MdBlock],
    fonts: &MdFontSet,
) -> (i32, Vec<TaskHitRect>) {
    let saved = SaveDC(hdc);
    IntersectClipRect(hdc, viewport.left, viewport.top, viewport.right, viewport.bottom);
    SetBkMode(hdc, TRANSPARENT as i32);

    let pad_x = 12;
    let content_left = viewport.left + pad_x;
    let content_right = (viewport.right - pad_x - 6).max(content_left + 40);
    let max_w = content_right - content_left;

    let mut y = viewport.top + 10 - scroll_y;
    let start_y = y;
    let mut task_hits = Vec::new();
    let mut task_ordinal = 0usize;

    if blocks.is_empty() {
        SelectObject(hdc, fonts.body as _);
        SetTextColor(hdc, COLOR_MUTED);
        let mut r = RECT {
            left: content_left,
            top: y,
            right: content_right,
            bottom: y + 24,
        };
        let empty = utf16("Empty note — click Edit to start writing Markdown.");
        DrawTextW(hdc, empty.as_ptr(), -1, &mut r, DT_LEFT | DT_VCENTER | DT_NOPREFIX);
        RestoreDC(hdc, saved);
        return (36, task_hits);
    }

    for block in blocks {
        match block {
            MdBlock::Heading { level, spans } => {
                let (font, line_h, color, gap_after) = match level {
                    1 => (fonts.h1, 26, COLOR_TEXT, 8),
                    2 => (fonts.h2, 23, COLOR_ACCENT, 6),
                    _ => (fonts.h3, 21, COLOR_TEXT, 5),
                };
                y += 4;
                let drawn_h = draw_wrapped_spans(
                    hdc,
                    spans,
                    content_left,
                    y,
                    max_w,
                    line_h,
                    Some((font, color)),
                    fonts,
                );
                y += drawn_h;
                if *level == 1 {
                    draw_hline(hdc, content_left, y + 2, content_right, COLOR_BORDER);
                    y += 6;
                }
                y += gap_after;
            }
            MdBlock::Paragraph { spans } => {
                if spans.is_empty() {
                    y += 10;
                } else {
                    let h = draw_wrapped_spans(hdc, spans, content_left, y, max_w, 20, None, fonts);
                    y += h + 6;
                }
            }
            MdBlock::BulletItem { spans } => {
                draw_round_rect(
                    hdc,
                    &RECT {
                        left: content_left + 4,
                        top: y + 7,
                        right: content_left + 9,
                        bottom: y + 12,
                    },
                    COLOR_ACCENT,
                    COLOR_ACCENT,
                    4,
                );
                let h = draw_wrapped_spans(
                    hdc,
                    spans,
                    content_left + 18,
                    y,
                    (max_w - 18).max(40),
                    20,
                    None,
                    fonts,
                );
                y += h + 4;
            }
            MdBlock::OrderedItem { index, spans } => {
                SelectObject(hdc, fonts.bold as _);
                SetTextColor(hdc, COLOR_ACCENT);
                let mut num_rc = RECT {
                    left: content_left,
                    top: y,
                    right: content_left + 24,
                    bottom: y + 20,
                };
                let nw = utf16(&format!("{index}."));
                DrawTextW(hdc, nw.as_ptr(), -1, &mut num_rc, DT_LEFT | DT_VCENTER | DT_NOPREFIX);
                let h = draw_wrapped_spans(
                    hdc,
                    spans,
                    content_left + 24,
                    y,
                    (max_w - 24).max(40),
                    20,
                    None,
                    fonts,
                );
                y += h + 4;
            }
            MdBlock::TaskItem { checked, spans } => {
                let cb_rc = RECT {
                    left: content_left + 2,
                    top: y + 3,
                    right: content_left + 16,
                    bottom: y + 17,
                };
                if *checked {
                    draw_round_rect(hdc, &cb_rc, COLOR_ACCENT, COLOR_ACCENT, 4);
                    let pen = CreatePen(PS_SOLID, 2, COLOR_ACCENT_CONTRAST);
                    let old_p = SelectObject(hdc, pen as _);
                    MoveToEx(hdc, cb_rc.left + 3, cb_rc.top + 7, std::ptr::null_mut());
                    LineTo(hdc, cb_rc.left + 6, cb_rc.top + 10);
                    LineTo(hdc, cb_rc.left + 11, cb_rc.top + 4);
                    SelectObject(hdc, old_p);
                    DeleteObject(pen as _);
                } else {
                    draw_round_rect(hdc, &cb_rc, COLOR_SURFACE_2, COLOR_BORDER, 4);
                }
                if cb_rc.bottom >= viewport.top && cb_rc.top <= viewport.bottom {
                    task_hits.push(TaskHitRect {
                        rect: RECT {
                            left: cb_rc.left - 3,
                            top: cb_rc.top - 3,
                            right: cb_rc.right + 16,
                            bottom: cb_rc.bottom + 3,
                        },
                        task_ordinal,
                    });
                }
                task_ordinal += 1;

                let base_override = if *checked {
                    Some((fonts.body, COLOR_MUTED))
                } else {
                    None
                };
                let h = draw_wrapped_spans(
                    hdc,
                    spans,
                    content_left + 24,
                    y,
                    (max_w - 24).max(40),
                    20,
                    base_override,
                    fonts,
                );
                y += h + 5;
            }
            MdBlock::Quote { spans } => {
                let body_h = measure_wrapped_spans_height(hdc, spans, (max_w - 16).max(40), 20, fonts);
                let box_rc = RECT {
                    left: content_left,
                    top: y,
                    right: content_right,
                    bottom: y + body_h + 8,
                };
                draw_round_rect(hdc, &box_rc, COLOR_SURFACE, COLOR_SURFACE, 6);
                let bar_rc = RECT {
                    left: content_left,
                    top: y,
                    right: content_left + 3,
                    bottom: box_rc.bottom,
                };
                let bar_b = CreateSolidBrush(COLOR_ACCENT);
                FillRect(hdc, &bar_rc, bar_b);
                DeleteObject(bar_b as _);

                draw_wrapped_spans(
                    hdc,
                    spans,
                    content_left + 12,
                    y + 4,
                    (max_w - 16).max(40),
                    20,
                    Some((fonts.italic, COLOR_MUTED)),
                    fonts,
                );
                y += body_h + 14;
            }
            MdBlock::Callout { title, lines } => {
                let inner_w = (max_w - 20).max(40);
                let mut lines_h = 0;
                for l in lines {
                    lines_h += measure_wrapped_spans_height(hdc, l, inner_w, 19, fonts).max(19);
                }
                let total_h = 26 + lines_h + 10;
                let box_rc = RECT {
                    left: content_left,
                    top: y,
                    right: content_right,
                    bottom: y + total_h,
                };
                draw_round_rect(hdc, &box_rc, COLOR_SURFACE, COLOR_BORDER, 8);
                let bar_b = CreateSolidBrush(COLOR_ACCENT);
                FillRect(
                    hdc,
                    &RECT {
                        left: content_left + 1,
                        top: y + 4,
                        right: content_left + 4,
                        bottom: box_rc.bottom - 4,
                    },
                    bar_b,
                );
                DeleteObject(bar_b as _);

                SelectObject(hdc, fonts.bold as _);
                SetTextColor(hdc, COLOR_ACCENT);
                let mut trc = RECT {
                    left: content_left + 12,
                    top: y + 5,
                    right: content_right - 10,
                    bottom: y + 25,
                };
                let tw = utf16(title);
                DrawTextW(hdc, tw.as_ptr(), -1, &mut trc, DT_LEFT | DT_VCENTER | DT_NOPREFIX);

                let mut cy = y + 27;
                for l in lines {
                    let lh = draw_wrapped_spans(hdc, l, content_left + 12, cy, inner_w, 19, None, fonts);
                    cy += lh;
                }
                y += total_h + 8;
            }
            MdBlock::CodeBlock { lang, code } => {
                let raw_lines: Vec<&str> = if code.is_empty() {
                    vec![""]
                } else {
                    code.split('\n').collect()
                };
                let wrapped = wrap_mono_lines(hdc, &raw_lines, (max_w - 20).max(40), fonts.mono);
                let box_h = 22 + (wrapped.len() as i32) * 17 + 10;
                let box_rc = RECT {
                    left: content_left,
                    top: y,
                    right: content_right,
                    bottom: y + box_h,
                };
                draw_round_rect(hdc, &box_rc, crate::win::rgb(0x14, 0x17, 0x15), COLOR_BORDER, 7);

                SelectObject(hdc, fonts.small_mono as _);
                SetTextColor(hdc, COLOR_MUTED);
                let mut hdr_rc = RECT {
                    left: content_left + 10,
                    top: y + 3,
                    right: content_right - 10,
                    bottom: y + 20,
                };
                let hw = utf16(&format!("{lang} · read-only"));
                DrawTextW(hdc, hw.as_ptr(), -1, &mut hdr_rc, DT_LEFT | DT_VCENTER | DT_NOPREFIX);
                draw_hline(hdc, content_left + 1, y + 21, content_right - 1, COLOR_BORDER);

                SelectObject(hdc, fonts.mono as _);
                SetTextColor(hdc, COLOR_TEXT);
                let mut cy = y + 25;
                for line in &wrapped {
                    let mut lrc = RECT {
                        left: content_left + 10,
                        top: cy,
                        right: content_right - 10,
                        bottom: cy + 17,
                    };
                    let lw = utf16(line);
                    DrawTextW(
                        hdc,
                        lw.as_ptr(),
                        -1,
                        &mut lrc,
                        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                    );
                    cy += 17;
                }
                y += box_h + 8;
            }
            MdBlock::TableRow { cells, is_header } => {
                let col_count = cells.len().max(1) as i32;
                let col_w = (max_w / col_count).max(36);
                let row_h = 24;
                let row_rc = RECT {
                    left: content_left,
                    top: y,
                    right: content_right,
                    bottom: y + row_h,
                };
                let fill = if *is_header { COLOR_SURFACE_2 } else { COLOR_SURFACE };
                draw_round_rect(hdc, &row_rc, fill, COLOR_BORDER, 2);
                SelectObject(hdc, if *is_header { fonts.bold } else { fonts.body } as _);
                SetTextColor(hdc, if *is_header { COLOR_ACCENT } else { COLOR_TEXT });
                for (c_idx, cell) in cells.iter().enumerate() {
                    let x0 = content_left + (c_idx as i32) * col_w;
                    let mut crc = RECT {
                        left: x0 + 6,
                        top: y,
                        right: (x0 + col_w - 4).min(content_right - 4),
                        bottom: y + row_h,
                    };
                    let cw = utf16(cell);
                    DrawTextW(
                        hdc,
                        cw.as_ptr(),
                        -1,
                        &mut crc,
                        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                    );
                }
                y += row_h + 2;
            }
            MdBlock::Divider => {
                draw_hline(hdc, content_left, y + 6, content_right, COLOR_BORDER);
                y += 14;
            }
        }
    }

    let content_h = (y - start_y + 12).max(20);
    let view_h = viewport.bottom - viewport.top;
    if content_h > view_h && view_h > 20 {
        let thumb_h = ((view_h * view_h) / content_h).clamp(24, view_h - 12);
        let max_scroll = (content_h - view_h).max(1);
        let ratio = (scroll_y as f32 / max_scroll as f32).clamp(0.0, 1.0);
        let thumb_top = viewport.top + 4 + ((view_h - thumb_h - 8) as f32 * ratio) as i32;
        draw_round_rect(
            hdc,
            &RECT {
                left: viewport.right - 7,
                top: thumb_top,
                right: viewport.right - 3,
                bottom: thumb_top + thumb_h,
            },
            COLOR_BORDER,
            COLOR_BORDER,
            3,
        );
    }

    RestoreDC(hdc, saved);
    (content_h, task_hits)
}

unsafe fn draw_hline(hdc: HDC, x0: i32, y: i32, x1: i32, color: u32) {
    let pen = CreatePen(PS_SOLID, 1, color);
    let old = SelectObject(hdc, pen as _);
    MoveToEx(hdc, x0, y, std::ptr::null_mut());
    LineTo(hdc, x1, y);
    SelectObject(hdc, old);
    DeleteObject(pen as _);
}

unsafe fn measure_token(hdc: HDC, font: HFONT, text: &str) -> i32 {
    if text.is_empty() {
        return 0;
    }
    let old = SelectObject(hdc, font as _);
    let wide: Vec<u16> = text.encode_utf16().collect();
    let mut sz = SIZE { cx: 0, cy: 0 };
    GetTextExtentPoint32W(hdc, wide.as_ptr(), wide.len() as i32, &mut sz);
    SelectObject(hdc, old);
    sz.cx
}

unsafe fn select_span_visual(
    span: &MdSpan,
    base_override: Option<(HFONT, u32)>,
    fonts: &MdFontSet,
) -> (HFONT, u32, bool, u32) {
    if let Some((f, c)) = base_override {
        if span.style == MdSpanStyle::InlineCode {
            return (fonts.mono, c, true, COLOR_SURFACE_2);
        }
        return (f, c, false, 0);
    }
    match span.style {
        MdSpanStyle::Normal => (fonts.body, COLOR_TEXT, false, 0),
        MdSpanStyle::Bold => (fonts.bold, COLOR_TEXT, false, 0),
        MdSpanStyle::Italic => (fonts.italic, COLOR_TEXT, false, 0),
        MdSpanStyle::BoldItalic => (fonts.bold_italic, COLOR_TEXT, false, 0),
        MdSpanStyle::Strike => (fonts.strike, COLOR_MUTED, false, 0),
        MdSpanStyle::InlineCode => (fonts.mono, COLOR_ACCENT, true, COLOR_SURFACE_2),
        MdSpanStyle::SafeLink => (fonts.bold, COLOR_ACCENT, false, 0),
        MdSpanStyle::BlockedLink => (fonts.bold, COLOR_DANGER, true, crate::win::COLOR_DANGER_BG),
        MdSpanStyle::Tag => (fonts.small_mono, COLOR_ACCENT, true, COLOR_SURFACE_2),
    }
}

#[derive(Clone)]
struct TokenPiece {
    text: String,
    font: HFONT,
    color: u32,
    pill: bool,
    pill_bg: u32,
    width: i32,
}

unsafe fn tokenize_spans(
    hdc: HDC,
    spans: &[MdSpan],
    base_override: Option<(HFONT, u32)>,
    fonts: &MdFontSet,
) -> Vec<TokenPiece> {
    let mut out = Vec::new();
    for sp in spans {
        let (font, color, pill, pill_bg) = select_span_visual(sp, base_override, fonts);
        if sp.text == "\n" {
            out.push(TokenPiece {
                text: "\n".to_string(),
                font,
                color,
                pill: false,
                pill_bg: 0,
                width: 0,
            });
            continue;
        }
        let mut word = String::new();
        for ch in sp.text.chars() {
            if ch == '\n' {
                if !word.is_empty() {
                    let w = measure_token(hdc, font, &word);
                    out.push(TokenPiece {
                        text: std::mem::take(&mut word),
                        font,
                        color,
                        pill,
                        pill_bg,
                        width: w + if pill { 8 } else { 0 },
                    });
                }
                out.push(TokenPiece {
                    text: "\n".to_string(),
                    font,
                    color,
                    pill: false,
                    pill_bg: 0,
                    width: 0,
                });
            } else if ch == ' ' {
                word.push(' ');
                let w = measure_token(hdc, font, &word);
                out.push(TokenPiece {
                    text: std::mem::take(&mut word),
                    font,
                    color,
                    pill,
                    pill_bg,
                    width: w + if pill { 6 } else { 0 },
                });
            } else {
                word.push(ch);
            }
        }
        if !word.is_empty() {
            let w = measure_token(hdc, font, &word);
            out.push(TokenPiece {
                text: word,
                font,
                color,
                pill,
                pill_bg,
                width: w + if pill { 8 } else { 0 },
            });
        }
    }
    out
}

unsafe fn measure_wrapped_spans_height(
    hdc: HDC,
    spans: &[MdSpan],
    max_w: i32,
    line_h: i32,
    fonts: &MdFontSet,
) -> i32 {
    let tokens = tokenize_spans(hdc, spans, None, fonts);
    if tokens.is_empty() {
        return line_h;
    }
    let mut lines = 1;
    let mut cx = 0;
    for tok in tokens {
        if tok.text == "\n" {
            lines += 1;
            cx = 0;
            continue;
        }
        if cx > 0 && cx + tok.width > max_w {
            lines += 1;
            cx = 0;
        }
        cx += tok.width;
    }
    lines * line_h
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_wrapped_spans(
    hdc: HDC,
    spans: &[MdSpan],
    x_start: i32,
    y_start: i32,
    max_w: i32,
    line_h: i32,
    base_override: Option<(HFONT, u32)>,
    fonts: &MdFontSet,
) -> i32 {
    let tokens = tokenize_spans(hdc, spans, base_override, fonts);
    if tokens.is_empty() {
        return line_h;
    }
    let mut cx = x_start;
    let mut cy = y_start;
    let x_limit = x_start + max_w;

    for tok in tokens {
        if tok.text == "\n" {
            cx = x_start;
            cy += line_h;
            continue;
        }
        if cx > x_start && cx + tok.width > x_limit {
            cx = x_start;
            cy += line_h;
        }
        if tok.pill {
            let trimmed = tok.text.trim_end();
            let inner_w = measure_token(hdc, tok.font, trimmed);
            let pill_rc = RECT {
                left: cx,
                top: cy + 1,
                right: (cx + inner_w + 8).min(x_limit),
                bottom: cy + line_h - 1,
            };
            draw_round_rect(hdc, &pill_rc, tok.pill_bg, COLOR_BORDER, 4);
            SelectObject(hdc, tok.font as _);
            SetTextColor(hdc, tok.color);
            let mut trc = pill_rc;
            let tw = utf16(trimmed);
            DrawTextW(
                hdc,
                tw.as_ptr(),
                -1,
                &mut trc,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
            cx += tok.width;
        } else {
            SelectObject(hdc, tok.font as _);
            SetTextColor(hdc, tok.color);
            let mut rc = RECT {
                left: cx,
                top: cy,
                right: (cx + tok.width + 2).min(x_limit),
                bottom: cy + line_h,
            };
            let wtxt = utf16(&tok.text);
            DrawTextW(
                hdc,
                wtxt.as_ptr(),
                -1,
                &mut rc,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
            cx += tok.width;
        }
    }

    (cy - y_start) + line_h
}

unsafe fn wrap_mono_lines(hdc: HDC, raw_lines: &[&str], max_w: i32, font: HFONT) -> Vec<String> {
    let char_w = measure_token(hdc, font, "M").max(7);
    let max_chars = (max_w / char_w).max(16) as usize;
    let mut out = Vec::new();
    for line in raw_lines {
        if line.is_empty() {
            out.push(String::new());
            continue;
        }
        let chars: Vec<char> = line.chars().collect();
        let mut start = 0;
        while start < chars.len() {
            let end = (start + max_chars).min(chars.len());
            out.push(chars[start..end].iter().collect());
            start = end;
        }
    }
    out
}
