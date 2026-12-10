//! Nhận xét neo theo đoạn văn, nhắc tên và hàng đợi thông báo.

use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::permissions::{authorize, effective_role, PageRole};
use crate::{ApiError, AppState};

use super::doc::{paragraph_bounds, Anchor, PageDoc};

#[derive(Deserialize)]
pub(super) struct NewComment {
    content: String,
    /// Neo theo số thứ tự đoạn; cách gọi thường dùng nhất.
    block: Option<usize>,
    /// Hoặc neo theo khoảng byte cụ thể trong nội dung trang.
    start: Option<usize>,
    end: Option<usize>,
    #[serde(default)]
    mentions: Vec<i64>,
}

#[derive(Deserialize)]
pub(super) struct ListQuery {
    #[serde(default)]
    include_resolved: bool,
}

#[derive(Deserialize)]
pub(super) struct Suggest {
    #[serde(default)]
    q: String,
}

#[derive(Deserialize)]
pub(super) struct Resolution {
    resolved: bool,
}

fn anchor_for(document: &PageDoc, input: &NewComment) -> Option<Anchor> {
    let content = document.content();
    let (start, end) = match (input.block, input.start, input.end) {
        (Some(block), _, _) => paragraph_bounds(&content, block)?,
        (None, Some(start), Some(end)) => (start, end),
        _ => return None,
    };
    if start == end {
        return None;
    }
    document.anchor(start, end)
}

/// `POST /api/pages/:page/collab/comments`
pub(super) async fn create(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(page): Path<i64>,
    Json(input): Json<NewComment>,
) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let pool = state.pool()?;
    if input.content.trim().is_empty() {
        return Err(ApiError::InvalidInput);
    }
    let document = state.collab.open(pool, page).await?;
    let anchor = anchor_for(&document, &input);

    let mut tx = pool.begin().await?;
    authorize(&mut tx, page, user, PageRole::Commenter).await?;
    // Nhắc tên đi qua đúng hàm kiểm quyền chung: ai không xem được trang thì không nhắc được.
    for mentioned in &input.mentions {
        if effective_role(&mut tx, page, *mentioned).await?.is_none() {
            return Err(ApiError::Forbidden);
        }
    }
    let comment: i64 = sqlx::query_scalar(
        "INSERT INTO page_comments
             (page_id, author_id, content, anchor_start, anchor_end, anchor_text)
         VALUES ($1, $2, $3, $4, $5, $6) RETURNING id",
    )
    .bind(page)
    .bind(user)
    .bind(&input.content)
    .bind(anchor.as_ref().map(|anchor| anchor.start.clone()))
    .bind(anchor.as_ref().map(|anchor| anchor.end.clone()))
    .bind(anchor.as_ref().map_or("", |anchor| anchor.text.as_str()))
    .fetch_one(&mut *tx)
    .await?;

    for mentioned in &input.mentions {
        sqlx::query(
            "INSERT INTO page_comment_mentions (comment_id, user_id) VALUES ($1, $2)
             ON CONFLICT DO NOTHING",
        )
        .bind(comment)
        .bind(mentioned)
        .execute(&mut *tx)
        .await?;
        // Hộp thư đi nằm trong cùng giao dịch với nhận xét: không có nhận xét thì không có thông báo.
        super::notify::enqueue_mention(&mut tx, page, comment, *mentioned).await?;
    }
    tx.commit().await?;

    Ok(Json(json!({
        "id": comment,
        "anchor_text": anchor.as_ref().map(|anchor| anchor.text.clone()),
        "mentions": input.mentions,
    })))
}

/// `GET /api/pages/:page/collab/comments`
pub(super) async fn list(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(page): Path<i64>,
    Query(query): Query<ListQuery>,
) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let pool = state.pool()?;
    let document = state.collab.open(pool, page).await?;

    let mut tx = pool.begin().await?;
    authorize(&mut tx, page, user, PageRole::Viewer).await?;
    #[allow(clippy::type_complexity)]
    let rows: Vec<(i64, i64, String, Option<Vec<u8>>, Option<Vec<u8>>, String, bool)> =
        sqlx::query_as(
            "SELECT id, author_id, content, anchor_start, anchor_end, anchor_text,
                    resolved_at IS NOT NULL
             FROM page_comments WHERE page_id = $1 AND ($2 OR resolved_at IS NULL)
             ORDER BY id",
        )
        .bind(page)
        .bind(query.include_resolved)
        .fetch_all(&mut *tx)
        .await?;
    let mut comments = Vec::with_capacity(rows.len());
    for (id, author, content, start, end, anchor_text, resolved) in rows {
        let mentions: Vec<i64> = sqlx::query_scalar(
            "SELECT user_id FROM page_comment_mentions WHERE comment_id = $1 ORDER BY user_id",
        )
        .bind(id)
        .fetch_all(&mut *tx)
        .await?;
        let resolved_anchor = match (&start, &end) {
            (Some(start), Some(end)) => document.resolve(start, end),
            _ => None,
        };
        comments.push(json!({
            "id": id,
            "author_id": author,
            "content": content,
            "resolved": resolved,
            "mentions": mentions,
            // Mất chỗ neo thì nhận xét vẫn đọc được, chỉ không gắn vào đoạn nào.
            "anchor_lost": start.is_some() && resolved_anchor.is_none(),
            "anchor": resolved_anchor,
            "anchor_text": anchor_text,
        }));
    }
    tx.commit().await?;
    Ok(Json(json!({"comments": comments})))
}

/// `POST /api/pages/:page/collab/comments/:comment/resolution`
pub(super) async fn resolve(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((page, comment)): Path<(i64, i64)>,
    Json(input): Json<Resolution>,
) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let pool = state.pool()?;
    let mut tx = pool.begin().await?;
    authorize(&mut tx, page, user, PageRole::Commenter).await?;
    // Giải quyết chỉ đổi trạng thái; nội dung nhận xét không bị xóa.
    let updated = sqlx::query(
        "UPDATE page_comments SET resolved_at = CASE WHEN $3 THEN now() ELSE NULL END
         WHERE id = $1 AND page_id = $2",
    )
    .bind(comment)
    .bind(page)
    .bind(input.resolved)
    .execute(&mut *tx)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    tx.commit().await?;
    Ok(Json(json!({"id": comment, "resolved": input.resolved})))
}

/// `GET /api/pages/:page/collab/mention-candidates?q=`
pub(super) async fn candidates(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(page): Path<i64>,
    Query(query): Query<Suggest>,
) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let pool = state.pool()?;
    let mut tx = pool.begin().await?;
    authorize(&mut tx, page, user, PageRole::Commenter).await?;
    // Gợi ý lọc qua đúng hàm kiểm quyền chung, nên người không xem được trang không lọt vào.
    let people: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object('id', u.id, 'name', u.subject)
         FROM users u
         JOIN pages p ON p.id = $1
         JOIN workspace_members m ON m.workspace_id = p.workspace_id AND m.user_id = u.id
         WHERE effective_role($1, u.id) IS NOT NULL
           AND ($2 = '' OR strpos(lower(u.subject), lower($2)) > 0)
         ORDER BY u.id",
    )
    .bind(page)
    .bind(&query.q)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({"candidates": people})))
}
