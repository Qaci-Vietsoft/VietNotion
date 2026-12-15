//! Cây trang: tạo trang con không giới hạn cấp, lấy cả cây con, chuyển trang (chặn chu trình),
//! thùng rác theo cả cây và khôi phục.

use axum::{
    body::Bytes,
    extract::{Path, State},
    http::HeaderMap,
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgConnection;

use super::{decode, Ctx, Ids, Trash};
use crate::{permissions::PageRole, ApiError, AppState};

#[derive(Deserialize)]
struct NewPage {
    title: String,
}

#[derive(Deserialize)]
struct MoveTarget {
    /// `None` nghĩa là đưa trang ra cấp ngoài cùng.
    #[serde(default)]
    parent: Option<i64>,
}

/// Số cấp của một trang, trang ngoài cùng là cấp 1.
pub(crate) async fn depth(db: &mut PgConnection, page: i64) -> Result<i64, ApiError> {
    Ok(sqlx::query_scalar(
        "WITH RECURSIVE up AS (
            SELECT id, parent_id, 1 AS depth FROM pages WHERE id = $1
            UNION
            SELECT p.id, p.parent_id, up.depth + 1 FROM up JOIN pages p ON p.id = up.parent_id
         )
         SELECT coalesce(max(depth), 0)::bigint FROM up",
    )
    .bind(page)
    .fetch_one(db)
    .await?)
}

pub(crate) async fn create_child(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(ids): Path<Ids>,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    let mut ctx = Ctx::begin(&state, &headers).await?;
    let parent = ctx.open(ids.page()?, PageRole::Editor, Trash::Live).await?;
    let input: NewPage = decode(&body)?;
    if input.title.trim().is_empty() || input.title.len() > 512 {
        return Err(ApiError::InvalidInput);
    }
    ctx.lock_tree(parent.workspace).await?;
    let user = ctx.user;
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO pages(workspace_id, parent_id, title, created_by)
         VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind(parent.workspace)
    .bind(parent.id)
    .bind(&input.title)
    .bind(user)
    .fetch_one(ctx.db())
    .await?;
    let level = depth(ctx.db(), id).await?;
    ctx.commit().await?;
    Ok(Json(
        json!({"id": id, "parent_id": parent.id, "title": input.title, "depth": level}),
    ))
}

/// Đổi tên trang. Cần quyền sửa, như mọi thay đổi nội dung trang khác.
///
/// Có đường này thì giao diện tạo được ngay một trang "Không tên" rồi cho sửa tiêu đề ngay trên
/// trang, thay cho hộp hỏi tên của trình duyệt.
pub(crate) async fn rename(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(ids): Path<Ids>,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    let mut ctx = Ctx::begin(&state, &headers).await?;
    let page = ctx.open(ids.page()?, PageRole::Editor, Trash::Live).await?;
    let input: NewPage = decode(&body)?;
    let title = input.title.trim();
    if title.is_empty() || title.len() > 512 {
        return Err(ApiError::InvalidInput);
    }
    sqlx::query("UPDATE pages SET title = $2, updated_at = now() WHERE id = $1")
        .bind(page.id)
        .bind(title)
        .execute(ctx.db())
        .await?;
    ctx.commit().await?;
    Ok(Json(json!({"id": page.id, "title": title})))
}

/// Cả cây con trong một lần gọi, đã lọc theo quyền xem và bỏ trang trong thùng rác.
pub(crate) async fn subtree(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(ids): Path<Ids>,
) -> Result<Json<Value>, ApiError> {
    let mut ctx = Ctx::begin(&state, &headers).await?;
    let page = ctx.open(ids.page()?, PageRole::Viewer, Trash::Live).await?;
    let user = ctx.user;
    let pages: Vec<Value> = sqlx::query_scalar(
        "WITH RECURSIVE tree AS (
            SELECT id, parent_id, title, 1 AS depth FROM pages
            WHERE id = $1 AND deleted_at IS NULL
            UNION
            SELECT p.id, p.parent_id, p.title, t.depth + 1 FROM pages p
            JOIN tree t ON p.parent_id = t.id
            WHERE p.deleted_at IS NULL AND effective_role(p.id, $2) IS NOT NULL
              -- Hàng của bảng dữ liệu cũng là trang con, nhưng không hiện trong cây (như Notion):
              -- bảng 500 hàng không được thả 500 trang vào thanh bên. Hàng mở từ chính bảng.
              AND NOT EXISTS (SELECT 1 FROM db_rows r WHERE r.page_id = p.id)
         )
         SELECT jsonb_build_object('id', id, 'parent_id', parent_id, 'title', title,
                                   'depth', depth,
                                   'role', effective_role(id, $2),
                                   'is_database', EXISTS (SELECT 1 FROM db_tables d WHERE d.page_id = tree.id))
         FROM tree ORDER BY depth, id",
    )
    .bind(page.id)
    .bind(user)
    .fetch_all(ctx.db())
    .await?;
    ctx.commit().await?;
    Ok(Json(json!({"count": pages.len(), "pages": pages})))
}

