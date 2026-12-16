//! Bộ khung dùng chung cho các bài kiểm nhóm `pages`: dựng ứng dụng thật trên một lược đồ
//! riêng, đăng nhập vài người dùng và gọi vào router qua HTTP như người dùng thật.
#![allow(dead_code)]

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
use vietnotion_server::{
    app,
    auth::DevAuthProvider,
    pages::{PlantUmlRenderer, UrlFetcher},
    AppState,
};

pub struct Fixture {
    pub router: Router,
    pub db: PgPool,
}

impl Fixture {
    pub async fn new(db: PgPool) -> Self {
        Self::build(db, None, None).await
    }

    pub async fn with_fetcher(db: PgPool, fetcher: Arc<dyn UrlFetcher>) -> Self {
        Self::build(db, Some(fetcher), None).await
    }

    /// Bộ dựng PlantUML giả: bài kiểm chỉ ra một lệnh ngoài, không cần cài Java.
    pub async fn with_plantuml(db: PgPool, renderer: Arc<PlantUmlRenderer>) -> Self {
        Self::build(db, None, Some(renderer)).await
    }

    async fn build(
        db: PgPool,
        fetcher: Option<Arc<dyn UrlFetcher>>,
        plantuml: Option<Arc<PlantUmlRenderer>>,
    ) -> Self {
        let state = AppState::new(Some(db.clone())).with_auth_provider(Arc::new(
            DevAuthProvider::from_config(db.clone(), true).unwrap(),
        ));
        let state = match fetcher {
            Some(fetcher) => state.with_url_fetcher(fetcher),
            None => state,
        };
        let state = match plantuml {
            Some(renderer) => state.with_plantuml(renderer),
            None => state,
        };
        Self {
            router: app(state),
            db,
        }
    }

    /// Một không gian làm việc với `members` thành viên, ai cũng là `member`.
    pub async fn workspace(&self, name: &str, members: &[i64]) -> i64 {
        let workspace: i64 =
            sqlx::query_scalar("INSERT INTO workspaces(name) VALUES ($1) RETURNING id")
                .bind(name)
                .fetch_one(&self.db)
                .await
                .unwrap();
        for member in members {
            sqlx::query("INSERT INTO workspace_members VALUES ($1, $2, 'member')")
                .bind(workspace)
                .bind(member)
                .execute(&self.db)
                .await
                .unwrap();
        }
        workspace
    }

