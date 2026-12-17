use crate::core::models::{
    current_version_code, AppUpdateCheck, AuthMeResponse, AuthUser, CreateItemInput, DesktopError,
    Item, UpdateItemInput, WorkspaceLockStatus,
};
use crate::core::tiptap::{plain_text_to_tiptap_doc, with_updated_inline_tags};
use serde_json::{json, Value};

pub struct HttpResponse {
    pub status: u16,
    pub body: Vec<u8>,
}

pub trait ApiTransport {
    fn request(
        &self,
        method: &str,
        url: &str,
        body: Option<&[u8]>,
        headers: &[(&str, &str)],
    ) -> Result<HttpResponse, DesktopError>;
}

pub struct DesktopApiClient<'a, T: ApiTransport> {
    base_url: &'a str,
    token: Option<String>,
    transport: &'a T,
}

impl<'a, T: ApiTransport> DesktopApiClient<'a, T> {
    pub fn new(base_url: &'a str, token: Option<&str>, transport: &'a T) -> Self {
        Self {
            base_url: base_url.trim_end_matches('/'),
            token: token.map(|s| s.to_string()),
            transport,
        }
    }

    pub fn login(&mut self, username: &str, password: &str) -> Result<AuthUser, DesktopError> {
        let payload = json!({ "username": username, "password": password });
        let url = format!("{}/api/v1/auth/login", self.base_url);
        let bytes = serde_json::to_vec(&payload).map_err(|e| DesktopError::Parse(e.to_string()))?;
        let resp = self.transport.request(
            "POST",
            &url,
            Some(&bytes),
            &[
                ("Content-Type", "application/json"),
                ("X-Client-Mode", "desktop"),
            ],
        )?;
        let user: AuthUser = decode_json_response(resp)?;
        if let Some(ref tok) = user.token {
            self.token = Some(tok.clone());
        }
        Ok(user)
    }

    pub fn me(&self) -> Result<AuthMeResponse, DesktopError> {
        self.json_request("GET", "/api/v1/auth/me", None)
    }

    pub fn list_items(&self) -> Result<Vec<Item>, DesktopError> {
        self.json_request("GET", "/api/v1/items", None)
    }

    pub fn get_item(&self, item_id: &str) -> Result<Item, DesktopError> {
        self.json_request("GET", &format!("/api/v1/items/{item_id}"), None)
    }

    pub fn create_item(&self, input: &CreateItemInput) -> Result<Item, DesktopError> {
        let val = serde_json::to_value(input).map_err(|e| DesktopError::Parse(e.to_string()))?;
        self.json_request("POST", "/api/v1/items", Some(&val))
    }

    pub fn create_workspace(&self, title: &str) -> Result<Item, DesktopError> {
        let clean = title.trim();
        let ws_title = if clean.is_empty() {
            "Personal Workspace"
        } else {
            clean
        };
        self.create_item(&CreateItemInput {
            item_type: "workspace".to_string(),
            title: ws_title.to_string(),
            parent_id: None,
            properties: Some(json!({})),
            content: Some(json!({})),
        })
    }

    pub fn create_note_in_workspace(
        &self,
        workspace_id: &str,
        title: &str,
        tags: &[&str],
    ) -> Result<Item, DesktopError> {
        if workspace_id.trim().is_empty() {
            return Err(DesktopError::InvalidConfig(
                "A workspace must be selected before creating notes".to_string(),
            ));
        }
        let props = if tags.is_empty() {
            None
        } else {
            Some(json!({ "tags": tags }))
        };
        self.create_item(&CreateItemInput {
            item_type: "note".to_string(),
            title: title.to_string(),
            parent_id: Some(workspace_id.to_string()),
            properties: props,
            content: Some(json!({ "type": "doc", "content": [{ "type": "paragraph" }] })),
        })
    }

