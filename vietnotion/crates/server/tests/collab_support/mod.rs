//! Giàn kiểm dùng chung cho vùng `collaboration`: một không gian mẫu, máy khách HTTP và
//! máy khách WebSocket viết bằng Rust (không cần trình duyệt).

#![allow(dead_code)]

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use futures_util::{SinkExt, StreamExt};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use sqlx::PgPool;
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{connect_async, MaybeTlsStream, WebSocketStream};
use tower::ServiceExt;
use vietnotion_server::collab::doc::{body_of, new_doc};
use vietnotion_server::{app, auth::DevAuthProvider, AppState};
use yrs::updates::decoder::Decode;
use yrs::{Doc, GetString, ReadTxn, StateVector, Text, TextRef, Transact, Update};

/// Như `support::with_database`, nhưng pool rộng hơn: mỗi kết nối thời gian thực cần
/// lấy kết nối riêng mỗi lần kiểm lại quyền.
pub async fn with_database<F, Fut>(test: F)
where
    F: FnOnce(PgPool) -> Fut + Send + 'static,
    Fut: std::future::Future<Output = ()> + Send + 'static,
{
    let url = std::env::var("DATABASE_URL").expect("Cần DATABASE_URL để kiểm trên PostgreSQL");
    let admin = sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .connect(&url)
        .await
        .unwrap();
    let suffix: String = sqlx::query_scalar("SELECT replace(gen_random_uuid()::text, '-', '')")
        .fetch_one(&admin)
        .await
        .unwrap();
    let schema = format!("vn_test_{suffix}");
    sqlx::query(&format!("CREATE SCHEMA {schema}"))
        .execute(&admin)
        .await
        .unwrap();
    let set_path = format!("SET search_path TO {schema}");
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(16)
        .after_connect(move |conn, _| {
            let statement = set_path.clone();
            Box::pin(async move {
                sqlx::query(&statement).execute(conn).await?;
                Ok(())
            })
        })
        .connect(&url)
        .await
        .unwrap();

    let test_pool = pool.clone();
    let result = tokio::spawn(async move {
        vietnotion_server::migrations::up(&test_pool)
            .await
            .expect("chạy di trú");
        test(test_pool).await;
    })
    .await;
    pool.close().await;
    sqlx::query(&format!("DROP SCHEMA {schema} CASCADE"))
        .execute(&admin)
        .await
        .unwrap();
    result.unwrap();
}

/// Chốt chặn cho mọi lần chờ sự kiện. Chờ xong ngay khi sự kiện tới; con số này chỉ quyết
/// định sau bao lâu thì coi là hỏng, nên đặt rộng để máy CI chậm không làm bài kiểm đỏ oan.
pub const WAIT_LIMIT: Duration = Duration::from_secs(20);

/// Người dùng số 1: chủ trang.
pub const OWNER: usize = 1;
/// Người dùng số 2: có quyền sửa.
pub const EDITOR: usize = 2;
/// Người dùng số 3: chỉ có quyền xem.
pub const VIEWER: usize = 3;
/// Người dùng số 4: ngoài không gian làm việc.
pub const OUTSIDER: usize = 4;
/// Người dùng số 5: thành viên không gian nhưng không được cấp quyền trên trang.
pub const STRANGER: usize = 5;

/// Trang dùng cho mọi bài kiểm trong vùng này.
pub const PAGE: i64 = 1;

pub struct Fixture {
    pub db: PgPool,
    pub router: Router,
    pub addr: SocketAddr,
    tokens: Vec<String>,
}