    /// Trang ngoài cùng; người tạo thành chủ trang nhờ trigger `initial_page_owner`. Các bài kiểm
    /// quyền cần trang chỉ mở cho người được cấp, nên tắt quyền chung mặc định của không gian.
    pub async fn root_page(&self, workspace: i64, title: &str, creator: i64) -> i64 {
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO pages(workspace_id, parent_id, title, created_by)
             VALUES ($1, NULL, $2, $3) RETURNING id",
        )
        .bind(workspace)
        .bind(title)
        .bind(creator)
        .fetch_one(&self.db)
        .await
        .unwrap();
        sqlx::query("UPDATE pages SET member_role = NULL WHERE id = $1")
            .bind(id)
            .execute(&self.db)
            .await
            .unwrap();
        id
    }

    pub async fn login(&self, subject: &str) -> String {
        let (status, body) = self
            .send(
                "POST",
                "/api/auth/login",
                None,
                Some(json!({"subject": subject})),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        body["token"].as_str().unwrap().to_string()
    }

    pub async fn send(
        &self,
        method: &str,
        uri: &str,
        token: Option<&str>,
        payload: Option<Value>,
    ) -> (StatusCode, Value) {
        let mut builder = Request::builder().method(method).uri(uri);
        if let Some(token) = token {
            builder = builder.header("authorization", format!("Bearer {token}"));
        }
        let body = match &payload {
            Some(payload) => {
                builder = builder.header("content-type", "application/json");
                Body::from(payload.to_string())
            }
            None => Body::empty(),
        };
        let response = self
            .router
            .clone()
            .oneshot(builder.body(body).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let value = serde_json::from_slice(&bytes)
            .unwrap_or_else(|_| json!(String::from_utf8_lossy(&bytes)));
        (status, value)
    }

    /// Gửi nguyên byte (tải tệp lên), kèm vài tiêu đề tự chọn.
    pub async fn send_bytes(
        &self,
        uri: &str,
        token: &str,
        headers: &[(&str, &str)],
        bytes: Vec<u8>,
    ) -> (StatusCode, Value) {
        let mut builder = Request::builder()
            .method("POST")
            .uri(uri)
            .header("authorization", format!("Bearer {token}"));
        for (name, value) in headers {
            builder = builder.header(*name, *value);
        }
        let response = self
            .router
            .clone()
            .oneshot(builder.body(Body::from(bytes)).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let body = response.into_body().collect().await.unwrap().to_bytes();
        let value =
            serde_json::from_slice(&body).unwrap_or_else(|_| json!(String::from_utf8_lossy(&body)));
        (status, value)
    }

    pub async fn get(&self, uri: &str, token: &str) -> (StatusCode, Value) {
        self.send("GET", uri, Some(token), None).await
    }

    pub async fn post(&self, uri: &str, token: &str, payload: Value) -> (StatusCode, Value) {
        self.send("POST", uri, Some(token), Some(payload)).await
    }

    pub async fn patch(&self, uri: &str, token: &str, payload: Value) -> (StatusCode, Value) {
        self.send("PATCH", uri, Some(token), Some(payload)).await
    }

    pub async fn delete(&self, uri: &str, token: &str) -> (StatusCode, Value) {
        self.send("DELETE", uri, Some(token), None).await
    }

    /// Như [`Self::post`] nhưng bắt buộc thành công, trả thẳng phần thân.
    pub async fn ok(&self, method: &str, uri: &str, token: &str, payload: Value) -> Value {
        let (status, body) = self.send(method, uri, Some(token), Some(payload)).await;
        assert_eq!(status, StatusCode::OK, "{method} {uri}: {body}");
        body
    }

    pub async fn child(&self, parent: i64, token: &str, title: &str) -> i64 {
        self.ok(
            "POST",
            &format!("/api/pages/{parent}/children"),
            token,
            json!({"title": title}),
        )
        .await["id"]
            .as_i64()
            .unwrap()
    }

    pub async fn block(&self, page: i64, token: &str, payload: Value) -> i64 {
        self.ok(
            "POST",
            &format!("/api/pages/{page}/content"),
            token,
            payload,
        )
        .await["id"]
            .as_i64()
            .unwrap()
    }

    pub async fn blocks(&self, page: i64, token: &str) -> Vec<Value> {
        let (status, body) = self.get(&format!("/api/pages/{page}/content"), token).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        body["blocks"].as_array().unwrap().clone()
    }

    /// Cây con thấy được, dạng `(id, parent_id, title)`.
    pub async fn tree(&self, page: i64, token: &str) -> Vec<(i64, Option<i64>, String)> {
        let (status, body) = self.get(&format!("/api/pages/{page}/tree"), token).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        body["pages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|page| {
                (
                    page["id"].as_i64().unwrap(),
                    page["parent_id"].as_i64(),
                    page["title"].as_str().unwrap().to_string(),
                )
            })
            .collect()
    }

    /// Cấp quyền ngay tại trang này. `effective_role` dừng ở quyền gần nhất, nên đây cũng là
    /// cách hạ quyền của một người ở một trang con.
    pub async fn grant(&self, page: i64, user: i64, role: &str) {
        sqlx::query(
            "INSERT INTO page_permissions VALUES ($1, $2, $3::page_role)
             ON CONFLICT (page_id, user_id) DO UPDATE SET role = EXCLUDED.role",
        )
        .bind(page)
        .bind(user)
        .bind(role)
        .execute(&self.db)
        .await
        .unwrap();
    }

    /// Cắt trang khỏi quyền thừa hưởng và chỉ để lại chủ sở hữu trong danh sách: mọi người khác
    /// không còn vai trò nào ở trang này.
    pub async fn restrict(&self, page: i64, owner: i64) {
        sqlx::query("UPDATE pages SET inherit_permissions = false WHERE id = $1")
            .bind(page)
            .execute(&self.db)
            .await
            .unwrap();
        sqlx::query("DELETE FROM page_permissions WHERE page_id = $1 AND user_id <> $2")
            .bind(page)
            .bind(owner)
            .execute(&self.db)
            .await
            .unwrap();
        self.grant(page, owner, "owner").await;
    }

    pub async fn revoke(&self, page: i64, user: i64) {
        sqlx::query("DELETE FROM page_permissions WHERE page_id = $1 AND user_id = $2")
            .bind(page)
            .bind(user)
            .execute(&self.db)
            .await
            .unwrap();
    }
}