    pub fn ensure_daily_note_in_workspace(
        &self,
        items: &[Item],
        workspace_id: &str,
        date_str: &str,
    ) -> Result<(Item, Vec<Item>), DesktopError> {
        if workspace_id.trim().is_empty() {
            return Err(DesktopError::InvalidConfig(
                "A workspace must be selected before opening Today's Daily Note".to_string(),
            ));
        }
        if let Some(existing) = find_daily_note_in_workspace(items, workspace_id, date_str) {
            return Ok((existing.clone(), Vec::new()));
        }

        let mut created_items = Vec::new();
        let daily_root = items
            .iter()
            .find(|i| {
                i.item_type == "folder"
                    && i.parent_id.as_deref() == Some(workspace_id)
                    && (i.properties.get("system_folder").and_then(|v| v.as_str()) == Some("daily-root")
                        || i.title.trim() == "Daily Notes")
            })
            .cloned();

        let root_id = match daily_root {
            Some(r) => r.id,
            None => {
                let r = self.create_item(&CreateItemInput {
                    item_type: "folder".to_string(),
                    title: "Daily Notes".to_string(),
                    parent_id: Some(workspace_id.to_string()),
                    properties: Some(json!({ "system_folder": "daily-root", "tags": ["daily"] })),
                    content: Some(json!({})),
                })?;
                let id = r.id.clone();
                created_items.push(r);
                id
            }
        };

        let month_key = if date_str.len() >= 7 {
            &date_str[..7]
        } else {
            "Archive"
        };
        let month_folder = items
            .iter()
            .find(|i| {
                i.item_type == "folder"
                    && i.parent_id.as_deref() == Some(root_id.as_str())
                    && (i.properties.get("daily_month").and_then(|v| v.as_str()) == Some(month_key)
                        || i.title.trim() == month_key)
            })
            .cloned();

        let month_id = match month_folder {
            Some(m) => m.id,
            None => {
                let m = self.create_item(&CreateItemInput {
                    item_type: "folder".to_string(),
                    title: month_key.to_string(),
                    parent_id: Some(root_id),
                    properties: Some(json!({
                        "system_folder": "daily-month",
                        "daily_month": month_key,
                        "tags": ["daily"]
                    })),
                    content: Some(json!({})),
                })?;
                let id = m.id.clone();
                created_items.push(m);
                id
            }
        };

        let note = self.create_item(&CreateItemInput {
            item_type: "note".to_string(),
            title: date_str.to_string(),
            parent_id: Some(month_id),
            properties: Some(json!({
                "is_daily": true,
                "daily_date": date_str,
                "tags": ["daily"]
            })),
            content: Some(json!({
                "type": "doc",
                "content": [
                    { "type": "heading", "attrs": { "level": 2 }, "content": [{ "type": "text", "text": "Focus" }] },
                    { "type": "paragraph" },
                    { "type": "heading", "attrs": { "level": 2 }, "content": [{ "type": "text", "text": "Tasks" }] },
                    {
                        "type": "taskList",
                        "content": [
                            {
                                "type": "taskItem",
                                "attrs": { "checked": false },
                                "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "Plan today" }] }]
                            }
                        ]
                    },
                    { "type": "heading", "attrs": { "level": 2 }, "content": [{ "type": "text", "text": "Log" }] },
                    { "type": "paragraph" }
                ]
            })),
        })?;
        created_items.push(note.clone());
        Ok((note, created_items))
    }

    pub fn update_item(&self, item_id: &str, patch: &UpdateItemInput) -> Result<Item, DesktopError> {
        let val = serde_json::to_value(patch).map_err(|e| DesktopError::Parse(e.to_string()))?;
        self.json_request("PATCH", &format!("/api/v1/items/{item_id}"), Some(&val))
    }

    pub fn save_plain_note_text(&self, item: &Item, plain_text: &str) -> Result<Item, DesktopError> {
        let (doc, search_text, tags) = plain_text_to_tiptap_doc(plain_text);
        let properties = with_updated_inline_tags(&item.properties, tags);
        self.update_item(
            &item.id,
            &UpdateItemInput {
                title: None,
                properties: Some(properties),
                content: Some(doc),
                search_text: Some(search_text),
            },
        )
    }