impl Fixture {
    pub async fn new(db: PgPool) -> Self {
        let state = AppState::new(Some(db.clone())).with_auth_provider(Arc::new(
            DevAuthProvider::from_config(db.clone(), true).unwrap(),
        ));
        let router = app(state);

        let mut tokens = vec![String::new()];
        for name in ["chu", "bien", "xem", "ngoai", "la"] {
            tokens.push(login(&router, name).await);
        }

        sqlx::raw_sql(
            "INSERT INTO workspaces(name) VALUES ('Nhóm');
             INSERT INTO workspace_members VALUES (1,1,'admin'), (1,2,'member'), (1,3,'member'), (1,5,'member');
             INSERT INTO pages(workspace_id,parent_id,title,inherit_permissions,created_by)
                 VALUES (1,NULL,'Trang chung',true,1);
             INSERT INTO page_blocks(page_id,content) VALUES (1,'Đoạn một'),(1,'Đoạn hai');
             INSERT INTO page_permissions VALUES (1,2,'editor'), (1,3,'viewer');
             -- Kiểm quyền theo từng người: trang không mở chung cho cả không gian.
             UPDATE pages SET member_role = NULL;",
        )
        .execute(&db)
        .await
        .unwrap();

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let served = router.clone();
        tokio::spawn(async move {
            let _ = axum::serve(listener, served).await;
        });

        Self {
            db,
            router,
            addr,
            tokens,
        }
    }

    pub fn token(&self, user: usize) -> &str {
        &self.tokens[user]
    }

    pub async fn call(
        &self,
        method: &str,
        uri: &str,
        user: usize,
        payload: Option<Value>,
    ) -> (StatusCode, Value) {
        let mut request = Request::builder()
            .method(method)
            .uri(uri)
            .header("authorization", format!("Bearer {}", self.token(user)));
        let body = match payload {
            Some(payload) => {
                request = request.header("content-type", "application/json");
                Body::from(payload.to_string())
            }
            None => Body::empty(),
        };
        let response = self
            .router
            .clone()
            .oneshot(request.body(body).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let value = serde_json::from_slice(&bytes)
            .unwrap_or_else(|_| json!(String::from_utf8_lossy(&bytes)));
        (status, value)
    }

    pub async fn get(&self, uri: &str, user: usize) -> Value {
        let (status, body) = self.call("GET", uri, user, None).await;
        assert_eq!(status, StatusCode::OK, "{uri}: {body}");
        body
    }

    /// Mở một máy khách thời gian thực cho trang mẫu.
    pub async fn connect(&self, user: usize) -> Client {
        Client::connect(self.addr, PAGE, self.token(user))
            .await
            .unwrap()
    }

    /// Như `connect`, nhưng trả lại lỗi thay vì dừng bài kiểm (dùng cho cảnh bị từ chối).
    pub async fn try_connect(&self, user: usize) -> Result<Client, String> {
        Client::connect(self.addr, PAGE, self.token(user)).await
    }

    /// Đặt lại vai trò của một người trên trang mẫu.
    pub async fn set_role(&self, user: i64, role: &str) {
        sqlx::query(
            "INSERT INTO page_permissions (page_id, user_id, role) VALUES ($1, $2, $3::page_role)
             ON CONFLICT (page_id, user_id) DO UPDATE SET role = EXCLUDED.role",
        )
        .bind(PAGE)
        .bind(user)
        .bind(role)
        .execute(&self.db)
        .await
        .unwrap();
    }

    /// Thu hồi mọi quyền của một người trên trang mẫu, như người chủ vừa gỡ quyền.
    pub async fn revoke(&self, user: i64) {
        sqlx::query("DELETE FROM page_permissions WHERE page_id = $1 AND user_id = $2")
            .bind(PAGE)
            .bind(user)
            .execute(&self.db)
            .await
            .unwrap();
    }
}

async fn login(router: &Router, name: &str) -> String {
    let request = Request::builder()
        .method("POST")
        .uri("/api/auth/login")
        .header("content-type", "application/json")
        .body(Body::from(json!({"subject": name}).to_string()))
        .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    body["token"].as_str().unwrap().to_string()
}

/// Máy khách thời gian thực: giữ bản sao CRDT của riêng mình, hệt như một trình duyệt.
pub struct Client {
    socket: WebSocketStream<MaybeTlsStream<TcpStream>>,
    doc: Doc,
    text: TextRef,
    /// Đã nhận thông điệp đóng kết nối từ máy chủ chưa.
    pub closed: bool,
    /// Lý do máy chủ đưa ra khi ngắt kết nối.
    pub close_reason: Option<String>,
    /// Dấu đời tài liệu máy chủ gửi trong `sync` đầu tiên.
    pub epoch: String,
}

impl Client {
    pub async fn connect(addr: SocketAddr, page: i64, token: &str) -> Result<Self, String> {
        let url = format!("ws://{addr}/api/pages/{page}/collab/ws?token={token}");
        let (socket, _) = connect_async(url)
            .await
            .map_err(|error| error.to_string())?;
        let doc = new_doc();
        let text = body_of(&doc);
        let mut client = Self {
            socket,
            doc,
            text,
            closed: false,
            close_reason: None,
            epoch: String::new(),
        };
        // Thông điệp đầu tiên luôn là toàn bộ trạng thái tài liệu.
        let hello = client
            .recv()
            .await
            .expect("máy chủ phải gửi trạng thái đầu");
        assert_eq!(hello["type"], "sync", "{hello}");
        client.epoch = hello["epoch"].as_str().unwrap_or_default().to_string();
        Ok(client)
    }

