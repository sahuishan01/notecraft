use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MdSpanStyle {
    Normal,
    Bold,
    Italic,
    BoldItalic,
    Strike,
    InlineCode,
    SafeLink,
    BlockedLink,
    Tag,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MdSpan {
    pub text: String,
    pub style: MdSpanStyle,
    /// Only populated for strictly validated `https://` or loopback `http://` URLs.
    pub safe_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MdBlock {
    Heading { level: u8, spans: Vec<MdSpan> },
    Paragraph { spans: Vec<MdSpan> },
    BulletItem { spans: Vec<MdSpan> },
    OrderedItem { index: usize, spans: Vec<MdSpan> },
    TaskItem { checked: bool, spans: Vec<MdSpan> },
    Quote { spans: Vec<MdSpan> },
    Callout { title: String, lines: Vec<Vec<MdSpan>> },
    CodeBlock { lang: String, code: String },
    TableRow { cells: Vec<String>, is_header: bool },
    Divider,
}

/// Strips dangerous ASCII control chars and Unicode BiDi override characters (Trojan Source defense).
pub fn sanitize_inert_text(raw: &str) -> String {
    raw.chars()
        .filter(|&c| {
            if matches!(
                c,
                '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{200E}' | '\u{200F}'
            ) {
                return false;
            }
            if c.is_control() && c != '\n' && c != '\t' {
                return false;
            }
            true
        })
        .collect()
}

/// Validates external URLs strictly for passive display / explicit browser launch.
/// Rejects `javascript:`, `vbscript:`, `data:`, `file:`, `cmd:`, `ms-msdt:`, UNC shares,
/// embedded credentials, whitespace, quotes, and non-loopback plain `http://`.
pub fn sanitize_external_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 2048 {
        return None;
    }
    if trimmed.chars().any(|c| {
        c.is_whitespace() || c.is_control() || matches!(c, '"' | '\'' | '<' | '>' | '`')
    }) {
        return None;
    }
    if trimmed.starts_with("\\\\") {
        return None;
    }

    let lower = trimmed.to_ascii_lowercase();
    let (is_https, rest) = if lower.starts_with("https://") {
        (true, &trimmed[8..])
    } else if lower.starts_with("http://") {
        (false, &trimmed[7..])
    } else {
        return None;
    };

    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') || authority.contains('\\') {
        return None;
    }

    if !is_https {
        let host = if authority.starts_with('[') {
            authority.split(']').next().unwrap_or("").trim_start_matches('[')
        } else {
            authority.split(':').next().unwrap_or("")
        };
        let host_lower = host.to_ascii_lowercase();
        if host_lower != "localhost" && host_lower != "127.0.0.1" && host_lower != "::1" {
            return None;
        }
    }

    Some(trimmed.to_string())
}

