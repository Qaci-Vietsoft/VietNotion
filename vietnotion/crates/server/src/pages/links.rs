//! Liên kết giữa các trang. Liên kết lưu theo định danh trang nên đổi tiêu đề không làm gãy;
//! tiêu đề hiện hành của trang đích được đọc lại mỗi lần. Danh sách liên kết ngược dùng chung
//! route `/api/pages/:page/backlinks` đã có, cũng lọc theo quyền xem của người đang xem.

use axum::{
    body::Bytes,
    extract::{Path, State},
    http::HeaderMap,
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};

use super::{decode, Ctx, Ids, Trash};
use crate::{permissions::PageRole, ApiError, AppState};

#[derive(Deserialize)]
struct NewLink {
    target: i64,
}

pub(crate) async fn create(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(ids): Path<Ids>,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    let input: NewLink = decode(&body)?;
    let mut ctx = Ctx::begin(&state, &headers).await?;
    let source = ctx.open(ids.page()?, PageRole::Editor, Trash::Live).await?;
    let target = ctx
        .open(input.target, PageRole::Viewer, Trash::Live)
        .await?;
    sqlx::query(
        "INSERT INTO page_links(source_id, target_id) VALUES ($1, $2)
         ON CONFLICT (source_id, target_id) DO NOTHING",
    )
    .bind(source.id)
    .bind(target.id)
    .execute(ctx.db())
    .await?;
    ctx.commit().await?;
    Ok(Json(
        json!({"source_id": source.id, "target_id": target.id, "title": target.title}),
    ))
}

/// Liên kết đi ra từ một trang, kèm tiêu đề hiện hành của trang đích. Trang đích trong thùng rác
/// hiện rõ là đã xóa và không mở được cho tới khi được khôi phục.
pub(crate) async fn outgoing(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(ids): Path<Ids>,
) -> Result<Json<Value>, ApiError> {
    let mut ctx = Ctx::begin(&state, &headers).await?;
    let page = ctx.open(ids.page()?, PageRole::Viewer, Trash::Live).await?;
    let user = ctx.user;
    let links: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
                    'target_id', p.id,
                    'title', p.title,
                    'deleted', p.deleted_at IS NOT NULL,
                    'openable', p.deleted_at IS NULL)
         FROM page_links l JOIN pages p ON p.id = l.target_id
         WHERE l.source_id = $1 AND effective_role(p.id, $2) IS NOT NULL
         ORDER BY p.id",
    )
    .bind(page.id)
    .bind(user)
    .fetch_all(ctx.db())
    .await?;
    ctx.commit().await?;
    Ok(Json(json!({"count": links.len(), "links": links})))
}
