#![allow(non_snake_case)]
//! Quy trình phê duyệt tài liệu (NOT-21.1).

#[path = "support/databases.rs"]
mod harness;
mod support;

use axum::http::StatusCode;
use harness::{Harness, OWNER, VIEWER};
use serde_json::{json, Value};

const REVIEWER: i64 = 3;

async fn setup(pool: sqlx::PgPool) -> Harness {
    let api = Harness::new(pool).await;
    sqlx::raw_sql(
        "INSERT INTO users(subject) VALUES ('nguoi-duyet');
         INSERT INTO workspace_members VALUES (1, 3, 'member');
         INSERT INTO page_blocks (page_id, content) VALUES (1, 'Quy chế bản 1');",
    )
    .execute(&api.pool)
    .await
    .unwrap();
    api
}

async fn grant_reviewer(api: &Harness) {
    sqlx::query("INSERT INTO page_permissions VALUES (1, 3, 'viewer')").execute(&api.pool).await.unwrap();
}

async fn status(api: &Harness, user: i64) -> Value {
    let (code, body) = api.get("/api/pages/1/approval", user).await;
    assert_eq!(code, StatusCode::OK, "{body}");
    body
}

async fn submit(api: &Harness, user: i64, reviewer: i64) -> (StatusCode, Value) {
    api.post("/api/pages/1/approval", user, json!({"reviewer": reviewer})).await
}

async fn decide(api: &Harness, user: i64, decision: &str, reason: &str, signature: &str) -> (StatusCode, Value) {
    api.post("/api/pages/1/approval/decision", user, json!({"decision": decision, "reason": reason, "signature": signature})).await
}

#[tokio::test]
async fn approvals__gui_duyet_dung_nguoi_dung_quyen() {
    support::with_database(|pool| async move {
        let api = setup(pool).await;
        // Không tự duyệt tài liệu của mình.
        assert_eq!(submit(&api, VIEWER, VIEWER).await.0, StatusCode::UNPROCESSABLE_ENTITY);
        // Người duyệt chưa xem được trang thì chưa chọn được.
        let (code, body) = submit(&api, VIEWER, REVIEWER).await;
        assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        grant_reviewer(&api).await;
        assert_eq!(submit(&api, VIEWER, REVIEWER).await.0, StatusCode::OK);
        // Chỉ một yêu cầu đang chờ cho mỗi trang.
        assert_eq!(submit(&api, OWNER, REVIEWER).await.0, StatusCode::UNPROCESSABLE_ENTITY);
        // Người chỉ xem (người duyệt) không gửi duyệt được.
        assert_eq!(submit(&api, REVIEWER, OWNER).await.0, StatusCode::FORBIDDEN);

        let seen = status(&api, REVIEWER).await;
        assert_eq!(seen["current"]["reviewer"], REVIEWER);
        assert_eq!(seen["current"]["requested_by"], VIEWER);
        let (_, inbox) = api.get("/api/approvals/pending", REVIEWER).await;
        assert_eq!(inbox["approvals"][0]["page_id"], 1);
        assert!(api.get("/api/approvals/pending", OWNER).await.1["approvals"].as_array().unwrap().is_empty());
    })
    .await;
}

#[tokio::test]
async fn approvals__chi_nguoi_duoc_chi_dinh_quyet_dinh_va_tra_lai_phai_co_ly_do() {
    support::with_database(|pool| async move {
        let api = setup(pool).await;
        grant_reviewer(&api).await;
        submit(&api, VIEWER, REVIEWER).await;
        let sig = status(&api, REVIEWER).await["signature"].as_str().unwrap().to_string();

        // Chủ trang cũng không quyết thay người duyệt.
        assert_eq!(decide(&api, OWNER, "approve", "", &sig).await.0, StatusCode::FORBIDDEN);
        assert_eq!(decide(&api, VIEWER, "approve", "", &sig).await.0, StatusCode::FORBIDDEN);
        // Trả lại mà không có lý do thì không được.
        assert_eq!(decide(&api, REVIEWER, "return", "  ", &sig).await.0, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(decide(&api, REVIEWER, "tuy-y", "", &sig).await.0, StatusCode::BAD_REQUEST);

        let (code, body) = decide(&api, REVIEWER, "return", "Thiếu mục phạm vi áp dụng", &sig).await;
        assert_eq!(code, StatusCode::OK, "{body}");
        let after = status(&api, VIEWER).await;
        assert!(after["current"].is_null());
        assert_eq!(after["history"][0]["status"], "returned");
        assert_eq!(after["history"][0]["reason"], "Thiếu mục phạm vi áp dụng");
        // Không còn yêu cầu nào để quyết định.
        assert_eq!(decide(&api, REVIEWER, "approve", "", &sig).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    })
    .await;
}

#[tokio::test]
async fn approvals__chi_dong_y_duoc_ban_da_xem_va_ban_da_duyet_biet_khi_bi_sua() {
    support::with_database(|pool| async move {
        let api = setup(pool).await;
        grant_reviewer(&api).await;
        submit(&api, VIEWER, REVIEWER).await;
        let seen = status(&api, REVIEWER).await["signature"].as_str().unwrap().to_string();

        // Trang bị sửa sau khi người duyệt mở: không được đồng ý bản cũ.
        sqlx::query("UPDATE page_blocks SET content = 'Quy chế bản 2 (đã đổi)' WHERE page_id = 1").execute(&api.pool).await.unwrap();
        let (code, body) = decide(&api, REVIEWER, "approve", "", &seen).await;
        assert_eq!(code, StatusCode::CONFLICT);
        assert_eq!(body["error"], "page_changed");
        // Đọc lại bản mới rồi mới đồng ý được.
        let fresh = body["signature"].as_str().unwrap().to_string();
        assert_ne!(fresh, seen);
        assert_eq!(decide(&api, REVIEWER, "approve", "", &fresh).await.0, StatusCode::OK);
        assert_eq!(status(&api, OWNER).await["approved_and_unchanged"], true);

        // Sửa tiếp thì dấu "đã duyệt" không còn đúng với nội dung hiện tại.
        sqlx::query("UPDATE page_blocks SET content = 'Quy chế bản 3' WHERE page_id = 1").execute(&api.pool).await.unwrap();
        assert_eq!(status(&api, OWNER).await["approved_and_unchanged"], false);
    })
    .await;
}

#[tokio::test]
async fn approvals__nguoi_gui_hoac_chu_trang_rut_lai_duoc() {
    support::with_database(|pool| async move {
        let api = setup(pool).await;
        grant_reviewer(&api).await;
        submit(&api, VIEWER, REVIEWER).await;
        // Người duyệt (chỉ xem) không rút được; người gửi thì được.
        assert_eq!(api.delete("/api/pages/1/approval", REVIEWER).await.0, StatusCode::FORBIDDEN);
        assert_eq!(api.delete("/api/pages/1/approval", VIEWER).await.0, StatusCode::OK);
        assert!(status(&api, OWNER).await["current"].is_null());
        // Gửi lại được, và chủ trang rút giúp được.
        assert_eq!(submit(&api, VIEWER, REVIEWER).await.0, StatusCode::OK);
        assert_eq!(api.delete("/api/pages/1/approval", OWNER).await.0, StatusCode::OK);
        assert_eq!(status(&api, OWNER).await["history"].as_array().unwrap().len(), 2);
    })
    .await;
}