    pub fn content(&self) -> String {
        self.text.get_string(&self.doc.transact())
    }

    /// Sửa nội dung ở phía máy khách và gửi thay đổi lên máy chủ.
    pub async fn insert(&mut self, index: usize, text: &str) {
        let update = self.insert_offline(index, text);
        self.send(json!({"type": "update", "update": BASE64.encode(update)}))
            .await;
    }

    /// Sửa nội dung mà không gửi đi, dùng để dựng tình huống mất mạng.
    pub fn insert_offline(&mut self, index: usize, text: &str) -> Vec<u8> {
        let before = self.doc.transact().state_vector();
        self.text
            .insert(&mut self.doc.transact_mut(), index as u32, text);
        self.doc.transact().encode_diff_v1(&before)
    }

    pub async fn remove(&mut self, index: usize, length: usize) {
        let before = self.doc.transact().state_vector();
        self.text
            .remove_range(&mut self.doc.transact_mut(), index as u32, length as u32);
        let update = self.doc.transact().encode_diff_v1(&before);
        self.send(json!({"type": "update", "update": BASE64.encode(update)}))
            .await;
    }

    /// Gửi toàn bộ trạng thái của mình, như một máy khách vừa nối lại sau khi mất mạng.
    pub async fn push_all(&mut self) {
        let update = self
            .doc
            .transact()
            .encode_state_as_update_v1(&StateVector::default());
        self.send(json!({"type": "update", "update": BASE64.encode(update)}))
            .await;
    }

    pub async fn cursor(&mut self, anchor: usize) {
        self.send(json!({"type": "cursor", "anchor": anchor})).await;
    }

    pub async fn composing(&mut self, active: bool) {
        self.send(json!({"type": "composing", "active": active}))
            .await;
    }

    pub async fn send(&mut self, message: Value) {
        self.socket
            .send(Message::Text(message.to_string()))
            .await
            .unwrap();
    }

    /// Đọc một thông điệp, tự gộp thay đổi vào bản sao của mình. `None` là hết thời gian chờ.
    pub async fn recv(&mut self) -> Option<Value> {
        loop {
            let next = tokio::time::timeout(Duration::from_millis(1500), self.socket.next()).await;
            let message = match next {
                Err(_) => return None,
                Ok(None) => {
                    self.closed = true;
                    return None;
                }
                Ok(Some(Err(_))) => {
                    self.closed = true;
                    return None;
                }
                Ok(Some(Ok(message))) => message,
            };
            match message {
                Message::Text(text) => {
                    let value: Value = serde_json::from_str(&text).unwrap();
                    if value["type"] == "update" || value["type"] == "sync" {
                        let bytes = BASE64.decode(value["update"].as_str().unwrap()).unwrap();
                        self.doc
                            .transact_mut()
                            .apply_update(Update::decode_v1(&bytes).unwrap())
                            .unwrap();
                    }
                    return Some(value);
                }
                Message::Close(frame) => {
                    self.closed = true;
                    self.close_reason = frame.map(|frame| frame.reason.to_string());
                    return Some(json!({"type": "closed"}));
                }
                _ => continue,
            }
        }
    }

