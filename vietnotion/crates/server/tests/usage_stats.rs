//! Thống kê sử dụng (`usage_daily`): mỗi ngày, mỗi người, mỗi tính năng một dòng kèm số lần.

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

async fn call(router: &Router, method: &str, uri: &str, token: Option<&str>) -> StatusCode {
    let mut request = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json");
    if let Some(token) = token {
        request = request.header("authorization", format!("Bearer {token}"));
    }
    let body = if method == "GET" { Body::empty() } else { Body::from(json!({"title": "Sổ tay"}).to_string()) };
    router.clone().oneshot(request.body(body).unwrap()).await.unwrap().status()
}

async fn login(router: &Router, name: &str) -> String {
    let request = Request::builder()
        .method("POST")
        .uri("/api/auth/login")
        .header("content-type", "application/json")
        .body(Body::from(json!({ "subject": name }).to_string()))
        .unwrap();
    let bytes = router.clone().oneshot(request).await.unwrap().into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice::<Value>(&bytes).unwrap()["token"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn dem_nguoi_dung_theo_ngay_va_tinh_nang_khong_luu_noi_dung() {
    support::with_database(|db| async move {
        let state = AppState::new(Some(db.clone()))
            .with_auth_provider(Arc::new(DevAuthProvider::from_config(db.clone(), true).unwrap()));
        let counter = state.usage();
        let router = app(state);
        let an = login(&router, "An").await;
        let chi = login(&router, "Chi").await;
        sqlx::raw_sql(
            "INSERT INTO workspaces(name) VALUES ('Công ty');
             INSERT INTO workspace_members VALUES (1,1,'admin');
             INSERT INTO pages(workspace_id,parent_id,title,inherit_permissions,created_by)
                 VALUES (1,NULL,'Kế hoạch',true,1);",
        )
        .execute(&db)
        .await
        .unwrap();

        // An mở trang hai lần và đổi tên một lần; Chi chỉ gọi một đường đã đăng nhập.
        assert_eq!(call(&router, "GET", "/api/pages/1", Some(&an)).await, StatusCode::OK);
        assert_eq!(call(&router, "GET", "/api/pages/1", Some(&an)).await, StatusCode::OK);
        assert_eq!(call(&router, "PATCH", "/api/pages/1/title", Some(&an)).await, StatusCode::OK);
        assert_eq!(call(&router, "GET", "/api/workspaces", Some(&chi)).await, StatusCode::OK);
        // Không tính: yêu cầu thất bại, chưa đăng nhập, kiểm tra sức khoẻ.
        assert_ne!(call(&router, "GET", "/api/pages/1", Some(&chi)).await, StatusCode::OK);
        call(&router, "GET", "/api/pages/1", None).await;
        call(&router, "GET", "/api/health", Some(&an)).await;
        call(&router, "GET", "/api/workspaces", Some("phien-gia")).await;

        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM usage_daily").fetch_one(&db).await.unwrap(),
            0,
            "chưa đổ lô thì chưa ghi gì"
        );
        counter.flush(&db).await.unwrap();

        let rows: Vec<(String, String, i32, bool)> = sqlx::query_as(
            "SELECT u.subject, d.feature, d.count, d.day = (now() AT TIME ZONE 'Asia/Ho_Chi_Minh')::date
             FROM usage_daily d JOIN users u ON u.id = d.user_id ORDER BY 1, 2",
        )
        .fetch_all(&db)
        .await
        .unwrap();
        assert_eq!(
            rows,
            vec![
                ("dev:An".into(), "doc_trang".into(), 2, true),
                ("dev:An".into(), "mo_app".into(), 3, true),
                ("dev:An".into(), "soan_trang".into(), 1, true),
                ("dev:Chi".into(), "mo_app".into(), 1, true),
            ]
        );

        // Lô sau cộng dồn vào dòng đã có.
        call(&router, "GET", "/api/pages/1", Some(&an)).await;
        counter.flush(&db).await.unwrap();
        let count: i32 = sqlx::query_scalar(
            "SELECT count FROM usage_daily d JOIN users u ON u.id = d.user_id WHERE u.subject = 'dev:An' AND feature = 'doc_trang'",
        )
        .fetch_one(&db)
        .await
        .unwrap();
        assert_eq!(count, 3);

        // Bảng chỉ có ngày, người, tính năng, số lần.
        let columns: Vec<String> = sqlx::query_scalar(
            "SELECT column_name::text FROM information_schema.columns
             WHERE table_name = 'usage_daily' AND table_schema = current_schema() ORDER BY ordinal_position",
        )
        .fetch_all(&db)
        .await
        .unwrap();
        assert_eq!(columns, ["day", "user_id", "feature", "count"]);

        // Xoá tài khoản thì số liệu của người đó xoá theo.
        sqlx::query("DELETE FROM users WHERE subject = 'dev:Chi'").execute(&db).await.unwrap();
        let left: i64 = sqlx::query_scalar("SELECT count(DISTINCT user_id) FROM usage_daily").fetch_one(&db).await.unwrap();
        assert_eq!(left, 1);
    })
    .await;
}
