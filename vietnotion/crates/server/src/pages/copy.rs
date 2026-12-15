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
        let (date, subject): (String, String) =
            sqlx::query_as("SELECT current_date::text, subject FROM users WHERE id = $1")
                .bind(user)
                .fetch_one(ctx.db())
                .await?;
        Ok(Self {
            date,
            creator: subject.strip_prefix("dev:").unwrap_or(&subject).to_string(),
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
        // Bản sao không được rộng quyền hơn bản gốc. Trang gốc của lần chép nằm ở cấp ngoài cùng
        // thì nhận đúng quyền chung đang áp dụng cho bản gốc (trang riêng tư chép ra vẫn riêng
        // tư, thay vì nhận mặc định "mở cho cả không gian"); các trang khác giữ quyền chung riêng
        // của bản gốc (thường là không có — thừa hưởng từ cha mới).
        let general: Option<String> = if *id == source && new_parent.is_none() {
            let found: Option<(String, i64, String)> =
                sqlx::query_as(crate::permissions::GENERAL_ACCESS_SQL)
                    .bind(*id)
                    .fetch_optional(ctx.db())
                    .await?;
            found.map(|(role, _, _)| role)
        } else {
            sqlx::query_scalar("SELECT member_role::text FROM pages WHERE id = $1")
                .bind(*id)
                .fetch_one(ctx.db())
                .await?
        };
        sqlx::query("UPDATE pages SET member_role = $2::text::page_role WHERE id = $1")
            .bind(copy)
            .bind(general)
            .execute(ctx.db())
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

    copy_databases(ctx, &pages).await?;

    Ok(Copied {
        root: pages[&source],
        skipped: total - pages.len() as i64,
    })
}

/// Đổi mã cột/bảng/hàng cũ sang mã mới trong cấu hình JSON (quan hệ, tổng hợp, lọc, sắp xếp).
fn remap_json(value: &Value, columns: &HashMap<i64, i64>, pages: &HashMap<i64, i64>) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(key, inner)| {
                    let mapped = match (key.as_str(), inner.as_i64()) {
                        ("relation" | "target" | "column" | "column_id", Some(id)) => {
                            json!(columns.get(&id).copied().unwrap_or(id))
                        }
                        ("target_table", Some(id)) => json!(pages.get(&id).copied().unwrap_or(id)),
                        _ => remap_json(inner, columns, pages),
                    };
                    (key.clone(), mapped)
                })
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(|item| remap_json(item, columns, pages)).collect()),
        other => other.clone(),
    }
}

type ColumnRow = (i64, String, String, bool, i32, Value);
type ViewRow = (String, String, Option<i64>, Vec<i64>, Vec<i64>, Option<Value>, Value, Option<i64>, Option<i64>);