    pub fn list_workspace_locks(&self) -> Result<Vec<WorkspaceLockStatus>, DesktopError> {
        self.json_request("GET", "/api/v1/workspaces/locks", None)
    }

    pub fn unlock_workspace(
        &self,
        workspace_id: &str,
        password: &str,
        recovery: bool,
    ) -> Result<WorkspaceLockStatus, DesktopError> {
        let payload = json!({ "password": password, "recovery": recovery });
        self.json_request(
            "POST",
            &format!("/api/v1/workspaces/{workspace_id}/unlock"),
            Some(&payload),
        )
    }

    pub fn relock_workspace(&self, workspace_id: &str) -> Result<(), DesktopError> {
        self.empty_request("POST", &format!("/api/v1/workspaces/{workspace_id}/relock"))
    }

    pub fn relock_all_workspaces(&self) -> Result<(), DesktopError> {
        self.empty_request("POST", "/api/v1/workspaces/relock-all")
    }

    pub fn check_windows_update(&self) -> Result<AppUpdateCheck, DesktopError> {
        let code = current_version_code();
        self.json_request(
            "GET",
            &format!("/api/v1/app/update?platform=windows&version_code={code}"),
            None,
        )
    }

    fn json_request<R: serde::de::DeserializeOwned>(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
    ) -> Result<R, DesktopError> {
        let url = format!("{}{}", self.base_url, path);
        let bytes = match body {
            Some(v) => Some(serde_json::to_vec(v).map_err(|e| DesktopError::Parse(e.to_string()))?),
            None => None,
        };
        let auth_header = self.token.as_ref().map(|t| format!("Bearer {t}"));
        let mut headers = Vec::new();
        if body.is_some() {
            headers.push(("Content-Type", "application/json"));
        }
        if let Some(ref auth) = auth_header {
            headers.push(("Authorization", auth.as_str()));
        }
        let resp = self
            .transport
            .request(method, &url, bytes.as_deref(), &headers)?;
        decode_json_response(resp)
    }

    fn empty_request(&self, method: &str, path: &str) -> Result<(), DesktopError> {
        let url = format!("{}{}", self.base_url, path);
        let auth_header = self.token.as_ref().map(|t| format!("Bearer {t}"));
        let mut headers = Vec::new();
        if let Some(ref auth) = auth_header {
            headers.push(("Authorization", auth.as_str()));
        }
        let resp = self.transport.request(method, &url, None, &headers)?;
        ensure_success_status(resp.status, &resp.body)
    }
}

fn ensure_success_status(status: u16, body: &[u8]) -> Result<(), DesktopError> {
    if (200..300).contains(&status) {
        return Ok(());
    }
    let msg = extract_error_message(body);
    match status {
        401 => Err(DesktopError::Unauthorized),
        423 => Err(DesktopError::Locked(msg)),
        _ => Err(DesktopError::Http {
            status,
            message: msg,
        }),
    }
}

fn decode_json_response<R: serde::de::DeserializeOwned>(
    resp: HttpResponse,
) -> Result<R, DesktopError> {
    ensure_success_status(resp.status, &resp.body)?;
    serde_json::from_slice(&resp.body).map_err(|e| DesktopError::Parse(e.to_string()))
}

fn extract_error_message(body: &[u8]) -> String {
    if let Ok(val) = serde_json::from_slice::<Value>(body) {
        if let Some(msg) = val.get("error").and_then(|v| v.as_str()) {
            return msg.to_string();
        }
    }
    let text = String::from_utf8_lossy(body).trim().to_string();
    if text.is_empty() {
        "Request failed".to_string()
    } else {
        text
    }
}

/// Finds the workspace containing `item_id` (if any) by walking `parent_id`.
pub fn root_workspace_for_item(items: &[Item], item_id: &str) -> Option<String> {
    let mut cursor = items.iter().find(|i| i.id == item_id)?;
    for _ in 0..32 {
        if cursor.item_type == "workspace" {
            return Some(cursor.id.clone());
        }
        let parent_id = cursor.parent_id.as_deref()?;
        cursor = items.iter().find(|i| i.id == parent_id)?;
    }
    None
}

