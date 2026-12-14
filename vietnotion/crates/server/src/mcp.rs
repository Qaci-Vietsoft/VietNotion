//! Cổng MCP (Model Context Protocol) của VietNotion (NOT-18.1): cho trợ lý AI bên ngoài (Claude
//! Desktop, IDE, tác tử) tìm, đọc và ghi trang **bằng đúng quyền của chủ token**.
//!
//! Giao thức: JSON-RPC 2.0 trên HTTP (Streamable HTTP, chế độ trả JSON thẳng, không SSE) tại
//! `POST /api/mcp`, xác thực bằng token API (`Authorization: Bearer vnt_…`).
//!
//! **Che định danh trên đường ra.** Mọi chữ do công cụ trả về (tên trang, đoạn trích, nội dung) đi qua
//! lớp che PII của sản phẩm trước khi tới mô hình bên ngoài: số căn cước, điện thoại, email… thành
//! chỗ giữ như `[SDT_1]`. Chiều ghi không khôi phục chỗ giữ — mô hình viết lại `[SDT_1]` thì trang sẽ
//! chứa đúng chữ đó, không phải số thật; mô tả công cụ nói rõ điều này.
//!
//! Công cụ ghi cần token phạm vi `write`; token `read` chỉ dùng được các công cụ đọc.

use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::post,
    Json, Router,
};
use pii_shield::{PiiShield, ShieldSession};
use serde_json::{json, Value};

use crate::{
    audit, integrations,
    search_data::retrieval::retrieve,
    tokens::{scope_of, Scope},
    ApiError, AppState,
};

const PROTOCOLS: &[&str] = &["2025-06-18", "2025-03-26", "2024-11-05"];

pub fn router() -> Router<AppState> {
    Router::new().route("/api/mcp", post(rpc).get(no_stream))
}

/// Không có luồng SSE từ máy chủ: client đọc phản hồi JSON của từng POST.
async fn no_stream() -> Response {
    StatusCode::METHOD_NOT_ALLOWED.into_response()
}

fn tools() -> Value {
    json!([
        {
            "name": "list_workspaces",
            "description": "Liệt kê các không gian làm việc VietNotion mà người dùng là thành viên.",
            "inputSchema": {"type": "object", "properties": {}}
        },
        {
            "name": "search_pages",
            "description": "Tìm trang trong một không gian bằng từ khóa (gõ không dấu cũng được). Chỉ trả các trang người dùng xem được. Thông tin cá nhân trong kết quả đã được che.",
            "inputSchema": {"type": "object", "required": ["workspace_id", "query"], "properties": {
                "workspace_id": {"type": "integer"},
                "query": {"type": "string"},
                "limit": {"type": "integer", "minimum": 1, "maximum": 20, "default": 8}
            }}
        },
        {
            "name": "read_page",
            "description": "Đọc nội dung một trang dưới dạng Markdown. Thông tin cá nhân (căn cước, điện thoại, email, tên…) đã được che thành chỗ giữ như [SDT_1].",
            "inputSchema": {"type": "object", "required": ["page_id"], "properties": {"page_id": {"type": "integer"}}}
        },
        {
            "name": "create_page",
            "description": "Tạo trang mới từ Markdown (cần token quyền ghi). Đừng viết lại các chỗ giữ như [SDT_1] vào trang: chúng không phải dữ liệu thật.",
            "inputSchema": {"type": "object", "required": ["workspace_id", "title"], "properties": {
                "workspace_id": {"type": "integer"},
                "title": {"type": "string"},
                "markdown": {"type": "string"},
                "parent_page_id": {"type": "integer"}
            }}
        },
        {
            "name": "append_to_page",
            "description": "Thêm Markdown vào cuối một trang (cần token quyền ghi và quyền sửa trang).",
            "inputSchema": {"type": "object", "required": ["page_id", "markdown"], "properties": {
                "page_id": {"type": "integer"},
                "markdown": {"type": "string"}
            }}
        }
    ])
}

/// Che định danh trong một đoạn chữ trước khi trả cho mô hình bên ngoài. Không che được thì **không
/// trả gì** (fail-closed), đúng nguyên tắc của lớp che.
fn masked(text: &str) -> Result<String, ApiError> {
    PiiShield::new()
        .mask(&mut ShieldSession::new(), text)
        .map_err(|error| ApiError::Rejected(format!("Không che được thông tin cá nhân nên không trả nội dung: {error}")))
}