    /// Đọc hết thông điệp đang chờ trong `millis` và trả về danh sách đã nhận.
    pub async fn drain(&mut self, millis: u64) -> Vec<Value> {
        let deadline = tokio::time::Instant::now() + Duration::from_millis(millis);
        let mut seen = Vec::new();
        while tokio::time::Instant::now() < deadline {
            let remaining = deadline - tokio::time::Instant::now();
            match tokio::time::timeout(remaining, self.socket.next()).await {
                Ok(Some(Ok(Message::Text(text)))) => {
                    let value: Value = serde_json::from_str(&text).unwrap();
                    if value["type"] == "update" {
                        let bytes = BASE64.decode(value["update"].as_str().unwrap()).unwrap();
                        self.doc
                            .transact_mut()
                            .apply_update(Update::decode_v1(&bytes).unwrap())
                            .unwrap();
                    }
                    seen.push(value);
                }
                Ok(Some(Ok(Message::Close(frame)))) => {
                    self.closed = true;
                    self.close_reason = frame.map(|frame| frame.reason.to_string());
                    seen.push(json!({"type": "closed"}));
                }
                Ok(Some(Ok(_))) => continue,
                Ok(Some(Err(_))) | Ok(None) => {
                    self.closed = true;
                    break;
                }
                Err(_) => break,
            }
        }
        seen
    }

    /// Chờ tới khi nhận được thông điệp có `type` cho trước.
    pub async fn wait_for(&mut self, kind: &str) -> Value {
        for _ in 0..40 {
            match self.recv().await {
                Some(value) if value["type"] == kind => return value,
                Some(_) => continue,
                None => break,
            }
        }
        panic!("không nhận được thông điệp {kind}");
    }

    /// Chờ tới khi nhận được một thông điệp thỏa `matches`, rồi trả về nó.
    ///
    /// Đây là chờ theo sự kiện: trả về ngay khi thông điệp tới. `WAIT_LIMIT` chỉ là chốt
    /// chặn để bài kiểm hỏng thì báo lỗi thay vì treo, không phải thời gian "đủ để máy chủ kịp".
    pub async fn wait_message(&mut self, what: &str, matches: impl Fn(&Value) -> bool) -> Value {
        let deadline = tokio::time::Instant::now() + WAIT_LIMIT;
        while tokio::time::Instant::now() < deadline && !self.closed {
            if let Some(message) = self.recv().await {
                if matches(&message) {
                    return message;
                }
            }
        }
        panic!(
            "không nhận được: {what} (nội dung hiện có: {:?})",
            self.content()
        );
    }

    /// Chờ tới khi điều kiện trên máy khách đúng (kiểm ngay trước, rồi sau mỗi thông điệp tới).
    pub async fn wait_until(&mut self, what: &str, done: impl Fn(&Client) -> bool) {
        let deadline = tokio::time::Instant::now() + WAIT_LIMIT;
        while !done(self) {
            if tokio::time::Instant::now() >= deadline || self.closed {
                panic!(
                    "không đạt được: {what} (nội dung hiện có: {:?})",
                    self.content()
                );
            }
            self.recv().await;
        }
    }

    /// Chờ tới khi nội dung chứa đủ các đoạn chữ cho trước.
    pub async fn wait_content_has(&mut self, parts: &[&str]) {
        let what = format!("nội dung chứa {parts:?}");
        self.wait_until(&what, |client| {
            let content = client.content();
            parts.iter().all(|part| content.contains(part))
        })
        .await;
    }

    pub async fn close(mut self) {
        let _ = self.socket.close(None).await;
    }
}
