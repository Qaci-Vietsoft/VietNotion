//! Dịch vụ AI người dùng tự nhập khoá (Claude, OpenAI, Gemini): máy chủ chỉ nhận ba dịch vụ cố định,
//! từ chối khoá hay tên mô hình không hợp lệ trước khi gọi ra ngoài, và không bao giờ nhắc lại khoá
//! trong câu trả lời. Không bài nào ở đây gọi mạng thật.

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

async fn ask(router: &Router, token: &str, ai: &[(&str, &str)]) -> (StatusCode, String) {
    let mut request = Request::builder()
        .method("POST")
        .uri("/api/ai/chat")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {token}"));
    for (name, value) in ai {
        request = request.header(*name, *value);
    }
    let body = json!({"question": "Quy trình nghỉ phép thế nào?", "scope": "workspace", "workspace": 1});
    let response = router.clone().oneshot(request.body(Body::from(body.to_string())).unwrap()).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8_lossy(&bytes).into_owned())
}

#[tokio::test]
async fn khoa_rieng_sai_hay_thieu_thi_tu_choi_truoc_khi_goi_ra_ngoai() {
    support::with_database(|db| async move {
        // Máy chủ không cấu hình mô hình mặc định nào.
        let state = AppState::new(Some(db.clone()))
            .with_auth_provider(Arc::new(DevAuthProvider::from_config(db.clone(), true).unwrap()));
        let router = app(state);
        let token = login(&router, "An").await;
        let key = "sk-bi-mat-0123456789abcdef";

        // Không chọn dịch vụ riêng, máy chủ lại không có mô hình: chưa dùng được AI.
        let (status, _) = ask(&router, &token, &[]).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);

        // Dịch vụ lạ (kể cả một địa chỉ): từ chối, không có cách nào trỏ máy chủ tới nơi khác.
        for vendor in ["mistral", "https://evil.example/v1"] {
            let (status, body) = ask(
                &router,
                &token,
                &[("x-vietnotion-ai-vendor", vendor), ("x-vietnotion-ai-model", "m"), ("x-vietnotion-ai-key", key)],
            )
            .await;
            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{vendor}");
            assert!(body.contains("Claude, OpenAI hoặc Gemini"), "{body}");
        }

        // Thiếu khoá.
        let (status, body) = ask(
            &router,
            &token,
            &[("x-vietnotion-ai-vendor", "anthropic"), ("x-vietnotion-ai-model", "claude-sonnet-5-5")],
        )
        .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert!(body.contains("Chưa nhập khoá API cho Claude"), "{body}");

        // Tên mô hình có ký tự lạ: từ chối, và câu trả lời không nhắc lại khoá.
        let (status, body) = ask(
            &router,
            &token,
            &[("x-vietnotion-ai-vendor", "openai"), ("x-vietnotion-ai-model", "../v1/files"), ("x-vietnotion-ai-key", key)],
        )
        .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert!(body.contains("tên mô hình không hợp lệ"), "{body}");
        assert!(!body.contains(key));

        // Khoá quá ngắn.
        let (status, body) = ask(
            &router,
            &token,
            &[("x-vietnotion-ai-vendor", "gemini"), ("x-vietnotion-ai-model", "gemini-3.8-flash"), ("x-vietnotion-ai-key", "abc")],
        )
        .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert!(body.contains("khoá API không hợp lệ"), "{body}");
    })
    .await;
}
