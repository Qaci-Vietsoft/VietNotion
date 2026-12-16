//! Thông báo: hộp thư đi ghi cùng giao dịch với nhận xét, tiến trình nền lấy việc bằng
//! `FOR UPDATE SKIP LOCKED`, và khóa sự kiện duy nhất chặn gửi trùng khi chạy lại.

use std::time::Duration;

use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::Json;
use serde_json::{json, Value};
use sqlx::{PgPool, Postgres, Transaction};

use crate::permissions::{authorize, effective_role, PageRole};
use crate::{ApiError, AppState};

/// Mỗi vòng lấy nhiều nhất bấy nhiêu việc.
const BATCH: i64 = 32;

/// Kết quả một vòng gửi.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Delivery {
    /// Số thông báo vừa được tạo.
    pub sent: u64,
    /// Số việc bị bỏ vì người nhận đã mất quyền xem trang.
    pub skipped: u64,
}

/// Khóa sự kiện: một người chỉ nhận một thông báo cho một lần được nhắc tên.
fn mention_key(comment: i64, user: i64) -> String {
    format!("comment_mention:{comment}:{user}")
}

/// Xếp việc gửi thông báo nhắc tên vào hộp thư đi, trong giao dịch của người gọi.
pub(super) async fn enqueue_mention(
    tx: &mut Transaction<'_, Postgres>,
    page: i64,
    comment: i64,
    recipient: i64,
) -> Result<(), ApiError> {
    sqlx::query(
        "INSERT INTO notification_outbox (event_key, recipient_id, page_id, comment_id)
         VALUES ($1, $2, $3, $4) ON CONFLICT (event_key) DO NOTHING",
    )
    .bind(mention_key(comment, recipient))
    .bind(recipient)
    .bind(page)
    .bind(comment)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Khóa sự kiện nhắc tên trong nội dung trang: mỗi người chỉ nhận một thông báo cho mỗi trang, dù bị
/// nhắc bao nhiêu lần.
fn page_mention_key(page: i64, user: i64) -> String {
    format!("page_mention:{page}:{user}")
}

/// `POST /api/pages/:page/collab/mentions` `{user}` — nhắc tên một người ngay trong nội dung trang.
/// Người nhắc phải sửa được trang; người được nhắc phải xem được trang (thông báo còn được kiểm lại
/// lúc gửi). Nhắc lại nhiều lần chỉ tạo một thông báo.
pub(super) async fn mention_in_page(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(page): Path<i64>,
    Json(input): Json<MentionInput>,
) -> Result<Json<Value>, ApiError> {
    let actor = state.user(&headers).await?;
    let pool = state.pool()?;
    let mut tx = pool.begin().await?;
    authorize(&mut tx, page, actor, PageRole::Editor).await?;
    if input.user == actor || effective_role(&mut tx, page, input.user).await?.is_none() {
        return Err(ApiError::Rejected("Người được nhắc chưa xem được trang này.".into()));
    }
    sqlx::query(
        "INSERT INTO notification_outbox (event_key, recipient_id, page_id, comment_id, actor_id)
         VALUES ($1, $2, $3, NULL, $4) ON CONFLICT (event_key) DO NOTHING",
    )
    .bind(page_mention_key(page, input.user))
    .bind(input.user)
    .bind(page)
    .bind(actor)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({"mentioned": input.user})))
}

#[derive(serde::Deserialize)]
pub(super) struct MentionInput {
    user: i64,
}

