#![allow(dead_code)]
//! Thế giới dùng chung cho các kịch bản kết hợp (`ket_hop_*.rs`): An (id 1, quản trị) và Bình
//! (id 2, thành viên) trong không gian "Công ty" (id 1), Copilot là mô hình giả tất định.

use std::{sync::Arc, time::Duration};

use axum::{
    body::Body,
    http::{Request, StatusCode},
    Router,
};
use http_body_util::BodyExt;
use llm_gateway::{DeterministicFakeProvider, Gateway};
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;
use vietnotion_server::{app, auth::DevAuthProvider, AppState};

pub struct World {
    pub router: Router,
    pub db: PgPool,
    pub an: String,
    pub binh: String,
}

impl World {
    pub async fn new(db: PgPool) -> Self {
        let state = AppState::new(Some(db.clone()))
            .with_auth_provider(Arc::new(DevAuthProvider::from_config(db.clone(), true).unwrap()))
            .with_model_gateway(Arc::new(Gateway::new(Arc::new(DeterministicFakeProvider), Duration::from_secs(5))));
        let router = app(state);
        let an = login(&router, "An").await;
        let binh = login(&router, "Bình").await;
        sqlx::raw_sql(
            "INSERT INTO workspaces(name) VALUES ('Công ty');
             INSERT INTO workspace_members VALUES (1, 1, 'admin'), (1, 2, 'member');",
        )
        .execute(&db)
        .await
        .unwrap();
        Self { router, db, an, binh }
    }

    pub async fn call(&self, method: &str, uri: &str, token: &str, body: Value) -> (StatusCode, Value) {
        let request = Request::builder()
            .method(method)
            .uri(uri)
            .header("content-type", "application/json")
            .header("authorization", format!("Bearer {token}"))
            .body(Body::from(if body.is_null() { String::new() } else { body.to_string() }))
            .unwrap();
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let text = String::from_utf8_lossy(&bytes).to_string();
        (status, serde_json::from_str(&text).unwrap_or(Value::String(text)))
    }

    pub async fn ok(&self, method: &str, uri: &str, token: &str, body: Value) -> Value {
        let (status, value) = self.call(method, uri, token, body).await;
        assert!(status.is_success(), "{method} {uri}: {status} {value}");
        value
    }

    pub async fn page(&self, title: &str, text: &str) -> i64 {
        let id = self.ok("POST", "/api/workspaces/1/pages", &self.an, json!({"title": title})).await["id"]
            .as_i64()
            .unwrap();
        self.ok("POST", &format!("/api/pages/{id}/content"), &self.an, json!({"type": "paragraph", "content": text}))
            .await;
        id
    }

    /// Tiêu đề các trang tìm kiếm trả về cho `token`.
    pub async fn search(&self, token: &str, q: &str) -> Vec<String> {
        let found = self.ok("GET", &format!("/api/workspaces/1/search?q={q}"), token, Value::Null).await;
        found["results"]
            .as_array()
            .unwrap()
            .iter()
            .map(|hit| hit["title"].as_str().unwrap_or_default().to_string())
            .collect()
    }

    /// Tiêu đề các nguồn Copilot đọc khi hỏi trong cả không gian.
    pub async fn copilot(&self, token: &str, question: &str) -> Vec<String> {
        let reply = self
            .ok("POST", "/api/ai/chat", token, json!({"question": question, "scope": "workspace", "workspace": 1}))
            .await;
        reply["sources"]
            .as_array()
            .unwrap()
            .iter()
            .map(|source| source["title"].as_str().unwrap().to_string())
            .collect()
    }

    pub async fn backlink_titles(&self, page: i64, token: &str) -> Vec<String> {
        let list = self.ok("GET", &format!("/api/pages/{page}/backlinks"), token, Value::Null).await;
        list.as_array().unwrap().iter().map(|p| p["title"].as_str().unwrap().to_string()).collect()
    }

    pub async fn outgoing_titles(&self, page: i64, token: &str) -> Vec<String> {
        let list = self.ok("GET", &format!("/api/pages/{page}/links"), token, Value::Null).await;
        list["links"].as_array().unwrap().iter().map(|p| p["title"].as_str().unwrap_or_default().to_string()).collect()
    }

    pub async fn root_titles(&self, token: &str) -> Vec<String> {
        let roots = self.ok("GET", "/api/workspaces/1/pages", token, Value::Null).await;
        roots["pages"].as_array().unwrap().iter().map(|p| p["title"].as_str().unwrap().to_string()).collect()
    }

    pub async fn notification_pages(&self, token: &str) -> Vec<i64> {
        let inbox = self.ok("GET", "/api/notifications", token, Value::Null).await;
        inbox["notifications"].as_array().unwrap().iter().filter_map(|n| n["page_id"].as_i64()).collect()
    }
}

pub async fn login(router: &Router, name: &str) -> String {
    let request = Request::builder()
        .method("POST")
        .uri("/api/auth/login")
        .header("content-type", "application/json")
        .body(Body::from(json!({"subject": name}).to_string()))
        .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice::<Value>(&bytes).unwrap()["token"].as_str().unwrap().to_string()
}

