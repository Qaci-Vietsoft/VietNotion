#![allow(non_snake_case)]
//! Token API cá nhân (NOT-18.1).

#[path = "support/databases.rs"]
mod harness;
mod support;

use axum::http::{Method, StatusCode};
use harness::{Harness, OWNER, VIEWER};
use serde_json::{json, Value};

async fn make(api: &Harness, user: i64, scope: &str) -> (i64, String) {
    let (code, body) = api.post("/api/tokens", user, json!({"name": "Thử", "scope": scope})).await;
    assert_eq!(code, StatusCode::OK, "{body}");
    (body["id"].as_i64().unwrap(), body["token"].as_str().unwrap().to_string())
}

async fn with(api: &Harness, method: Method, uri: &str, token: &str, body: Option<Value>) -> (StatusCode, Value) {
    api.send_bearer(method, uri, token, body).await
}

#[tokio::test]
async fn tokens__chi_luu_ma_bam_va_chi_hien_mot_lan() {
    support::with_database(|pool| async move {
        let api = Harness::new(pool).await;
        let (_, token) = make(&api, OWNER, "read").await;
        assert!(token.starts_with("vnt_") && token.len() == 4 + 64);
        // Trong cơ sở dữ liệu không có token nguyên vẹn, chỉ có mã băm.
        let plain: i64 = sqlx::query_scalar("SELECT count(*) FROM api_tokens WHERE token_hash = $1 OR prefix = $1")
            .bind(&token)
            .fetch_one(&api.pool)
            .await
            .unwrap();
        assert_eq!(plain, 0);
        // Danh sách nhận ra được token qua tiền tố, không có token hay mã băm.
        let (_, list) = api.get("/api/tokens", OWNER).await;
        let shown = list["tokens"][0].to_string();
        assert!(shown.contains(&token[..8]) && !shown.contains(&token) && !shown.contains("hash"), "{shown}");
        // Dùng token như phiên đăng nhập của chủ nó.
        assert_eq!(with(&api, Method::GET, "/api/pages/1/content", &token, None).await.0, StatusCode::OK);
        assert_eq!(with(&api, Method::GET, "/api/pages/1/content", "vnt_khong-ton-tai", None).await.0, StatusCode::UNAUTHORIZED);
    })
    .await;
}

#[tokio::test]
async fn tokens__pham_vi_doc_khong_ghi_duoc_pham_vi_ghi_thi_duoc() {
    support::with_database(|pool| async move {
        let api = Harness::new(pool).await;
        let (_, read) = make(&api, OWNER, "read").await;
        let (_, write) = make(&api, OWNER, "write").await;
        let body = json!({"type": "paragraph", "content": "qua token"});
        let (code, _) = with(&api, Method::POST, "/api/pages/1/content", &read, Some(body.clone())).await;
        assert_eq!(code, StatusCode::FORBIDDEN);
        let (code, reply) = with(&api, Method::POST, "/api/pages/1/content", &write, Some(body)).await;
        assert_eq!(code, StatusCode::OK, "{reply}");
        // Mọi cách ghi đều bị chặn với token đọc, không chỉ một tuyến.
        for (method, uri) in [(Method::PATCH, "/api/pages/1/title"), (Method::DELETE, "/api/pages/1/trash"), (Method::PUT, "/api/pages/1/permissions/2")] {
            let (code, _) = with(&api, method, uri, &read, Some(json!({"title": "x"}))).await;
            assert_eq!(code, StatusCode::FORBIDDEN, "{uri}");
        }
    })
    .await;
}

#[tokio::test]
async fn tokens__khong_tu_quan_ly_token_va_thu_hoi_co_hieu_luc_ngay() {
    support::with_database(|pool| async move {
        let api = Harness::new(pool).await;
        let (id, write) = make(&api, OWNER, "write").await;
        // Token (kể cả quyền ghi) không tạo, xem hay thu hồi token được.
        assert_eq!(with(&api, Method::POST, "/api/tokens", &write, Some(json!({"name": "x", "scope": "write"}))).await.0, StatusCode::FORBIDDEN);
        assert_eq!(with(&api, Method::GET, "/api/tokens", &write, None).await.0, StatusCode::FORBIDDEN);
        assert_eq!(with(&api, Method::DELETE, &format!("/api/tokens/{id}"), &write, None).await.0, StatusCode::FORBIDDEN);
        // Người khác không thu hồi được token của mình.
        assert_eq!(api.delete(&format!("/api/tokens/{id}"), VIEWER).await.0, StatusCode::NOT_FOUND);
        assert_eq!(api.delete(&format!("/api/tokens/{id}"), OWNER).await.0, StatusCode::OK);
        assert_eq!(with(&api, Method::GET, "/api/pages/1/content", &write, None).await.0, StatusCode::UNAUTHORIZED);
        assert!(api.get("/api/tokens", OWNER).await.1["tokens"].as_array().unwrap().is_empty());
    })
    .await;
}

#[tokio::test]
async fn tokens__hanh_dong_dung_bang_quyen_cua_chu_token() {
    support::with_database(|pool| async move {
        let api = Harness::new(pool).await;
        sqlx::raw_sql("INSERT INTO pages(workspace_id, title, created_by) VALUES (1, 'Riêng của chủ', 1);
             UPDATE pages SET member_role = NULL;").execute(&api.pool).await.unwrap();
        sqlx::query("INSERT INTO page_permissions VALUES (2, 1, 'owner')").execute(&api.pool).await.ok();
        let (_, token) = make(&api, VIEWER, "write").await;
        // Người dùng 2 chỉ có quyền trên trang 1.
        assert_eq!(with(&api, Method::GET, "/api/pages/1/content", &token, None).await.0, StatusCode::OK);
        let (code, _) = with(&api, Method::GET, "/api/pages/2/content", &token, None).await;
        assert_ne!(code, StatusCode::OK, "token không được vượt quyền của chủ");
    })
    .await;
}

#[tokio::test]
async fn tokens__gioi_han_so_token_dang_dung() {
    support::with_database(|pool| async move {
        let api = Harness::new(pool).await;
        for _ in 0..20 {
            make(&api, OWNER, "read").await;
        }
        let (code, _) = api.post("/api/tokens", OWNER, json!({"name": "thứ 21", "scope": "read"})).await;
        assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY);
        let (code, _) = api.post("/api/tokens", OWNER, json!({"name": "", "scope": "read"})).await;
        assert_eq!(code, StatusCode::BAD_REQUEST);
        let (code, _) = api.post("/api/tokens", OWNER, json!({"name": "x", "scope": "admin"})).await;
        assert_eq!(code, StatusCode::BAD_REQUEST);
    })
    .await;
}
