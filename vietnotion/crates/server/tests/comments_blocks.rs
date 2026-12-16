//! Nhận xét neo theo khối và chuông thông báo (WBS C-1, C-4).
//!
//! Neo theo vị trí trong tài liệu cùng sửa giữ nguyên và có bài kiểm riêng
//! (`collaboration_comments_mentions`); ở đây là cách neo giao diện dùng: theo id khối.

mod support;

use std::sync::Arc;

use axum::{
    body::Body,
    http::{Request, StatusCode},
    Router,
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;
use vietnotion_server::{app, auth::DevAuthProvider, collab, AppState};

async fn call(
    router: &Router,
    method: &str,
    uri: &str,
    token: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {token}"))
        .body(Body::from(body.map(|b| b.to_string()).unwrap_or_default()))
        .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn login(router: &Router, name: &str) -> String {
    let (_, body) = {
        let request = Request::builder()
            .method("POST")
            .uri("/api/auth/login")
            .header("content-type", "application/json")
            .body(Body::from(json!({ "subject": name }).to_string()))
            .unwrap();
        let bytes = router
            .clone()
            .oneshot(request)
            .await
            .unwrap()
            .into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes();
        ((), serde_json::from_slice::<Value>(&bytes).unwrap())
    };
    body["token"].as_str().unwrap().to_string()
}

struct Fixture {
    db: PgPool,
    router: Router,
    an: String,
    binh: String,
}

/// Trang 1 (An chủ, Bình nhận xét được) có hai khối 1, 2; trang 2 có khối 3.
async fn fixture(db: PgPool) -> Fixture {
    let state = AppState::new(Some(db.clone())).with_auth_provider(Arc::new(
        DevAuthProvider::from_config(db.clone(), true).unwrap(),
    ));
    let router = app(state);
    let an = login(&router, "An").await;
    let binh = login(&router, "Bình").await;
    sqlx::raw_sql(
        "INSERT INTO workspaces(name) VALUES ('Công ty');
         INSERT INTO workspace_members VALUES (1,1,'admin'), (1,2,'member');
         INSERT INTO pages(workspace_id,parent_id,title,inherit_permissions,created_by) VALUES
             (1,NULL,'Kế hoạch',true,1), (1,NULL,'Trang khác',true,1);
         INSERT INTO page_permissions VALUES (1,2,'commenter');
         INSERT INTO page_blocks(page_id,content,block_type,position) VALUES
             (1,'Mục tiêu quý 1','paragraph',1), (1,'Ngân sách dự kiến','paragraph',2),
             (2,'Khối của trang khác','paragraph',1);
             UPDATE pages SET member_role = NULL;",
    )
    .execute(&db)
    .await
    .unwrap();
    Fixture {
        db,
        router,
        an,
        binh,
    }
}

#[tokio::test]
async fn nhan_xet_neo_theo_khoi_va_con_doc_duoc_khi_khoi_bi_xoa() {
    support::with_database(|db| async move {
        let f = fixture(db).await;
        let uri = "/api/pages/1/collab/comments";
        let (status, body) = call(
            &f.router,
            "POST",
            uri,
            &f.binh,
            Some(json!({"content": "Số này đã duyệt chưa?", "block_id": 2})),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["anchor_text"], json!("Ngân sách dự kiến"));

        let (_, list) = call(&f.router, "GET", uri, &f.an, None).await;
        let comment = &list["comments"][0];
        assert_eq!(comment["block_id"], json!(2));
        assert_eq!(comment["author_name"], json!("Bình"));
        assert_eq!(comment["anchor_lost"], json!(false));

        // Xoá khối: nhận xét vẫn đọc được, đoạn trích còn, và báo là đã mất chỗ neo.
        let (status, _) = call(&f.router, "DELETE", "/api/pages/1/content/2", &f.an, None).await;
        assert_eq!(status, StatusCode::OK);
        let (_, list) = call(&f.router, "GET", uri, &f.an, None).await;
        let comment = &list["comments"][0];
        assert_eq!(comment["block_id"], Value::Null);
        assert_eq!(comment["anchor_lost"], json!(true));
        assert_eq!(comment["anchor_text"], json!("Ngân sách dự kiến"));
    })
    .await;
}

#[tokio::test]
async fn khong_neo_duoc_vao_khoi_cua_trang_khac() {
    support::with_database(|db| async move {
        let f = fixture(db).await;
        let (status, _) = call(
            &f.router,
            "POST",
            "/api/pages/1/collab/comments",
            &f.an,
            Some(json!({"content": "Thử", "block_id": 3})),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    })
    .await;
}

#[tokio::test]
async fn chuong_thong_bao_dem_chua_doc_va_mo_la_da_doc() {
    support::with_database(|db| async move {
        let f = fixture(db).await;
        let (status, body) = call(
            &f.router,
            "POST",
            "/api/pages/1/collab/comments",
            &f.an,
            Some(json!({"content": "Bình xem giúp mục tiêu", "block_id": 1, "mentions": [2]})),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        collab::deliver_pending(&f.db).await.unwrap();

        let (_, inbox) = call(&f.router, "GET", "/api/notifications", &f.binh, None).await;
        assert_eq!(inbox["unread"], json!(1), "{inbox}");
        let item = &inbox["notifications"][0];
        assert_eq!(item["page_title"], json!("Kế hoạch"));
        assert_eq!(item["author"], json!("An"));
        assert_eq!(item["excerpt"], json!("Bình xem giúp mục tiêu"));

        let id = item["id"].as_i64().unwrap();
        let (status, _) = call(
            &f.router,
            "GET",
            &format!("/api/notifications/{id}"),
            &f.binh,
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let (_, inbox) = call(&f.router, "GET", "/api/notifications", &f.binh, None).await;
        assert_eq!(inbox["unread"], json!(0));
        assert_eq!(inbox["notifications"][0]["read"], json!(true));
    })
    .await;
}

#[tokio::test]
async fn mat_quyen_xem_trang_thi_thong_bao_cu_khong_con_lo_ten_trang() {
    support::with_database(|db| async move {
        let f = fixture(db).await;
        call(
            &f.router,
            "POST",
            "/api/pages/1/collab/comments",
            &f.an,
            Some(json!({"content": "Nhắc Bình", "block_id": 1, "mentions": [2]})),
        )
        .await;
        collab::deliver_pending(&f.db).await.unwrap();
        let (status, _) = call(
            &f.router,
            "DELETE",
            "/api/pages/1/permissions/2",
            &f.an,
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let (_, inbox) = call(&f.router, "GET", "/api/notifications", &f.binh, None).await;
        assert_eq!(
            inbox["count"],
            json!(0),
            "thông báo của trang đã mất quyền vẫn hiện: {inbox}"
        );
    })
    .await;
}
