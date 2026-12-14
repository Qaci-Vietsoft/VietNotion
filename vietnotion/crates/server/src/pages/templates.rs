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

/// Bộ mẫu sẵn cho sinh viên, dùng được ngay ở không gian mới. Mỗi mẫu là một cây một cấp gồm
/// các khối; `{{ngay}}` và `{{nguoi_tao}}` là chỗ đánh dấu được điền khi tạo trang từ mẫu.
pub const STUDENT_TEMPLATES: &[(&str, &[(&str, &str)])] = &[
    (
        "Ghi chép môn học",
        &[
            ("heading", "Ghi chép môn học"),
            ("paragraph", "Ngày: {{ngay}}"),
            ("paragraph", "Người ghi: {{nguoi_tao}}"),
            ("heading", "Ý chính"),
            ("bulleted_list", ""),
            ("heading", "Câu hỏi còn lại"),
            ("todo", ""),
        ],
    ),
    (
        "Đồ án nhóm",
        &[
            ("heading", "Đồ án nhóm"),
            ("paragraph", "Người tạo: {{nguoi_tao}} — Ngày lập: {{ngay}}"),
            ("heading", "Mục tiêu"),
            ("paragraph", ""),
            ("heading", "Phân công"),
            ("table", ""),
            ("heading", "Mốc thời gian"),
            ("numbered_list", ""),
        ],
    ),
    (
        "Kế hoạch học kỳ",
        &[
            ("heading", "Kế hoạch học kỳ"),
            ("paragraph", "Lập ngày {{ngay}} bởi {{nguoi_tao}}"),
            ("heading", "Môn học"),
            ("table", ""),
            ("heading", "Mục tiêu điểm"),
            ("bulleted_list", ""),
            ("callout", "Nhớ xem lại kế hoạch mỗi tuần."),
        ],
    ),
    (
        "Biên bản họp",
        &[
            ("heading", "Biên bản họp"),
            ("paragraph", "Ngày: {{ngay}}"),
            ("paragraph", "Chủ trì: {{nguoi_tao}}"),
            ("heading", "Tham dự"),
            ("bulleted_list", ""),
            ("heading", "Quyết định"),
            ("numbered_list", ""),
            ("heading", "Việc cần làm"),
            ("todo", ""),
        ],
    ),
];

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

async fn seed(ctx: &mut Ctx, workspace: i64) -> Result<(), ApiError> {
    let user = ctx.user;
    for (title, blocks) in STUDENT_TEMPLATES {
        let page: i64 = sqlx::query_scalar(
            "INSERT INTO pages(workspace_id, parent_id, title, created_by, is_template)
             VALUES ($1, NULL, $2, $3, true) RETURNING id",
        )
        .bind(workspace)
        .bind(title)
        .bind(user)
        .fetch_one(ctx.db())
        .await?;
        for (position, (block_type, content)) in blocks.iter().enumerate() {
            let props = super::blocks::normalize(block_type, content, &Value::Null)?;
            sqlx::query(
                "INSERT INTO page_blocks(page_id, block_type, content, props, position)
                 VALUES ($1, $2, $3, $4, $5)",
            )
            .bind(page)
            .bind(block_type)
            .bind(content)
            .bind(&props)
            .bind(position as f64)
            .execute(ctx.db())
            .await?;
        }
    }
    Ok(())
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
