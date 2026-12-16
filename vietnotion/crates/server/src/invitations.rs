//! Lời mời vào không gian và lời mời chia sẻ trang.
//!
//! Trước đây quản trị thêm thẳng một người vào không gian, và người đó phải đăng nhập trước một
//! lần. Giờ mọi lời thêm từ bên ngoài đều là một lời mời chờ người nhận chấp nhận:
//!
//! * Quản trị mời vào không gian (`member` hoặc `admin`).
//! * Chủ trang mời một người chưa ở trong không gian xem trang đó với vai trò `viewer`,
//!   `commenter`, `editor` hoặc `owner`. Chấp nhận thì người nhận vào không gian với vai trò
//!   thành viên và chỉ thấy những trang được chia sẻ. Người đã ở trong không gian thì được cấp
//!   quyền ngay, không cần mời.
//!
//! Người được mời nêu bằng định danh đăng nhập: email (viết thường) ở bản mạng, tên ở bản chạy
//! máy với đăng nhập phát triển (`dev:<tên>`). Mỗi handler tự kiểm quyền, giống `workspaces`.

use axum::{
    body::Bytes,
    extract::{Path, State},
    http::HeaderMap,
    routing::{delete, get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgConnection;

use crate::{
    pages::decode,
    permissions::{authorize, PageRole},
    ApiError, AppState,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/invitations", get(mine))
        .route("/api/invitations/:invitation", delete(revoke))
        .route("/api/invitations/:invitation/accept", post(accept))
        .route("/api/invitations/:invitation/decline", post(decline))
        .route(
            "/api/workspaces/:workspace/invitations",
            get(workspace_pending).post(invite_to_workspace),
        )
        .route(
            "/api/pages/:page/invitations",
            get(page_pending).post(invite_to_page),
        )
}

#[derive(Deserialize)]
struct Invite {
    subject: String,
    role: String,
}

/// Email viết thường, tên giữ nguyên; bỏ tiền tố `dev:` nếu người dùng gõ cả vào.
fn normalize(subject: &str) -> Result<String, ApiError> {
    let trimmed = subject.trim();
    let trimmed = trimmed.strip_prefix("dev:").unwrap_or(trimmed).trim();
    if trimmed.is_empty() || trimmed.len() > 256 {
        return Err(ApiError::InvalidInput);
    }
    Ok(if trimmed.contains('@') { trimmed.to_lowercase() } else { trimmed.to_string() })
}

/// Câu SQL: tài khoản `users u` khớp với lời mời `i`.
const MATCHES: &str = "(u.subject = i.subject OR u.subject = 'dev:' || i.subject)";

async fn subject_of(db: &mut PgConnection, user: i64) -> Result<String, ApiError> {
    Ok(sqlx::query_scalar("SELECT subject FROM users WHERE id = $1")
        .bind(user)
        .fetch_one(db)
        .await?)
}

/// Tài khoản (nếu đã có) ứng với một định danh được mời.
async fn account_for(db: &mut PgConnection, subject: &str) -> Result<Option<i64>, ApiError> {
    Ok(sqlx::query_scalar(
        "SELECT id FROM users WHERE subject = $1 OR subject = 'dev:' || $1
         ORDER BY subject = $1 DESC LIMIT 1",
    )
    .bind(subject)
    .fetch_optional(db)
    .await?)
}

async fn workspace_role(db: &mut PgConnection, workspace: i64, user: i64) -> Result<Option<String>, ApiError> {
    Ok(sqlx::query_scalar("SELECT role FROM workspace_members WHERE workspace_id=$1 AND user_id=$2")
        .bind(workspace)
        .bind(user)
        .fetch_optional(db)
        .await?)
}

/// Một lời mời dạng JSON cho giao diện: ai mời, vào đâu, với quyền gì.
const SHAPE: &str = "jsonb_build_object(
    'id', i.id, 'subject', i.subject, 'workspace_id', i.workspace_id, 'workspace_name', w.name,
    'workspace_role', i.workspace_role, 'page_id', i.page_id, 'page_title', p.title,
    'page_role', i.page_role::text, 'invited_by', inviter.subject, 'created_at', i.created_at)";
const FROM: &str = "FROM invitations i
    JOIN workspaces w ON w.id = i.workspace_id
    JOIN users inviter ON inviter.id = i.invited_by
    LEFT JOIN pages p ON p.id = i.page_id";

async fn mine(State(state): State<AppState>, headers: HeaderMap) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let rows: Vec<Value> = sqlx::query_scalar(&format!(
        "SELECT {SHAPE} {FROM} JOIN users u ON u.id = $1 AND {MATCHES}
         WHERE i.status = 'pending' ORDER BY i.id"
    ))
    .bind(user)
    .fetch_all(state.pool()?)
    .await?;
    Ok(Json(json!({"count": rows.len(), "invitations": rows})))
}

