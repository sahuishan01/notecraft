use crate::error::AppError;
use crate::models::{CreateItemInput, ListItemsQuery, SetKvInput, SetLinksInput, UpdateItemInput};
use crate::routes::attachments::{list_item_attachments, AttachmentsDir};
use crate::routes::auth::SessionContext;
use crate::routes::items::{
    create_item, delete_item, get_backlinks, get_item, list_items, set_links, update_item,
};
use crate::routes::plugins::{get_kv, list_plugins, set_kv};
use crate::routes::workspaces::{
    list_workspace_locks, relock_workspace, unlock_workspace, UnlockWorkspaceInput,
};
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::SqlitePool;

#[derive(Debug, Deserialize)]
pub struct JsonRpcRequest {
    pub jsonrpc: Option<String>,
    pub id: Option<Value>,
    pub method: String,
    #[serde(default)]
    pub params: Value,
}

#[derive(Debug, Serialize)]
struct JsonRpcResponse {
    jsonrpc: &'static str,
    id: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<JsonRpcError>,
}

#[derive(Debug, Serialize)]
struct JsonRpcError {
    code: i64,
    message: String,
}

fn ok_rpc(id: Value, result: Value) -> Response {
    Json(JsonRpcResponse {
        jsonrpc: "2.0",
        id,
        result: Some(result),
        error: None,
    })
    .into_response()
}

fn err_rpc(id: Value, code: i64, message: impl Into<String>) -> Response {
    Json(JsonRpcResponse {
        jsonrpc: "2.0",
        id,
        result: None,
        error: Some(JsonRpcError {
            code,
            message: message.into(),
        }),
    })
    .into_response()
}

fn tool_text(val: Value) -> Value {
    let text = serde_json::to_string_pretty(&val).unwrap_or_else(|_| val.to_string());
    json!({
        "content": [{ "type": "text", "text": text }],
        "structuredContent": val,
        "isError": false
    })
}

fn tool_error(err: AppError) -> Value {
    json!({
        "content": [{ "type": "text", "text": err.to_string() }],
        "isError": true
    })
}

fn mcp_tools_schema() -> Value {
    json!([
        {
            "name": "list_items",
            "description": "List notes, folders, workspaces, whiteboards, or databases visible to the authenticated user.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "type": { "type": "string", "description": "Filter by item type (note, folder, workspace, board, database)" },
                    "parent_id": { "type": "string", "description": "Filter by parent folder or workspace ID" },
                    "q": { "type": "string", "description": "Optional FTS5 search query" },
                    "include_archived": { "type": "boolean" }
                }
            }
        },
        {
            "name": "get_item",
            "description": "Get a single NoteCraft item by ID.",
            "inputSchema": {
                "type": "object",
                "required": ["id"],
                "properties": {
                    "id": { "type": "string" }
                }
            }
        },
        {
            "name": "create_item",
            "description": "Create a new note, folder, workspace, whiteboard, or database.",
            "inputSchema": {
                "type": "object",
                "required": ["type", "title"],
                "properties": {
                    "id": { "type": "string" },
                    "type": { "type": "string" },
                    "title": { "type": "string" },
                    "parent_id": { "type": ["string", "null"] },
                    "properties": { "type": "object" },
                    "content": { "type": "object" },
                    "search_text": { "type": "string" },
                    "sort_order": { "type": "integer" }
                }
            }
        },
        {
            "name": "update_item",
            "description": "Update an existing item's title, parent, properties, content, search_text, sort_order, or archive state.",
            "inputSchema": {
                "type": "object",
                "required": ["id"],
                "properties": {
                    "id": { "type": "string" },
                    "title": { "type": "string" },
                    "parent_id": { "type": ["string", "null"] },
                    "properties": { "type": "object" },
                    "content": { "type": "object" },
                    "search_text": { "type": "string" },
                    "sort_order": { "type": "integer" },
                    "is_archived": { "type": "boolean" }
                }
            }
        },
        {
            "name": "delete_item",
            "description": "Delete an item by ID.",
            "inputSchema": {
                "type": "object",
                "required": ["id"],
                "properties": {
                    "id": { "type": "string" }
                }
            }
        },
        {
            "name": "search_items",
            "description": "Full-text search across NoteCraft items.",
            "inputSchema": {
                "type": "object",
                "required": ["q"],
                "properties": {
                    "q": { "type": "string" },
                    "type": { "type": "string" }
                }
            }
        },
        {
            "name": "set_item_links",
            "description": "Replace outgoing wikilinks/relations from a source item to target item IDs.",
            "inputSchema": {
                "type": "object",
                "required": ["id", "target_ids"],
                "properties": {
                    "id": { "type": "string" },
                    "target_ids": { "type": "array", "items": { "type": "string" } },
                    "relation": { "type": "string" }
                }
            }
        },
        {
            "name": "get_item_backlinks",
            "description": "List all items that link to the given item ID.",
            "inputSchema": {
                "type": "object",
                "required": ["id"],
                "properties": {
                    "id": { "type": "string" }
                }
            }
        },
        {
            "name": "list_item_attachments",
            "description": "List binary attachments associated with an item.",
            "inputSchema": {
                "type": "object",
                "required": ["id"],
                "properties": {
                    "id": { "type": "string" }
                }
            }
        },
        {
            "name": "list_workspace_locks",
            "description": "List lock and unlock status for workspaces.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "unlock_workspace",
            "description": "Unlock a password-protected workspace for the current token/session.",
            "inputSchema": {
                "type": "object",
                "required": ["workspace_id", "password"],
                "properties": {
                    "workspace_id": { "type": "string" },
                    "password": { "type": "string" }
                }
            }
        },
        {
            "name": "relock_workspace",
            "description": "Re-lock an unlocked workspace.",
            "inputSchema": {
                "type": "object",
                "required": ["workspace_id"],
                "properties": {
                    "workspace_id": { "type": "string" }
                }
            }
        },
        {
            "name": "list_plugins",
            "description": "List NoteCraft plugin states for the authenticated user.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "get_plugin_kv",
            "description": "Read a plugin KV entry.",
            "inputSchema": {
                "type": "object",
                "required": ["plugin_id", "key"],
                "properties": {
                    "plugin_id": { "type": "string" },
                    "key": { "type": "string" }
                }
            }
        },
        {
            "name": "set_plugin_kv",
            "description": "Write a plugin KV entry.",
            "inputSchema": {
                "type": "object",
                "required": ["plugin_id", "key", "value"],
                "properties": {
                    "plugin_id": { "type": "string" },
                    "key": { "type": "string" },
                    "value": {}
                }
            }
        }
    ])
}