fn text_result(text: String) -> Value {
    json!({"content": [{"type": "text", "text": text}]})
}

fn arg_i64(args: &Value, key: &str) -> Result<i64, ApiError> {
    args.get(key).and_then(Value::as_i64).ok_or(ApiError::InvalidInput)
}

fn arg_str<'a>(args: &'a Value, key: &str) -> Result<&'a str, ApiError> {
    args.get(key).and_then(Value::as_str).ok_or(ApiError::InvalidInput)
}

/// Lời gọi công cụ → kết quả. Lỗi nghiệp vụ trả về dạng `isError` để mô hình đọc được lý do.
async fn call_tool(state: &AppState, headers: &HeaderMap, name: &str, args: &Value) -> Result<Value, ApiError> {
    let user = state.user(headers).await?;
    let scope = scope_of(state, headers).await?;
    let pool = state.db.as_ref().ok_or(ApiError::Unavailable)?;
    let writes = matches!(name, "create_page" | "append_to_page");
    if writes && scope == Scope::Read {
        return Err(ApiError::Rejected("Token này chỉ có quyền đọc nên không dùng được công cụ ghi.".into()));
    }
    match name {
        "list_workspaces" => {
            let rows: Vec<(i64, String, String)> = sqlx::query_as(
                "SELECT w.id, w.name, m.role FROM workspaces w JOIN workspace_members m ON m.workspace_id = w.id
                  WHERE m.user_id = $1 ORDER BY w.id",
            )
            .bind(user)
            .fetch_all(pool)
            .await?;
            let list: Vec<Value> = rows.into_iter().map(|(id, name, role)| json!({"id": id, "name": name, "role": role})).collect();
            Ok(text_result(masked(&serde_json::to_string_pretty(&list).unwrap_or_default())?))
        }
        "search_pages" => {
            let workspace = arg_i64(args, "workspace_id")?;
            let query = arg_str(args, "query")?;
            let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(8).clamp(1, 20) as usize;
            let mut tx = pool.begin().await?;
            let hits = retrieve(state, &mut tx, workspace, user, query, limit).await?;
            let mut out = Vec::new();
            for hit in &hits {
                let row: Option<(String, Option<String>)> = sqlx::query_as(
                    "SELECT p.title, (SELECT b.content FROM page_blocks b WHERE b.page_id = p.id ORDER BY b.id LIMIT 1)
                       FROM pages p WHERE p.id = $1",
                )
                .bind(hit.page_id.0)
                .fetch_optional(&mut *tx)
                .await?;
                if let Some((title, excerpt)) = row {
                    out.push(json!({"page_id": hit.page_id.0, "title": title, "excerpt": excerpt}));
                }
            }
            tx.commit().await?;
            let body = if out.is_empty() { "Không tìm thấy trang nào.".to_string() } else { serde_json::to_string_pretty(&out).unwrap_or_default() };
            Ok(text_result(masked(&body)?))
        }
        "read_page" => {
            let page = arg_i64(args, "page_id")?;
            let mut tx = pool.begin().await?;
            let (workspace, title, markdown) = integrations::read_page(&mut tx, page, user).await?;
            tx.commit().await?;
            let _ = audit::emit(state, workspace, Some(page), Some(&title), user, "view", &integrations::detail("mcp"), true).await;
            // Markdown của trang đã mở đầu bằng tiêu đề; không thêm lần nữa.
            Ok(text_result(masked(&markdown)?))
        }
        "create_page" => {
            let workspace = arg_i64(args, "workspace_id")?;
            let title = arg_str(args, "title")?;
            let markdown = args.get("markdown").and_then(Value::as_str).unwrap_or("");
            let parent = args.get("parent_page_id").and_then(Value::as_i64);
            let mut tx = pool.begin().await?;
            let page = integrations::create_page(&mut tx, workspace, parent, user, title, markdown, &[]).await?;
            tx.commit().await?;
            let _ = audit::emit(state, workspace, Some(page), Some(title), user, "create", &integrations::detail("mcp"), false).await;
            Ok(text_result(format!("Đã tạo trang mã {page}.")))
        }
        "append_to_page" => {
            let page = arg_i64(args, "page_id")?;
            let markdown = arg_str(args, "markdown")?;
            let mut tx = pool.begin().await?;
            let (workspace, added) = integrations::append(&mut tx, page, user, markdown).await?;
            tx.commit().await?;
            let _ = audit::emit(state, workspace, Some(page), None, user, "edit", &integrations::detail("mcp"), true).await;
            Ok(text_result(format!("Đã thêm {added} khối vào trang {page}.")))
        }
        _ => Err(ApiError::Rejected(format!("Không có công cụ tên {name}."))),
    }
}