async fn workspace_pending(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(workspace): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let mut db = state.pool()?.acquire().await?;
    match workspace_role(&mut db, workspace, user).await?.as_deref() {
        Some("admin") => {}
        Some(_) => return Err(ApiError::Forbidden),
        None => return Err(ApiError::NotFound),
    }
    let rows: Vec<Value> = sqlx::query_scalar(&format!(
        "SELECT {SHAPE} {FROM} WHERE i.workspace_id = $1 AND i.page_id IS NULL AND i.status = 'pending'
         ORDER BY i.id"
    ))
    .bind(workspace)
    .fetch_all(&mut *db)
    .await?;
    Ok(Json(json!(rows)))
}

async fn page_pending(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(page): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let mut db = state.pool()?.acquire().await?;
    authorize(&mut db, page, user, PageRole::Owner).await?;
    let rows: Vec<Value> = sqlx::query_scalar(&format!(
        "SELECT {SHAPE} {FROM} WHERE i.page_id = $1 AND i.status = 'pending' ORDER BY i.id"
    ))
    .bind(page)
    .fetch_all(&mut *db)
    .await?;
    Ok(Json(json!(rows)))
}

/// Tạo (hoặc cập nhật vai trò của) lời mời đang chờ.
async fn upsert(
    db: &mut PgConnection,
    workspace: i64,
    page: Option<i64>,
    subject: &str,
    workspace_role: &str,
    page_role: Option<&str>,
    inviter: i64,
) -> Result<Value, ApiError> {
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO invitations (workspace_id, page_id, subject, workspace_role, page_role, invited_by)
         VALUES ($1, $2, $3, $4, $5::page_role, $6)
         ON CONFLICT (workspace_id, subject, coalesce(page_id, 0)) WHERE status = 'pending'
         DO UPDATE SET workspace_role = EXCLUDED.workspace_role, page_role = EXCLUDED.page_role,
                       invited_by = EXCLUDED.invited_by, created_at = now()
         RETURNING id",
    )
    .bind(workspace)
    .bind(page)
    .bind(subject)
    .bind(workspace_role)
    .bind(page_role)
    .bind(inviter)
    .fetch_one(&mut *db)
    .await?;
    Ok(sqlx::query_scalar(&format!("SELECT {SHAPE} {FROM} WHERE i.id = $1"))
        .bind(id)
        .fetch_one(db)
        .await?)
}

