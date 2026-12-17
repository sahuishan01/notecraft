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

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct MockTransport {
        calls: RefCell<Vec<(String, String, Option<String>, Vec<(String, String)>)>>,
        responder: Box<dyn Fn(&str, &str, Option<&str>) -> HttpResponse>,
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
        assert!(calls[2].1.contains("platform=windows&version_code=100"));
    }
}