pub fn list_workspaces(items: &[Item]) -> Vec<&Item> {
    let mut ws: Vec<&Item> = items
        .iter()
        .filter(|i| i.item_type == "workspace")
        .collect();
    ws.sort_by_key(|a| a.title.to_ascii_lowercase());
    ws
}

pub fn workspace_is_locked(locks: &[WorkspaceLockStatus], ws_id: &str) -> bool {
    locks
        .iter()
        .any(|l| l.workspace_id == ws_id && l.is_locked && !l.is_unlocked)
}

pub fn resolve_active_workspace<'a>(
    items: &'a [Item],
    locks: &[WorkspaceLockStatus],
    preferred_ws_id: Option<&str>,
) -> Option<&'a Item> {
    let workspaces = list_workspaces(items);
    if workspaces.is_empty() {
        return None;
    }
    if let Some(pref) = preferred_ws_id {
        if let Some(found) = workspaces.iter().find(|w| w.id == pref) {
            return Some(*found);
        }
    }
    if let Some(unlocked) = workspaces
        .iter()
        .find(|w| !workspace_is_locked(locks, &w.id))
    {
        return Some(*unlocked);
    }
    Some(workspaces[0])
}

pub fn notes_in_workspace<'a>(items: &'a [Item], workspace_id: &str) -> Vec<&'a Item> {
    let mut notes: Vec<&Item> = items
        .iter()
        .filter(|i| {
            i.item_type == "note"
                && root_workspace_for_item(items, &i.id).as_deref() == Some(workspace_id)
        })
        .collect();
    notes.sort_by_key(|a| std::cmp::Reverse(a.updated_at));
    notes
}

pub fn note_folder_path(items: &[Item], item: &Item) -> String {
    let mut parts = Vec::new();
    let mut cursor_parent = item.parent_id.as_deref();
    for _ in 0..32 {
        let Some(pid) = cursor_parent else { break };
        let Some(parent) = items.iter().find(|i| i.id == pid) else {
            break;
        };
        if parent.item_type == "workspace" {
            break;
        }
        parts.push(if parent.title.trim().is_empty() {
            "Untitled Folder"
        } else {
            parent.title.as_str()
        });
        cursor_parent = parent.parent_id.as_deref();
    }
    parts.reverse();
    parts.join(" / ")
}

