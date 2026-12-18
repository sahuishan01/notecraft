use serde_json::{json, Map, Value};
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StickyContentMode {
    EditablePlain {
        text: String,
    },
    ReadOnlyRichPreview {
        preview_text: String,
        reason: String,
    },
}

const RICH_NODE_TYPES: &[&str] = &[
    "callout",
    "table",
    "tableRow",
    "tableHeader",
    "tableCell",
    "details",
    "detailsSummary",
    "detailsContent",
    "toggle",
    "mathBlock",
    "mathInline",
    "mermaidBlock",
    "mermaid",
    "codeBlock",
    "image",
    "attachment",
    "file",
    "bookmark",
    "linkCard",
    "embed",
    "video",
    "audio",
];

pub fn inspect_tiptap_doc(doc: &Value) -> StickyContentMode {
    let mut rich_reasons: BTreeSet<&'static str> = BTreeSet::new();
    detect_rich_features(doc, &mut rich_reasons);

    if rich_reasons.is_empty() {
        let text = render_doc_to_plain_text(doc);
        StickyContentMode::EditablePlain { text }
    } else {
        let preview_text = render_doc_to_plain_text(doc);
        let fallback = if preview_text.trim().is_empty() {
            "[Rich content note - open in browser to view or edit]".to_string()
        } else {
            preview_text
        };
        let list: Vec<&str> = rich_reasons.into_iter().collect();
        StickyContentMode::ReadOnlyRichPreview {
            preview_text: fallback,
            reason: format!(
                "Contains rich formatting ({}) — read-only preview here to preserve blocks. Open in browser to edit.",
                list.join(", ")
            ),
        }
    }
}

fn detect_rich_features(node: &Value, reasons: &mut BTreeSet<&'static str>) {
    let Some(obj) = node.as_object() else {
        return;
    };
    if let Some(kind) = obj.get("type").and_then(|v| v.as_str()) {
        if let Some(reason) = classify_rich_node(kind) {
            reasons.insert(reason);
        } else if !matches!(
            kind,
            "doc"
                | "paragraph"
                | "heading"
                | "bulletList"
                | "orderedList"
                | "listItem"
                | "taskList"
                | "taskItem"
                | "blockquote"
                | "horizontalRule"
                | "hardBreak"
                | "text"
        ) {
            reasons.insert("rich blocks");
        }
    }

    if let Some(marks) = obj.get("marks").and_then(|v| v.as_array()) {
        if !marks.is_empty() {
            reasons.insert("inline styles/links");
        }
    }

    if let Some(children) = obj.get("content").and_then(|v| v.as_array()) {
        for child in children {
            detect_rich_features(child, reasons);
        }
    }
}

fn classify_rich_node(kind: &str) -> Option<&'static str> {
    if !RICH_NODE_TYPES.contains(&kind) {
        return None;
    }
    Some(match kind {
        "callout" => "callout",
        "table" | "tableRow" | "tableHeader" | "tableCell" => "table",
        "details" | "detailsSummary" | "detailsContent" | "toggle" => "toggle",
        "mathBlock" | "mathInline" => "math",
        "mermaidBlock" | "mermaid" => "diagram",
        "codeBlock" => "code block",
        "image" => "image",
        "attachment" | "file" => "attachment",
        _ => "embed",
    })
}

pub fn render_doc_to_plain_text(doc: &Value) -> String {
    let mut blocks = Vec::new();
    if let Some(children) = doc.get("content").and_then(|v| v.as_array()) {
        for child in children {
            render_block(child, 0, &mut blocks);
        }
    }
    blocks.join("\n")
}