/// Chạy một vòng gửi. Quyền xem được kiểm lại ngay lúc gửi, không dùng lại kết quả lúc tạo.
pub async fn deliver_pending(pool: &PgPool) -> Result<Delivery, ApiError> {
    let mut tx = pool.begin().await?;
    // (mã việc, khóa sự kiện, người nhận, trang, nhận xét, người làm, lời nhắn)
    type Pending = (i64, String, i64, i64, Option<i64>, Option<i64>, Option<String>);
    let claimed: Vec<Pending> = sqlx::query_as(
        "SELECT id, event_key, recipient_id, page_id, comment_id, actor_id, message FROM notification_outbox
         WHERE state = 'pending' ORDER BY id LIMIT $1 FOR UPDATE SKIP LOCKED",
    )
    .bind(BATCH)
    .fetch_all(&mut *tx)
    .await?;

    let mut delivery = Delivery::default();
    for (id, event_key, recipient, page, comment, actor, message) in claimed {
        let allowed = effective_role(&mut tx, page, recipient).await?.is_some();
        if !allowed {
            sqlx::query(
                "UPDATE notification_outbox
                 SET state = 'skipped', attempts = attempts + 1, processed_at = now()
                 WHERE id = $1",
            )
            .bind(id)
            .execute(&mut *tx)
            .await?;
            delivery.skipped += 1;
            continue;
        }
        let link = match comment {
            Some(comment) => format!("/pages/{page}#comment-{comment}"),
            None => format!("/pages/{page}"),
        };
        let created = sqlx::query(
            "INSERT INTO notifications (event_key, recipient_id, page_id, comment_id, link, actor_id, message)
             VALUES ($1, $2, $3, $4, $5, $6, $7) ON CONFLICT (event_key) DO NOTHING",
        )
        .bind(&event_key)
        .bind(recipient)
        .bind(page)
        .bind(comment)
        .bind(link)
        .bind(actor)
        .bind(message)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE notification_outbox
             SET state = 'sent', attempts = attempts + 1, processed_at = now()
             WHERE id = $1",
        )
        .bind(id)
        .execute(&mut *tx)
        .await?;
        delivery.sent += created.rows_affected();
    }
    tx.commit().await?;
    Ok(delivery)
}

/// Tiến trình nền gửi thông báo. Dùng khi chạy server thật.
pub fn spawn_worker(pool: PgPool, every: Duration) {
    tokio::spawn(async move {
        loop {
            if let Err(error) = deliver_pending(&pool).await {
                eprintln!("gửi thông báo lỗi: {error:?}");
            }
            tokio::time::sleep(every).await;
        }
    });
}

/// `GET /api/notifications`
pub(super) async fn list(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let pool = state.pool()?;
    let items: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object('id', n.id, 'page_id', n.page_id, 'comment_id', n.comment_id,
                                   'link', n.link, 'created_at', n.created_at, 'message', n.message,
                                   'read', n.read_at IS NOT NULL,
                                   'page_title', p.title,
                                   'author', regexp_replace(COALESCE(u.subject, a.subject), '^dev:', ''),
                                   'excerpt', left(c.content, 140))
         FROM notifications n
         JOIN pages p ON p.id = n.page_id
         LEFT JOIN page_comments c ON c.id = n.comment_id
         LEFT JOIN users u ON u.id = c.author_id
         LEFT JOIN users a ON a.id = n.actor_id
         WHERE n.recipient_id = $1
           -- Mất quyền xem trang thì thông báo cũ cũng không còn hiện tên trang hay đoạn trích.
           AND effective_role(n.page_id, $1) IS NOT NULL
           -- Trang trong thùng rác thì thông báo ẩn theo (khôi phục thì hiện lại), không trỏ vào
           -- một trang không mở được.
           AND p.deleted_at IS NULL
         ORDER BY n.id DESC",
    )
    .bind(user)
    .fetch_all(pool)
    .await?;
    let unread = items
        .iter()
        .filter(|item| item["read"] == json!(false))
        .count();
    Ok(Json(
        json!({"count": items.len(), "unread": unread, "notifications": items}),
    ))
}

/// `GET /api/notifications/:notification` — mở thông báo: trả về trang và nhận xét cần cuộn tới.
pub(super) async fn open(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(notification): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let pool = state.pool()?;
    let mut tx = pool.begin().await?;
    let row: Option<(i64, Option<i64>, String)> = sqlx::query_as(
        "SELECT page_id, comment_id, link FROM notifications WHERE id = $1 AND recipient_id = $2",
    )
    .bind(notification)
    .bind(user)
    .fetch_optional(&mut *tx)
    .await?;
    let (page, comment, link) = row.ok_or(ApiError::NotFound)?;
    authorize(&mut tx, page, user, PageRole::Viewer).await?;
    // Mở thông báo là đã đọc nó.
    sqlx::query("UPDATE notifications SET read_at = now() WHERE id = $1 AND read_at IS NULL")
        .bind(notification)
        .execute(&mut *tx)
        .await?;
    let anchor: Option<i32> = match comment {
        Some(comment) => sqlx::query_scalar(
            "SELECT 1 FROM page_comments WHERE id = $1 AND page_id = $2 AND anchor_start IS NOT NULL",
        )
        .bind(comment)
        .bind(page)
        .fetch_optional(&mut *tx)
        .await?,
        None => None,
    };
    tx.commit().await?;
    Ok(Json(json!({
        "page_id": page,
        "comment_id": comment,
        "link": link,
        "scroll_to_comment": anchor.is_some(),
    })))
}