fn error(id: &Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

/// Một thông điệp JSON-RPC; `None` cho thông báo (không có `id`, không đáp lại).
async fn handle(state: &AppState, headers: &HeaderMap, message: &Value) -> Option<Value> {
    let method = message.get("method").and_then(Value::as_str).unwrap_or("");
    // Thông báo (không có `id`) không được đáp lại.
    let id = message.get("id").cloned()?;
    if message.get("jsonrpc") != Some(&json!("2.0")) || method.is_empty() {
        return Some(error(&id, -32600, "Yêu cầu JSON-RPC không hợp lệ"));
    }
    let params = message.get("params").cloned().unwrap_or(Value::Null);
    let reply = match method {
        "initialize" => {
            let asked = params.get("protocolVersion").and_then(Value::as_str).unwrap_or("");
            let version = PROTOCOLS.iter().find(|v| **v == asked).unwrap_or(&PROTOCOLS[0]);
            json!({
                "protocolVersion": version,
                "capabilities": {"tools": {"listChanged": false}},
                "serverInfo": {"name": "vietnotion", "version": env!("CARGO_PKG_VERSION")},
                "instructions": "VietNotion: tìm, đọc và ghi trang theo đúng quyền của chủ token. Thông tin cá nhân trong nội dung trả về đã được che thành chỗ giữ như [SDT_1]."
            })
        }
        "ping" => json!({}),
        "tools/list" => json!({"tools": tools()}),
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
            match call_tool(state, headers, name, &args).await {
                Ok(result) => result,
                // Chưa đăng nhập là lỗi giao thức; còn lại là lỗi công cụ để mô hình tự đọc và xử lý.
                Err(ApiError::Unauthorized) => return Some(error(&id, -32001, "Token không hợp lệ")),
                Err(failure) => {
                    let text = match failure {
                        ApiError::Rejected(reason) => reason,
                        ApiError::NotFound => "Không tìm thấy, hoặc bạn không có quyền xem.".into(),
                        ApiError::Forbidden => "Bạn không có quyền làm việc này.".into(),
                        ApiError::InvalidInput => "Tham số không hợp lệ.".into(),
                        _ => "Lỗi máy chủ.".into(),
                    };
                    json!({"content": [{"type": "text", "text": text}], "isError": true})
                }
            }
        }
        _ => return Some(error(&id, -32601, "Phương thức không được hỗ trợ")),
    };
    Some(json!({"jsonrpc": "2.0", "id": id, "result": reply}))
}

async fn rpc(State(state): State<AppState>, headers: HeaderMap, Json(body): Json<Value>) -> Response {
    // Phải đăng nhập mới được hỏi bất cứ gì (kể cả initialize), để người lạ không dò được máy chủ.
    if state.user(&headers).await.is_err() {
        return (StatusCode::UNAUTHORIZED, "Cần token API (Authorization: Bearer vnt_…)").into_response();
    }
    match body {
        Value::Array(batch) => {
            let mut replies = Vec::new();
            for message in &batch {
                if let Some(reply) = handle(&state, &headers, message).await {
                    replies.push(reply);
                }
            }
            if replies.is_empty() {
                StatusCode::ACCEPTED.into_response()
            } else {
                Json(Value::Array(replies)).into_response()
            }
        }
        message => match handle(&state, &headers, &message).await {
            Some(reply) => Json(reply).into_response(),
            None => StatusCode::ACCEPTED.into_response(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_has_a_description_and_an_object_schema() {
        for tool in tools().as_array().unwrap() {
            assert!(tool["description"].as_str().is_some_and(|d| d.len() > 20), "{tool}");
            assert_eq!(tool["inputSchema"]["type"], "object");
        }
    }

    #[test]
    fn outgoing_text_hides_personal_identifiers() {
        let out = masked("Liên hệ 0912345678 hoặc an.nguyen@example.com").unwrap();
        assert!(!out.contains("0912345678") && !out.contains("an.nguyen@example.com"), "{out}");
    }
}