pub async fn handle_mcp(
    State(pool): State<SqlitePool>,
    Extension(attachments_dir): Extension<AttachmentsDir>,
    ctx: SessionContext,
    Json(req): Json<JsonRpcRequest>,
) -> Response {
    let _ = &req.jsonrpc;
    let id = match req.id {
        Some(v) => v,
        None => {
            // Notification (e.g. notifications/initialized)
            return StatusCode::ACCEPTED.into_response();
        }
    };

    match req.method.as_str() {
        "initialize" => ok_rpc(
            id,
            json!({
                "protocolVersion": "2024-11-05",
                "capabilities": {
                    "tools": {}
                },
                "serverInfo": {
                    "name": "notecraft-mcp",
                    "version": "0.3.1"
                }
            }),
        ),
        "ping" => ok_rpc(id, json!({})),
        "tools/list" => ok_rpc(id, json!({ "tools": mcp_tools_schema() })),
        "tools/call" => {
            let Some(name) = req.params.get("name").and_then(Value::as_str) else {
                return err_rpc(id, -32602, "missing params.name");
            };
            let args = req
                .params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));

            let result = dispatch_tool(pool, attachments_dir, ctx, name, args).await;
            ok_rpc(id, result)
        }
        other => err_rpc(id, -32601, format!("method not found: {other}")),
    }
}

