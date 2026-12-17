//! Bộ khung dựng sẵn cho các bài kiểm của khu vực bảng dữ liệu: một workspace, hai người
//! dùng và một trang bảng, rồi gọi API thật qua router đầy đủ.

#![allow(dead_code)]

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;
use vietnotion_server::{app, auth::AuthProvider, AppState};

/// Nhận diện người dùng bằng chính mã người dùng trong tiêu đề `Authorization`, để bài
/// kiểm không phải đi qua đăng nhập.
struct TokenIsUserId;

#[axum::async_trait]
impl AuthProvider for TokenIsUserId {
    async fn login(&self, _subject: &str) -> Result<String, vietnotion_server::ApiError> {
        Err(vietnotion_server::ApiError::Unavailable)
    }

    async fn current_user(&self, token: &str) -> Result<i64, vietnotion_server::ApiError> {
        token
            .parse()
            .map_err(|_| vietnotion_server::ApiError::Unauthorized)
    }

    async fn logout(&self, _token: &str) -> Result<(), vietnotion_server::ApiError> {
        Ok(())
    }
}

pub struct Harness {
    router: axum::Router,
    pub pool: PgPool,
    /// Trang bảng dữ liệu, cũng là mã của bảng.
    pub table: i64,
}

/// Người dùng 1 là chủ trang bảng, người dùng 2 chỉ được xem.
pub const OWNER: i64 = 1;
pub const VIEWER: i64 = 2;

impl Harness {
    pub async fn new(pool: PgPool) -> Self {
        sqlx::raw_sql(
            "INSERT INTO users(subject) VALUES ('chu'), ('khach');
             INSERT INTO workspaces(name) VALUES ('Nhóm');
             INSERT INTO workspace_members VALUES (1, 1, 'admin'), (1, 2, 'member');
             INSERT INTO pages(workspace_id, title, created_by) VALUES (1, 'Công việc', 1);
             INSERT INTO page_permissions VALUES (1, 2, 'editor');
             -- Quyền theo từng người: trang không mở chung cho cả không gian.
             UPDATE pages SET member_role = NULL;",
        )
        .execute(&pool)
        .await
        .unwrap();
        let state = AppState::new(Some(pool.clone())).with_auth_provider(Arc::new(TokenIsUserId));
        Self {
            router: app(state),
            pool,
            table: 1,
        }
    }

    async fn send(
        &self,
        method: Method,
        uri: &str,
        user: i64,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let request = Request::builder()
            .method(method)
            .uri(uri)
            .header("authorization", format!("Bearer {user}"))
            .header("content-type", "application/json");
        let request = match body {
            Some(body) => request.body(Body::from(body.to_string())).unwrap(),
            None => request.body(Body::empty()).unwrap(),
        };
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        (status, value)
    }

    /// Phản hồi thô (không giả định JSON): trạng thái, tiêu đề `content-type`, thân dạng chữ.
    pub async fn get_raw(&self, uri: &str, user: i64) -> (StatusCode, String, String) {
        let request = Request::builder()
            .method(Method::GET)
            .uri(uri)
            .header("authorization", format!("Bearer {user}"))
            .body(Body::empty())
            .unwrap();
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let kind = response
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (status, kind, String::from_utf8_lossy(&bytes).into_owned())
    }

    /// Gửi với chuỗi bearer tuỳ ý (token API `vnt_…`, hoặc chuỗi sai).
    pub async fn send_bearer(&self, method: Method, uri: &str, bearer: &str, body: Option<Value>) -> (StatusCode, Value) {
        let request = Request::builder()
            .method(method)
            .uri(uri)
            .header("authorization", format!("Bearer {bearer}"))
            .header("content-type", "application/json");
        let request = match body {
            Some(body) => request.body(Body::from(body.to_string())).unwrap(),
            None => request.body(Body::empty()).unwrap(),
        };
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
    }

    /// Như `send_bearer` nhưng trả cả tiêu đề phản hồi (để kiểm CORS); `bearer = None` là không xác thực.
    pub async fn send_full(&self, method: Method, uri: &str, bearer: Option<&str>, body: Option<Value>) -> (StatusCode, axum::http::HeaderMap, String) {
        let mut request = Request::builder().method(method).uri(uri).header("content-type", "application/json");
        if let Some(bearer) = bearer {
            request = request.header("authorization", format!("Bearer {bearer}"));
        }
        let request = match body {
            Some(body) => request.body(Body::from(body.to_string())).unwrap(),
            None => request.body(Body::empty()).unwrap(),
        };
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let headers = response.headers().clone();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (status, headers, String::from_utf8_lossy(&bytes).into_owned())
    }

