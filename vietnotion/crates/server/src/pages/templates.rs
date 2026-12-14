//! Mẫu trang: đánh dấu một cây trang làm mẫu, danh sách mẫu của không gian (có sẵn bộ mẫu cho
//! sinh viên) và tạo trang mới từ mẫu bằng cách sao chép cả cây với định danh mới.

use axum::{
    body::Bytes,
    extract::{Path, State},
    http::HeaderMap,
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};

use super::{
    copy::{self, CopyTarget, Substitutions},
    decode, Ctx, Ids, Trash,
};
use crate::{permissions::PageRole, ApiError, AppState};

/// Bộ mẫu dựng sẵn: sinh từ `tools/demo/templates.py` (nguồn duy nhất, sửa mẫu ở đó rồi chạy lại) và
/// nhúng vào tệp thực thi. Mỗi mẫu có nhóm; có thể kèm trang con. `{{ngay}}` và `{{nguoi_tao}}` là chỗ
/// đánh dấu được điền khi tạo trang từ mẫu.
const STARTER_JSON: &str = include_str!("starter_templates.json");

#[derive(Deserialize)]
struct StarterBlock {
    #[serde(rename = "type")]
    kind: String,
    content: String,
    #[serde(default)]
    props: Value,
    #[serde(default)]
    children: Vec<StarterBlock>,
}

#[derive(Deserialize)]
struct StarterPage {
    title: String,
    blocks: Vec<StarterBlock>,
}

#[derive(Deserialize)]
struct Starter {
    title: String,
    category: String,
    blocks: Vec<StarterBlock>,
    #[serde(default)]
    children: Vec<StarterPage>,
}

/// Bộ mẫu dựng sẵn đã đọc. Hỏng ở đây là lỗi lúc biên dịch (có bài kiểm giữ tệp luôn đọc được).
fn starters() -> &'static [Starter] {
    static PARSED: std::sync::OnceLock<Vec<Starter>> = std::sync::OnceLock::new();
    PARSED.get_or_init(|| serde_json::from_str(STARTER_JSON).expect("starter_templates.json đọc được"))
}

#[derive(Deserialize)]
struct MarkTemplate {
    #[serde(default = "yes")]
    is_template: bool,
}

fn yes() -> bool {
    true
}

/// Đánh dấu (hoặc bỏ đánh dấu) cả cây con là mẫu. Bỏ đánh dấu không đụng tới trang đã tạo từ mẫu
/// vì trang tạo từ mẫu là bản sao độc lập.
pub(crate) async fn mark(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(ids): Path<Ids>,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    let input: MarkTemplate = decode(&body).unwrap_or(MarkTemplate { is_template: true });
    let mut ctx = Ctx::begin(&state, &headers).await?;
    let page = ctx.open(ids.page()?, PageRole::Editor, Trash::Live).await?;
    let user = ctx.user;
    let marked = sqlx::query(
        "WITH RECURSIVE tree AS (
            SELECT id FROM pages WHERE id = $1 AND deleted_at IS NULL
            UNION
            SELECT p.id FROM pages p JOIN tree t ON p.parent_id = t.id
            WHERE p.deleted_at IS NULL AND effective_role(p.id, $3) IS NOT NULL
         )
         UPDATE pages SET is_template = $2 WHERE id IN (SELECT id FROM tree)",
    )
    .bind(page.id)
    .bind(input.is_template)
    .bind(user)
    .execute(ctx.db())
    .await?;
    ctx.commit().await?;
    Ok(Json(
        json!({"page": page.id, "is_template": input.is_template, "marked": marked.rows_affected()}),
    ))
}

/// Danh sách mẫu của một không gian. Không gian chưa có mẫu nào người dùng xem được thì bộ mẫu
/// sinh viên được dựng sẵn cho người đó, nên không gian mới đã có mẫu để dùng ngay.
pub(crate) async fn list(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(ids): Path<Ids>,
) -> Result<Json<Value>, ApiError> {
    let workspace = ids.workspace.ok_or(ApiError::NotFound)?;
    let mut ctx = Ctx::begin(&state, &headers).await?;
    ctx.member_of(workspace).await?;
    let mut templates = roots(&mut ctx, workspace).await?;
    if templates.is_empty() {
        seed(&mut ctx, workspace).await?;
        templates = roots(&mut ctx, workspace).await?;
    }
    ctx.commit().await?;
    Ok(Json(
        json!({"count": templates.len(), "templates": templates}),
    ))
}

