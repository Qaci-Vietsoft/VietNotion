//! Đổi tên trang (`PATCH /api/pages/:page/title`): cần quyền sửa, tên không được rỗng.

mod support;

use std::sync::Arc;

use axum::{
    body::Body,
    http::{Request, StatusCode},
    Router,
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;
use vietnotion_server::{app, auth::DevAuthProvider, AppState};

async fn call(
    router: &Router,
    method: &str,
    uri: &str,
    token: &str,
    body: Value,
) -> (StatusCode, String) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {token}"))
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8(bytes.to_vec()).unwrap())
}

async fn login(router: &Router, name: &str) -> String {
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
    serde_json::from_slice::<Value>(&bytes).unwrap()["token"]
        .as_str()
        .unwrap()
        .to_string()
}

#[tokio::test]
async fn nguoi_sua_doi_duoc_ten_nguoi_xem_thi_khong() {
    support::with_database(|db| async move {
        let state = AppState::new(Some(db.clone())).with_auth_provider(Arc::new(
            DevAuthProvider::from_config(db.clone(), true).unwrap(),
        ));
        let router = app(state);
        let owner = login(&router, "An").await;
        let viewer = login(&router, "Chi").await;
        sqlx::raw_sql(
            "INSERT INTO workspaces(name) VALUES ('Công ty');
             INSERT INTO workspace_members VALUES (1,1,'admin'), (1,2,'member');
             INSERT INTO pages(workspace_id,parent_id,title,inherit_permissions,created_by)
                 VALUES (1,NULL,'Không tên',true,1);
             INSERT INTO page_permissions VALUES (1,2,'viewer');
             UPDATE pages SET member_role = NULL;",
        )
        .execute(&db)
        .await
        .unwrap();

        let (status, body) = call(
            &router,
            "PATCH",
            "/api/pages/1/title",
            &owner,
            json!({"title": "  Kế hoạch quý 1  "}),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let title: String = sqlx::query_scalar("SELECT title FROM pages WHERE id = 1")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(title, "Kế hoạch quý 1", "bỏ khoảng trắng hai đầu");

        let (status, _) = call(
            &router,
            "PATCH",
            "/api/pages/1/title",
            &viewer,
            json!({"title": "Đổi trộm"}),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);

        let (status, _) = call(
            &router,
            "PATCH",
            "/api/pages/1/title",
            &owner,
            json!({"title": "   "}),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    })
    .await;
}
