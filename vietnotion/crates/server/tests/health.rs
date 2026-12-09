use http_body_util::BodyExt;
use sqlx::postgres::PgPoolOptions;
use tower::ServiceExt;
use vietnotion_server::{app, AppState};

async fn call_health(state: AppState) -> (axum::http::StatusCode, serde_json::Value) {
    let request = axum::http::Request::builder()
        .uri("/api/health")
        .body(axum::body::Body::empty())
        .unwrap();

    let response = app(state).oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    (status, body)
}

#[tokio::test]
async fn health_endpoint_returns_ok_without_database_url() {
    let (status, body) = call_health(AppState::new(None)).await;

    assert_eq!(status, axum::http::StatusCode::OK);
    assert_eq!(body["status"], "ok");
    assert_eq!(body["database"], "not_configured");
}

#[tokio::test]
async fn health_endpoint_reports_connected_database() {
    let Ok(database_url) = std::env::var("DATABASE_URL") else {
        eprintln!(
            "Bỏ qua: cần DATABASE_URL (chạy `docker compose up -d` rồi export DATABASE_URL)."
        );
        return;
    };

    let pool = PgPoolOptions::new()
        .connect_lazy(&database_url)
        .expect("tạo pool lazy không cần kết nối ngay không được lỗi");

    let (status, body) = call_health(AppState::new(Some(pool))).await;

    assert_eq!(status, axum::http::StatusCode::OK);
    assert_eq!(body["status"], "ok");
    assert_eq!(body["database"], "connected");
}