/// `true` khi `candidate` nằm trong cây con của `page` (kể cả chính nó).
pub(crate) async fn is_descendant(
    db: &mut PgConnection,
    page: i64,
    candidate: i64,
) -> Result<bool, ApiError> {
    Ok(sqlx::query_scalar(
        "WITH RECURSIVE down AS (
            SELECT id FROM pages WHERE id = $1
            UNION
            SELECT p.id FROM pages p JOIN down d ON p.parent_id = d.id
         )
         SELECT EXISTS (SELECT 1 FROM down WHERE id = $2)",
    )
    .bind(page)
    .bind(candidate)
    .fetch_one(db)
    .await?)
}

pub(crate) async fn move_page(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(ids): Path<Ids>,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    let input: MoveTarget = decode(&body)?;
    let mut ctx = Ctx::begin(&state, &headers).await?;
    let page = ctx.open(ids.page()?, PageRole::Editor, Trash::Live).await?;
    // Khóa trước khi kiểm chu trình: yêu cầu đến sau luôn thấy kết quả của yêu cầu đến trước.
    ctx.lock_tree(page.workspace).await?;
    if let Some(parent) = input.parent {
        let target = ctx.open(parent, PageRole::Editor, Trash::Live).await?;
        if target.workspace != page.workspace {
            return Err(ApiError::Rejected(
                "Không chuyển trang sang không gian khác".into(),
            ));
        }
        if is_descendant(ctx.db(), page.id, parent).await? {
            return Err(ApiError::Rejected(
                "Trang đích nằm trong cây con của trang được chuyển, thao tác sẽ tạo thành vòng"
                    .into(),
            ));
        }
    }
    // Hàng của bảng dữ liệu là một trang nhưng thuộc về bảng: chuyển ra ngoài thì hàng vẫn nằm
    // trong bảng mà quyền lại theo chỗ mới (bảng hạn chế mà hàng lộ ra). Trang thường cũng không
    // chui vào trong bảng được — ở đó chỉ có hàng.
    let (is_row, into_table): (bool, bool) = sqlx::query_as(
        "SELECT EXISTS (SELECT 1 FROM db_rows WHERE page_id = $1),
                EXISTS (SELECT 1 FROM db_tables WHERE page_id = $2)",
    )
    .bind(page.id)
    .bind(input.parent)
    .fetch_one(ctx.db())
    .await?;
    if is_row {
        return Err(ApiError::Rejected(
            "Đây là một hàng của bảng dữ liệu: sắp xếp hay xoá hàng ngay trong bảng.".into(),
        ));
    }
    if into_table {
        return Err(ApiError::Rejected(
            "Không chuyển trang vào trong bảng dữ liệu; thêm một hàng mới trong bảng.".into(),
        ));
    }
    crate::permissions::keep_access_on_move(ctx.db(), page.id, input.parent.is_none()).await?;
    sqlx::query("UPDATE pages SET parent_id = $2, updated_at = now() WHERE id = $1")
        .bind(page.id)
        .bind(input.parent)
        .execute(ctx.db())
        .await?;
    if input.parent.is_none() {
        keep_reachable(ctx.db(), page.id).await?;
    }
    let level = depth(ctx.db(), page.id).await?;
    ctx.commit().await?;
    Ok(Json(
        json!({"id": page.id, "parent_id": input.parent, "depth": level}),
    ))
}

/// Trang ra cấp ngoài cùng thì không còn trang cha để thừa hưởng quyền, nên người tạo giữ quyền
/// chủ đúng như khi trang ngoài cùng được tạo mới (trigger `initial_page_owner`).
async fn keep_reachable(db: &mut PgConnection, page: i64) -> Result<(), ApiError> {
    sqlx::query(
        "INSERT INTO page_permissions(page_id, user_id, role)
         SELECT id, created_by, 'owner' FROM pages WHERE id = $1 AND parent_id IS NULL
         ON CONFLICT (page_id, user_id) DO NOTHING",
    )
    .bind(page)
    .execute(db)
    .await?;
    Ok(())
}

