//! Xuất một trang ra Markdown. Khối công thức giữ nguyên văn LaTeX, khối mã giữ nguyên nội dung
//! và ngôn ngữ, nên bản xuất không làm mất phần nào của trang.

use axum::{
    extract::{Path, State},
    http::HeaderMap,
    Json,
};
use serde_json::{json, Value};

use super::{Ctx, Ids, Trash};
use crate::{permissions::PageRole, ApiError, AppState};

type BlockRowRaw = (i64, String, String, Value, Option<i64>, f64);

fn block_markdown(block: &BlockRowRaw, children: &[&BlockRowRaw]) -> String {
    let (_, block_type, content, props, _, _) = block;
    let nested = |blocks: &[&BlockRowRaw]| {
        blocks
            .iter()
            .map(|child| block_markdown(child, &[]))
            .collect::<Vec<_>>()
            .join("\n\n")
    };
    match block_type.as_str() {
        "heading" => {
            let level = props.get("level").and_then(Value::as_i64).unwrap_or(1) as usize;
            format!("{} {content}", "#".repeat(level.clamp(1, 6) + 1))
        }
        "bulleted_list" => format!("- {content}"),
        "numbered_list" => format!("1. {content}"),
        "todo" => {
            let checked = props
                .get("checked")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            format!("- [{}] {content}", if checked { "x" } else { " " })
        }
        "quote" => format!("> {content}"),
        "divider" => "---".to_string(),
        "code" => {
            let language = props
                .get("language")
                .and_then(Value::as_str)
                .unwrap_or_default();
            format!("```{language}\n{content}\n```")
        }
        // Bản Markdown giữ nguyên văn LaTeX chứ không giữ ảnh đã dựng.
        "math" => format!("$$\n{content}\n$$"),
        "image" => {
            let reference = props
                .get("attachment")
                .and_then(Value::as_str)
                .map(|id| format!("/api/attachments/{id}"))
                .unwrap_or_default();
            format!("![{content}]({reference})")
        }
        "embed" => {
            let url = props.get("url").and_then(Value::as_str).unwrap_or_default();
            format!("[{content}]({url})")
        }
        "callout" => {
            let level = props
                .get("level")
                .and_then(Value::as_str)
                .unwrap_or("note")
                .to_uppercase();
            format!("> [!{level}]\n> {content}")
        }
        "toggle" => format!(
            "<details><summary>{content}</summary>\n\n{}\n\n</details>",
            nested(children)
        ),
        _ => content.clone(),
    }
}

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
        let blocks: Vec<BlockRowRaw> = sqlx::query_as(
            "SELECT id, block_type, content, props, parent_block_id, position FROM page_blocks
             WHERE page_id = $1 ORDER BY position, id",
        )
        .bind(id)
        .fetch_all(ctx.db())
        .await?;
        out.push_str(&format!(
            "{} {title}\n\n",
            "#".repeat((*depth as usize).clamp(1, 6))
        ));
        for block in blocks.iter().filter(|block| block.4.is_none()) {
            let children: Vec<&BlockRowRaw> = blocks
                .iter()
                .filter(|child| child.4 == Some(block.0))
                .collect();
            out.push_str(&block_markdown(block, &children));
            out.push_str("\n\n");
        }
    }
    ctx.commit().await?;
    Ok(Json(json!({"page": page.id, "markdown": out})))
}