async fn dispatch_tool(
    pool: SqlitePool,
    attachments_dir: AttachmentsDir,
    ctx: SessionContext,
    name: &str,
    args: Value,
) -> Value {
    match name {
        "list_items" | "search_items" => {
            let q: ListItemsQuery = match serde_json::from_value(args) {
                Ok(v) => v,
                Err(e) => return tool_error(AppError::BadRequest(e.to_string())),
            };
            match list_items(State(pool), ctx, Query(q)).await {
                Ok(Json(items)) => tool_text(json!({ "items": items })),
                Err(e) => tool_error(e),
            }
        }
        "get_item" => {
            let Some(id) = args.get("id").and_then(Value::as_str).map(str::to_string) else {
                return tool_error(AppError::BadRequest("missing id".into()));
            };
            match get_item(State(pool), ctx, Path(id)).await {
                Ok(Json(item)) => tool_text(json!(item)),
                Err(e) => tool_error(e),
            }
        }
        "create_item" => {
            let input: CreateItemInput = match serde_json::from_value(args) {
                Ok(v) => v,
                Err(e) => return tool_error(AppError::BadRequest(e.to_string())),
            };
            match create_item(State(pool), ctx, Json(input)).await {
                Ok((_, Json(item))) => tool_text(json!(item)),
                Err(e) => tool_error(e),
            }
        }
        "update_item" => {
            let Some(id) = args.get("id").and_then(Value::as_str).map(str::to_string) else {
                return tool_error(AppError::BadRequest("missing id".into()));
            };
            let input: UpdateItemInput = match serde_json::from_value(args) {
                Ok(v) => v,
                Err(e) => return tool_error(AppError::BadRequest(e.to_string())),
            };
            match update_item(State(pool), ctx, Path(id), Json(input)).await {
                Ok(Json(item)) => tool_text(json!(item)),
                Err(e) => tool_error(e),
            }
        }
        "delete_item" => {
            let Some(id) = args.get("id").and_then(Value::as_str).map(str::to_string) else {
                return tool_error(AppError::BadRequest("missing id".into()));
            };
            match delete_item(State(pool), Some(Extension(attachments_dir)), ctx, Path(id)).await {
                Ok(_) => tool_text(json!({ "deleted": true })),
                Err(e) => tool_error(e),
            }
        }
        "set_item_links" => {
            let Some(id) = args.get("id").and_then(Value::as_str).map(str::to_string) else {
                return tool_error(AppError::BadRequest("missing id".into()));
            };
            let input: SetLinksInput = match serde_json::from_value(args) {
                Ok(v) => v,
                Err(e) => return tool_error(AppError::BadRequest(e.to_string())),
            };
            match set_links(State(pool), ctx, Path(id), Json(input)).await {
                Ok(_) => tool_text(json!({ "updated": true })),
                Err(e) => tool_error(e),
            }
        }
        "get_item_backlinks" => {
            let Some(id) = args.get("id").and_then(Value::as_str).map(str::to_string) else {
                return tool_error(AppError::BadRequest("missing id".into()));
            };
            match get_backlinks(State(pool), ctx, Path(id)).await {
                Ok(Json(items)) => tool_text(json!({ "backlinks": items })),
                Err(e) => tool_error(e),
            }
        }
        "list_item_attachments" => {
            let Some(id) = args.get("id").and_then(Value::as_str).map(str::to_string) else {
                return tool_error(AppError::BadRequest("missing id".into()));
            };
            match list_item_attachments(State(pool), ctx, Path(id)).await {
                Ok(Json(atts)) => tool_text(json!({ "attachments": atts })),
                Err(e) => tool_error(e),
            }
        }
        "list_workspace_locks" => match list_workspace_locks(State(pool), ctx).await {
            Ok(Json(locks)) => tool_text(json!({ "workspaces": locks })),
            Err(e) => tool_error(e),
        },
        "unlock_workspace" => {
            let Some(ws_id) = args
                .get("workspace_id")
                .and_then(Value::as_str)
                .map(str::to_string)
            else {
                return tool_error(AppError::BadRequest("missing workspace_id".into()));
            };
            let input: UnlockWorkspaceInput = match serde_json::from_value(args) {
                Ok(v) => v,
                Err(e) => return tool_error(AppError::BadRequest(e.to_string())),
            };
            match unlock_workspace(State(pool), ctx, Path(ws_id), Json(input)).await {
                Ok(Json(status)) => tool_text(json!(status)),
                Err(e) => tool_error(e),
            }
        }
        "relock_workspace" => {
            let Some(ws_id) = args
                .get("workspace_id")
                .and_then(Value::as_str)
                .map(str::to_string)
            else {
                return tool_error(AppError::BadRequest("missing workspace_id".into()));
            };
            match relock_workspace(State(pool), ctx, Path(ws_id)).await {
                Ok(_) => tool_text(json!({ "relocked": true })),
                Err(e) => tool_error(e),
            }
        }
        "list_plugins" => match list_plugins(State(pool), ctx.user).await {
            Ok(Json(plugins)) => tool_text(json!({ "plugins": plugins })),
            Err(e) => tool_error(e),
        },
        "get_plugin_kv" => {
            let Some(plugin_id) = args
                .get("plugin_id")
                .and_then(Value::as_str)
                .map(str::to_string)
            else {
                return tool_error(AppError::BadRequest("missing plugin_id".into()));
            };
            let Some(key) = args.get("key").and_then(Value::as_str).map(str::to_string) else {
                return tool_error(AppError::BadRequest("missing key".into()));
            };
            match get_kv(State(pool), ctx.user, Path((plugin_id, key))).await {
                Ok(Json(val)) => tool_text(json!({ "value": val })),
                Err(e) => tool_error(e),
            }
        }
        "set_plugin_kv" => {
            let Some(plugin_id) = args
                .get("plugin_id")
                .and_then(Value::as_str)
                .map(str::to_string)
            else {
                return tool_error(AppError::BadRequest("missing plugin_id".into()));
            };
            let Some(key) = args.get("key").and_then(Value::as_str).map(str::to_string) else {
                return tool_error(AppError::BadRequest("missing key".into()));
            };
            let value = args.get("value").cloned().unwrap_or(Value::Null);
            match set_kv(
                State(pool),
                ctx.user,
                Path((plugin_id, key)),
                Json(SetKvInput { value }),
            )
            .await
            {
                Ok(_) => tool_text(json!({ "updated": true })),
                Err(e) => tool_error(e),
            }
        }
        other => tool_error(AppError::BadRequest(format!("unknown MCP tool: {other}"))),
    }
}
