//! Phần server của việc dùng ngoại tuyến: phát bản lưu về máy, nhận hàng đợi thay đổi, và
//! **kiểm lại quyền với từng thay đổi** trước khi ghi.
//!
//! Phần chạy trên máy người dùng (mở trang khi mất mạng, giữ hàng đợi qua các lần đóng mở ứng
//! dụng, hiện trạng thái ngoại tuyến) thuộc giao diện. Server góp đúng bốn việc, và đó là
//! những gì tệp này làm:
//!
//! - `GET /api/offline/pages/:page` — bản lưu của một trang, kèm việc ghi nhận máy khách đã
//!   tải trang đó về (`offline_cached_pages`), để lần đồng bộ sau biết bản lưu nào phải xóa.
//! - `GET /api/offline/manifest` — danh sách trang đã có sẵn ngoại tuyến; trang chưa từng tải
//!   về không nằm trong danh sách, nên máy khách nói rõ "chưa có sẵn ngoại tuyến" thay vì hiện
//!   trang trống.
//! - `POST /api/offline/sync` — nhận cả hàng đợi thay đổi. Mỗi thay đổi được kiểm quyền lại
//!   bằng hàm kiểm quyền dùng chung; thay đổi trên trang người dùng đã mất quyền sửa bị từ
//!   chối kèm lý do. Mã thay đổi do máy khách sinh làm khóa chính, nên gửi lại cùng một hàng
//!   đợi sau khi mở lại ứng dụng không ghi nội dung hai lần.
//! - `GET /api/offline/capabilities` — nêu rõ tính năng nào chưa dùng được ngoại tuyến ở giai
//!   đoạn này, thay vì để thao tác thất bại không lời giải thích.

use axum::{
    extract::{Path, State},
    http::HeaderMap,
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgPool;

use crate::permissions::{authorize, effective_role, PageRole};
use crate::{ApiError, AppState};

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route("/api/offline/pages/:page", get(snapshot))
        .route("/api/offline/manifest", get(manifest))
        .route("/api/offline/sync", post(sync))
        .route("/api/offline/capabilities", get(capabilities))
}

/// Tính năng chưa dùng được ngoại tuyến ở giai đoạn này, kèm lý do để giao diện nói rõ.
const OFFLINE_GAPS: &[(&str, &str)] = &[
    (
        "databases",
        "Bảng dữ liệu chưa dùng được ngoại tuyến ở giai đoạn này",
    ),
    (
        "search",
        "Tìm kiếm toàn văn cần kết nối, bản ngoại tuyến chỉ mở được trang đã tải về",
    ),
    ("ai", "Trợ lý viết cần kết nối tới mô hình ngôn ngữ"),
];

async fn capabilities() -> Json<Value> {
    Json(json!({
        "unavailable_offline": OFFLINE_GAPS.iter().map(|(feature, reason)| json!({
            "feature": feature,
            "reason": reason,
        })).collect::<Vec<_>>()
    }))
}

/// Bản lưu một trang để dùng ngoại tuyến, và ghi nhận trang đã nằm trên máy người dùng.
async fn snapshot(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(page): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let pool = state.db.as_ref().ok_or(ApiError::Unavailable)?;
    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE")
        .execute(&mut *tx)
        .await?;
    let role = authorize(&mut tx, page, user, PageRole::Viewer).await?;
    let title: String = sqlx::query_scalar("SELECT title FROM pages WHERE id = $1")
        .bind(page)
        .fetch_one(&mut *tx)
        .await?;
    let blocks: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object('id', id, 'content', content)
           FROM page_blocks WHERE page_id = $1 ORDER BY id",
    )
    .bind(page)
    .fetch_all(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO offline_cached_pages (user_id, page_id) VALUES ($1,$2)
         ON CONFLICT (user_id, page_id) DO UPDATE SET cached_at = now()",
    )
    .bind(user)
    .bind(page)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(Json(json!({
        "page_id": page,
        "title": title,
        "blocks": blocks,
        "role": role.as_str(),
        // Sửa được ngoại tuyến hay không là kết luận của server, để máy khách không tự đoán.
        "editable": role >= PageRole::Editor,
        "available_offline": true,
    })))
}

async fn manifest(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let pool = state.db.as_ref().ok_or(ApiError::Unavailable)?;
    let pages: Vec<i64> = sqlx::query_scalar(
        "SELECT page_id FROM offline_cached_pages WHERE user_id = $1 ORDER BY page_id",
    )
    .bind(user)
    .fetch_all(pool)
    .await?;
    Ok(Json(json!({"available_offline": pages})))
}

#[derive(Deserialize)]
struct Change {
    /// Mã do máy khách sinh; giữ nguyên qua các lần đóng mở ứng dụng nên dùng làm khóa chống
    /// ghi hai lần.
    client_change_id: String,
    page_id: i64,
    block_id: i64,
    content: String,
}

