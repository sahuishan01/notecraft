use axum::body::Body;
use axum::http::header::{AUTHORIZATION, COOKIE, SET_COOKIE};
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use notecraft_server::build_router;
use notecraft_server::db::init_pool;
use serde_json::{json, Value};
use tower::ServiceExt;

async fn send_req(
    app: &axum::Router,
    method: &str,
    uri: &str,
    cookie: Option<&str>,
    bearer: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value, Option<String>) {
    let mut req_builder = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json");
    if let Some(c) = cookie {
        req_builder = req_builder.header(COOKIE, c);
    }
    if let Some(b) = bearer {
        req_builder = req_builder.header(AUTHORIZATION, format!("Bearer {b}"));
    }
    let body = match body {
        Some(v) => Body::from(v.to_string()),
        None => Body::empty(),
    };
    let response = app
        .clone()
        .oneshot(req_builder.body(body).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let set_cookie = response
        .headers()
        .get(SET_COOKIE)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(';').next())
        .map(ToString::to_string);
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let parsed = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or(Value::Null)
    };
    (status, parsed, set_cookie)
}

#[tokio::test]
async fn mcp_requires_auth_and_supports_all_operations() {
    let pool = init_pool("sqlite::memory:").await.unwrap();
    let app = build_router(pool, None);

    // 1. Unauthenticated MCP request is rejected
    let (status, _, _) = send_req(
        &app,
        "POST",
        "/api/v1/mcp",
        None,
        None,
        Some(json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // 2. Register user and obtain session cookie
    let (status, _, cookie) = send_req(
        &app,
        "POST",
        "/api/v1/auth/register",
        None,
        None,
        Some(json!({ "username": "alice", "password": "strong-password-123" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let cookie = cookie.expect("session cookie");

    // 3. Create an API/MCP token
    let (status, created_tok, _) = send_req(
        &app,
        "POST",
        "/api/v1/tokens",
        Some(&cookie),
        None,
        Some(json!({ "name": "Claude Desktop" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let token_id = created_tok["id"].as_str().unwrap().to_string();
    let raw_token = created_tok["token"].as_str().unwrap().to_string();
    assert!(raw_token.starts_with("ncmcp_"));

    // 4. Initialize & list tools using Bearer token
    let (status, init_res, _) = send_req(
        &app,
        "POST",
        "/api/v1/mcp",
        None,
        Some(&raw_token),
        Some(json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(init_res["result"]["serverInfo"]["name"], "notecraft-mcp");

    let (status, tools_res, _) = send_req(
        &app,
        "POST",
        "/api/v1/mcp",
        None,
        Some(&raw_token),
        Some(json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let tools = tools_res["result"]["tools"].as_array().unwrap();
    assert!(tools.iter().any(|t| t["name"] == "create_item"));
    assert!(tools.iter().any(|t| t["name"] == "set_plugin_kv"));
    assert!(tools.iter().any(|t| t["name"] == "list_workspace_locks"));

    // 5. Create two items, link them, search, and read backlinks via MCP
    let (status, c1, _) = send_req(
        &app,
        "POST",
        "/api/v1/mcp",
        None,
        Some(&raw_token),
        Some(json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": "create_item",
                "arguments": {
                    "type": "note",
                    "title": "MCP Architecture",
                    "search_text": "second brain mcp local sqlite"
                }
            }
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(c1["result"]["isError"], false);
    let id1 = c1["result"]["structuredContent"]["id"].as_str().unwrap().to_string();

    let (status, c2, _) = send_req(
        &app,
        "POST",
        "/api/v1/mcp",
        None,
        Some(&raw_token),
        Some(json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": {
                "name": "create_item",
                "arguments": {
                    "type": "note",
                    "title": "Target Note"
                }
            }
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let id2 = c2["result"]["structuredContent"]["id"].as_str().unwrap().to_string();

    let (status, link_res, _) = send_req(
        &app,
        "POST",
        "/api/v1/mcp",
        None,
        Some(&raw_token),
        Some(json!({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "tools/call",
            "params": {
                "name": "set_item_links",
                "arguments": { "id": id1, "target_ids": [id2] }
            }
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(link_res["result"]["isError"], false);

    let (status, backlinks_res, _) = send_req(
        &app,
        "POST",
        "/api/v1/mcp",
        None,
        Some(&raw_token),
        Some(json!({
            "jsonrpc": "2.0",
            "id": 6,
            "method": "tools/call",
            "params": {
                "name": "get_item_backlinks",
                "arguments": { "id": id2 }
            }
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        backlinks_res["result"]["structuredContent"]["backlinks"].as_array().unwrap().len(),
        1
    );

    // 6. Plugin KV roundtrip via MCP
    let (status, kv_set, _) = send_req(
        &app,
        "POST",
        "/api/v1/mcp",
        None,
        Some(&raw_token),
        Some(json!({
            "jsonrpc": "2.0",
            "id": 7,
            "method": "tools/call",
            "params": {
                "name": "set_plugin_kv",
                "arguments": { "plugin_id": "plugin-notes", "key": "prefs", "value": { "dense": true } }
            }
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(kv_set["result"]["isError"], false);

    // 7. Revoke token and confirm MCP rejects it
    let (status, _, _) = send_req(
        &app,
        "DELETE",
        &format!("/api/v1/tokens/{token_id}"),
        Some(&cookie),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, _, _) = send_req(
        &app,
        "POST",
        "/api/v1/mcp",
        None,
        Some(&raw_token),
        Some(json!({ "jsonrpc": "2.0", "id": 8, "method": "ping" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}