fn render_block(node: &Value, list_index: usize, out: &mut Vec<String>) {
    let Some(obj) = node.as_object() else {
        return;
    };
    let kind = obj.get("type").and_then(|v| v.as_str()).unwrap_or("");
    let attrs = obj.get("attrs").and_then(|v| v.as_object());

    match kind {
        "paragraph" => {
            out.push(collect_inline_text(node));
        }
        "heading" => {
            let level = attrs
                .and_then(|a| a.get("level"))
                .and_then(|v| v.as_u64())
                .unwrap_or(1)
                .clamp(1, 6) as usize;
            let prefix = "#".repeat(level);
            let txt = collect_inline_text(node);
            out.push(format!("{prefix} {txt}"));
        }
        "bulletList" => {
            if let Some(children) = obj.get("content").and_then(|v| v.as_array()) {
                for item in children {
                    render_list_item(item, "- ", out);
                }
            }
        }
        "orderedList" => {
            let start = attrs
                .and_then(|a| a.get("start"))
                .and_then(|v| v.as_u64())
                .unwrap_or(1) as usize;
            if let Some(children) = obj.get("content").and_then(|v| v.as_array()) {
                for (i, item) in children.iter().enumerate() {
                    let prefix = format!("{}. ", start + i);
                    render_list_item(item, &prefix, out);
                }
            }
        }
        "taskList" => {
            if let Some(children) = obj.get("content").and_then(|v| v.as_array()) {
                for item in children {
                    let checked = item
                        .get("attrs")
                        .and_then(|a| a.get("checked"))
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    let marker = if checked { "- [x] " } else { "- [ ] " };
                    render_list_item(item, marker, out);
                }
            }
        }
        "listItem" | "taskItem" => {
            let marker = if list_index > 0 {
                format!("{list_index}. ")
            } else {
                "- ".to_string()
            };
            render_list_item(node, &marker, out);
        }
        "blockquote" => {
            let mut inner = Vec::new();
            if let Some(children) = obj.get("content").and_then(|v| v.as_array()) {
                for c in children {
                    render_block(c, 0, &mut inner);
                }
            }
            for line in inner {
                out.push(format!("> {line}"));
            }
        }
        "horizontalRule" => {
            out.push("---".to_string());
        }
        "callout" => {
            let title = attrs
                .and_then(|a| a.get("title"))
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or("Callout");
            let mut inner = Vec::new();
            if let Some(children) = obj.get("content").and_then(|v| v.as_array()) {
                for c in children {
                    render_block(c, 0, &mut inner);
                }
            }
            out.push(format!("[{title}]"));
            for line in inner {
                out.push(format!("  {line}"));
            }
        }
        "details" | "toggle" => {
            let mut summary = String::new();
            let mut body_lines = Vec::new();
            if let Some(children) = obj.get("content").and_then(|v| v.as_array()) {
                for c in children {
                    let ctype = c.get("type").and_then(|v| v.as_str()).unwrap_or("");
                    if ctype == "detailsSummary" {
                        summary = collect_inline_text(c);
                    } else {
                        render_block(c, 0, &mut body_lines);
                    }
                }
            }
            if !summary.is_empty() {
                out.push(format!("> {summary}"));
            }
            for line in body_lines {
                out.push(format!("  {line}"));
            }
        }
        "detailsContent" => {
            if let Some(children) = obj.get("content").and_then(|v| v.as_array()) {
                for c in children {
                    render_block(c, 0, out);
                }
            }
        }
        "table" => {
            if let Some(rows) = obj.get("content").and_then(|v| v.as_array()) {
                for row in rows {
                    let mut cells = Vec::new();
                    if let Some(row_cells) = row.get("content").and_then(|v| v.as_array()) {
                        for cell in row_cells {
                            let mut cell_lines = Vec::new();
                            if let Some(cell_blocks) = cell.get("content").and_then(|v| v.as_array())
                            {
                                for b in cell_blocks {
                                    render_block(b, 0, &mut cell_lines);
                                }
                            }
                            cells.push(cell_lines.join(" "));
                        }
                    }
                    out.push(format!("| {} |", cells.join(" | ")));
                }
            }
        }
        "codeBlock" | "mermaidBlock" | "mermaid" | "mathBlock" => {
            let label = match kind {
                "mathBlock" => "Math",
                "mermaidBlock" | "mermaid" => "Diagram",
                _ => attrs
                    .and_then(|a| a.get("language"))
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                    .unwrap_or("Code"),
            };
            let body = collect_inline_text(node);
            let raw_attr = attrs
                .and_then(|a| a.get("latex").or_else(|| a.get("code")))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let content_text = if body.is_empty() { raw_attr.to_string() } else { body };
            out.push(format!("[{label}]"));
            if !content_text.is_empty() {
                out.push(content_text);
            }
        }
        "image" => {
            let alt = attrs
                .and_then(|a| a.get("alt").or_else(|| a.get("title")))
                .and_then(|v| v.as_str())
                .unwrap_or("Image");
            out.push(format!("[Image: {alt}]"));
        }
        "attachment" | "file" | "bookmark" | "linkCard" | "embed" | "video" | "audio" => {
            let label = attrs
                .and_then(|a| {
                    a.get("title")
                        .or_else(|| a.get("name"))
                        .or_else(|| a.get("filename"))
                        .or_else(|| a.get("src"))
                        .or_else(|| a.get("url"))
                        .or_else(|| a.get("href"))
                })
                .and_then(|v| v.as_str())
                .unwrap_or(kind);
            out.push(format!("[{kind}: {label}]"));
        }
        _ => {
            let inline = collect_inline_text(node);
            if !inline.is_empty() {
                out.push(inline);
            } else if let Some(children) = obj.get("content").and_then(|v| v.as_array()) {
                for c in children {
                    render_block(c, 0, out);
                }
            }
        }
    }
}

