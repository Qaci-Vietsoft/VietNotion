//! Đường vào của không gian làm việc: liệt kê không gian của người đang đăng nhập, mở một không
//! gian mới và liệt kê hay tạo trang ngoài cùng.
//!
//! Phần còn lại của API luôn bắt đầu từ một trang đã biết (`/api/pages/:page/...`), nên nếu
//! thiếu những đường này thì giao diện web không có cách nào tự dựng được cây trang đầu tiên.
//! Quyền vẫn đi qua đúng một hàm kiểm quyền dùng chung: tư cách thành viên cho thao tác ở mức
//! không gian, [`crate::permissions::effective_role`] cho từng trang.

use axum::{
    body::Bytes,
    extract::{Path, State},
    http::HeaderMap,
    routing::get,
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgConnection;

use crate::{pages::decode, ApiError, AppState};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/workspaces", get(list).post(create))
        .route(
            "/api/workspaces/:workspace/pages",
            get(root_pages).post(create_root_page),
        )
        .route("/api/workspaces/:workspace/trash", get(trashed_pages))
        .route("/api/workspaces/:workspace/shared", get(shared_pages))
        // Lời mời vào không gian / chia sẻ trang: mỗi handler tự kiểm quyền như ở đây.
        .merge(crate::invitations::router())
}

#[derive(Deserialize)]
struct Named {
    name: String,
}

/// Trang ngoài cùng mới: mặc định mở cho cả không gian; `private` thì chỉ người tạo.
#[derive(Deserialize)]
struct NewRootPage {
    title: String,
    #[serde(default)]
    private: bool,
}

fn check_name(name: &str) -> Result<(), ApiError> {
    if name.trim().is_empty() || name.len() > 512 {
        return Err(ApiError::InvalidInput);
    }
    Ok(())
}

/// Vai trò của người dùng trong không gian, hoặc `NotFound` nếu không phải thành viên.
///
/// Người ngoài không được biết không gian đó có tồn tại, nên trả `NotFound` chứ không phải
/// `Forbidden`.
async fn member_role(db: &mut PgConnection, workspace: i64, user: i64) -> Result<String, ApiError> {
    sqlx::query_scalar(
        "SELECT role FROM workspace_members WHERE workspace_id = $1 AND user_id = $2",
    )
    .bind(workspace)
    .bind(user)
    .fetch_optional(db)
    .await?
    .ok_or(ApiError::NotFound)
}

async fn list(State(state): State<AppState>, headers: HeaderMap) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let rows: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object('id', w.id, 'name', w.name, 'role', m.role)
           FROM workspaces w JOIN workspace_members m ON m.workspace_id = w.id
          WHERE m.user_id = $1 ORDER BY w.id",
    )
    .bind(user)
    .fetch_all(state.pool()?)
    .await?;
    Ok(Json(json!({"count": rows.len(), "workspaces": rows})))
}

async fn create(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let input: Named = decode(&body)?;
    check_name(&input.name)?;
    let mut tx = state.pool()?.begin().await?;
    let id: i64 = sqlx::query_scalar("INSERT INTO workspaces(name) VALUES ($1) RETURNING id")
        .bind(&input.name)
        .fetch_one(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO workspace_members VALUES ($1, $2, 'admin')")
        .bind(id)
        .bind(user)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(json!({"id": id, "name": input.name, "role": "admin"})))
}

/// Trang ngoài cùng của một không gian mà người gọi được xem.
async fn root_pages(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(workspace): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let mut tx = state.pool()?.begin().await?;
    member_role(&mut tx, workspace, user).await?;
    let rows: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object('id', p.id, 'parent_id', NULL::bigint, 'title', p.title,
                                   'depth', 1, 'role', effective_role(p.id, $2),
                                   'shared_with_workspace', p.member_role IS NOT NULL,
                                   'mine', p.created_by = $2)
           FROM pages p
          WHERE p.workspace_id = $1 AND p.parent_id IS NULL AND p.deleted_at IS NULL
            AND p.is_template = false AND effective_role(p.id, $2) IS NOT NULL
          ORDER BY p.id",
    )
    .bind(workspace)
    .bind(user)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({"count": rows.len(), "pages": rows})))
}

/// "Được chia sẻ với tôi" (như Notion): trang ngoài cùng mà **người khác** tạo rồi chia sẻ cho
/// mình, cộng trang không với tới được từ cây vì không xem được trang cha (ví dụ được cấp riêng
/// một trang con của trang hạn chế). Trang có cha xem được thì đã hiện trong cây con của cha,
/// nên không liệt kê lại — mỗi trang chỉ hiện một chỗ.
async fn shared_pages(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(workspace): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let mut tx = state.pool()?.begin().await?;
    member_role(&mut tx, workspace, user).await?;
    let rows: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object('id', p.id, 'parent_id', NULL::bigint, 'title', p.title,
                                   'depth', 1, 'role', effective_role(p.id, $2),
                                   'orphan', p.parent_id IS NOT NULL)
           FROM pages p
          WHERE p.workspace_id = $1 AND p.deleted_at IS NULL AND p.is_template = false
            AND NOT EXISTS (SELECT 1 FROM db_rows r WHERE r.page_id = p.id)
            AND effective_role(p.id, $2) IS NOT NULL
            AND (
                 (p.parent_id IS NOT NULL AND effective_role(p.parent_id, $2) IS NULL)
              OR (p.parent_id IS NULL AND p.created_by IS DISTINCT FROM $2
                  AND (p.member_role IS NULL OR EXISTS (
                        SELECT 1 FROM workspace_members m
                         WHERE m.workspace_id = p.workspace_id AND m.user_id = $2 AND m.role = 'guest')))
            )
          ORDER BY p.title, p.id",
    )
    .bind(workspace)
    .bind(user)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({"count": rows.len(), "pages": rows})))
}

/// Gốc của từng lần xóa đang nằm trong thùng rác: đúng những trang `POST /restore` nhận.
async fn trashed_pages(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(workspace): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let mut tx = state.pool()?.begin().await?;
    member_role(&mut tx, workspace, user).await?;
    let rows: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object('id', p.id, 'title', p.title,
                                   'deleted_at', p.deleted_at)
           FROM pages p
          WHERE p.workspace_id = $1 AND p.trash_root_id = p.id
            AND effective_role(p.id, $2) IS NOT NULL
          ORDER BY p.deleted_at DESC, p.id",
    )
    .bind(workspace)
    .bind(user)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({"count": rows.len(), "pages": rows})))
}

/// Trang ngoài cùng mới. Trigger `initial_page_owner` cho người tạo quyền chủ trang, trigger
/// `root_page_shared_with_workspace` mở trang cho mọi thành viên; trang riêng tư thì tắt ngay.
/// Khách không tạo được trang ngoài cùng: khách chỉ làm việc trong trang được mời.
async fn create_root_page(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(workspace): Path<i64>,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let input: NewRootPage = decode(&body)?;
    check_name(&input.title)?;
    let mut tx = state.pool()?.begin().await?;
    if member_role(&mut tx, workspace, user).await? == "guest" {
        return Err(ApiError::Forbidden);
    }
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO pages(workspace_id, parent_id, title, created_by)
         VALUES ($1, NULL, $2, $3) RETURNING id",
    )
    .bind(workspace)
    .bind(&input.title)
    .bind(user)
    .fetch_one(&mut *tx)
    .await?;
    if input.private {
        sqlx::query("UPDATE pages SET member_role = NULL WHERE id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(Json(json!({
        "id": id, "parent_id": Value::Null, "title": input.title, "depth": 1,
        "shared_with_workspace": !input.private,
    })))
}
