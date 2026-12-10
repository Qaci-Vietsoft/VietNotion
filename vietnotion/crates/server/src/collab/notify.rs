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

/// Chạy một vòng gửi. Quyền xem được kiểm lại ngay lúc gửi, không dùng lại kết quả lúc tạo.
pub async fn deliver_pending(pool: &PgPool) -> Result<Delivery, ApiError> {
    let mut tx = pool.begin().await?;
    let claimed: Vec<(i64, String, i64, i64, Option<i64>)> = sqlx::query_as(
        "SELECT id, event_key, recipient_id, page_id, comment_id FROM notification_outbox
         WHERE state = 'pending' ORDER BY id LIMIT $1 FOR UPDATE SKIP LOCKED",
    )
    .bind(BATCH)
    .fetch_all(&mut *tx)
    .await?;

    let mut delivery = Delivery::default();
    for (id, event_key, recipient, page, comment) in claimed {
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
            "INSERT INTO notifications (event_key, recipient_id, page_id, comment_id, link)
             VALUES ($1, $2, $3, $4, $5) ON CONFLICT (event_key) DO NOTHING",
        )
        .bind(&event_key)
        .bind(recipient)
        .bind(page)
        .bind(comment)
        .bind(link)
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
        "SELECT jsonb_build_object('id', id, 'page_id', page_id, 'comment_id', comment_id,
                                   'link', link, 'created_at', created_at)
         FROM notifications WHERE recipient_id = $1 ORDER BY id",
    )
    .bind(user)
    .fetch_all(pool)
    .await?;
    Ok(Json(json!({"count": items.len(), "notifications": items})))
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