/// Trang gốc của mỗi mẫu: là mẫu, không nằm trong thùng rác, và người xem có quyền xem.
async fn roots(ctx: &mut Ctx, workspace: i64) -> Result<Vec<Value>, ApiError> {
    let user = ctx.user;
    Ok(sqlx::query_scalar(
        // Kèm một dòng mô tả (khối chữ đầu tiên không phải tiêu đề) và số trang con, để thư
        // viện mẫu hiện được thẻ có nội dung thay vì chỉ một cái tên.
        "SELECT jsonb_build_object(
                    'id', p.id,
                    'title', p.title,
                    'category', p.template_category,
                    'description', (SELECT b.content FROM page_blocks b
                                     WHERE b.page_id = p.id
                                       AND b.block_type IN ('paragraph', 'callout', 'quote')
                                       AND b.content <> ''
                                     ORDER BY b.position, b.id LIMIT 1),
                    'children', (SELECT count(*) FROM pages c
                                  WHERE c.parent_id = p.id AND c.deleted_at IS NULL))
         FROM pages p
         WHERE p.workspace_id = $1 AND p.is_template AND p.deleted_at IS NULL
           AND NOT EXISTS (
               SELECT 1 FROM pages parent
               WHERE parent.id = p.parent_id AND parent.is_template
           )
           AND effective_role(p.id, $2) IS NOT NULL
         ORDER BY p.id",
    )
    .bind(workspace)
    .bind(user)
    .fetch_all(ctx.db())
    .await?)
}

/// Ghi các khối của một mẫu vào trang `page`. Khối gấp mở mang khối con qua `parent_block_id`.
async fn write_blocks(ctx: &mut Ctx, page: i64, blocks: &[StarterBlock]) -> Result<(), ApiError> {
    for (position, block) in blocks.iter().enumerate() {
        let props = super::blocks::normalize(&block.kind, &block.content, &block.props)?;
        let parent: i64 = sqlx::query_scalar(
            "INSERT INTO page_blocks(page_id, block_type, content, props, position)
             VALUES ($1, $2, $3, $4, $5) RETURNING id",
        )
        .bind(page)
        .bind(&block.kind)
        .bind(&block.content)
        .bind(&props)
        .bind(position as f64)
        .fetch_one(ctx.db())
        .await?;
        for (child_position, child) in block.children.iter().enumerate() {
            let child_props = super::blocks::normalize(&child.kind, &child.content, &child.props)?;
            sqlx::query(
                "INSERT INTO page_blocks(page_id, block_type, content, props, position, parent_block_id)
                 VALUES ($1, $2, $3, $4, $5, $6)",
            )
            .bind(page)
            .bind(&child.kind)
            .bind(&child.content)
            .bind(&child_props)
            .bind(child_position as f64)
            .bind(parent)
            .execute(ctx.db())
            .await?;
        }
    }
    Ok(())
}

/// Dựng một mẫu dựng sẵn (và trang con của nó) trong không gian.
async fn install(ctx: &mut Ctx, workspace: i64, starter: &Starter) -> Result<(), ApiError> {
    let user = ctx.user;
    let page: i64 = sqlx::query_scalar(
        "INSERT INTO pages(workspace_id, parent_id, title, created_by, is_template, template_category)
         VALUES ($1, NULL, $2, $3, true, $4) RETURNING id",
    )
    .bind(workspace)
    .bind(&starter.title)
    .bind(user)
    .bind(&starter.category)
    .fetch_one(ctx.db())
    .await?;
    write_blocks(ctx, page, &starter.blocks).await?;
    for child in &starter.children {
        let sub: i64 = sqlx::query_scalar(
            "INSERT INTO pages(workspace_id, parent_id, title, created_by, is_template)
             VALUES ($1, $2, $3, $4, true) RETURNING id",
        )
        .bind(workspace)
        .bind(page)
        .bind(&child.title)
        .bind(user)
        .fetch_one(ctx.db())
        .await?;
        write_blocks(ctx, sub, &child.blocks).await?;
    }
    Ok(())
}

