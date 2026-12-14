#![allow(non_snake_case)]
//! Nhắc tên ngay trong nội dung trang (gõ `@`): thông báo nói đúng ai nhắc, mỗi người một thông báo.

#[path = "support/databases.rs"]
mod harness;
mod support;

use axum::http::StatusCode;
use harness::{Harness, OWNER, VIEWER};
use serde_json::json;

async fn world(pool: sqlx::PgPool) -> Harness {
    let api = Harness::new(pool).await;
    sqlx::raw_sql(
        "INSERT INTO users(subject) VALUES ('nguoi-xem'), ('nguoi-ngoai');
         INSERT INTO workspace_members VALUES (1, 3, 'member');
         INSERT INTO page_permissions VALUES (1, 3, 'viewer');",
    )
    .execute(&api.pool)
    .await
    .unwrap();
    api
}

#[tokio::test]
async fn mentions__nhac_ten_trong_trang_tao_mot_thong_bao_ghi_ro_nguoi_nhac() {
    support::with_database(|pool| async move {
        let api = world(pool).await;
        for _ in 0..3 {
            let (code, body) = api.post("/api/pages/1/collab/mentions", OWNER, json!({"user": VIEWER})).await;
            assert_eq!(code, StatusCode::OK, "{body}");
        }
        vietnotion_server::collab::deliver_pending(&api.pool).await.unwrap();
        let (_, inbox) = api.get("/api/notifications", VIEWER).await;
        let list = inbox["notifications"].as_array().unwrap();
        assert_eq!(list.len(), 1, "nhắc ba lần chỉ một thông báo: {inbox}");
        assert_eq!(list[0]["page_id"], 1);
        assert_eq!(list[0]["author"], "chu", "thông báo phải nói ai đã nhắc");
        assert!(list[0]["comment_id"].is_null());
    })
    .await;
}

#[tokio::test]
async fn mentions__chi_nguoi_sua_duoc_nhac_va_chi_nhac_duoc_nguoi_xem_duoc_trang() {
    support::with_database(|pool| async move {
        let api = world(pool).await;
        // Người chỉ có quyền xem không nhắc tên được.
        assert_eq!(api.post("/api/pages/1/collab/mentions", 3, json!({"user": OWNER})).await.0, StatusCode::FORBIDDEN);
        // Không nhắc được người chưa xem được trang (user 4 ngoài không gian), cũng không tự nhắc mình.
        assert_eq!(api.post("/api/pages/1/collab/mentions", OWNER, json!({"user": 4})).await.0, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(api.post("/api/pages/1/collab/mentions", OWNER, json!({"user": OWNER})).await.0, StatusCode::UNPROCESSABLE_ENTITY);
        vietnotion_server::collab::deliver_pending(&api.pool).await.unwrap();
        assert!(api.get("/api/notifications", 4).await.1["notifications"].as_array().unwrap().is_empty());
    })
    .await;
}
