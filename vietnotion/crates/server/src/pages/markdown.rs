//! Xuất một trang ra Markdown. Khối đi qua đúng bộ chuyển khối → Markdown dùng chung
//! (`search_data::blocks`), nên đường này, bản xuất và chỉ mục tìm kiếm ra cùng một Markdown.

use axum::{
    extract::{Path, State},
    http::HeaderMap,
    Json,
};
use serde_json::{json, Value};

use super::{Ctx, Ids, Trash};
use crate::search_data::blocks::{self, blocks_json_sql, StoredBlock};
use crate::{permissions::PageRole, ApiError, AppState};

pub(crate) async fn export(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(ids): Path<Ids>,
) -> Result<Json<Value>, ApiError> {
    let mut ctx = Ctx::begin(&state, &headers).await?;
    let page = ctx.open(ids.page()?, PageRole::Viewer, Trash::Live).await?;
    let user = ctx.user;
    let pages: Vec<(i64, String, i64)> = sqlx::query_as(
        "WITH RECURSIVE tree AS (
            SELECT id, title, 1 AS depth FROM pages WHERE id = $1 AND deleted_at IS NULL
            UNION
            SELECT p.id, p.title, t.depth + 1 FROM pages p JOIN tree t ON p.parent_id = t.id
            WHERE p.deleted_at IS NULL AND effective_role(p.id, $2) IS NOT NULL
         )
         SELECT id, title, depth::bigint FROM tree ORDER BY depth, id",
    )
    .bind(page.id)
    .bind(user)
    .fetch_all(ctx.db())
    .await?;
    let mut out = String::new();
    for (id, title, depth) in &pages {
        let stored: sqlx::types::Json<Vec<StoredBlock>> =
            sqlx::query_scalar(&format!("SELECT {}", blocks_json_sql("$1")))
                .bind(id)
                .fetch_one(ctx.db())
                .await?;
        out.push_str(&format!(
            "{} {title}\n\n",
            "#".repeat((*depth as usize).clamp(1, 6))
        ));
        let body = blocks::markdown(&blocks::tree(&stored), &|text| text.to_string());
        if !body.is_empty() {
            out.push_str(&body);
            out.push_str("\n\n");
        }
    }
    ctx.commit().await?;
    Ok(Json(json!({"page": page.id, "markdown": out})))
}
