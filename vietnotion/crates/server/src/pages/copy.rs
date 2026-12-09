//! Sao chép một cây trang: mọi trang và mọi khối mang định danh mới, liên kết nội bộ trong cây
//! được sửa sang bản sao, liên kết ra ngoài cây giữ nguyên trang đích cũ. Trang trong cây mà
//! người sao chép không có quyền xem thì bị bỏ qua và được báo lại số lượng.

use std::collections::HashMap;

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

/// Chỗ đánh dấu trong mẫu được thay bằng ngày tạo và người tạo tại thời điểm tạo trang.
pub(crate) struct Substitutions {
    pub date: String,
    pub creator: String,
}

impl Substitutions {
    /// Lấy ngày của máy chủ và tên người đang tạo trang.
    pub(crate) async fn load(ctx: &mut Ctx) -> Result<Self, ApiError> {
        let user = ctx.user;
        let (date, subject): (String, String) = sqlx::query_as(
            "SELECT current_date::text, subject FROM users WHERE id = $1",
        )
        .bind(user)
        .fetch_one(ctx.db())
        .await?;
        Ok(Self {
            date,
            creator: subject
                .strip_prefix("dev:")
                .unwrap_or(&subject)
                .to_string(),
        })
    }

    pub(crate) fn apply(&self, text: &str) -> String {
        let mut out = text.to_string();
        for marker in ["{{ngay}}", "{{ngay_tao}}", "{{date}}", "{{today}}"] {
            out = out.replace(marker, &self.date);
        }
        for marker in ["{{nguoi_tao}}", "{{creator}}", "{{author}}"] {
            out = out.replace(marker, &self.creator);
        }
        out
    }
}

type PageRowRaw = (i64, Option<i64>, String, bool);
type BlockRowRaw = (i64, String, String, Value, Option<i64>, f64);

pub(crate) struct Copied {
    pub root: i64,
    pub skipped: i64,
}

/// Sao chép cây trang bắt đầu từ `source` vào dưới `parent` (hoặc ra cấp ngoài cùng).
pub(crate) async fn copy_tree(
    ctx: &mut Ctx,
    workspace: i64,
    source: i64,
    parent: Option<i64>,
    substitutions: Option<&Substitutions>,
) -> Result<Copied, ApiError> {
    ctx.lock_tree(workspace).await?;
    let user = ctx.user;
    let visible: Vec<PageRowRaw> = sqlx::query_as(
        "WITH RECURSIVE tree AS (
            SELECT id, parent_id, title, inherit_permissions, 1 AS depth FROM pages
            WHERE id = $1 AND deleted_at IS NULL
            UNION
            SELECT p.id, p.parent_id, p.title, p.inherit_permissions, t.depth + 1 FROM pages p
            JOIN tree t ON p.parent_id = t.id
            WHERE p.deleted_at IS NULL AND effective_role(p.id, $2) IS NOT NULL
         )
         SELECT id, parent_id, title, inherit_permissions FROM tree ORDER BY depth, id",
    )
    .bind(source)
    .bind(user)
    .fetch_all(ctx.db())
    .await?;
    if visible.is_empty() {
        return Err(ApiError::NotFound);
    }
    let total: i64 = sqlx::query_scalar(
        "WITH RECURSIVE tree AS (
            SELECT id FROM pages WHERE id = $1 AND deleted_at IS NULL
            UNION
            SELECT p.id FROM pages p JOIN tree t ON p.parent_id = t.id
            WHERE p.deleted_at IS NULL
         )
         SELECT count(*) FROM tree",
    )
    .bind(source)
    .fetch_one(ctx.db())
    .await?;

    let mut pages: HashMap<i64, i64> = HashMap::new();
    for (id, old_parent, title, inherit) in &visible {
        let new_parent = if *id == source {
            parent
        } else {
            old_parent.and_then(|old| pages.get(&old).copied())
        };
        if *id != source && new_parent.is_none() {
            continue;
        }
        let title = substitutions.map_or_else(|| title.clone(), |subs| subs.apply(title));
        let copy: i64 = sqlx::query_scalar(
            "INSERT INTO pages(workspace_id, parent_id, title, inherit_permissions, created_by)
             VALUES ($1, $2, $3, $4, $5) RETURNING id",
        )
        .bind(workspace)
        .bind(new_parent)
        .bind(&title)
        .bind(inherit)
        .bind(user)
        .fetch_one(ctx.db())
        .await?;
        pages.insert(*id, copy);
        copy_blocks(ctx, *id, copy, substitutions).await?;
    }

    let sources: Vec<i64> = pages.keys().copied().collect();
    let links: Vec<(i64, i64)> =
        sqlx::query_as("SELECT source_id, target_id FROM page_links WHERE source_id = ANY($1)")
            .bind(&sources)
            .fetch_all(ctx.db())
            .await?;
    for (old_source, old_target) in links {
        let Some(&new_source) = pages.get(&old_source) else {
            continue;
        };
        // Liên kết giữa hai trang cùng trong cây trỏ sang bản sao; liên kết ra ngoài giữ nguyên.
        let new_target = pages.get(&old_target).copied().unwrap_or(old_target);
        sqlx::query(
            "INSERT INTO page_links(source_id, target_id) VALUES ($1, $2)
             ON CONFLICT (source_id, target_id) DO NOTHING",
        )
        .bind(new_source)
        .bind(new_target)
        .execute(ctx.db())
        .await?;
    }

    Ok(Copied {
        root: pages[&source],
        skipped: total - pages.len() as i64,
    })
}