async fn invite_to_workspace(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(workspace): Path<i64>,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let input: Invite = decode(&body)?;
    if input.role != "member" && input.role != "admin" {
        return Err(ApiError::InvalidInput);
    }
    let subject = normalize(&input.subject)?;
    let mut tx = state.pool()?.begin().await?;
    match workspace_role(&mut tx, workspace, user).await?.as_deref() {
        Some("admin") => {}
        Some(_) => return Err(ApiError::Forbidden),
        None => return Err(ApiError::NotFound),
    }
    if let Some(target) = account_for(&mut tx, &subject).await? {
        let current = workspace_role(&mut tx, workspace, target).await?;
        // Đã ở trong không gian (kể cả chính mình) thì không có gì để mời, trừ lời mời nâng một
        // thành viên lên quản trị — vẫn cần người đó tự chấp nhận.
        // Khách (chỉ vào nhờ lời mời xem trang) thì mời làm thành viên thật vẫn được.
        let promoting = (input.role == "admin" && current.as_deref() == Some("member"))
            || current.as_deref() == Some("guest");
        if target == user || (current.is_some() && !promoting) {
            return Err(ApiError::Rejected("Người này đã ở trong không gian.".into()));
        }
    }
    let invitation = upsert(&mut tx, workspace, None, &subject, &input.role, None, user).await?;
    tx.commit().await?;
    Ok(Json(json!({"status": "invited", "invitation": invitation})))
}

async fn invite_to_page(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(page): Path<i64>,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let input: Invite = decode(&body)?;
    let role: PageRole = serde_json::from_value(Value::String(input.role.clone()))
        .map_err(|_| ApiError::InvalidInput)?;
    let subject = normalize(&input.subject)?;
    let mut tx = state.pool()?.begin().await?;
    authorize(&mut tx, page, user, PageRole::Owner).await?;
    let workspace: i64 = sqlx::query_scalar("SELECT workspace_id FROM pages WHERE id = $1")
        .bind(page)
        .fetch_one(&mut *tx)
        .await?;
    if let Some(target) = account_for(&mut tx, &subject).await? {
        if target == user {
            return Err(ApiError::Rejected("Không tự mời chính mình được.".into()));
        }
        if workspace_role(&mut tx, workspace, target).await?.is_some() {
            // Người trong không gian: cấp quyền ngay như nút chia sẻ sẵn có.
            sqlx::query(
                "INSERT INTO page_permissions (page_id, user_id, role) VALUES ($1, $2, $3::page_role)
                 ON CONFLICT (page_id, user_id) DO UPDATE SET role = EXCLUDED.role",
            )
            .bind(page)
            .bind(target)
            .bind(role.as_str())
            .execute(&mut *tx)
            .await?;
            tx.commit().await?;
            return Ok(Json(json!({"status": "granted", "user": target, "role": role.as_str()})));
        }
    }
    let invitation =
        upsert(&mut tx, workspace, Some(page), &subject, "guest", Some(role.as_str()), user).await?;
    tx.commit().await?;
    Ok(Json(json!({"status": "invited", "invitation": invitation})))
}

/// Lời mời đang chờ dành cho chính người gọi, khoá lại để chấp nhận/từ chối một lần.
async fn own_pending(
    db: &mut PgConnection,
    invitation: i64,
    user: i64,
) -> Result<(i64, Option<i64>, String, Option<String>), ApiError> {
    let subject = subject_of(db, user).await?;
    sqlx::query_as(
        "SELECT workspace_id, page_id, workspace_role, page_role::text FROM invitations
         WHERE id = $1 AND status = 'pending' AND (subject = $2 OR 'dev:' || subject = $2)
         FOR UPDATE",
    )
    .bind(invitation)
    .bind(subject)
    .fetch_optional(db)
    .await?
    .ok_or(ApiError::NotFound)
}

