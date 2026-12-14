//! Phần dùng chung của các tích hợp ngoài (cổng MCP, web clipper): đọc một trang ra Markdown và
//! ghi Markdown vào trang, **luôn qua kiểm quyền của chủ token**.

use serde_json::json;
use sqlx::PgConnection;

use crate::{
    permissions::{authorize, PageRole},
    search_data::{export::snapshot, import::markdown_blocks, import::markdown_line_block},
    ApiError,
};

/// Giới hạn một lần ghi từ ngoài vào: đủ cho một bài báo dài, không đủ để nhồi cơ sở dữ liệu.
pub const MAX_MARKDOWN_BYTES: usize = 200 * 1024;
pub const MAX_BLOCKS: usize = 2_000;
pub const MAX_TITLE_CHARS: usize = 512;

/// Trang dưới dạng Markdown: `(tiêu đề, markdown)`. Cần quyền xem.
pub async fn read_page(db: &mut PgConnection, page: i64, user: i64) -> Result<(i64, String, String), ApiError> {
    authorize(db, page, user, PageRole::Viewer).await?;
    let workspace: i64 = sqlx::query_scalar("SELECT workspace_id FROM pages WHERE id = $1 AND deleted_at IS NULL")
        .bind(page)
        .fetch_optional(&mut *db)
        .await?
        .ok_or(ApiError::NotFound)?;
    let shot = snapshot(db, page, user).await?;
    Ok((workspace, shot.title, shot.markdown))
}

fn check_markdown(markdown: &str) -> Result<Vec<String>, ApiError> {
    if markdown.len() > MAX_MARKDOWN_BYTES {
        return Err(ApiError::Rejected(format!("Nội dung quá lớn (tối đa {} KB).", MAX_MARKDOWN_BYTES / 1024)));
    }
    let blocks = markdown_blocks(markdown, false);
    if blocks.len() > MAX_BLOCKS {
        return Err(ApiError::Rejected(format!("Nội dung có quá nhiều khối (tối đa {MAX_BLOCKS}).")));
    }
    Ok(blocks)
}

async fn insert_blocks(db: &mut PgConnection, page: i64, blocks: &[String], first_position: f64) -> Result<(), ApiError> {
    if blocks.is_empty() {
        return Ok(());
    }
    let (mut types, mut contents, mut props) = (Vec::new(), Vec::new(), Vec::new());
    for block in blocks {
        let (block_type, content, block_props) = markdown_line_block(block);
        types.push(block_type.to_string());
        contents.push(content);
        props.push(block_props);
    }
    sqlx::query(
        "INSERT INTO page_blocks (page_id, block_type, content, props, position)
         SELECT $1, t.block_type, t.content, t.props, $5 + t.ord - 1
           FROM unnest($2::text[], $3::text[], $4::jsonb[]) WITH ORDINALITY AS t(block_type, content, props, ord)
         ORDER BY t.ord",
    )
    .bind(page)
    .bind(&types)
    .bind(&contents)
    .bind(&props)
    .bind(first_position)
    .execute(db)
    .await?;
    Ok(())
}

/// Tạo trang mới từ Markdown. Có `parent` thì cần quyền sửa trang đó (và phải cùng không gian);
/// không thì người tạo phải là thành viên không gian. Trả `(mã trang, tiêu đề đã dùng)`.
pub async fn create_page(
    db: &mut PgConnection,
    workspace: i64,
    parent: Option<i64>,
    user: i64,
    title: &str,
    markdown: &str,
    leading: &[String],
) -> Result<i64, ApiError> {
    let title = title.trim();
    if title.is_empty() || title.chars().count() > MAX_TITLE_CHARS {
        return Err(ApiError::InvalidInput);
    }
    let mut blocks: Vec<String> = leading.to_vec();
    blocks.extend(check_markdown(markdown)?);
    match parent {
        Some(parent) => {
            authorize(db, parent, user, PageRole::Editor).await?;
            let same: Option<bool> = sqlx::query_scalar("SELECT workspace_id = $2 AND deleted_at IS NULL FROM pages WHERE id = $1")
                .bind(parent)
                .bind(workspace)
                .fetch_optional(&mut *db)
                .await?;
            if same != Some(true) {
                return Err(ApiError::NotFound);
            }
        }
        None => {
            let member: Option<i64> = sqlx::query_scalar("SELECT user_id FROM workspace_members WHERE workspace_id = $1 AND user_id = $2")
                .bind(workspace)
                .bind(user)
                .fetch_optional(&mut *db)
                .await?;
            member.ok_or(ApiError::NotFound)?;
        }
    }
    let page: i64 = sqlx::query_scalar(
        "INSERT INTO pages(workspace_id, parent_id, title, created_by) VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind(workspace)
    .bind(parent)
    .bind(title)
    .bind(user)
    .fetch_one(&mut *db)
    .await?;
    insert_blocks(db, page, &blocks, 0.0).await?;
    Ok(page)
}

/// Thêm Markdown vào cuối một trang. Cần quyền sửa.
pub async fn append(db: &mut PgConnection, page: i64, user: i64, markdown: &str) -> Result<(i64, usize), ApiError> {
    authorize(db, page, user, PageRole::Editor).await?;
    let blocks = check_markdown(markdown)?;
    let workspace: i64 = sqlx::query_scalar("SELECT workspace_id FROM pages WHERE id = $1 AND deleted_at IS NULL")
        .bind(page)
        .fetch_optional(&mut *db)
        .await?
        .ok_or(ApiError::NotFound)?;
    let last: f64 = sqlx::query_scalar("SELECT COALESCE(max(position), -1) FROM page_blocks WHERE page_id = $1 AND parent_block_id IS NULL")
        .bind(page)
        .fetch_one(&mut *db)
        .await?;
    insert_blocks(db, page, &blocks, last + 1.0).await?;
    Ok((workspace, blocks.len()))
}

/// Chuỗi `json!` rỗng dùng làm `detail` mặc định của sự kiện kiểm toán.
pub fn detail(via: &str) -> serde_json::Value {
    json!({ "via": via })
}