async fn copy_blocks(
    ctx: &mut Ctx,
    source: i64,
    target: i64,
    substitutions: Option<&Substitutions>,
) -> Result<(), ApiError> {
    let blocks: Vec<BlockRowRaw> = sqlx::query_as(
        "SELECT id, block_type, content, props, parent_block_id, position FROM page_blocks
         WHERE page_id = $1 ORDER BY position, id",
    )
    .bind(source)
    .fetch_all(ctx.db())
    .await?;
    // Khối cha được chèn trước khối con, nên bảng đổi định danh luôn sẵn khi tới khối con.
    let mut ordered = blocks;
    ordered.sort_by(|left, right| {
        left.4
            .is_some()
            .cmp(&right.4.is_some())
            .then(left.5.total_cmp(&right.5))
            .then(left.0.cmp(&right.0))
    });
    let mut mapping: HashMap<i64, i64> = HashMap::new();
    for (id, block_type, content, props, parent, position) in ordered {
        let content = substitutions.map_or_else(|| content.clone(), |subs| subs.apply(&content));
        let mut props = props;
        if let Some(latex) = props.get_mut("latex") {
            *latex = json!(content);
        }
        let new_parent = parent.and_then(|old| mapping.get(&old).copied());
        let copy: i64 = sqlx::query_scalar(
            "INSERT INTO page_blocks(page_id, block_type, content, props, parent_block_id, position)
             VALUES ($1, $2, $3, $4, $5, $6) RETURNING id",
        )
        .bind(target)
        .bind(&block_type)
        .bind(&content)
        .bind(&props)
        .bind(new_parent)
        .bind(position)
        .fetch_one(ctx.db())
        .await?;
        mapping.insert(id, copy);
    }
    Ok(())
}

#[derive(Deserialize)]
pub(crate) struct CopyTarget {
    #[serde(default)]
    pub parent: Option<i64>,
}

/// Nơi đặt bản sao: dưới một trang có quyền sửa, hoặc ra cấp ngoài cùng của cùng không gian.
pub(crate) async fn destination(
    ctx: &mut Ctx,
    workspace: i64,
    parent: Option<i64>,
) -> Result<Option<i64>, ApiError> {
    let Some(parent) = parent else {
        ctx.member_of(workspace).await?;
        return Ok(None);
    };
    let target = ctx.open(parent, PageRole::Editor, Trash::Live).await?;
    if target.workspace != workspace {
        return Err(ApiError::Rejected(
            "Bản sao phải nằm trong cùng không gian".into(),
        ));
    }
    Ok(Some(parent))
}

pub(crate) async fn copy_page(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(ids): Path<Ids>,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    let input: CopyTarget = decode(&body).unwrap_or(CopyTarget { parent: None });
    let mut ctx = Ctx::begin(&state, &headers).await?;
    let source = ctx.open(ids.page()?, PageRole::Viewer, Trash::Live).await?;
    let parent = destination(&mut ctx, source.workspace, input.parent).await?;
    let copied = copy_tree(&mut ctx, source.workspace, source.id, parent, None).await?;
    ctx.commit().await?;
    Ok(Json(
        json!({"page": copied.root, "skipped": copied.skipped}),
    ))
}