/// Neutralizes HTML tags inside Markdown so zero script/HTML/event-handler markup is ever
/// interpreted; active `<script>`, `<style>`, `<iframe>`, `<object>`, `<embed>` payloads are
/// redacted cleanly as inert text notices.
pub fn neutralize_raw_html(raw: &str) -> String {
    let clean = sanitize_inert_text(raw);
    let mut out = String::with_capacity(clean.len());
    let lower = clean.to_ascii_lowercase();
    let bytes = clean.as_bytes();
    let mut i = 0;

    while i < clean.len() {
        if bytes[i] == b'<' {
            // Redact whole <script>...</script> and <style>...</style> blocks
            if lower[i..].starts_with("<script") {
                if let Some(end_rel) = lower[i..].find("</script>") {
                    out.push_str("[blocked script]");
                    i += end_rel + 9;
                    continue;
                }
            }
            if lower[i..].starts_with("<style") {
                if let Some(end_rel) = lower[i..].find("</style>") {
                    out.push_str("[blocked style]");
                    i += end_rel + 8;
                    continue;
                }
            }
            if lower[i..].starts_with("<!--") {
                if let Some(end_rel) = lower[i..].find("-->") {
                    i += end_rel + 3;
                    continue;
                }
            }
            if let Some(gt_rel) = clean[i..].find('>') {
                let tag_slice = &lower[i + 1..i + gt_rel];
                let tag_name = tag_slice
                    .trim_start_matches('/')
                    .split(|c: char| c.is_whitespace() || c == '/')
                    .next()
                    .unwrap_or("");
                let is_dangerous_tag = matches!(
                    tag_name,
                    "script"
                        | "iframe"
                        | "object"
                        | "embed"
                        | "applet"
                        | "svg"
                        | "img"
                        | "form"
                        | "input"
                        | "button"
                        | "meta"
                        | "link"
                        | "base"
                        | "frame"
                        | "frameset"
                        | "a"
                ) || tag_slice.contains("on")
                    || tag_slice.contains("javascript:")
                    || tag_slice.contains("vbscript:");
                if is_dangerous_tag {
                    if !tag_name.is_empty() && !tag_slice.trim_start().starts_with('/') {
                        out.push_str(&format!("[blocked <{tag_name}>]"));
                    }
                    i += gt_rel + 1;
                    continue;
                }
            }
        }
        let ch = clean[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }

    out
}

pub fn parse_inline_markdown(raw: &str) -> Vec<MdSpan> {
    let text = neutralize_raw_html(raw);
    let mut spans: Vec<MdSpan> = Vec::new();
    let mut buf = String::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;

    let flush_buf = |b: &mut String, out: &mut Vec<MdSpan>| {
        if !b.is_empty() {
            out.push(MdSpan {
                text: std::mem::take(b),
                style: MdSpanStyle::Normal,
                safe_url: None,
            });
        }
    };

    while i < chars.len() {
        // Inline code: `code`
        if chars[i] == '`' {
            if let Some(end) = find_char_after(&chars, i + 1, '`') {
                flush_buf(&mut buf, &mut spans);
                let code: String = chars[i + 1..end].iter().collect();
                spans.push(MdSpan {
                    text: code,
                    style: MdSpanStyle::InlineCode,
                    safe_url: None,
                });
                i = end + 1;
                continue;
            }
        }

        // Bold+Italic: ***text***
        if i + 2 < chars.len() && chars[i] == '*' && chars[i + 1] == '*' && chars[i + 2] == '*' {
            if let Some(end) = find_triple_star(&chars, i + 3) {
                flush_buf(&mut buf, &mut spans);
                spans.push(MdSpan {
                    text: chars[i + 3..end].iter().collect(),
                    style: MdSpanStyle::BoldItalic,
                    safe_url: None,
                });
                i = end + 3;
                continue;
            }
        }

        // Bold: **text** or __text__
        if i + 1 < chars.len()
            && ((chars[i] == '*' && chars[i + 1] == '*') || (chars[i] == '_' && chars[i + 1] == '_'))
        {
            let marker = chars[i];
            if let Some(end) = find_double_char(&chars, i + 2, marker) {
                flush_buf(&mut buf, &mut spans);
                spans.push(MdSpan {
                    text: chars[i + 2..end].iter().collect(),
                    style: MdSpanStyle::Bold,
                    safe_url: None,
                });
                i = end + 2;
                continue;
            }
        }

        // Strikethrough: ~~text~~
        if i + 1 < chars.len() && chars[i] == '~' && chars[i + 1] == '~' {
            if let Some(end) = find_double_char(&chars, i + 2, '~') {
                flush_buf(&mut buf, &mut spans);
                spans.push(MdSpan {
                    text: chars[i + 2..end].iter().collect(),
                    style: MdSpanStyle::Strike,
                    safe_url: None,
                });
                i = end + 2;
                continue;
            }
        }

        // Italic: *text* (non-space start)
        if chars[i] == '*' && i + 1 < chars.len() && !chars[i + 1].is_whitespace() {
            if let Some(end) = find_char_after(&chars, i + 1, '*') {
                flush_buf(&mut buf, &mut spans);
                spans.push(MdSpan {
                    text: chars[i + 1..end].iter().collect(),
                    style: MdSpanStyle::Italic,
                    safe_url: None,
                });
                i = end + 1;
                continue;
            }
        }

        // Markdown link or image: ![alt](url) or [label](url)
        if chars[i] == '!' && i + 1 < chars.len() && chars[i + 1] == '[' {
            if let Some((label, url, next_i)) = parse_md_link_at(&chars, i + 1) {
                flush_buf(&mut buf, &mut spans);
                let safe = sanitize_external_url(&url);
                spans.push(MdSpan {
                    text: if safe.is_some() {
                        format!("[image: {label}]")
                    } else {
                        format!("[blocked media: {label}]")
                    },
                    style: if safe.is_some() {
                        MdSpanStyle::SafeLink
                    } else {
                        MdSpanStyle::BlockedLink
                    },
                    safe_url: safe,
                });
                i = next_i;
                continue;
            }
        }

        if chars[i] == '[' {
            if let Some((label, url, next_i)) = parse_md_link_at(&chars, i) {
                flush_buf(&mut buf, &mut spans);
                let safe = sanitize_external_url(&url);
                if safe.is_some() {
                    spans.push(MdSpan {
                        text: label,
                        style: MdSpanStyle::SafeLink,
                        safe_url: safe,
                    });
                } else {
                    spans.push(MdSpan {
                        text: format!("{label} [blocked link]"),
                        style: MdSpanStyle::BlockedLink,
                        safe_url: None,
                    });
                }
                i = next_i;
                continue;
            }
        }

        // Inline #tag
        if chars[i] == '#'
            && (i == 0 || chars[i - 1].is_whitespace())
            && i + 1 < chars.len()
            && (chars[i + 1].is_ascii_alphanumeric() || chars[i + 1] == '_')
        {
            let mut end = i + 1;
            while end < chars.len()
                && (chars[end].is_ascii_alphanumeric()
                    || matches!(chars[end], '_' | '-' | '/'))
            {
                end += 1;
            }
            flush_buf(&mut buf, &mut spans);
            spans.push(MdSpan {
                text: chars[i..end].iter().collect(),
                style: MdSpanStyle::Tag,
                safe_url: None,
            });
            i = end;
            continue;
        }

        buf.push(chars[i]);
        i += 1;
    }

    flush_buf(&mut buf, &mut spans);
    spans
}

fn find_char_after(chars: &[char], start: usize, target: char) -> Option<usize> {
    (start..chars.len()).find(|&idx| chars[idx] == target && idx > start)
}

fn find_double_char(chars: &[char], start: usize, target: char) -> Option<usize> {
    let mut j = start;
    while j + 1 < chars.len() {
        if chars[j] == target && chars[j + 1] == target && j > start {
            return Some(j);
        }
        j += 1;
    }
    None
}

fn find_triple_star(chars: &[char], start: usize) -> Option<usize> {
    let mut j = start;
    while j + 2 < chars.len() {
        if chars[j] == '*' && chars[j + 1] == '*' && chars[j + 2] == '*' && j > start {
            return Some(j);
        }
        j += 1;
    }
    None
}

fn parse_md_link_at(chars: &[char], start_bracket: usize) -> Option<(String, String, usize)> {
    let close_bracket = (start_bracket + 1..chars.len()).find(|&idx| chars[idx] == ']')?;
    if close_bracket + 1 >= chars.len() || chars[close_bracket + 1] != '(' {
        return None;
    }
    let close_paren = (close_bracket + 2..chars.len()).find(|&idx| chars[idx] == ')')?;
    let label: String = chars[start_bracket + 1..close_bracket].iter().collect();
    let url: String = chars[close_bracket + 2..close_paren].iter().collect();
    Some((
        if label.trim().is_empty() {
            "link".to_string()
        } else {
            label
        },
        url,
        close_paren + 1,
    ))
}

/// Parses plain/Markdown text (strictly passive, no HTML/script evaluation) into `MdBlock`s.
pub fn parse_markdown_text(raw: &str) -> Vec<MdBlock> {
    let clean = sanitize_inert_text(raw).replace("\r\n", "\n");
    let lines: Vec<&str> = clean.split('\n').collect();
    let mut blocks = Vec::new();
    let mut i = 0;

    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();

        // Fenced code block (passive read-only display; no execution)
        if let Some(fence_rest) = trimmed.strip_prefix("```") {
            let lang = sanitize_inert_text(fence_rest.trim());
            let mut code_lines = Vec::new();
            i += 1;
            while i < lines.len() {
                if lines[i].trim().starts_with("```") {
                    i += 1;
                    break;
                }
                code_lines.push(sanitize_inert_text(lines[i]));
                i += 1;
            }
            blocks.push(MdBlock::CodeBlock {
                lang: if lang.is_empty() {
                    "code".to_string()
                } else {
                    lang
                },
                code: code_lines.join("\n"),
            });
            continue;
        }

        if trimmed == "---" || trimmed == "***" || trimmed == "___" {
            blocks.push(MdBlock::Divider);
            i += 1;
            continue;
        }

        if let Some(rest) = trimmed.strip_prefix("### ") {
            blocks.push(MdBlock::Heading {
                level: 3,
                spans: parse_inline_markdown(rest),
            });
            i += 1;
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("## ") {
            blocks.push(MdBlock::Heading {
                level: 2,
                spans: parse_inline_markdown(rest),
            });
            i += 1;
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("# ") {
            blocks.push(MdBlock::Heading {
                level: 1,
                spans: parse_inline_markdown(rest),
            });
            i += 1;
            continue;
        }

        if let Some(rest) = trimmed
            .strip_prefix("- [x] ")
            .or_else(|| trimmed.strip_prefix("- [X] "))
            .or_else(|| trimmed.strip_prefix("[x] "))
            .or_else(|| trimmed.strip_prefix("[X] "))
        {
            blocks.push(MdBlock::TaskItem {
                checked: true,
                spans: parse_inline_markdown(rest),
            });
            i += 1;
            continue;
        }
        if let Some(rest) = trimmed
            .strip_prefix("- [ ] ")
            .or_else(|| trimmed.strip_prefix("[ ] "))
        {
            blocks.push(MdBlock::TaskItem {
                checked: false,
                spans: parse_inline_markdown(rest),
            });
            i += 1;
            continue;
        }

        if let Some(rest) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
        {
            blocks.push(MdBlock::BulletItem {
                spans: parse_inline_markdown(rest),
            });
            i += 1;
            continue;
        }

        if let Some((num, rest)) = parse_ordered_line(trimmed) {
            blocks.push(MdBlock::OrderedItem {
                index: num,
                spans: parse_inline_markdown(rest),
            });
            i += 1;
            continue;
        }

        if let Some(rest) = trimmed.strip_prefix("> ") {
            blocks.push(MdBlock::Quote {
                spans: parse_inline_markdown(rest),
            });
            i += 1;
            continue;
        }

        // Markdown pipe table rows
        if trimmed.starts_with('|') && trimmed.ends_with('|') && trimmed.len() > 2 {
            let cells: Vec<String> = trimmed
                .trim_matches('|')
                .split('|')
                .map(|c| neutralize_raw_html(c.trim()))
                .collect();
            let is_sep = cells
                .iter()
                .all(|c| !c.is_empty() && c.chars().all(|ch| ch == '-' || ch == ':'));
            if !is_sep {
                let is_header = i + 1 < lines.len()
                    && lines[i + 1].trim().starts_with('|')
                    && lines[i + 1].contains("---");
                blocks.push(MdBlock::TableRow { cells, is_header });
            }
            i += 1;
            continue;
        }

        blocks.push(MdBlock::Paragraph {
            spans: parse_inline_markdown(line),
        });
        i += 1;
    }

    blocks
}

fn parse_ordered_line(trimmed: &str) -> Option<(usize, &str)> {
    let dot_pos = trimmed.find(". ")?;
    if dot_pos == 0 || dot_pos > 4 {
        return None;
    }
    let num: usize = trimmed[..dot_pos].parse().ok()?;
    Some((num, &trimmed[dot_pos + 2..]))
}

/// Converts either a TipTap JSON document or Markdown-formatted paragraph text inside TipTap
/// into sandboxed `MdBlock` display primitives.
pub fn render_tiptap_to_md_blocks(doc: &Value) -> Vec<MdBlock> {
    let Some(content) = doc.get("content").and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    let mut blocks = Vec::new();
    for node in content {
        convert_tiptap_node(node, &mut blocks);
    }
    blocks
}

fn convert_tiptap_node(node: &Value, out: &mut Vec<MdBlock>) {
    let Some(obj) = node.as_object() else {
        return;
    };
    let kind = obj.get("type").and_then(|v| v.as_str()).unwrap_or("");
    let attrs = obj.get("attrs").and_then(|v| v.as_object());

    match kind {
        "heading" => {
            let level = attrs
                .and_then(|a| a.get("level"))
                .and_then(|v| v.as_u64())
                .unwrap_or(2)
                .clamp(1, 3) as u8;
            out.push(MdBlock::Heading {
                level,
                spans: tiptap_inline_spans(node),
            });
        }
        "paragraph" => {
            let has_marks = tiptap_has_inline_marks(node);
            if has_marks {
                out.push(MdBlock::Paragraph {
                    spans: tiptap_inline_spans(node),
                });
            } else {
                let raw = tiptap_raw_text(node);
                out.extend(parse_markdown_text(&raw));
            }
        }
        "bulletList" => {
            if let Some(items) = obj.get("content").and_then(|v| v.as_array()) {
                for item in items {
                    out.push(MdBlock::BulletItem {
                        spans: tiptap_inline_spans(item),
                    });
                }
            }
        }
        "orderedList" => {
            let start = attrs
                .and_then(|a| a.get("start"))
                .and_then(|v| v.as_u64())
                .unwrap_or(1) as usize;
            if let Some(items) = obj.get("content").and_then(|v| v.as_array()) {
                for (idx, item) in items.iter().enumerate() {
                    out.push(MdBlock::OrderedItem {
                        index: start + idx,
                        spans: tiptap_inline_spans(item),
                    });
                }
            }
        }
        "taskList" => {
            if let Some(items) = obj.get("content").and_then(|v| v.as_array()) {
                for item in items {
                    let checked = item
                        .get("attrs")
                        .and_then(|a| a.get("checked"))
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    out.push(MdBlock::TaskItem {
                        checked,
                        spans: tiptap_inline_spans(item),
                    });
                }
            }
        }
        "blockquote" => {
            out.push(MdBlock::Quote {
                spans: tiptap_inline_spans(node),
            });
        }
        "callout" => {
            let title = attrs
                .and_then(|a| a.get("title").or_else(|| a.get("variant")))
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("Note");
            let mut inner_blocks = Vec::new();
            if let Some(children) = obj.get("content").and_then(|v| v.as_array()) {
                for c in children {
                    convert_tiptap_node(c, &mut inner_blocks);
                }
            }
            let lines = inner_blocks
                .into_iter()
                .map(|b| match b {
                    MdBlock::Paragraph { spans }
                    | MdBlock::Heading { spans, .. }
                    | MdBlock::Quote { spans }
                    | MdBlock::BulletItem { spans } => spans,
                    MdBlock::TaskItem { checked, spans } => {
                        let mut s = vec![MdSpan {
                            text: if checked { "[x] " } else { "[ ] " }.to_string(),
                            style: MdSpanStyle::Bold,
                            safe_url: None,
                        }];
                        s.extend(spans);
                        s
                    }
                    MdBlock::CodeBlock { code, .. } => vec![MdSpan {
                        text: code,
                        style: MdSpanStyle::InlineCode,
                        safe_url: None,
                    }],
                    _ => Vec::new(),
                })
                .collect();
            out.push(MdBlock::Callout {
                title: neutralize_raw_html(title),
                lines,
            });
        }
        "details" | "toggle" => {
            let mut title = "Toggle".to_string();
            let mut body_spans = Vec::new();
            if let Some(children) = obj.get("content").and_then(|v| v.as_array()) {
                for c in children {
                    let ctype = c.get("type").and_then(|v| v.as_str()).unwrap_or("");
                    if ctype == "detailsSummary" {
                        let s = tiptap_raw_text(c);
                        if !s.trim().is_empty() {
                            title = neutralize_raw_html(&s);
                        }
                    } else {
                        body_spans.push(tiptap_inline_spans(c));
                    }
                }
            }
            out.push(MdBlock::Callout {
                title,
                lines: body_spans,
            });
        }
        "codeBlock" | "mermaidBlock" | "mermaid" | "mathBlock" => {
            let lang = match kind {
                "mathBlock" => "Math (passive)",
                "mermaidBlock" | "mermaid" => "Mermaid Diagram",
                _ => attrs
                    .and_then(|a| a.get("language"))
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("Code"),
            };
            let code_attr = attrs
                .and_then(|a| a.get("latex").or_else(|| a.get("code")))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let body = tiptap_raw_text(node);
            let final_code = if body.is_empty() { code_attr } else { &body };
            out.push(MdBlock::CodeBlock {
                lang: sanitize_inert_text(lang),
                code: sanitize_inert_text(final_code),
            });
        }
        "table" => {
            if let Some(rows) = obj.get("content").and_then(|v| v.as_array()) {
                for (r_idx, row) in rows.iter().enumerate() {
                    let mut cells = Vec::new();
                    let mut is_header = r_idx == 0;
                    if let Some(row_cells) = row.get("content").and_then(|v| v.as_array()) {
                        for cell in row_cells {
                            if cell.get("type").and_then(|v| v.as_str()) == Some("tableHeader") {
                                is_header = true;
                            }
                            cells.push(neutralize_raw_html(&tiptap_raw_text(cell)));
                        }
                    }
                    out.push(MdBlock::TableRow { cells, is_header });
                }
            }
        }
        "horizontalRule" => out.push(MdBlock::Divider),
        "image" => {
            let alt = attrs
                .and_then(|a| a.get("alt").or_else(|| a.get("title")))
                .and_then(|v| v.as_str())
                .unwrap_or("Image");
            out.push(MdBlock::Paragraph {
                spans: vec![MdSpan {
                    text: format!("[Image: {}]", neutralize_raw_html(alt)),
                    style: MdSpanStyle::Tag,
                    safe_url: None,
                }],
            });
        }
        "attachment" | "file" | "bookmark" | "linkCard" | "embed" | "video" | "audio" => {
            let label = attrs
                .and_then(|a| a.get("title").or_else(|| a.get("name")).or_else(|| a.get("filename")))
                .and_then(|v| v.as_str())
                .unwrap_or(kind);
            out.push(MdBlock::Paragraph {
                spans: vec![MdSpan {
                    text: format!("[{kind}: {}]", neutralize_raw_html(label)),
                    style: MdSpanStyle::Tag,
                    safe_url: None,
                }],
            });
        }
        _ => {
            if let Some(children) = obj.get("content").and_then(|v| v.as_array()) {
                for c in children {
                    convert_tiptap_node(c, out);
                }
            }
        }
    }
}

fn tiptap_has_inline_marks(node: &Value) -> bool {
    if let Some(marks) = node.get("marks").and_then(|v| v.as_array()) {
        if !marks.is_empty() {
            return true;
        }
    }
    node.get("content")
        .and_then(|v| v.as_array())
        .is_some_and(|arr| arr.iter().any(tiptap_has_inline_marks))
}

fn tiptap_raw_text(node: &Value) -> String {
    let mut out = String::new();
    let Some(obj) = node.as_object() else {
        return out;
    };
    let kind = obj.get("type").and_then(|v| v.as_str()).unwrap_or("");
    if kind == "text" {
        if let Some(t) = obj.get("text").and_then(|v| v.as_str()) {
            out.push_str(t);
        }
        return out;
    }
    if kind == "hardBreak" {
        out.push('\n');
        return out;
    }
    if let Some(children) = obj.get("content").and_then(|v| v.as_array()) {
        for c in children {
            out.push_str(&tiptap_raw_text(c));
        }
    }
    out
}

fn tiptap_inline_spans(node: &Value) -> Vec<MdSpan> {
    let mut spans = Vec::new();
    collect_tiptap_spans(node, &mut spans);
    spans
}

fn collect_tiptap_spans(node: &Value, out: &mut Vec<MdSpan>) {
    let Some(obj) = node.as_object() else {
        return;
    };
    let kind = obj.get("type").and_then(|v| v.as_str()).unwrap_or("");
    if kind == "text" {
        let raw_text = obj.get("text").and_then(|v| v.as_str()).unwrap_or("");
        let safe_text = neutralize_raw_html(raw_text);
        let marks = obj.get("marks").and_then(|v| v.as_array());
        let mut is_bold = false;
        let mut is_italic = false;
        let mut is_strike = false;
        let mut is_code = false;
        let mut link_href: Option<String> = None;

        if let Some(list) = marks {
            for m in list {
                let mtype = m.get("type").and_then(|v| v.as_str()).unwrap_or("");
                match mtype {
                    "bold" => is_bold = true,
                    "italic" => is_italic = true,
                    "strike" => is_strike = true,
                    "code" => is_code = true,
                    "link" => {
                        link_href = m
                            .get("attrs")
                            .and_then(|a| a.get("href"))
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string());
                    }
                    _ => {}
                }
            }
        }

        if let Some(href) = link_href {
            let safe = sanitize_external_url(&href);
            out.push(MdSpan {
                text: if safe.is_some() {
                    safe_text
                } else {
                    format!("{safe_text} [blocked link]")
                },
                style: if safe.is_some() {
                    MdSpanStyle::SafeLink
                } else {
                    MdSpanStyle::BlockedLink
                },
                safe_url: safe,
            });
            return;
        }

        let style = if is_code {
            MdSpanStyle::InlineCode
        } else if is_bold && is_italic {
            MdSpanStyle::BoldItalic
        } else if is_bold {
            MdSpanStyle::Bold
        } else if is_italic {
            MdSpanStyle::Italic
        } else if is_strike {
            MdSpanStyle::Strike
        } else {
            out.extend(parse_inline_markdown(&safe_text));
            return;
        };

        out.push(MdSpan {
            text: safe_text,
            style,
            safe_url: None,
        });
        return;
    }

    if kind == "mathInline" {
        let latex = obj
            .get("attrs")
            .and_then(|a| a.get("latex"))
            .and_then(|v| v.as_str())
            .unwrap_or("");
        out.push(MdSpan {
            text: sanitize_inert_text(latex),
            style: MdSpanStyle::InlineCode,
            safe_url: None,
        });
        return;
    }

    if kind == "hardBreak" {
        out.push(MdSpan {
            text: "\n".to_string(),
            style: MdSpanStyle::Normal,
            safe_url: None,
        });
        return;
    }

    if let Some(children) = obj.get("content").and_then(|v| v.as_array()) {
        for c in children {
            collect_tiptap_spans(c, out);
        }
    }
}

/// Toggles checkbox line `task_ordinal` (0-based among task lines) inside plain Markdown text.
pub fn toggle_task_in_plain_markdown(raw: &str, target_task_ordinal: usize) -> Option<String> {
    let clean = raw.replace("\r\n", "\n");
    let mut lines: Vec<String> = clean.split('\n').map(|s| s.to_string()).collect();
    let mut seen = 0usize;

    for line in &mut lines {
        let t = line.trim_start();
        let indent_len = line.len() - t.len();
        let indent = &line[..indent_len];
        let toggled = if let Some(rest) = t.strip_prefix("- [ ] ") {
            Some(format!("{indent}- [x] {rest}"))
        } else if let Some(rest) = t.strip_prefix("- [x] ").or_else(|| t.strip_prefix("- [X] ")) {
            Some(format!("{indent}- [ ] {rest}"))
        } else if let Some(rest) = t.strip_prefix("[ ] ") {
            Some(format!("{indent}[x] {rest}"))
        } else {
            t.strip_prefix("[x] ")
                .or_else(|| t.strip_prefix("[X] "))
                .map(|rest| format!("{indent}[ ] {rest}"))
        };

        if let Some(next_line) = toggled {
            if seen == target_task_ordinal {
                *line = next_line;
                return Some(lines.join("\n"));
            }
            seen += 1;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn blocks_dangerous_urls_and_allows_only_safe_urls() {
        assert_eq!(
            sanitize_external_url("https://notes.algosculptor.com/?item=1"),
            Some("https://notes.algosculptor.com/?item=1".to_string())
        );
        assert_eq!(
            sanitize_external_url("http://127.0.0.1:8150/api/v1/health"),
            Some("http://127.0.0.1:8150/api/v1/health".to_string())
        );
        assert!(sanitize_external_url("javascript:alert(1)").is_none());
        assert!(sanitize_external_url("vbscript:msgbox(1)").is_none());
        assert!(sanitize_external_url("data:text/html,<script>alert(1)</script>").is_none());
        assert!(sanitize_external_url("file:///C:/Windows/System32/cmd.exe").is_none());
        assert!(sanitize_external_url("ms-msdt:/id PCWDiagnostic").is_none());
        assert!(sanitize_external_url("cmd:calc.exe").is_none());
        assert!(sanitize_external_url("\\\\attacker\\share\\evil.exe").is_none());
        assert!(sanitize_external_url("http://evil.com/phish").is_none());
        assert!(sanitize_external_url("https://evil.com\"onerror=alert(1)").is_none());
    }

    #[test]
    fn neutralizes_script_svg_img_and_bidi_payloads_in_markdown() {
        let evil = "# Plan\n<script>fetch('http://evil')</script>\n<img src=x onerror=alert(1)>\n[Run](javascript:alert(1)) and [Safe](https://notes.algosculptor.com)\nHel\u{202E}lo";
        let blocks = parse_markdown_text(evil);

        assert!(matches!(blocks[0], MdBlock::Heading { level: 1, .. }));
        let serialized = format!("{blocks:?}");
        assert!(!serialized.contains("<script"));
        assert!(!serialized.contains("onerror"));
        assert!(!serialized.contains("javascript:"));
        assert!(!serialized.contains('\u{202E}'));
        assert!(serialized.contains("[blocked script]"));
        assert!(serialized.contains("blocked link"));
        assert!(serialized.contains("SafeLink"));
    }

    #[test]
    fn parses_headings_tasks_quotes_codeblocks_and_inline_spans() {
        let md = "## Notes\n- [ ] Write **bold** and `code` #work\n> Remember backup\n```powershell\nGet-Process\n```\n---";
        let blocks = parse_markdown_text(md);
        assert_eq!(blocks.len(), 5);
        assert!(matches!(blocks[0], MdBlock::Heading { level: 2, .. }));
        assert!(matches!(blocks[1], MdBlock::TaskItem { checked: false, .. }));
        assert!(matches!(blocks[2], MdBlock::Quote { .. }));
        assert!(matches!(blocks[3], MdBlock::CodeBlock { .. }));
        assert_eq!(blocks[4], MdBlock::Divider);
    }

    #[test]
    fn converts_tiptap_rich_doc_and_toggles_tasks_safely() {
        let doc = json!({
            "type": "doc",
            "content": [
                {
                    "type": "callout",
                    "attrs": { "title": "Warning" },
                    "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "Stay safe" }] }]
                },
                {
                    "type": "paragraph",
                    "content": [{
                        "type": "text",
                        "text": "Click",
                        "marks": [{ "type": "link", "attrs": { "href": "file:///C:/cmd.exe" } }]
                    }]
                }
            ]
        });
        let blocks = render_tiptap_to_md_blocks(&doc);
        assert!(matches!(blocks[0], MdBlock::Callout { .. }));
        if let MdBlock::Paragraph { ref spans } = blocks[1] {
            assert_eq!(spans[0].style, MdSpanStyle::BlockedLink);
            assert!(spans[0].safe_url.is_none());
        } else {
            panic!("expected paragraph");
        }

        let toggled = toggle_task_in_plain_markdown("- [ ] First\n- [x] Second", 0).unwrap();
        assert_eq!(toggled, "- [x] First\n- [x] Second");
    }
}