pub fn find_daily_note_in_workspace<'a>(
    items: &'a [Item],
    workspace_id: &str,
    date_str: &str,
) -> Option<&'a Item> {
    notes_in_workspace(items, workspace_id).into_iter().find(|n| {
        n.title.trim() == date_str
            || n.properties.get("daily_date").and_then(|v| v.as_str()) == Some(date_str)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    type CapturedCall = (String, String, Option<String>, Vec<(String, String)>);
    type ResponderFn = Box<dyn Fn(&str, &str, Option<&str>) -> HttpResponse>;

    struct MockTransport {
        calls: RefCell<Vec<CapturedCall>>,
        responder: ResponderFn,
    }

    impl ApiTransport for MockTransport {
        fn request(
            &self,
            method: &str,
            url: &str,
            body: Option<&[u8]>,
            headers: &[(&str, &str)],
        ) -> Result<HttpResponse, DesktopError> {
            let body_str = body.map(|b| String::from_utf8_lossy(b).to_string());
            let hdrs = headers
                .iter()
                .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
                .collect();
            self.calls.borrow_mut().push((
                method.to_string(),
                url.to_string(),
                body_str.clone(),
                hdrs,
            ));
            Ok((self.responder)(method, url, body_str.as_deref()))
        }
    }

    #[test]
    fn desktop_login_sends_client_mode_header_and_maps_423_locked() {
        let transport = MockTransport {
            calls: RefCell::new(Vec::new()),
            responder: Box::new(|method, url, _body| {
                if url.ends_with("/api/v1/auth/login") && method == "POST" {
                    return HttpResponse {
                        status: 200,
                        body: json!({
                            "id": "u1",
                            "username": "ishan",
                            "role": "admin",
                            "is_active": true,
                            "quota_bytes": 524288000,
                            "used_bytes": 0,
                            "token": "tok-desktop-123"
                        })
                        .to_string()
                        .into_bytes(),
                    };
                }
                if url.ends_with("/api/v1/items/secret-note") && method == "PATCH" {
                    return HttpResponse {
                        status: 423,
                        body: json!({ "error": "Workspace is locked" })
                            .to_string()
                            .into_bytes(),
                    };
                }
                HttpResponse {
                    status: 200,
                    body: json!([]).to_string().into_bytes(),
                }
            }),
        };

        let mut client = DesktopApiClient::new("https://notes.algosculptor.com", None, &transport);
        let user = client.login("ishan", "pass123").unwrap();
        assert_eq!(user.token.as_deref(), Some("tok-desktop-123"));

        let note = Item {
            id: "secret-note".into(),
            item_type: "note".into(),
            title: "Vault".into(),
            parent_id: Some("ws1".into()),
            owner_id: None,
            owner_username: None,
            access_role: Some("owner".into()),
            properties: json!({}),
            content: json!({}),
            search_text: String::new(),
            sort_order: 0,
            is_archived: false,
            created_at: 1,
            updated_at: 1,
        };

        let err = client.save_plain_note_text(&note, "hello").unwrap_err();
        assert_eq!(err, DesktopError::Locked("Workspace is locked".into()));

        let calls = transport.calls.borrow();
        assert!(calls[0]
            .3
            .contains(&("X-Client-Mode".to_string(), "desktop".to_string())));
        assert!(calls[1]
            .3
            .contains(&("Authorization".to_string(), "Bearer tok-desktop-123".to_string())));
    }

    #[test]
    fn unlock_recovery_relock_and_windows_update_query_hit_exact_endpoints() {
        let transport = MockTransport {
            calls: RefCell::new(Vec::new()),
            responder: Box::new(|_m, url, _b| {
                if url.contains("/unlock") {
                    return HttpResponse {
                        status: 200,
                        body: json!({
                            "workspace_id": "ws1",
                            "title": "Private",
                            "is_owner": true,
                            "is_locked": true,
                            "is_unlocked": true,
                            "unlocked_until": 12345
                        })
                        .to_string()
                        .into_bytes(),
                    };
                }
                if url.contains("/api/v1/app/update") {
                    return HttpResponse {
                        status: 200,
                        body: json!({
                            "update_available": true,
                            "mode": "github_releases",
                            "latest_version_name": "0.2.0",
                            "latest_version_code": 200,
                            "sha256": "abc",
                            "release_notes": "Sticky update",
                            "mandatory": false,
                            "download_path": "/api/v1/app/update/download?platform=windows"
                        })
                        .to_string()
                        .into_bytes(),
                    };
                }
                HttpResponse {
                    status: 204,
                    body: Vec::new(),
                }
            }),
        };

        let client =
            DesktopApiClient::new("https://notes.algosculptor.com", Some("tok-1"), &transport);
        let status = client.unlock_workspace("ws1", "acct-pass", true).unwrap();
        assert!(status.is_unlocked);
        client.relock_all_workspaces().unwrap();
        let upd = client.check_windows_update().unwrap();
        assert!(upd.update_available);
        assert_eq!(upd.latest_version_code, 200);

        let calls = transport.calls.borrow();
        assert!(calls[0].2.as_deref().unwrap().contains("\"recovery\":true"));
        assert!(calls[1].1.ends_with("/api/v1/workspaces/relock-all"));
        assert!(calls[2].1.contains("platform=windows&version_code=200"));
    }

    fn make_item(id: &str, item_type: &str, title: &str, parent_id: Option<&str>) -> Item {
        Item {
            id: id.to_string(),
            item_type: item_type.to_string(),
            title: title.to_string(),
            parent_id: parent_id.map(str::to_string),
            owner_id: Some("u1".into()),
            owner_username: Some("ishan".into()),
            access_role: Some("owner".into()),
            properties: json!({}),
            content: json!({}),
            search_text: String::new(),
            sort_order: 0,
            is_archived: false,
            created_at: 1,
            updated_at: 1,
        }
    }

    #[test]
    fn resolves_active_workspace_filters_notes_and_creates_daily_notes_inside_selected_workspace() {
        let ws1 = make_item("ws-1", "workspace", "Personal", None);
        let ws2 = make_item("ws-2", "workspace", "Work", None);
        let fld = make_item("fld-1", "folder", "Projects", Some("ws-2"));
        let note_ws1 = make_item("n-1", "note", "Personal Note", Some("ws-1"));
        let note_ws2 = make_item("n-2", "note", "Work Spec", Some("fld-1"));
        let note_gen = make_item("n-gen", "note", "General", None);
        let items = vec![
            ws1,
            ws2,
            fld,
            note_ws1,
            note_ws2.clone(),
            note_gen,
        ];
        let locks = vec![WorkspaceLockStatus {
            workspace_id: "ws-1".into(),
            title: "Personal".into(),
            is_owner: true,
            is_locked: true,
            is_unlocked: false,
            unlocked_until: None,
        }];

        let picked = resolve_active_workspace(&items, &locks, None).unwrap();
        assert_eq!(picked.id, "ws-2");

        let explicit = resolve_active_workspace(&items, &locks, Some("ws-1")).unwrap();
        assert_eq!(explicit.id, "ws-1");

        let work_notes = notes_in_workspace(&items, "ws-2");
        assert_eq!(work_notes.len(), 1);
        assert_eq!(work_notes[0].id, "n-2");
        assert_eq!(note_folder_path(&items, &note_ws2), "Projects");

        let seq = std::cell::Cell::new(0);
        let transport = MockTransport {
            calls: RefCell::new(Vec::new()),
            responder: Box::new(move |method, url, body| {
                assert_eq!(method, "POST");
                assert!(url.ends_with("/api/v1/items"));
                let parsed: Value = serde_json::from_str(body.unwrap()).unwrap();
                let n = seq.get() + 1;
                seq.set(n);
                HttpResponse {
                    status: 201,
                    body: json!({
                        "id": format!("created-{n}"),
                        "type": parsed["type"],
                        "title": parsed["title"],
                        "parent_id": parsed["parent_id"],
                        "owner_id": "u1",
                        "owner_username": "ishan",
                        "access_role": "owner",
                        "properties": parsed.get("properties").cloned().unwrap_or(json!({})),
                        "content": parsed.get("content").cloned().unwrap_or(json!({})),
                        "search_text": "",
                        "sort_order": n,
                        "is_archived": false,
                        "created_at": n,
                        "updated_at": n
                    })
                    .to_string()
                    .into_bytes(),
                }
            }),
        };

        let client = DesktopApiClient::new("https://notes.algosculptor.com", Some("tok"), &transport);
        assert!(client.create_note_in_workspace("", "No WS", &[]).is_err());

        let (daily, created) = client
            .ensure_daily_note_in_workspace(&items, "ws-2", "2026-12-17")
            .unwrap();
        assert_eq!(created.len(), 3); // Daily Notes -> 2026-12 -> 2026-12-17 inside ws-2!
        assert_eq!(created[0].title, "Daily Notes");
        assert_eq!(created[0].parent_id.as_deref(), Some("ws-2"));
        assert_eq!(created[1].title, "2026-12");
        assert_eq!(created[1].parent_id.as_deref(), Some("created-1"));
        assert_eq!(daily.title, "2026-12-17");
        assert_eq!(daily.parent_id.as_deref(), Some("created-2"));
        assert_eq!(daily.properties["tags"], json!(["daily"]));
    }
}
