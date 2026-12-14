//! Quy trình phê duyệt tài liệu (NOT-21.1): gửi duyệt, người duyệt đồng ý hoặc trả lại kèm lý do.
//!
//! Quy tắc:
//!
//! * Người **sửa được trang** mới gửi duyệt, và chọn một người duyệt khác mình, đã xem được trang.
//! * **Chỉ người duyệt được chỉ định** quyết định. Trả lại bắt buộc có lý do.
//! * Người duyệt đồng ý/trả lại đúng **bản họ đã xem**: giao diện gửi kèm `signature` của nội dung
//!   lúc mở, và nếu trang đã bị sửa thì máy chủ từ chối (409) để họ đọc lại. Không thể "đồng ý"
//!   một bản khác với bản đã đọc.
//! * Mỗi trang một yêu cầu đang chờ; người gửi (hoặc chủ trang) rút lại được.

use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgConnection;

use crate::{
    permissions::{authorize, effective_role, PageRole},
    ApiError, AppState,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/pages/:page/approval",
            get(status).post(submit).delete(cancel),
        )
        .route("/api/pages/:page/approval/decision", axum::routing::post(decide))
        .route("/api/approvals/pending", get(pending_for_me))
}

/// Mã băm nội dung trang: tiêu đề và mọi khối (kiểu, nội dung, thuộc tính, chỗ đứng).
async fn signature(db: &mut PgConnection, page: i64) -> Result<String, ApiError> {
    Ok(sqlx::query_scalar(
        "SELECT md5(p.title || '|' || COALESCE(
                (SELECT string_agg(to_jsonb(b)::text, '|' ORDER BY b.position, b.id)
                   FROM page_blocks b WHERE b.page_id = p.id), ''))
           FROM pages p WHERE p.id = $1",
    )
    .bind(page)
    .fetch_one(db)
    .await?)
}

const ROW: &str = "SELECT a.id, a.status, a.reason, a.requested_by, rq.subject, a.reviewer_id, rv.subject,
        to_char(a.requested_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
        to_char(a.decided_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
   FROM page_approvals a JOIN users rq ON rq.id = a.requested_by JOIN users rv ON rv.id = a.reviewer_id";

type Row = (i64, String, Option<String>, i64, String, i64, String, String, Option<String>);

fn person(subject: &str) -> &str {
    subject.strip_prefix("dev:").unwrap_or(subject)
}

fn describe(row: Row) -> Value {
    let (id, status, reason, by, by_name, reviewer, reviewer_name, at, decided) = row;
    json!({"id": id, "status": status, "reason": reason, "requested_by": by, "requested_by_name": person(&by_name),
           "reviewer": reviewer, "reviewer_name": person(&reviewer_name), "requested_at": at, "decided_at": decided})
}

async fn status(State(state): State<AppState>, headers: HeaderMap, Path(page): Path<i64>) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let pool = state.db.as_ref().ok_or(ApiError::Unavailable)?;
    let mut tx = pool.begin().await?;
    authorize(&mut tx, page, user, PageRole::Viewer).await?;
    let rows: Vec<Row> = sqlx::query_as(&format!("{ROW} WHERE a.page_id = $1 ORDER BY a.id DESC LIMIT 20"))
        .bind(page)
        .fetch_all(&mut *tx)
        .await?;
    let items: Vec<Value> = rows.into_iter().map(describe).collect();
    let current = items.iter().find(|i| i["status"] == "pending").cloned();
    // Trạng thái hiện tại của tài liệu: chờ duyệt, đã duyệt (và còn khớp bản đã duyệt không), hay chưa.
    let latest_approved: Option<String> = sqlx::query_scalar(
        "SELECT decided_signature FROM page_approvals WHERE page_id = $1 AND status = 'approved' ORDER BY id DESC LIMIT 1",
    )
    .bind(page)
    .fetch_optional(&mut *tx)
    .await?
    .flatten();
    let sig = signature(&mut tx, page).await?;
    Ok(Json(json!({
        "signature": sig,
        "current": current,
        "history": items,
        "approved_and_unchanged": latest_approved.as_deref() == Some(sig.as_str()),
    })))
}

#[derive(Deserialize)]
struct Submit {
    reviewer: i64,
}

async fn submit(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(page): Path<i64>,
    Json(input): Json<Submit>,
) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let pool = state.db.as_ref().ok_or(ApiError::Unavailable)?;
    let mut tx = pool.begin().await?;
    authorize(&mut tx, page, user, PageRole::Editor).await?;
    if input.reviewer == user {
        return Err(ApiError::Rejected("Hãy chọn người khác làm người duyệt, không tự duyệt tài liệu của mình.".into()));
    }
    // Người duyệt phải xem được trang, nếu không họ không đọc được thứ cần duyệt.
    if effective_role(&mut tx, page, input.reviewer).await?.is_none() {
        return Err(ApiError::Rejected("Người được chọn chưa xem được trang này; hãy chia sẻ trang cho họ trước.".into()));
    }
    let sig = signature(&mut tx, page).await?;
    let inserted = sqlx::query_scalar::<_, i64>(
        "INSERT INTO page_approvals (page_id, requested_by, reviewer_id, status, requested_signature)
         VALUES ($1, $2, $3, 'pending', $4) RETURNING id",
    )
    .bind(page)
    .bind(user)
    .bind(input.reviewer)
    .bind(&sig)
    .fetch_one(&mut *tx)
    .await;
    match inserted {
        Ok(_) => {}
        Err(sqlx::Error::Database(error)) if error.code().as_deref() == Some("23505") => {
            return Err(ApiError::Rejected("Trang này đang chờ duyệt; rút yêu cầu cũ trước khi gửi lại.".into()));
        }
        Err(other) => return Err(other.into()),
    }
    tx.commit().await?;
    Ok(Json(json!({"status": "pending"})))
}