async fn accept(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(invitation): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let mut tx = state.pool()?.begin().await?;
    let (workspace, page, workspace_role, page_role) = own_pending(&mut tx, invitation, user).await?;
    // Đã là thành viên thì giữ vai trò cũ; chỉ lời mời làm quản trị (quản trị mời, người nhận
    // tự chấp nhận) mới nâng lên quản trị, và lời mời vào không gian nâng khách thành thành viên.
    // Không lời mời nào hạ quyền ai: lời mời xem trang không biến thành viên thành khách.
    sqlx::query(
        "INSERT INTO workspace_members VALUES ($1, $2, $3) ON CONFLICT (workspace_id, user_id)
         DO UPDATE SET role = EXCLUDED.role
         WHERE EXCLUDED.role = 'admin'
            OR (workspace_members.role = 'guest' AND EXCLUDED.role = 'member')",
    )
    .bind(workspace)
    .bind(user)
    .bind(&workspace_role)
    .execute(&mut *tx)
    .await?;
    if let (Some(page), Some(role)) = (page, page_role.as_deref()) {
        sqlx::query(
            "INSERT INTO page_permissions (page_id, user_id, role) VALUES ($1, $2, $3::page_role)
             ON CONFLICT (page_id, user_id) DO UPDATE SET role = EXCLUDED.role",
        )
        .bind(page)
        .bind(user)
        .bind(role)
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query("UPDATE invitations SET status = 'accepted', decided_at = now() WHERE id = $1")
        .bind(invitation)
        .execute(&mut *tx)
        .await?;
    // Đã vào không gian rồi thì lời mời "vào làm thành viên" cùng không gian không còn việc gì
    // để làm: đóng luôn, để nó không treo ở màn của người nhận lẫn của quản trị.
    sqlx::query(&format!(
        "UPDATE invitations i SET status = 'accepted', decided_at = now()
           FROM users u
          WHERE u.id = $2 AND {MATCHES} AND i.workspace_id = $1 AND i.page_id IS NULL
            AND i.workspace_role = 'member' AND i.status = 'pending' AND $3 <> 'guest'"
    ))
    .bind(workspace)
    .bind(user)
    .bind(&workspace_role)
    .execute(&mut *tx)
    .await?;
    let name: String = sqlx::query_scalar("SELECT name FROM workspaces WHERE id = $1")
        .bind(workspace)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    let detail = json!({"change": "join", "invitation": invitation, "page_role": page_role});
    let _ = crate::audit::emit(&state, workspace, page, None, user, "member", &detail, false).await;
    Ok(Json(json!({"workspace": workspace, "workspace_name": name, "page": page})))
}

async fn decline(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(invitation): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let mut tx = state.pool()?.begin().await?;
    own_pending(&mut tx, invitation, user).await?;
    sqlx::query("UPDATE invitations SET status = 'declined', decided_at = now() WHERE id = $1")
        .bind(invitation)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(json!({"status": "declined"})))
}

/// Thu hồi lời mời đang chờ: người đã mời, quản trị không gian, hoặc chủ trang (lời mời trang).
async fn revoke(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(invitation): Path<i64>,
) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let mut tx = state.pool()?.begin().await?;
    let (workspace, page, inviter): (i64, Option<i64>, i64) = sqlx::query_as(
        "SELECT workspace_id, page_id, invited_by FROM invitations WHERE id = $1 AND status = 'pending' FOR UPDATE",
    )
    .bind(invitation)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::NotFound)?;
    let role = workspace_role(&mut tx, workspace, user).await?;
    let allowed = match (role.as_deref(), page) {
        (None, _) => return Err(ApiError::NotFound),
        (Some("admin"), _) => true,
        _ if inviter == user => true,
        (_, Some(page)) => authorize(&mut tx, page, user, PageRole::Owner).await.is_ok(),
        _ => false,
    };
    if !allowed {
        return Err(ApiError::Forbidden);
    }
    sqlx::query("UPDATE invitations SET status = 'revoked', decided_at = now() WHERE id = $1")
        .bind(invitation)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(json!({"status": "revoked"})))
}

#[cfg(test)]
mod tests {
    use super::normalize;

    #[test]
    fn email_viet_thuong_ten_giu_nguyen() {
        assert_eq!(normalize("  An.Nguyen@VNU.edu.vn ").unwrap(), "an.nguyen@vnu.edu.vn");
        assert_eq!(normalize("dev:Bình").unwrap(), "Bình");
        assert_eq!(normalize("Bình").unwrap(), "Bình");
        assert!(normalize("   ").is_err());
    }
}