fn render_list_item(node: &Value, marker: &str, out: &mut Vec<String>) {
    let mut lines = Vec::new();
    if let Some(children) = node.get("content").and_then(|v| v.as_array()) {
        for c in children {
            render_block(c, 0, &mut lines);
        }
    }
    if lines.is_empty() {
        out.push(marker.trim_end().to_string());
    } else {
        for (idx, line) in lines.into_iter().enumerate() {
            if idx == 0 {
                out.push(format!("{marker}{line}"));
            } else {
                out.push(format!("  {line}"));
            }
        }
    }
}

fn collect_inline_text(node: &Value) -> String {
    let Some(obj) = node.as_object() else {
        return String::new();
    };
    let kind = obj.get("type").and_then(|v| v.as_str()).unwrap_or("");
    match kind {
        "text" => obj
            .get("text")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        "hardBreak" => "\n".to_string(),
        "mathInline" => {
            let latex = obj
                .get("attrs")
                .and_then(|a| a.get("latex"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            format!("${latex}$")
        }
        "image" => {
            let alt = obj
                .get("attrs")
                .and_then(|a| a.get("alt").or_else(|| a.get("title")))
                .and_then(|v| v.as_str())
                .unwrap_or("image");
            format!("[Image: {alt}]")
        }
        _ => {
            let mut acc = String::new();
            if let Some(children) = obj.get("content").and_then(|v| v.as_array()) {
                for c in children {
                    acc.push_str(&collect_inline_text(c));
                }
            }
            acc
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopTaskEntry {
    pub task_index: usize,
    pub text: String,
    pub checked: bool,
}

pub fn extract_tiptap_tasks(doc: &Value) -> Vec<DesktopTaskEntry> {
    let mut out = Vec::new();
    let mut idx = 0usize;
    collect_tiptap_tasks_walk(doc, &mut idx, &mut out);
    out
}

fn collect_tiptap_tasks_walk(node: &Value, idx: &mut usize, out: &mut Vec<DesktopTaskEntry>) {
    let Some(obj) = node.as_object() else {
        return;
    };
    if obj.get("type").and_then(|v| v.as_str()) == Some("taskItem") {
        let checked = obj
            .get("attrs")
            .and_then(|a| a.get("checked"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let raw = collect_inline_text(node);
        let text = raw.split_whitespace().collect::<Vec<_>>().join(" ");
        out.push(DesktopTaskEntry {
            task_index: *idx,
            text: if text.is_empty() {
                "(Untitled task)".to_string()
            } else {
                text
            },
            checked,
        });
        *idx += 1;
    }
    if let Some(children) = obj.get("content").and_then(|v| v.as_array()) {
        for c in children {
            collect_tiptap_tasks_walk(c, idx, out);
        }
    }
}

pub fn toggle_task_in_tiptap_doc(
    doc: &Value,
    target_idx: usize,
    forced_checked: Option<bool>,
) -> Option<(Value, String)> {
    let mut cloned = doc.clone();
    let mut seen = 0usize;
    let mut changed = false;
    toggle_task_walk(&mut cloned, target_idx, forced_checked, &mut seen, &mut changed);
    if !changed {
        return None;
    }
    let search_text = render_doc_to_plain_text(&cloned);
    Some((cloned, search_text))
}

fn toggle_task_walk(
    node: &mut Value,
    target_idx: usize,
    forced_checked: Option<bool>,
    seen: &mut usize,
    changed: &mut bool,
) {
    let Some(obj) = node.as_object_mut() else {
        return;
    };
    if obj.get("type").and_then(|v| v.as_str()) == Some("taskItem") {
        if *seen == target_idx {
            let cur = obj
                .get("attrs")
                .and_then(|a| a.get("checked"))
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let next_val = forced_checked.unwrap_or(!cur);
            if !obj.contains_key("attrs") || !obj["attrs"].is_object() {
                obj.insert("attrs".to_string(), json!({}));
            }
            if let Some(attrs) = obj.get_mut("attrs").and_then(|v| v.as_object_mut()) {
                attrs.insert("checked".to_string(), Value::Bool(next_val));
                *changed = true;
            }
        }
        *seen += 1;
    }
    if let Some(children) = obj.get_mut("content").and_then(|v| v.as_array_mut()) {
        for c in children {
            toggle_task_walk(c, target_idx, forced_checked, seen, changed);
        }
    }
}

/// Converts plain Win32 `EDIT` text back to TipTap JSON `doc` + extracted `#inline_tags`.
pub fn plain_text_to_tiptap_doc(text: &str) -> (Value, String, Vec<String>) {
    let normalized = text.replace("\r\n", "\n");
    let lines: Vec<&str> = normalized.split('\n').collect();
    let mut nodes: Vec<Value> = Vec::new();
    let mut search_chunks: Vec<String> = Vec::new();

    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];

        if parse_task_line(line).is_some() {
            let mut items = Vec::new();
            while i < lines.len() {
                let Some((c, b)) = parse_task_line(lines[i]) else {
                    break;
                };
                if !b.is_empty() {
                    search_chunks.push(b.to_string());
                }
                items.push(json!({
                    "type": "taskItem",
                    "attrs": { "checked": c },
                    "content": [paragraph_node(b)]
                }));
                i += 1;
            }
            nodes.push(json!({ "type": "taskList", "content": items }));
            continue;
        }

        if let Some(body) = parse_bullet_line(line) {
            let mut items = Vec::new();
            while i < lines.len() {
                if parse_task_line(lines[i]).is_some() {
                    break;
                }
                let Some(b) = parse_bullet_line(lines[i]) else {
                    break;
                };
                if !b.is_empty() {
                    search_chunks.push(b.to_string());
                }
                items.push(json!({
                    "type": "listItem",
                    "content": [paragraph_node(b)]
                }));
                i += 1;
            }
            let _ = body;
            nodes.push(json!({ "type": "bulletList", "content": items }));
            continue;
        }

        if let Some(body) = parse_ordered_line(line) {
            let mut items = Vec::new();
            while i < lines.len() {
                let Some(b) = parse_ordered_line(lines[i]) else {
                    break;
                };
                if !b.is_empty() {
                    search_chunks.push(b.to_string());
                }
                items.push(json!({
                    "type": "listItem",
                    "content": [paragraph_node(b)]
                }));
                i += 1;
            }
            let _ = body;
            nodes.push(json!({
                "type": "orderedList",
                "attrs": { "start": 1 },
                "content": items
            }));
            continue;
        }

        if line.trim() == "---" {
            nodes.push(json!({ "type": "horizontalRule" }));
            i += 1;
            continue;
        }

        if let Some((level, heading_body)) = parse_heading_line(line) {
            if !heading_body.is_empty() {
                search_chunks.push(heading_body.to_string());
            }
            nodes.push(json!({
                "type": "heading",
                "attrs": { "level": level },
                "content": text_nodes_or_empty(heading_body)
            }));
            i += 1;
            continue;
        }

        if let Some(quote_body) = line.strip_prefix("> ") {
            if !quote_body.is_empty() {
                search_chunks.push(quote_body.to_string());
            }
            nodes.push(json!({
                "type": "blockquote",
                "content": [paragraph_node(quote_body)]
            }));
            i += 1;
            continue;
        }

        if !line.trim().is_empty() {
            search_chunks.push(line.to_string());
        }
        nodes.push(paragraph_node(line));
        i += 1;
    }

    if nodes.is_empty() {
        nodes.push(paragraph_node(""));
    }

    let tags = extract_inline_tags(&normalized);
    let doc = json!({
        "type": "doc",
        "content": nodes
    });
    (doc, search_chunks.join(" "), tags)
}

pub fn with_updated_inline_tags(properties: &Value, tags: Vec<String>) -> Value {
    let mut map = match properties.as_object() {
        Some(obj) => obj.clone(),
        None => Map::new(),
    };
    map.insert("inline_tags".to_string(), Value::Array(tags.into_iter().map(Value::String).collect()));
    Value::Object(map)
}

fn paragraph_node(text: &str) -> Value {
    if text.is_empty() {
        json!({ "type": "paragraph" })
    } else {
        json!({
            "type": "paragraph",
            "content": [{ "type": "text", "text": text }]
        })
    }
}

fn text_nodes_or_empty(text: &str) -> Vec<Value> {
    if text.is_empty() {
        Vec::new()
    } else {
        vec![json!({ "type": "text", "text": text })]
    }
}

fn parse_task_line(line: &str) -> Option<(bool, &str)> {
    if let Some(rest) = line.strip_prefix("- [ ] ") {
        return Some((false, rest));
    }
    if let Some(rest) = line
        .strip_prefix("- [x] ")
        .or_else(|| line.strip_prefix("- [X] "))
    {
        return Some((true, rest));
    }
    None
}

fn parse_bullet_line(line: &str) -> Option<&str> {
    line.strip_prefix("- ").or_else(|| line.strip_prefix("* "))
}

fn parse_ordered_line(line: &str) -> Option<&str> {
    let dot_idx = line.find(". ")?;
    if dot_idx == 0 {
        return None;
    }
    if line[..dot_idx].chars().all(|c| c.is_ascii_digit()) {
        Some(&line[dot_idx + 2..])
    } else {
        None
    }
}

fn parse_heading_line(line: &str) -> Option<(u8, &str)> {
    let hashes = line.chars().take_while(|&c| c == '#').count();
    if hashes == 0 || hashes > 6 {
        return None;
    }
    let after = &line[hashes..];
    after.strip_prefix(' ').map(|rest| (hashes as u8, rest))
}

pub fn extract_inline_tags(text: &str) -> Vec<String> {
    let mut tags = BTreeSet::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'#' {
            let prev_ok = i == 0 || !is_tag_char(bytes[i - 1]);
            if prev_ok && i + 1 < bytes.len() && bytes[i + 1] != b'#' && bytes[i + 1] != b' ' {
                let start = i + 1;
                let mut end = start;
                while end < bytes.len() && is_tag_char(bytes[end]) {
                    end += 1;
                }
                let candidate = &text[start..end];
                let norm = candidate.trim_matches('/').to_ascii_lowercase();
                if !norm.is_empty() && norm.chars().any(|c| c.is_ascii_alphanumeric()) {
                    tags.insert(norm);
                }
                i = end;
                continue;
            }
        }
        i += 1;
    }
    tags.into_iter().collect()
}

fn is_tag_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'/')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_editable_sticky_doc_with_tasks_headings_and_tags() {
        let src = "# Release Checklist\r\nFirst line #desktop/win32\r\n- [ ] Tray icon\r\n- [x] Locks\r\n- Bullet item";
        let (doc, search, tags) = plain_text_to_tiptap_doc(src);
        assert!(search.contains("Release Checklist"));
        assert_eq!(tags, vec!["desktop/win32".to_string()]);

        match inspect_tiptap_doc(&doc) {
            StickyContentMode::EditablePlain { text } => {
                assert_eq!(
                    text,
                    "# Release Checklist\nFirst line #desktop/win32\n- [ ] Tray icon\n- [x] Locks\n- Bullet item"
                );
            }
            StickyContentMode::ReadOnlyRichPreview { reason, .. } => {
                panic!("expected editable plain doc, got read-only: {reason}");
            }
        }
    }

    #[test]
    fn rich_blocks_become_readonly_preview_with_complete_text() {
        let doc = json!({
            "type": "doc",
            "content": [
                {
                    "type": "callout",
                    "attrs": { "title": "Heads Up" },
                    "content": [
                        { "type": "paragraph", "content": [{ "type": "text", "text": "Deploy key stored in vault." }] }
                    ]
                },
                {
                    "type": "table",
                    "content": [
                        {
                            "type": "tableRow",
                            "content": [
                                { "type": "tableHeader", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "Env" }] }] },
                                { "type": "tableHeader", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "Host" }] }] }
                            ]
                        },
                        {
                            "type": "tableRow",
                            "content": [
                                { "type": "tableCell", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "Prod" }] }] },
                                { "type": "tableCell", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "notes.algosculptor.com" }] }] }
                            ]
                        }
                    ]
                },
                {
                    "type": "attachment",
                    "attrs": { "name": "architecture.pdf" }
                }
            ]
        });

        match inspect_tiptap_doc(&doc) {
            StickyContentMode::EditablePlain { .. } => panic!("rich blocks must not be editable"),
            StickyContentMode::ReadOnlyRichPreview {
                preview_text,
                reason,
            } => {
                assert!(reason.contains("callout"));
                assert!(reason.contains("table"));
                assert!(reason.contains("attachment"));
                assert!(preview_text.contains("[Heads Up]"));
                assert!(preview_text.contains("Deploy key stored in vault."));
                assert!(preview_text.contains("| Env | Host |"));
                assert!(preview_text.contains("| Prod | notes.algosculptor.com |"));
                assert!(preview_text.contains("[attachment: architecture.pdf]"));
            }
        }
    }

    #[test]
    fn preserves_non_tag_properties_when_updating_inline_tags() {
        let props = json!({ "manual_tags": ["ops"], "color": "sage" });
        let updated = with_updated_inline_tags(&props, vec!["win32".into()]);
        assert_eq!(updated["manual_tags"], json!(["ops"]));
        assert_eq!(updated["color"], json!("sage"));
        assert_eq!(updated["inline_tags"], json!(["win32"]));
    }

    #[test]
    fn extracts_and_toggles_tiptap_tasks_preserving_rich_blocks() {
        let doc = json!({
            "type": "doc",
            "content": [
                {
                    "type": "taskList",
                    "content": [
                        {
                            "type": "taskItem",
                            "attrs": { "checked": false },
                            "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "Build MSI" }] }]
                        },
                        {
                            "type": "taskItem",
                            "attrs": { "checked": true },
                            "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "Sign APK" }] }]
                        }
                    ]
                },
                {
                    "type": "callout",
                    "attrs": { "title": "Note" },
                    "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "Keep me" }] }]
                }
            ]
        });
        let tasks = extract_tiptap_tasks(&doc);
        assert_eq!(tasks.len(), 2);
        assert_eq!(tasks[0].text, "Build MSI");
        assert!(!tasks[0].checked);
        assert!(tasks[1].checked);

        let (toggled, _) = toggle_task_in_tiptap_doc(&doc, 0, None).unwrap();
        let after = extract_tiptap_tasks(&toggled);
        assert!(after[0].checked);
        assert_eq!(toggled["content"][1]["type"], "callout");
    }
}