    /// Yêu cầu không có tiêu đề xác thực (người ngoài, như trang công khai).
    pub async fn get_anon(&self, uri: &str) -> (StatusCode, axum::http::HeaderMap, String) {
        let request = Request::builder().method(Method::GET).uri(uri).body(Body::empty()).unwrap();
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let headers = response.headers().clone();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (status, headers, String::from_utf8_lossy(&bytes).into_owned())
    }

    /// POST biểu mẫu `application/x-www-form-urlencoded` không đăng nhập (mở khoá trang công khai).
    pub async fn post_form_anon(&self, uri: &str, form: &str) -> (StatusCode, axum::http::HeaderMap, String) {
        let request = Request::builder()
            .method(Method::POST)
            .uri(uri)
            .header("content-type", "application/x-www-form-urlencoded")
            .body(Body::from(form.to_string()))
            .unwrap();
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let headers = response.headers().clone();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (status, headers, String::from_utf8_lossy(&bytes).into_owned())
    }

    pub async fn get(&self, uri: &str, user: i64) -> (StatusCode, Value) {
        self.send(Method::GET, uri, user, None).await
    }

    pub async fn send_put(&self, uri: &str, user: i64, body: Value) -> (StatusCode, Value) {
        self.send(Method::PUT, uri, user, Some(body)).await
    }

    pub async fn post(&self, uri: &str, user: i64, body: Value) -> (StatusCode, Value) {
        self.send(Method::POST, uri, user, Some(body)).await
    }

    pub async fn patch(&self, uri: &str, user: i64, body: Value) -> (StatusCode, Value) {
        self.send(Method::PATCH, uri, user, Some(body)).await
    }

    pub async fn delete(&self, uri: &str, user: i64) -> (StatusCode, Value) {
        self.send(Method::DELETE, uri, user, None).await
    }

    pub async fn ok(&self, method: Method, uri: &str, user: i64, body: Option<Value>) -> Value {
        let label = method.to_string();
        let (status, value) = self.send(method, uri, user, body).await;
        assert!(status.is_success(), "{label} {uri} -> {status}: {value}");
        value
    }

    /// Tạo bảng dữ liệu trên trang có sẵn, kèm các cột cho trước.
    pub async fn create_table(&self, columns: Value) -> Value {
        self.ok(
            Method::POST,
            "/api/pages/1/database",
            OWNER,
            Some(json!({"columns": columns})),
        )
        .await
    }

    pub async fn column(&self, table: &Value, name: &str) -> i64 {
        table["columns"]
            .as_array()
            .unwrap()
            .iter()
            .find(|column| column["name"] == name)
            .unwrap_or_else(|| panic!("không có cột {name}"))["id"]
            .as_i64()
            .unwrap()
    }

    pub async fn add_row(&self, cells: Value) -> i64 {
        self.add_titled_row("", cells).await
    }

    pub async fn add_titled_row(&self, title: &str, cells: Value) -> i64 {
        let row = self
            .ok(
                Method::POST,
                &format!("/api/databases/{}/rows", self.table),
                OWNER,
                Some(json!({"title": title, "cells": cells})),
            )
            .await;
        row["id"].as_i64().unwrap()
    }

    pub async fn create_view(&self, body: Value) -> Value {
        self.ok(
            Method::POST,
            &format!("/api/databases/{}/views", self.table),
            OWNER,
            Some(body),
        )
        .await
    }

    pub async fn view_rows(&self, view: i64, user: i64, extra: &str) -> Value {
        self.ok(
            Method::GET,
            &format!("/api/databases/{}/views/{view}/rows{extra}", self.table),
            user,
            None,
        )
        .await
    }
}

/// Giá trị một ô của hàng trong kết quả chế độ xem.
pub fn cell(rows: &Value, row: i64, column: i64) -> Option<&Value> {
    rows["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["id"].as_i64() == Some(row))
        .and_then(|item| item["cells"].get(column.to_string()))
}

pub fn ids(rows: &Value) -> Vec<i64> {
    rows["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["id"].as_i64().unwrap())
        .collect()
}

/// Giá trị một cột theo đúng thứ tự hàng trả về; `None` là ô trống.
pub fn column_values(rows: &Value, column: i64) -> Vec<Option<String>> {
    rows["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            row["cells"]
                .get(column.to_string())
                .and_then(Value::as_str)
                .map(str::to_string)
        })
        .collect()
}

pub fn titles(rows: &Value) -> Vec<String> {
    rows["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["title"].as_str().unwrap().to_string())
        .collect()
}