async fn seed(ctx: &mut Ctx, workspace: i64) -> Result<(), ApiError> {
    for starter in starters() {
        install(ctx, workspace, starter).await?;
    }
    Ok(())
}

/// `POST /api/workspaces/:workspace/templates/starter` — thêm các mẫu dựng sẵn còn thiếu (theo tên) vào
/// một không gian đã có mẫu từ trước; mẫu cùng tên đã có thì giữ nguyên, không ghi đè bản người dùng sửa.
pub(crate) async fn add_starters(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(ids): Path<Ids>,
) -> Result<Json<Value>, ApiError> {
    let workspace = ids.workspace.ok_or(ApiError::NotFound)?;
    let mut ctx = Ctx::begin(&state, &headers).await?;
    ctx.member_of(workspace).await?;
    let existing: Vec<String> =
        sqlx::query_scalar("SELECT title FROM pages WHERE workspace_id = $1 AND is_template AND deleted_at IS NULL")
            .bind(workspace)
            .fetch_all(ctx.db())
            .await?;
    let mut added = 0;
    for starter in starters() {
        if !existing.contains(&starter.title) {
            install(&mut ctx, workspace, starter).await?;
            added += 1;
        }
    }
    ctx.commit().await?;
    Ok(Json(json!({"added": added, "total": starters().len()})))
}

/// Tạo trang từ mẫu: sao chép cả cây với định danh mới cho mọi trang và mọi khối, điền sẵn ngày
/// và người tạo, bỏ qua phần người tạo không có quyền xem và báo lại số trang bị bỏ qua.
pub(crate) async fn instantiate(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(ids): Path<Ids>,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    let input: CopyTarget = decode(&body).unwrap_or(CopyTarget { parent: None });
    let mut ctx = Ctx::begin(&state, &headers).await?;
    let source = ctx.open(ids.page()?, PageRole::Viewer, Trash::Live).await?;
    if !source.is_template {
        return Err(ApiError::Rejected("Trang này không phải mẫu".into()));
    }
    let parent = copy::destination(&mut ctx, source.workspace, input.parent).await?;
    let substitutions = Substitutions::load(&mut ctx).await?;
    let copied = copy::copy_tree(
        &mut ctx,
        source.workspace,
        source.id,
        parent,
        Some(&substitutions),
    )
    .await?;
    ctx.commit().await?;
    Ok(Json(json!({
        "page": copied.root,
        "template": source.id,
        "skipped": copied.skipped,
        "message": if copied.skipped > 0 {
            format!("Đã bỏ qua {} trang trong mẫu vì bạn không có quyền xem", copied.skipped)
        } else {
            "Đã sao chép toàn bộ mẫu".to_string()
        },
    })))
}

#[cfg(test)]
mod starter_tests {
    use super::*;

    #[test]
    fn the_embedded_starter_set_is_readable_and_every_block_is_valid() {
        let set = starters();
        assert!(set.len() >= 40, "bộ mẫu dựng sẵn phải đủ phong phú: {}", set.len());
        let mut titles = std::collections::HashSet::new();
        for starter in set {
            assert!(titles.insert(starter.title.clone()), "trùng tên mẫu: {}", starter.title);
            assert!(!starter.category.is_empty() && !starter.blocks.is_empty(), "{}", starter.title);
            // Mọi khối phải qua đúng bộ chuẩn hoá mà đường ghi thật dùng, nếu không mẫu sẽ hỏng lúc dựng.
            let all = starter.blocks.iter().chain(starter.children.iter().flat_map(|c| c.blocks.iter()));
            for block in all.flat_map(|b| std::iter::once(b).chain(b.children.iter())) {
                super::super::blocks::normalize(&block.kind, &block.content, &block.props)
                    .unwrap_or_else(|e| panic!("mẫu “{}” có khối {} hỏng: {e:?}", starter.title, block.kind));
            }
        }
    }

    #[test]
    fn categories_cover_work_study_life_and_freelance() {
        let cats: std::collections::HashSet<&str> = starters().iter().map(|s| s.category.as_str()).collect();
        for wanted in ["Công việc", "Dự án", "Kỹ thuật & Sản phẩm", "Marketing & Bán hàng", "Nhân sự", "Học tập", "Cuộc sống", "Làm tự do"] {
            assert!(cats.contains(wanted), "thiếu nhóm {wanted}: {cats:?}");
        }
    }
}