pub(crate) async fn trash(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(ids): Path<Ids>,
) -> Result<Json<Value>, ApiError> {
    let mut ctx = Ctx::begin(&state, &headers).await?;
    let page = ctx.open(ids.page()?, PageRole::Editor, Trash::Live).await?;
    ctx.lock_tree(page.workspace).await?;
    let user = ctx.user;
    // Thiếu quyền sửa ở bất kỳ trang nào trong cây thì cả thao tác bị từ chối.
    let blocked: i64 = sqlx::query_scalar(
        "WITH RECURSIVE tree AS (
            SELECT id FROM pages WHERE id = $1 AND deleted_at IS NULL
            UNION
            SELECT p.id FROM pages p JOIN tree t ON p.parent_id = t.id
            WHERE p.deleted_at IS NULL
         )
         SELECT count(*) FROM tree
         WHERE coalesce(effective_role(tree.id, $2), 'viewer') < 'editor'",
    )
    .bind(page.id)
    .bind(user)
    .fetch_one(ctx.db())
    .await?;
    if blocked > 0 {
        return Err(ApiError::Forbidden);
    }
    let trashed = sqlx::query(
        "WITH RECURSIVE tree AS (
            SELECT id FROM pages WHERE id = $1 AND deleted_at IS NULL
            UNION
            SELECT p.id FROM pages p JOIN tree t ON p.parent_id = t.id
            WHERE p.deleted_at IS NULL
         )
         UPDATE pages SET deleted_at = now(), trash_root_id = $1
         WHERE id IN (SELECT id FROM tree)",
    )
    .bind(page.id)
    .execute(ctx.db())
    .await?;
    ctx.commit().await?;
    Ok(Json(json!({"trashed": trashed.rows_affected()})))
}

pub(crate) async fn restore(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(ids): Path<Ids>,
) -> Result<Json<Value>, ApiError> {
    let mut ctx = Ctx::begin(&state, &headers).await?;
    let page = ctx
        .open(ids.page()?, PageRole::Editor, Trash::Trashed)
        .await?;
    ctx.lock_tree(page.workspace).await?;
    let root: Option<i64> = sqlx::query_scalar("SELECT trash_root_id FROM pages WHERE id = $1")
        .bind(page.id)
        .fetch_one(ctx.db())
        .await?;
    if root != Some(page.id) {
        return Err(ApiError::Rejected(
            "Khôi phục cả cây từ trang gốc của lần xóa".into(),
        ));
    }
    let restored = sqlx::query(
        "UPDATE pages SET deleted_at = NULL, trash_root_id = NULL WHERE trash_root_id = $1",
    )
    .bind(page.id)
    .execute(ctx.db())
    .await?;
    // Trang cha cũ không còn (bị xóa vĩnh viễn hoặc vẫn trong thùng rác) thì ra cấp ngoài cùng,
    // giữ nguyên ai đang mở được nó.
    let orphaned: bool = sqlx::query_scalar(
        "SELECT parent_id IS NOT NULL AND NOT EXISTS (
            SELECT 1 FROM pages parent WHERE parent.id = pages.parent_id AND parent.deleted_at IS NULL)
           FROM pages WHERE id = $1",
    )
    .bind(page.id)
    .fetch_one(ctx.db())
    .await?;
    if orphaned {
        crate::permissions::keep_access_on_move(ctx.db(), page.id, true).await?;
    }
    sqlx::query(
        "UPDATE pages SET parent_id = NULL WHERE id = $1 AND parent_id IS NOT NULL
         AND NOT EXISTS (
            SELECT 1 FROM pages parent
            WHERE parent.id = pages.parent_id AND parent.deleted_at IS NULL
         )",
    )
    .bind(page.id)
    .execute(ctx.db())
    .await?;
    keep_reachable(ctx.db(), page.id).await?;
    let parent: Option<i64> = sqlx::query_scalar("SELECT parent_id FROM pages WHERE id = $1")
        .bind(page.id)
        .fetch_one(ctx.db())
        .await?;
    ctx.commit().await?;
    Ok(Json(
        json!({"restored": restored.rows_affected(), "parent_id": parent}),
    ))
}

/// Xóa vĩnh viễn một trang đang ở thùng rác. Trang con còn lại ra cấp ngoài cùng.
pub(crate) async fn purge(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(ids): Path<Ids>,
) -> Result<Json<Value>, ApiError> {
    let mut ctx = Ctx::begin(&state, &headers).await?;
    let page = ctx
        .open(ids.page()?, PageRole::Owner, Trash::Trashed)
        .await?;
    ctx.lock_tree(page.workspace).await?;
    sqlx::query(
        "INSERT INTO page_permissions(page_id, user_id, role)
         SELECT child.id, child.created_by, 'owner' FROM pages child WHERE child.parent_id = $1
         ON CONFLICT (page_id, user_id) DO NOTHING",
    )
    .bind(page.id)
    .execute(ctx.db())
    .await?;
    sqlx::query("DELETE FROM pages WHERE id = $1")
        .bind(page.id)
        .execute(ctx.db())
        .await?;
    ctx.commit().await?;
    Ok(Json(json!({"purged": page.id})))
}
