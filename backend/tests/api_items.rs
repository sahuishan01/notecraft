use axum::body::Body;
use axum::http::header::{COOKIE, SET_COOKIE};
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
    body: Option<Value>,
) -> (StatusCode, Value, Option<String>) {
    let mut req_builder = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json");
    if let Some(c) = cookie {
        req_builder = req_builder.header(COOKIE, c);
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
async fn multiuser_quotas_admin_sharing_and_anonymous_route_safety() {
    let pool = init_pool("sqlite::memory:").await.unwrap();
    let app = build_router(pool, None);

    // 1. Register initial owner (automatically admin with 500 MiB default quota)
    let (status, admin_reg, admin_cookie) = send_req(
        &app,
        "POST",
        "/api/v1/auth/register",
        None,
        Some(json!({ "username": "admin", "password": "admin-password-1" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(admin_reg["role"], "admin");
    assert_eq!(admin_reg["quota_bytes"], 524_288_000);
    let admin_c = admin_cookie.unwrap();

    // Self-registration is blocked after owner exists
    let (status, _, _) = send_req(
        &app,
        "POST",
        "/api/v1/auth/register",
        None,
        Some(json!({ "username": "stranger", "password": "password-123" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // 2. Admin creates two regular users: alice (tiny quota 1024 bytes) & bob (default 500 MB)
    let (status, alice, _) = send_req(
        &app,
        "POST",
        "/api/v1/admin/users",
        Some(&admin_c),
        Some(json!({
            "username": "alice",
            "password": "alice-password-1",
            "role": "user",
            "quota_bytes": 1024
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let alice_id = alice["id"].as_str().unwrap().to_string();

    let (status, bob, _) = send_req(
        &app,
        "POST",
        "/api/v1/admin/users",
        Some(&admin_c),
        Some(json!({
            "username": "bob",
            "password": "bob-password-123"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(bob["quota_bytes"], 524_288_000);
    let bob_id = bob["id"].as_str().unwrap().to_string();

    // Login alice & bob
    let (status, _, alice_cookie) = send_req(
        &app,
        "POST",
        "/api/v1/auth/login",
        None,
        Some(json!({ "username": "alice", "password": "alice-password-1" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let alice_c = alice_cookie.unwrap();

    let (status, _, bob_cookie) = send_req(
        &app,
        "POST",
        "/api/v1/auth/login",
        None,
        Some(json!({ "username": "bob", "password": "bob-password-123" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let bob_c = bob_cookie.unwrap();

    // Non-admin cannot access admin endpoints
    let (status, _, _) = send_req(&app, "GET", "/api/v1/admin/users", Some(&alice_c), None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // 3. Quota enforcement for alice (1024 bytes max)
    let big_text = "x".repeat(1200);
    let (status, _, _) = send_req(
        &app,
        "POST",
        "/api/v1/items",
        Some(&alice_c),
        Some(json!({ "type": "note", "title": "Too Big", "search_text": big_text })),
    )
    .await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);

    // Admin increases alice's quota -> now succeeds
    let (status, _, _) = send_req(
        &app,
        "PATCH",
        &format!("/api/v1/admin/users/{alice_id}"),
        Some(&admin_c),
        Some(json!({ "quota_bytes": 10_485_760 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, alice_note, _) = send_req(
        &app,
        "POST",
        "/api/v1/items",
        Some(&alice_c),
        Some(json!({
            "type": "note",
            "title": "Alice Secret",
            "search_text": "Private confidential text"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let alice_note_id = alice_note["id"].as_str().unwrap().to_string();

    // 4. Isolation: bob cannot read or search alice's private note
    let (status, _, _) = send_req(
        &app,
        "GET",
        &format!("/api/v1/items/{alice_note_id}"),
        Some(&bob_c),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, bob_search, _) =
        send_req(&app, "GET", "/api/v1/items?q=confidential", Some(&bob_c), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(bob_search.as_array().unwrap().len(), 0);

    // 5. Per-user sharing: alice shares note as 'view' and a database as 'edit' with bob
    let (status, _, _) = send_req(
        &app,
        "PUT",
        &format!("/api/v1/items/{alice_note_id}/shares"),
        Some(&alice_c),
        Some(json!({ "user_id": bob_id, "permission": "view" })),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    // Bob can read but cannot patch or delete view-only shared note
    let (status, shared_note, _) = send_req(
        &app,
        "GET",
        &format!("/api/v1/items/{alice_note_id}"),
        Some(&bob_c),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(shared_note["access_role"], "view");

    let (status, _, _) = send_req(
        &app,
        "PATCH",
        &format!("/api/v1/items/{alice_note_id}"),
        Some(&bob_c),
        Some(json!({ "title": "Tampered" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _, _) = send_req(
        &app,
        "DELETE",
        &format!("/api/v1/items/{alice_note_id}"),
        Some(&bob_c),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // Shared database with child record inheritance
    let (status, alice_db, _) = send_req(
        &app,
        "POST",
        "/api/v1/items",
        Some(&alice_c),
        Some(json!({ "type": "database", "title": "Team Tasks" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let db_id = alice_db["id"].as_str().unwrap().to_string();

    let (status, _, _) = send_req(
        &app,
        "PUT",
        &format!("/api/v1/items/{db_id}/shares"),
        Some(&alice_c),
        Some(json!({ "user_id": bob_id, "permission": "edit" })),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, bob_row, _) = send_req(
        &app,
        "POST",
        "/api/v1/items",
        Some(&bob_c),
        Some(json!({
            "type": "record",
            "title": "Bob's Task",
            "parent_id": db_id,
            "properties": { "status": "Todo" }
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(bob_row["owner_id"], alice_id);

    // 6. Anonymous public share link & strict route safety
    let (status, pub_share, _) = send_req(
        &app,
        "POST",
        &format!("/api/v1/items/{db_id}/public-share"),
        Some(&alice_c),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let token = pub_share["token"].as_str().unwrap().to_string();

    // Anonymous GET works ONLY for that exact database + its child records, with zero owner/user leakage
    let (status, anon_doc, _) = send_req(
        &app,
        "GET",
        &format!("/api/v1/public/items/{token}"),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(anon_doc["id"], db_id);
    assert_eq!(anon_doc["title"], "Team Tasks");
    assert!(anon_doc.get("owner_id").is_none());
    assert!(anon_doc.get("owner_username").is_none());
    assert_eq!(anon_doc["records"].as_array().unwrap().len(), 1);
    assert_eq!(anon_doc["records"][0]["title"], "Bob's Task");

    // Invalid token or path traversal attempts return 404; private routes stay 401
    let (status, _, _) = send_req(&app, "GET", "/api/v1/public/items/bad-token", None, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _, _) = send_req(&app, "GET", "/api/v1/items", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // Revoking public share immediately invalidates link
    let (status, _, _) = send_req(
        &app,
        "DELETE",
        &format!("/api/v1/items/{db_id}/public-share"),
        Some(&alice_c),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _, _) = send_req(
        &app,
        "GET",
        &format!("/api/v1/public/items/{token}"),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // 7. Suspending user immediately invalidates their active session
    let (status, _, _) = send_req(
        &app,
        "PATCH",
        &format!("/api/v1/admin/users/{bob_id}"),
        Some(&admin_c),
        Some(json!({ "is_active": false })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _, _) = send_req(&app, "GET", "/api/v1/items", Some(&bob_c), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn app_update_config_and_check_modes() {
    let pool = init_pool("sqlite::memory:").await.unwrap();
    let app = build_router(pool, None);

    // Setup admin + regular user
    let (status, _, admin_c) = send_req(
        &app,
        "POST",
        "/api/v1/auth/register",
        None,
        Some(json!({ "username": "admin", "password": "admin-password-1" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let admin_c = admin_c.unwrap();

    let (status, _, _) = send_req(
        &app,
        "POST",
        "/api/v1/admin/users",
        Some(&admin_c),
        Some(json!({ "username": "member", "password": "member-password-1" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, _, member_c) = send_req(
        &app,
        "POST",
        "/api/v1/auth/login",
        None,
        Some(json!({ "username": "member", "password": "member-password-1" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let member_c = member_c.unwrap();

    // Non-admin blocked from reading/updating config
    let (status, _, _) =
        send_req(&app, "GET", "/api/v1/admin/update-config", Some(&member_c), None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // Admin configures manual mode
    let fake_sha = "a".repeat(64);
    let (status, cfg, _) = send_req(
        &app,
        "PUT",
        "/api/v1/admin/update-config",
        Some(&admin_c),
        Some(json!({
            "mode": "manual",
            "manual_version_name": "0.2.0",
            "manual_version_code": 10,
            "manual_apk_url": "https://example.com/notecraft-0.2.0.apk",
            "manual_sha256": fake_sha,
            "manual_notes": "Security update",
            "mandatory": true
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(cfg["mode"], "manual");

    // Client on older version sees update_available = true
    let (status, check_old, _) =
        send_req(&app, "GET", "/api/v1/app/update?version_code=5", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(check_old["update_available"], true);
    assert_eq!(check_old["latest_version_code"], 10);
    assert_eq!(check_old["sha256"], fake_sha);
    assert_eq!(check_old["mandatory"], true);

    // Client on latest version sees update_available = false
    let (status, check_curr, _) =
        send_req(&app, "GET", "/api/v1/app/update?version_code=10", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(check_curr["update_available"], false);

    // Disabled mode returns update_available = false
    let (status, _, _) = send_req(
        &app,
        "PUT",
        "/api/v1/admin/update-config",
        Some(&admin_c),
        Some(json!({ "mode": "disabled" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, check_disabled, _) =
        send_req(&app, "GET", "/api/v1/app/update?version_code=1", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(check_disabled["update_available"], false);
}

#[tokio::test]
async fn self_service_password_change_validates_current_and_keeps_active_session() {
    let pool = init_pool("sqlite::memory:").await.unwrap();
    let app = build_router(pool, None);

    let (status, _, cookie) = send_req(
        &app,
        "POST",
        "/api/v1/auth/register",
        None,
        Some(json!({ "username": "alice", "password": "old-password-1" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let cookie = cookie.unwrap();

    // Wrong current password rejected
    let (status, _, _) = send_req(
        &app,
        "POST",
        "/api/v1/auth/password",
        Some(&cookie),
        Some(json!({ "current_password": "wrong-password", "new_password": "new-password-2" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // Valid current password updates hash and preserves current session
    let (status, _, _) = send_req(
        &app,
        "POST",
        "/api/v1/auth/password",
        Some(&cookie),
        Some(json!({ "current_password": "old-password-1", "new_password": "new-password-2" })),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, me, _) = send_req(&app, "GET", "/api/v1/auth/me", Some(&cookie), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(me["authenticated"], true);

    // Old password rejected, new password succeeds
    let (status, _, _) = send_req(
        &app,
        "POST",
        "/api/v1/auth/login",
        None,
        Some(json!({ "username": "alice", "password": "old-password-1" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, _, _) = send_req(
        &app,
        "POST",
        "/api/v1/auth/login",
        None,
        Some(json!({ "username": "alice", "password": "new-password-2" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn attachments_quotas_range_xss_and_public_share_isolation() {
    let temp_dir = std::env::temp_dir().join(format!(
        "notecraft-att-test-{}",
        uuid::Uuid::new_v4()
    ));
    let pool = init_pool("sqlite::memory:").await.unwrap();
    let app = notecraft_server::build_router_with_attachments(pool, None, temp_dir.clone());

    // Admin registers, then creates low-quota alice (1024 bytes) & bob
    let (status, _, admin_c) = send_req(
        &app,
        "POST",
        "/api/v1/auth/register",
        None,
        Some(json!({ "username": "admin", "password": "admin-password-1" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let admin_c = admin_c.unwrap();

    let (status, _, _) = send_req(
        &app,
        "POST",
        "/api/v1/admin/users",
        Some(&admin_c),
        Some(json!({ "username": "alice", "password": "alice-password-1", "quota_bytes": 1024 })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, _, _) = send_req(
        &app,
        "POST",
        "/api/v1/admin/users",
        Some(&admin_c),
        Some(json!({ "username": "bob", "password": "bob-password-1", "quota_bytes": 10240 })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    let (_, _, alice_c) = send_req(
        &app,
        "POST",
        "/api/v1/auth/login",
        None,
        Some(json!({ "username": "alice", "password": "alice-password-1" })),
    )
    .await;
    let alice_c = alice_c.unwrap();

    let (_, _, bob_c) = send_req(
        &app,
        "POST",
        "/api/v1/auth/login",
        None,
        Some(json!({ "username": "bob", "password": "bob-password-1" })),
    )
    .await;
    let bob_c = bob_c.unwrap();

    // Alice creates a note and uploads two attachments
    let (status, note_a, _) = send_req(
        &app,
        "POST",
        "/api/v1/items",
        Some(&alice_c),
        Some(json!({ "type": "note", "title": "Note A" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let note_a_id = note_a["id"].as_str().unwrap().to_string();

    let (status, note_b, _) = send_req(
        &app,
        "POST",
        "/api/v1/items",
        Some(&alice_c),
        Some(json!({ "type": "note", "title": "Note B" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let note_b_id = note_b["id"].as_str().unwrap().to_string();

    // Exceeding quota via binary attachment fails cleanly with 413
    let req = Request::builder()
        .method("POST")
        .uri("/api/v1/attachments")
        .header(COOKIE, &alice_c)
        .header("content-type", "image/png")
        .header("x-file-name", "huge.png")
        .header("x-item-id", &note_a_id)
        .body(Body::from(vec![7_u8; 1500]))
        .unwrap();
    let resp = app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::PAYLOAD_TOO_LARGE);

    // Valid upload under quota succeeds
    let payload_a = b"PNGDATA-0123456789".to_vec();
    let req = Request::builder()
        .method("POST")
        .uri("/api/v1/attachments")
        .header(COOKIE, &alice_c)
        .header("content-type", "image/png")
        .header("x-file-name", "diagram%201.png")
        .header("x-item-id", &note_a_id)
        .body(Body::from(payload_a.clone()))
        .unwrap();
    let resp = app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let att_a: Value = serde_json::from_slice(&bytes).unwrap();
    let att_a_id = att_a["id"].as_str().unwrap().to_string();
    assert_eq!(att_a["filename"], "diagram 1.png");
    assert_eq!(att_a["size_bytes"], payload_a.len() as i64);

    // Upload unsafe SVG into Note B and verify forced download + CSP sandbox
    let svg_payload = b"<svg onload=\"alert(1)\"></svg>".to_vec();
    let req = Request::builder()
        .method("POST")
        .uri("/api/v1/attachments")
        .header(COOKIE, &alice_c)
        .header("content-type", "image/svg+xml")
        .header("x-file-name", "evil.svg")
        .header("x-item-id", &note_b_id)
        .body(Body::from(svg_payload.clone()))
        .unwrap();
    let resp = app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let att_b: Value = serde_json::from_slice(&bytes).unwrap();
    let att_b_id = att_b["id"].as_str().unwrap().to_string();

    let req = Request::builder()
        .method("GET")
        .uri(format!("/api/v1/attachments/{att_b_id}"))
        .header(COOKIE, &alice_c)
        .body(Body::empty())
        .unwrap();
    let resp = app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let disp = resp.headers().get("content-disposition").unwrap().to_str().unwrap();
    assert!(disp.starts_with("attachment;"));
    assert_eq!(
        resp.headers().get("x-content-type-options").unwrap().to_str().unwrap(),
        "nosniff"
    );
    assert!(resp.headers().get("content-security-policy").is_some());

    // HTTP Range request (bytes=0-6) works cleanly for media/audio streaming
    let req = Request::builder()
        .method("GET")
        .uri(format!("/api/v1/attachments/{att_a_id}"))
        .header(COOKIE, &alice_c)
        .header("range", "bytes=0-6")
        .body(Body::empty())
        .unwrap();
    let resp = app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::PARTIAL_CONTENT);
    let range_hdr = resp.headers().get("content-range").unwrap().to_str().unwrap().to_string();
    assert_eq!(range_hdr, format!("bytes 0-6/{}", payload_a.len()));
    let slice = resp.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(slice.as_ref(), b"PNGDATA");

    // Unauthorized Bob is blocked from reading/deleting Alice's attachment
    let req = Request::builder()
        .method("GET")
        .uri(format!("/api/v1/attachments/{att_a_id}"))
        .header(COOKIE, &bob_c)
        .body(Body::empty())
        .unwrap();
    assert_eq!(app.clone().oneshot(req).await.unwrap().status(), StatusCode::FORBIDDEN);

    // Public share route safety: Note A token can fetch Note A's attachment, NEVER Note B's
    let (status, share, _) = send_req(
        &app,
        "POST",
        &format!("/api/v1/items/{note_a_id}/public-share"),
        Some(&alice_c),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let pub_token = share["token"].as_str().unwrap().to_string();

    let req = Request::builder()
        .method("GET")
        .uri(format!("/api/v1/public/items/{pub_token}/attachments/{att_a_id}"))
        .body(Body::empty())
        .unwrap();
    let resp = app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body_bytes = resp.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(body_bytes.as_ref(), payload_a.as_slice());

    // Note B's attachment must return 404 through Note A's public token!
    let req = Request::builder()
        .method("GET")
        .uri(format!("/api/v1/public/items/{pub_token}/attachments/{att_b_id}"))
        .body(Body::empty())
        .unwrap();
    assert_eq!(app.clone().oneshot(req).await.unwrap().status(), StatusCode::NOT_FOUND);

    // Deleting Note A removes Attachment A on disk and frees Alice's quota
    let (status, _, _) = send_req(
        &app,
        "DELETE",
        &format!("/api/v1/items/{note_a_id}"),
        Some(&alice_c),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, me_alice, _) = send_req(&app, "GET", "/api/v1/auth/me", Some(&alice_c), None).await;
    assert_eq!(status, StatusCode::OK);
    let used_after_delete = me_alice["user"]["used_bytes"].as_i64().unwrap();
    assert!(used_after_delete < 200);

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn folder_nesting_unparent_cycle_guard_and_safe_delete() {
    let pool = init_pool("sqlite::memory:").await.unwrap();
    let app = build_router(pool, None);

    let (status, _, admin_c) = send_req(
        &app,
        "POST",
        "/api/v1/auth/register",
        None,
        Some(json!({ "username": "owner", "password": "owner-password-1" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let c = admin_c.unwrap();

    let (status, ws, _) = send_req(
        &app,
        "POST",
        "/api/v1/items",
        Some(&c),
        Some(json!({ "type": "workspace", "title": "Engineering" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let ws_id = ws["id"].as_str().unwrap().to_string();

    let (status, folder_a, _) = send_req(
        &app,
        "POST",
        "/api/v1/items",
        Some(&c),
        Some(json!({ "type": "folder", "title": "Projects", "parent_id": ws_id })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let folder_a_id = folder_a["id"].as_str().unwrap().to_string();

    let (status, folder_b, _) = send_req(
        &app,
        "POST",
        "/api/v1/items",
        Some(&c),
        Some(json!({ "type": "folder", "title": "2026", "parent_id": folder_a_id })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let folder_b_id = folder_b["id"].as_str().unwrap().to_string();

    let (status, note, _) = send_req(
        &app,
        "POST",
        "/api/v1/items",
        Some(&c),
        Some(json!({ "type": "note", "title": "Deep Note", "parent_id": folder_b_id })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let note_id = note["id"].as_str().unwrap().to_string();

    // Explicit null clears parent_id back to root while omitted parent_id keeps current parent
    let (status, unchanged, _) = send_req(
        &app,
        "PATCH",
        &format!("/api/v1/items/{note_id}"),
        Some(&c),
        Some(json!({ "title": "Deep Note v2" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(unchanged["parent_id"], folder_b_id);

    let (status, unparented, _) = send_req(
        &app,
        "PATCH",
        &format!("/api/v1/items/{note_id}"),
        Some(&c),
        Some(json!({ "parent_id": Value::Null })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(unparented["parent_id"], Value::Null);

    // Cycle guards: self-parenting and moving parent into descendant must fail
    let (status, _, _) = send_req(
        &app,
        "PATCH",
        &format!("/api/v1/items/{folder_a_id}"),
        Some(&c),
        Some(json!({ "parent_id": folder_a_id })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, _, _) = send_req(
        &app,
        "PATCH",
        &format!("/api/v1/items/{folder_a_id}"),
        Some(&c),
        Some(json!({ "parent_id": folder_b_id })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Deleting Folder A promotes Folder B cleanly up to Workspace without deleting it
    let (status, _, _) = send_req(
        &app,
        "DELETE",
        &format!("/api/v1/items/{folder_a_id}"),
        Some(&c),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, promoted, _) = send_req(
        &app,
        "GET",
        &format!("/api/v1/items/{folder_b_id}"),
        Some(&c),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(promoted["parent_id"], ws_id);

    // Database deletion still cascades child record rows
    let (status, db, _) = send_req(
        &app,
        "POST",
        "/api/v1/items",
        Some(&c),
        Some(json!({ "type": "database", "title": "Tasks" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let db_id = db["id"].as_str().unwrap().to_string();

    let (status, rec, _) = send_req(
        &app,
        "POST",
        "/api/v1/items",
        Some(&c),
        Some(json!({ "type": "record", "title": "Row 1", "parent_id": db_id })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let rec_id = rec["id"].as_str().unwrap().to_string();

    let (status, _, _) = send_req(
        &app,
        "DELETE",
        &format!("/api/v1/items/{db_id}"),
        Some(&c),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, _, _) = send_req(
        &app,
        "GET",
        &format!("/api/v1/items/{rec_id}"),
        Some(&c),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

async fn send_desktop_req(
    app: &axum::Router,
    method: &str,
    uri: &str,
    bearer: Option<&str>,
    desktop_mode: bool,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut req_builder = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json");
    if desktop_mode {
        req_builder = req_builder.header("x-client-mode", "desktop");
    }
    if let Some(tok) = bearer {
        req_builder = req_builder.header("authorization", format!("Bearer {tok}"));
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
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let parsed = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or(Value::Null)
    };
    (status, parsed)
}

#[tokio::test]
async fn workspace_locks_desktop_tokens_recovery_and_windows_ota() {
    let pool = init_pool("sqlite::memory:").await.unwrap();
    let app = build_router(pool.clone(), None);

    // 1. Register user via browser flow (must NOT leak session token in JSON body)
    let (status, reg_browser, browser_cookie) = send_req(
        &app,
        "POST",
        "/api/v1/auth/register",
        None,
        Some(json!({ "username": "owner", "password": "OwnerAccountPassword1!" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert!(reg_browser.get("token").is_none());
    let browser_c = browser_cookie.unwrap();

    // 2. Second session simulating Windows native client using X-Client-Mode: desktop
    let (status, desktop_login) = send_desktop_req(
        &app,
        "POST",
        "/api/v1/auth/login",
        None,
        true,
        Some(json!({ "username": "owner", "password": "OwnerAccountPassword1!" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let bearer_tok = desktop_login["token"].as_str().unwrap().to_string();
    assert!(!bearer_tok.is_empty());

    // 3. Create two workspaces (ws1 & ws2) plus nested folder/note/public share in ws1
    let (status, ws1) = send_desktop_req(
        &app,
        "POST",
        "/api/v1/items",
        Some(&bearer_tok),
        true,
        Some(json!({ "type": "workspace", "title": "Finance" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let ws1_id = ws1["id"].as_str().unwrap().to_string();

    let (status, ws2) = send_desktop_req(
        &app,
        "POST",
        "/api/v1/items",
        Some(&bearer_tok),
        true,
        Some(json!({ "type": "workspace", "title": "Personal" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let ws2_id = ws2["id"].as_str().unwrap().to_string();

    let (status, folder) = send_desktop_req(
        &app,
        "POST",
        "/api/v1/items",
        Some(&bearer_tok),
        true,
        Some(json!({ "type": "folder", "title": "Tax", "parent_id": ws1_id })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let folder_id = folder["id"].as_str().unwrap().to_string();

    let (status, note1) = send_desktop_req(
        &app,
        "POST",
        "/api/v1/items",
        Some(&bearer_tok),
        true,
        Some(json!({
            "type": "note",
            "title": "Secret Return",
            "parent_id": folder_id,
            "search_text": "confidential tax numbers"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let note1_id = note1["id"].as_str().unwrap().to_string();

    let (status, pub_share) = send_desktop_req(
        &app,
        "POST",
        &format!("/api/v1/items/{note1_id}/public-share"),
        Some(&bearer_tok),
        true,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let pub_token = pub_share["token"].as_str().unwrap().to_string();

    // 4. Lock ws1 and ws2 with DIFFERENT passwords via desktop session
    let (status, lock1) = send_desktop_req(
        &app,
        "PUT",
        &format!("/api/v1/workspaces/{ws1_id}/lock"),
        Some(&bearer_tok),
        true,
        Some(json!({ "password": "ws1-pin-alpha" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(lock1["is_locked"], true);
    assert_eq!(lock1["is_unlocked"], true);

    let (status, _) = send_desktop_req(
        &app,
        "PUT",
        &format!("/api/v1/workspaces/{ws2_id}/lock"),
        Some(&bearer_tok),
        true,
        Some(json!({ "password": "ws2-pin-beta" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    // 5. Browser session (separate session token!) must see ws1 locked, hidden child items, and HTTP 423 on direct access
    let (status, browser_locks, _) =
        send_req(&app, "GET", "/api/v1/workspaces/locks", Some(&browser_c), None).await;
    assert_eq!(status, StatusCode::OK);
    let ws1_status = browser_locks
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["workspace_id"] == ws1_id)
        .unwrap();
    assert_eq!(ws1_status["is_locked"], true);
    assert_eq!(ws1_status["is_unlocked"], false);

    let (status, browser_list, _) =
        send_req(&app, "GET", "/api/v1/items", Some(&browser_c), None).await;
    assert_eq!(status, StatusCode::OK);
    let listed_ids: Vec<&str> = browser_list
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["id"].as_str().unwrap())
        .collect();
    assert!(listed_ids.contains(&ws1_id.as_str()));
    assert!(!listed_ids.contains(&folder_id.as_str()));
    assert!(!listed_ids.contains(&note1_id.as_str()));

    let (status, _, _) = send_req(
        &app,
        "GET",
        &format!("/api/v1/items/{note1_id}"),
        Some(&browser_c),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::LOCKED);

    let (status, _, _) = send_req(
        &app,
        "POST",
        "/api/v1/items",
        Some(&browser_c),
        Some(json!({ "type": "note", "title": "Bypass", "parent_id": folder_id })),
    )
    .await;
    assert_eq!(status, StatusCode::LOCKED);

    // Anonymous public share for an item inside a locked workspace must be blocked
    let (status, _, _) = send_req(
        &app,
        "GET",
        &format!("/api/v1/public/items/{pub_token}"),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::LOCKED);

    // 6. Wrong workspace password rejected on unlock; right ws1 password unlocks ws1 only
    let (status, _, _) = send_req(
        &app,
        "POST",
        &format!("/api/v1/workspaces/{ws1_id}/unlock"),
        Some(&browser_c),
        Some(json!({ "password": "ws2-pin-beta" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, unlocked, _) = send_req(
        &app,
        "POST",
        &format!("/api/v1/workspaces/{ws1_id}/unlock"),
        Some(&browser_c),
        Some(json!({ "password": "ws1-pin-alpha" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(unlocked["is_unlocked"], true);

    let (status, got_note, _) = send_req(
        &app,
        "GET",
        &format!("/api/v1/items/{note1_id}"),
        Some(&browser_c),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(got_note["title"], "Secret Return");

    // 7. Relock all clears desktop session unlocks; recovery fallback allows owner account login password
    let (status, _) = send_desktop_req(
        &app,
        "POST",
        "/api/v1/workspaces/relock-all",
        Some(&bearer_tok),
        true,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, _) = send_desktop_req(
        &app,
        "GET",
        &format!("/api/v1/items/{note1_id}"),
        Some(&bearer_tok),
        true,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::LOCKED);

    // Owner unlocks ws2 via explicit recovery mode using account password
    let (status, recovered) = send_desktop_req(
        &app,
        "POST",
        &format!("/api/v1/workspaces/{ws2_id}/unlock"),
        Some(&bearer_tok),
        true,
        Some(json!({ "password": "OwnerAccountPassword1!", "recovery": true })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(recovered["is_unlocked"], true);

    // Owner removes ws1 lock using owner account login password recovery fallback
    let (status, _, _) = send_req(
        &app,
        "DELETE",
        &format!("/api/v1/workspaces/{ws1_id}/lock"),
        Some(&browser_c),
        Some(json!({ "current_password": "OwnerAccountPassword1!" })),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    // Now anonymous public share is accessible again because ws1 is unlocked permanently
    let (status, _, _) = send_req(
        &app,
        "GET",
        &format!("/api/v1/public/items/{pub_token}"),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    // 8. Multi-platform OTA: seed desktop cache and verify ?platform=windows
    sqlx::query(
        "UPDATE desktop_update_cache SET cached_json = ?, cached_at = ? WHERE id = 1",
    )
    .bind(
        json!({
            "version_name": "0.1.0",
            "version_code": 25,
            "apk_url": "https://github.com/sahuishan01/notecraft/releases/download/desktop-v0.1.0/notecraft-desktop-setup-0.1.0.exe",
            "sha256": "b".repeat(64),
            "release_notes": "VersionCode: 25\nInitial Windows desktop release"
        })
        .to_string(),
    )
    .bind(chrono::Utc::now().timestamp_millis())
    .execute(&pool)
    .await
    .unwrap();

    let (status, win_ota, _) = send_req(
        &app,
        "GET",
        "/api/v1/app/update?platform=windows&version_code=10",
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(win_ota["update_available"], true);
    assert_eq!(win_ota["latest_version_name"], "0.1.0");
    assert_eq!(win_ota["latest_version_code"], 25);
    assert_eq!(
        win_ota["download_path"],
        "/api/v1/app/update/download?platform=windows"
    );
}