#[derive(Deserialize)]
struct ChangeSet {
    changes: Vec<Change>,
    /// Những trang máy khách đang giữ bản lưu; server trả lại phần phải xóa.
    #[serde(default)]
    cached_page_ids: Vec<i64>,
}

/// Nhận cả hàng đợi thay đổi ngoại tuyến.
///
/// Mỗi thay đổi đi trong một giao dịch riêng, nên một thay đổi bị từ chối không làm mất những
/// thay đổi đã được chấp nhận.
async fn sync(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<ChangeSet>,
) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let pool = state.db.as_ref().ok_or(ApiError::Unavailable)?;

    let mut applied = Vec::new();
    let mut rejected = Vec::new();
    for change in &input.changes {
        match apply_change(pool, user, change).await? {
            Outcome::Applied => {
                // Sửa lúc ngoại tuyến cũng là một lần sửa: vào lịch sử, tới người đang mở trang.
                crate::pages::blocks::content_changed(&state, change.page_id, user).await;
                applied.push(&change.client_change_id)
            }
            Outcome::AlreadyApplied => applied.push(&change.client_change_id),
            Outcome::Rejected(reason) => rejected.push(json!({
                "client_change_id": change.client_change_id,
                "page_id": change.page_id,
                "reason": reason,
            })),
        }
    }

    // Bản lưu trên máy của trang người dùng đã mất quyền **xem** phải bị xóa ở lần đồng bộ này.
    let mut evict = Vec::new();
    for page in &input.cached_page_ids {
        let mut connection = pool.acquire().await?;
        if effective_role(&mut connection, *page, user)
            .await?
            .is_none()
        {
            evict.push(*page);
        }
    }
    if !evict.is_empty() {
        sqlx::query("DELETE FROM offline_cached_pages WHERE user_id = $1 AND page_id = ANY($2)")
            .bind(user)
            .bind(&evict)
            .execute(pool)
            .await?;
    }

    Ok(Json(json!({
        "applied": applied,
        "rejected": rejected,
        "evict_page_ids": evict,
    })))
}

enum Outcome {
    Applied,
    /// Thay đổi này đã được xử lý ở một lần đồng bộ trước; không ghi lại lần nữa.
    AlreadyApplied,
    Rejected(&'static str),
}

async fn apply_change(pool: &PgPool, user: i64, change: &Change) -> Result<Outcome, ApiError> {
    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE")
        .execute(&mut *tx)
        .await?;

    // Hàng đợi là dữ liệu từ máy khách, nên quyền được kiểm lại ở đây bằng đúng hàm kiểm quyền
    // dùng chung — không tin vào quyền máy khách còn nhớ từ lúc mất mạng.
    let role = effective_role(&mut tx, change.page_id, user).await?;
    let outcome = match role {
        None => Some("Bạn không còn quyền xem trang này"),
        Some(role) if role < PageRole::Editor => Some("Quyền sửa trang này đã bị thu hồi"),
        Some(_) => None,
    };

    let recorded = sqlx::query(
        "INSERT INTO offline_changes (client_change_id, user_id, page_id, outcome, reason)
         VALUES ($1,$2,$3,$4,$5) ON CONFLICT (client_change_id) DO NOTHING",
    )
    .bind(&change.client_change_id)
    .bind(user)
    .bind(change.page_id)
    .bind(if outcome.is_some() {
        "rejected"
    } else {
        "applied"
    })
    .bind(outcome)
    .execute(&mut *tx)
    .await?;
    if recorded.rows_affected() == 0 {
        tx.commit().await?;
        return Ok(Outcome::AlreadyApplied);
    }

    if let Some(reason) = outcome {
        tx.commit().await?;
        return Ok(Outcome::Rejected(reason));
    }

    let updated = sqlx::query("UPDATE page_blocks SET content = $3 WHERE page_id = $1 AND id = $2")
        .bind(change.page_id)
        .bind(change.block_id)
        .bind(&change.content)
        .execute(&mut *tx)
        .await?;
    if updated.rows_affected() == 0 {
        // Khối đã bị xóa trong lúc người dùng mất mạng: nêu rõ thay vì ghi vào chỗ không còn.
        sqlx::query(
            "UPDATE offline_changes SET outcome='rejected', reason=$2 WHERE client_change_id=$1",
        )
        .bind(&change.client_change_id)
        .bind("Khối này không còn trong trang")
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        return Ok(Outcome::Rejected("Khối này không còn trong trang"));
    }
    tx.commit().await?;
    Ok(Outcome::Applied)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_offline_gap_list_names_databases() {
        assert!(OFFLINE_GAPS
            .iter()
            .any(|(feature, _)| *feature == "databases"));
    }
}
