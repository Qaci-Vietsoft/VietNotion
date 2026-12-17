//! Kênh thời gian thực: đồng bộ CRDT, con trỏ của nhau, và ngắt ngay khi mất quyền.

use std::sync::Arc;
use std::time::Duration;

use axum::extract::ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, HeaderValue};
use axum::response::Response;
use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use futures_util::stream::{SplitSink, StreamExt};
use futures_util::SinkExt;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgPool;
use tokio::sync::broadcast::error::RecvError;

use crate::permissions::{effective_role, PageRole};
use crate::{ApiError, AppState};

use super::doc::{paragraph_at, Event, PageDoc, Presence};
use super::versions;

/// Khoảng kiểm lại quyền của một kết nối đang mở. Chưa có kênh thông báo đổi quyền,
/// nên kết nối tự soi lại bằng đúng hàm kiểm quyền chung.
fn permission_poll() -> Duration {
    let millis = std::env::var("VIETNOTION_COLLAB_PERMISSION_POLL_MS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(500);
    Duration::from_millis(millis)
}

#[derive(Deserialize)]
pub(super) struct Handshake {
    token: Option<String>,
}

/// `GET /api/pages/:page/collab/ws`
pub(super) async fn connect(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(page): Path<i64>,
    Query(handshake): Query<Handshake>,
    upgrade: WebSocketUpgrade,
) -> Result<Response, ApiError> {
    let mut headers = headers;
    if let Some(token) = handshake.token.as_deref() {
        let value = HeaderValue::from_str(&format!("Bearer {token}"))
            .map_err(|_| ApiError::Unauthorized)?;
        headers.insert(header::AUTHORIZATION, value);
    }
    let user = state.user(&headers).await?;
    let pool = state.pool()?.clone();

    let mut tx = pool.begin().await?;
    // Nối được là phải xem được; ai không xem được thì coi như trang không tồn tại.
    let role = crate::permissions::authorize(&mut tx, page, user, PageRole::Viewer).await?;
    let name: String = sqlx::query_scalar("SELECT subject FROM users WHERE id = $1")
        .bind(user)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;

    let document = state.collab.open(&pool, page).await?;
    let connection = state.collab.next_connection();
    Ok(upgrade.on_upgrade(move |socket| {
        serve(Session {
            socket,
            pool,
            document,
            page,
            user,
            name,
            role,
            connection,
        })
    }))
}

struct Session {
    socket: WebSocket,
    pool: PgPool,
    document: Arc<PageDoc>,
    page: i64,
    user: i64,
    name: String,
    role: PageRole,
    connection: u64,
}

/// Quyền tối thiểu phải giữ được để kết nối còn sống: ai vào với quyền sửa thì mất quyền
/// sửa cũng bị ngắt, ai vào với quyền xem thì bị ngắt khi mất quyền xem.
fn required_role(initial: PageRole) -> PageRole {
    initial.min(PageRole::Editor)
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Incoming {
    /// Thay đổi nội dung, mã hóa base64 của update v1.
    Update { update: String },
    /// Vị trí con trỏ và vùng chọn, tính theo byte trong nội dung trang.
    Cursor { anchor: usize, head: Option<usize> },
    /// Bộ gõ đang ghép chữ: tạm giữ thay đổi của người khác lại.
    Composing { active: bool },
}

async fn serve(session: Session) {
    let Session {
        socket,
        pool,
        document,
        page,
        user,
        name,
        role,
        connection,
    } = session;
    let minimum = required_role(role);
    let (mut sink, mut stream) = socket.split();
    let mut events = document.subscribe();

    let hello = json!({
        "type": "sync",
        "user_id": user,
        "role": role.as_str(),
        "epoch": document.epoch(),
        "update": BASE64.encode(document.state()),
    });
    if send(&mut sink, &hello).await.is_err() {
        return;
    }
    let roster = document.set_presence(
        connection,
        Presence {
            user_id: user,
            name: name.clone(),
            anchor: 0,
            head: 0,
            block: 0,
        },
    );
    document.publish(Event::Presence(roster));

    let mut composing = false;
    let mut held: Vec<Value> = Vec::new();
    let mut watch = tokio::time::interval(permission_poll());
    watch.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

    let farewell = loop {
        tokio::select! {
            incoming = stream.next() => {
                let Some(Ok(message)) = incoming else { break None };
                match message {
                    Message::Close(_) => break None,
                    Message::Text(text) => {
                        let Ok(request) = serde_json::from_str::<Incoming>(&text) else {
                            let _ = send(&mut sink, &json!({"type": "error", "reason": "invalid_message"})).await;
                            continue;
                        };
                        match request {
                            Incoming::Update { update } => {
                                let Ok(bytes) = BASE64.decode(update) else {
                                    let _ = send(&mut sink, &json!({"type": "error", "reason": "invalid_message"})).await;
                                    continue;
                                };
                                // Mỗi thay đổi gửi lên đều kiểm quyền sửa lại, nên thay đổi
                                // gửi sau khi bị thu hồi quyền bị từ chối.
                                if !allowed(&pool, page, user, PageRole::Editor).await {
                                    let _ = send(&mut sink, &json!({"type": "error", "reason": "permission_revoked"})).await;
                                    break Some("permission_revoked");
                                }
                                match document.apply(&bytes) {
                                    Ok(false) => continue,
                                    Err(_) => {
                                        let _ = send(&mut sink, &json!({"type": "error", "reason": "invalid_update"})).await;
                                        continue;
                                    }
                                    Ok(true) => {}
                                }
                                let state = document.state();
                                if super::doc::persist(&pool, page, &state).await.is_err() {
                                    break Some("storage_error");
                                }
                                // Chép về `page_blocks` — gốc mà trình soạn thảo, tìm kiếm,
                                // Copilot đọc — để sửa ở đây hiện ra ở mọi chỗ khác.
                                if super::mirror::mirror_text(&pool, page, &document.content()).await.is_err() {
                                    break Some("storage_error");
                                }
                                // Lịch sử phiên bản không được chặn người đang gõ, nhưng lỗi
                                // ở đây từng bị bỏ im lặng nên một lần sửa rơi khỏi lịch sử
                                // mà không ai biết.
                                if let Err(error) = versions::record_page_edit(&pool, page, user).await {
                                    eprintln!("không ghi được đợt sửa của trang {page}: {error:?}");
                                }
                                document.publish(Event::Update {
                                    update: Arc::new(bytes),
                                    author: user,
                                    from: connection,
                                });
                            }
                            Incoming::Cursor { anchor, head } => {
                                let content = document.content();
                                // Vị trí rơi giữa một ký tự (máy khách tính sai) thì lùi về đầu ký tự.
                                let on_char = |at: usize| {
                                    let mut at = at.min(content.len());
                                    while !content.is_char_boundary(at) {
                                        at -= 1;
                                    }
                                    at
                                };
                                let anchor = on_char(anchor);
                                let head = on_char(head.unwrap_or(anchor));
                                let roster = document.set_presence(connection, Presence {
                                    user_id: user,
                                    name: name.clone(),
                                    anchor,
                                    head,
                                    block: paragraph_at(&content, anchor),
                                });
                                document.publish(Event::Presence(roster));
                            }
                            Incoming::Composing { active } => {
                                composing = active;
                                if !composing {
                                    // Hết ghép chữ mới áp thay đổi đã giữ lại, nên chữ đang gõ không vỡ.
                                    for message in held.drain(..) {
                                        if send(&mut sink, &message).await.is_err() {
                                            return;
                                        }
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            event = events.recv() => {
                let message = match event {
                    Ok(Event::Update { update, author, from }) if from != connection => json!({
                        "type": "update",
                        "author": author,
                        "update": BASE64.encode(update.as_slice()),
                    }),
                    Ok(Event::Presence(roster)) => json!({"type": "presence", "users": roster}),
                    Ok(Event::Left { user_id, from }) if from != connection => {
                        json!({"type": "left", "user_id": user_id})
                    }
                    Ok(_) => continue,
                    Err(RecvError::Lagged(_)) => continue,
                    Err(RecvError::Closed) => break None,
                };
                if composing {
                    held.push(message);
                } else if send(&mut sink, &message).await.is_err() {
                    break None;
                }
            }
            _ = watch.tick() => {
                if !allowed(&pool, page, user, minimum).await {
                    let _ = send(&mut sink, &json!({"type": "error", "reason": "permission_revoked"})).await;
                    break Some("permission_revoked");
                }
            }
        }
    };

    if let Some(reason) = farewell {
        let _ = sink
            .send(Message::Close(Some(CloseFrame {
                code: 4403,
                reason: reason.into(),
            })))
            .await;
    }
    let roster = document.clear_presence(connection);
    document.publish(Event::Left {
        user_id: user,
        from: connection,
    });
    document.publish(Event::Presence(roster));
}

async fn send(
    sink: &mut SplitSink<WebSocket, Message>,
    message: &Value,
) -> Result<(), axum::Error> {
    sink.send(Message::Text(message.to_string())).await
}

/// Kiểm quyền bằng đúng hàm dùng chung, trên trạng thái mới nhất của cơ sở dữ liệu.
async fn allowed(pool: &PgPool, page: i64, user: i64, minimum: PageRole) -> bool {
    let Ok(mut connection) = pool.acquire().await else {
        return false;
    };
    matches!(
        effective_role(&mut connection, page, user).await,
        Ok(Some(role)) if role >= minimum
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_editor_loses_the_connection_when_demoted_to_viewer() {
        assert_eq!(required_role(PageRole::Owner), PageRole::Editor);
        assert_eq!(required_role(PageRole::Editor), PageRole::Editor);
        assert_eq!(required_role(PageRole::Viewer), PageRole::Viewer);
    }
}
