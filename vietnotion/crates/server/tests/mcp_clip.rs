#![allow(non_snake_case)]
//! Cổng MCP và web clipper (NOT-18.1, NOT-16.1).

#[path = "support/databases.rs"]
mod harness;
mod support;

use axum::http::{Method, StatusCode};
use harness::{Harness, OWNER, VIEWER};
use serde_json::{json, Value};

async fn token(api: &Harness, user: i64, scope: &str) -> String {
    api.post("/api/tokens", user, json!({"name": "t", "scope": scope})).await.1["token"].as_str().unwrap().to_string()
}

async fn rpc(api: &Harness, token: &str, message: Value) -> (StatusCode, Value) {
    api.send_bearer(Method::POST, "/api/mcp", token, Some(message)).await
}

async fn call(api: &Harness, token: &str, tool: &str, arguments: Value) -> Value {
    let (code, reply) = rpc(api, token, json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": tool, "arguments": arguments}})).await;
    assert_eq!(code, StatusCode::OK, "{reply}");
    reply["result"].clone()
}

fn text(result: &Value) -> String {
    result["content"][0]["text"].as_str().unwrap_or_default().to_string()
}

async fn world(pool: sqlx::PgPool) -> Harness {
    let api = Harness::new(pool).await;
    sqlx::raw_sql(
        "INSERT INTO page_blocks (page_id, content, block_type, position) VALUES
            (1, 'Quy chế nghỉ phép công ty', 'paragraph', 1),
            (1, 'Liên hệ chị Lan: 0912345678', 'paragraph', 2);
         INSERT INTO pages(workspace_id, title, created_by) VALUES (1, 'Trang riêng của chủ', 1);
         INSERT INTO page_blocks (page_id, content) VALUES (2, 'bí mật');
             UPDATE pages SET member_role = NULL;",
    )
    .execute(&api.pool)
    .await
    .unwrap();
    api
}

#[tokio::test]
async fn mcp__phai_co_token_va_noi_dung_giao_thuc_dung() {
    support::with_database(|pool| async move {
        let api = world(pool).await;
        let init = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-03-26"}});
        assert_eq!(rpc(&api, "vnt_sai", init.clone()).await.0, StatusCode::UNAUTHORIZED);
        assert_eq!(api.send_full(Method::POST, "/api/mcp", None, Some(init.clone())).await.0, StatusCode::UNAUTHORIZED);

        let t = token(&api, OWNER, "read").await;
        let (code, reply) = rpc(&api, &t, init).await;
        assert_eq!(code, StatusCode::OK);
        assert_eq!(reply["result"]["protocolVersion"], "2025-03-26");
        assert_eq!(reply["result"]["serverInfo"]["name"], "vietnotion");
        let (_, list) = rpc(&api, &t, json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"})).await;
        let names: Vec<&str> = list["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["list_workspaces", "search_pages", "read_page", "create_page", "append_to_page"]);
        // Thông báo (không có id) chỉ nhận, không đáp: 202.
        let (code, _) = rpc(&api, &t, json!({"jsonrpc": "2.0", "method": "notifications/initialized"})).await;
        assert_eq!(code, StatusCode::ACCEPTED);
        let (_, bad) = rpc(&api, &t, json!({"jsonrpc": "2.0", "id": 3, "method": "khong/co"})).await;
        assert_eq!(bad["error"]["code"], -32601);
        // Không có luồng SSE.
        assert_eq!(api.send_full(Method::GET, "/api/mcp", Some(&t), None).await.0, StatusCode::METHOD_NOT_ALLOWED);
    })
    .await;
}

#[tokio::test]
async fn mcp__noi_dung_tra_cho_mo_hinh_ngoai_da_che_thong_tin_ca_nhan() {
    support::with_database(|pool| async move {
        let api = world(pool).await;
        let t = token(&api, OWNER, "read").await;
        let read = text(&call(&api, &t, "read_page", json!({"page_id": 1})).await);
        assert!(read.contains("Quy chế nghỉ phép công ty"), "{read}");
        assert!(!read.contains("0912345678"), "số điện thoại phải được che: {read}");
        assert_eq!(read.matches("# Công việc").count(), 1, "tiêu đề chỉ xuất hiện một lần: {read}");
        let found = text(&call(&api, &t, "search_pages", json!({"workspace_id": 1, "query": "nghi phep"})).await);
        assert!(found.contains("\"page_id\": 1"), "{found}");
        assert!(!found.contains("0912345678"));
    })
    .await;
}

#[tokio::test]
async fn mcp__dung_quyen_cua_chu_token_va_token_doc_khong_ghi_duoc() {
    support::with_database(|pool| async move {
        let api = world(pool).await;
        // Người dùng 2 chỉ có quyền trên trang 1: trang 2 là "không tìm thấy".
        let other = token(&api, VIEWER, "write").await;
        let denied = call(&api, &other, "read_page", json!({"page_id": 2})).await;
        assert_eq!(denied["isError"], true);
        assert!(!text(&denied).contains("bí mật"));

        let read = token(&api, OWNER, "read").await;
        let refused = call(&api, &read, "create_page", json!({"workspace_id": 1, "title": "x"})).await;
        assert_eq!(refused["isError"], true, "{refused}");
        let n: i64 = sqlx::query_scalar("SELECT count(*) FROM pages WHERE title = 'x'").fetch_one(&api.pool).await.unwrap();
        assert_eq!(n, 0);

        let write = token(&api, OWNER, "write").await;
        let made = call(&api, &write, "create_page", json!({"workspace_id": 1, "title": "Từ trợ lý", "markdown": "# Mục 1\n\n- một\n- hai"})).await;
        assert!(text(&made).contains("Đã tạo trang"), "{made}");
        let (page, ): (i64,) = sqlx::query_as("SELECT id FROM pages WHERE title = 'Từ trợ lý'").fetch_one(&api.pool).await.unwrap();
        let blocks: Vec<(String,)> = sqlx::query_as("SELECT block_type FROM page_blocks WHERE page_id = $1 ORDER BY position").bind(page).fetch_all(&api.pool).await.unwrap();
        assert_eq!(blocks.iter().map(|b| b.0.as_str()).collect::<Vec<_>>(), ["heading", "bulleted_list", "bulleted_list"]);

        let appended = call(&api, &write, "append_to_page", json!({"page_id": page, "markdown": "Thêm một đoạn"})).await;
        assert!(text(&appended).contains("Đã thêm 1 khối"), "{appended}");
        let last: (String,) = sqlx::query_as("SELECT content FROM page_blocks WHERE page_id = $1 ORDER BY position DESC LIMIT 1").bind(page).fetch_one(&api.pool).await.unwrap();
        assert_eq!(last.0, "Thêm một đoạn");

        // Việc ghi qua MCP có trong nhật ký kiểm toán, ghi rõ là qua MCP.
        let (_, audit) = api.get("/api/workspaces/1/audit", OWNER).await;
        assert!(audit["events"].as_array().unwrap().iter().any(|e| e["action"] == "create" && e["detail"]["via"] == "mcp"), "{audit}");
    })
    .await;
}

#[tokio::test]
async fn clip__luu_trang_web_kem_nguon_dung_quyen_va_cors() {
    support::with_database(|pool| async move {
        let api = world(pool).await;
        let write = token(&api, OWNER, "write").await;
        let read = token(&api, OWNER, "read").await;
        let body = json!({"workspace_id": 1, "title": "Bài báo hay", "url": "https://example.com/bai-bao?a=1", "markdown": "## Giới thiệu\n\nĐoạn đầu.\n\nĐoạn hai."});

        // Preflight của bookmarklet chạy trên trang lạ.
        let (code, headers, _) = api.send_full(Method::OPTIONS, "/api/clip", None, None).await;
        assert_eq!(code, StatusCode::NO_CONTENT);
        assert_eq!(headers["access-control-allow-origin"], "*");
        assert!(headers["access-control-allow-headers"].to_str().unwrap().contains("authorization"));

        let (code, headers, reply) = api.send_full(Method::POST, "/api/clip", Some(&write), Some(body.clone())).await;
        assert_eq!(code, StatusCode::OK, "{reply}");
        assert_eq!(headers["access-control-allow-origin"], "*");
        let page = serde_json::from_str::<Value>(&reply).unwrap()["page_id"].as_i64().unwrap();
        let blocks: Vec<(String, String)> = sqlx::query_as("SELECT block_type, content FROM page_blocks WHERE page_id = $1 ORDER BY position").bind(page).fetch_all(&api.pool).await.unwrap();
        assert_eq!(blocks[0].1, "Nguồn: https://example.com/bai-bao?a=1");
        assert_eq!(blocks[1].0, "heading");
        assert_eq!(blocks.len(), 4);

        // Lỗi cũng mang CORS để bookmarklet đọc được lý do.
        let (code, headers, _) = api.send_full(Method::POST, "/api/clip", Some(&read), Some(body.clone())).await;
        assert_eq!(code, StatusCode::FORBIDDEN);
        assert_eq!(headers["access-control-allow-origin"], "*");
        assert_eq!(api.send_full(Method::POST, "/api/clip", None, Some(body.clone())).await.0, StatusCode::UNAUTHORIZED);

        // Địa chỉ nguồn phải là http(s); quá lớn thì từ chối; người ngoài không gian không clip vào được.
        for bad in ["javascript:alert(1)", "data:text/html,x", "ftp://x.y/z", "không phải url"] {
            let mut b = body.clone();
            b["url"] = json!(bad);
            assert_eq!(api.send_full(Method::POST, "/api/clip", Some(&write), Some(b)).await.0, StatusCode::BAD_REQUEST, "{bad}");
        }
        let mut huge = body.clone();
        huge["markdown"] = json!("x".repeat(210 * 1024));
        assert_eq!(api.send_full(Method::POST, "/api/clip", Some(&write), Some(huge)).await.0, StatusCode::UNPROCESSABLE_ENTITY);
        sqlx::query("INSERT INTO users(subject) VALUES ('ngoai')").execute(&api.pool).await.unwrap();
        let outsider = token(&api, 3, "write").await;
        assert_eq!(api.send_full(Method::POST, "/api/clip", Some(&outsider), Some(body)).await.0, StatusCode::NOT_FOUND);
    })
    .await;
}