/// Trang nào trong cây là bảng dữ liệu thì bản sao cũng là bảng: cột, chế độ xem, hàng và ô được
/// chép theo, mã cột/hàng trong cấu hình được đổi sang mã mới.
async fn copy_databases(ctx: &mut Ctx, pages: &HashMap<i64, i64>) -> Result<(), ApiError> {
    let sources: Vec<i64> = pages.keys().copied().collect();
    let tables: Vec<i64> = sqlx::query_scalar("SELECT page_id FROM db_tables WHERE page_id = ANY($1) ORDER BY page_id")
        .bind(&sources)
        .fetch_all(ctx.db())
        .await?;
    if tables.is_empty() {
        return Ok(());
    }
    let mut columns: HashMap<i64, i64> = HashMap::new();
    let mut table_columns: Vec<(i64, Vec<ColumnRow>)> = Vec::new();
    for table in &tables {
        let new_table = pages[table];
        sqlx::query("INSERT INTO db_tables(page_id) VALUES ($1)").bind(new_table).execute(ctx.db()).await?;
        let rows: Vec<ColumnRow> = sqlx::query_as(
            "SELECT id, name, kind::text, required, position, config FROM db_columns WHERE table_id = $1 ORDER BY position, id",
        )
        .bind(table)
        .fetch_all(ctx.db())
        .await?;
        for (id, name, kind, required, position, _) in &rows {
            let copy: i64 = sqlx::query_scalar(
                "INSERT INTO db_columns(table_id, name, kind, required, position) VALUES ($1, $2, $3::db_column_kind, $4, $5) RETURNING id",
            )
            .bind(new_table)
            .bind(name)
            .bind(kind)
            .bind(required)
            .bind(position)
            .fetch_one(ctx.db())
            .await?;
            columns.insert(*id, copy);
        }
        table_columns.push((*table, rows));
    }
    // Cấu hình cột (quan hệ, tổng hợp) đọc mã của cột khác: ghi sau khi mọi cột đã có mã mới.
    for (_, rows) in &table_columns {
        for (id, _, _, _, _, config) in rows {
            sqlx::query("UPDATE db_columns SET config = $2 WHERE id = $1")
                .bind(columns[id])
                .bind(remap_json(config, &columns, pages))
                .execute(ctx.db())
                .await?;
        }
    }
    for table in &tables {
        let new_table = pages[table];
        let views: Vec<ViewRow> = sqlx::query_as(
            "SELECT name, kind, group_by, hidden_columns, column_order, filter, sorts, date_column, end_column
               FROM db_views WHERE table_id = $1 ORDER BY id",
        )
        .bind(table)
        .fetch_all(ctx.db())
        .await?;
        let map = |id: i64| columns.get(&id).copied();
        for (name, kind, group_by, hidden, order, filter, sorts, date_column, end_column) in views {
            sqlx::query(
                "INSERT INTO db_views(table_id, name, kind, group_by, hidden_columns, column_order, filter, sorts, date_column, end_column)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
            )
            .bind(new_table)
            .bind(&name)
            .bind(&kind)
            .bind(group_by.and_then(map))
            .bind(hidden.iter().filter_map(|id| map(*id)).collect::<Vec<_>>())
            .bind(order.iter().filter_map(|id| map(*id)).collect::<Vec<_>>())
            .bind(filter.map(|f| remap_json(&f, &columns, pages)))
            .bind(remap_json(&sorts, &columns, pages))
            .bind(date_column.and_then(map))
            .bind(end_column.and_then(map))
            .execute(ctx.db())
            .await?;
        }
        let rows: Vec<(i64, f64)> = sqlx::query_as("SELECT page_id, position FROM db_rows WHERE table_id = $1")
            .bind(table)
            .fetch_all(ctx.db())
            .await?;
        for (row, position) in rows {
            // Hàng người sao chép không xem được thì đã không được chép trang, bỏ luôn hàng.
            let Some(&new_row) = pages.get(&row) else { continue };
            sqlx::query("INSERT INTO db_rows(page_id, table_id, position) VALUES ($1, $2, $3)")
                .bind(new_row)
                .bind(new_table)
                .bind(position)
                .execute(ctx.db())
                .await?;
            let cells: Vec<(i64, Value)> = sqlx::query_as("SELECT column_id, value FROM db_cells WHERE row_id = $1")
                .bind(row)
                .fetch_all(ctx.db())
                .await?;
            for (column, value) in cells {
                let Some(&new_column) = columns.get(&column) else { continue };
                // Ô quan hệ chứa mã hàng: hàng trong cùng cây trỏ sang bản sao.
                let value = match value.as_array() {
                    Some(ids) if ids.iter().all(Value::is_i64) => {
                        json!(ids.iter().filter_map(Value::as_i64).map(|id| pages.get(&id).copied().unwrap_or(id)).collect::<Vec<_>>())
                    }
                    _ => value,
                };
                sqlx::query("INSERT INTO db_cells(row_id, column_id, value) VALUES ($1, $2, $3)")
                    .bind(new_row)
                    .bind(new_column)
                    .bind(&value)
                    .execute(ctx.db())
                    .await?;
            }
        }
    }
    Ok(())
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