#[derive(Deserialize)]
struct Decision {
    decision: String,
    #[serde(default)]
    reason: String,
    /// Mã băm nội dung người duyệt đã xem.
    signature: String,
}

async fn decide(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(page): Path<i64>,
    Json(input): Json<Decision>,
) -> Result<Response, ApiError> {
    let user = state.user(&headers).await?;
    let pool = state.db.as_ref().ok_or(ApiError::Unavailable)?;
    let mut tx = pool.begin().await?;
    authorize(&mut tx, page, user, PageRole::Viewer).await?;
    let outcome = match input.decision.as_str() {
        "approve" => "approved",
        "return" => "returned",
        _ => return Err(ApiError::InvalidInput),
    };
    let reason = input.reason.trim();
    if outcome == "returned" && reason.is_empty() {
        return Err(ApiError::Rejected("Trả lại cần ghi lý do để người gửi biết sửa gì.".into()));
    }
    let request: Option<(i64, i64)> =
        sqlx::query_as("SELECT id, reviewer_id FROM page_approvals WHERE page_id = $1 AND status = 'pending' FOR UPDATE")
            .bind(page)
            .fetch_optional(&mut *tx)
            .await?;
    let (id, reviewer) = request.ok_or_else(|| ApiError::Rejected("Trang này không có yêu cầu nào đang chờ duyệt.".into()))?;
    if reviewer != user {
        return Err(ApiError::Forbidden);
    }
    let current = signature(&mut tx, page).await?;
    if current != input.signature {
        // Trang đã đổi sau khi người duyệt mở: không cho quyết định trên một bản chưa đọc.
        return Ok((
            StatusCode::CONFLICT,
            Json(json!({"error": "page_changed", "signature": current})),
        )
            .into_response());
    }
    sqlx::query(
        "UPDATE page_approvals SET status = $2, reason = NULLIF($3, ''), decided_at = now(), decided_signature = $4 WHERE id = $1",
    )
    .bind(id)
    .bind(outcome)
    .bind(reason)
    .bind(&current)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({"status": outcome})).into_response())
}

async fn cancel(State(state): State<AppState>, headers: HeaderMap, Path(page): Path<i64>) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let pool = state.db.as_ref().ok_or(ApiError::Unavailable)?;
    let mut tx = pool.begin().await?;
    let role = authorize(&mut tx, page, user, PageRole::Editor).await?;
    let requester: Option<i64> =
        sqlx::query_scalar("SELECT requested_by FROM page_approvals WHERE page_id = $1 AND status = 'pending' FOR UPDATE")
            .bind(page)
            .fetch_optional(&mut *tx)
            .await?;
    let requester = requester.ok_or_else(|| ApiError::Rejected("Trang này không có yêu cầu nào đang chờ duyệt.".into()))?;
    if requester != user && role != PageRole::Owner {
        return Err(ApiError::Forbidden);
    }
    sqlx::query("UPDATE page_approvals SET status = 'cancelled', decided_at = now() WHERE page_id = $1 AND status = 'pending'")
        .bind(page)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(json!({"status": "cancelled"})))
}

/// Các yêu cầu đang chờ **tôi** duyệt, ở mọi không gian; chỉ những trang tôi còn xem được.
async fn pending_for_me(State(state): State<AppState>, headers: HeaderMap) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let pool = state.db.as_ref().ok_or(ApiError::Unavailable)?;
    let rows: Vec<(i64, i64, String, i64, String, String)> = sqlx::query_as(
        "SELECT a.id, p.id, p.title, p.workspace_id, rq.subject,
                to_char(a.requested_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
           FROM page_approvals a
           JOIN pages p ON p.id = a.page_id AND p.deleted_at IS NULL
           JOIN users rq ON rq.id = a.requested_by
          WHERE a.reviewer_id = $1 AND a.status = 'pending' AND effective_role(p.id, $1) IS NOT NULL
          ORDER BY a.id DESC",
    )
    .bind(user)
    .fetch_all(pool)
    .await?;
    Ok(Json(json!({"approvals": rows.into_iter().map(|(id, page, title, workspace, by, at)| json!({
        "id": id, "page_id": page, "title": title, "workspace_id": workspace, "requested_by_name": person(&by), "requested_at": at,
    })).collect::<Vec<_>>()})))
}
