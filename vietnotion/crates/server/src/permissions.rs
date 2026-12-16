use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, Postgres, Transaction};

use crate::ApiError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PageRole {
    Viewer,
    Commenter,
    Editor,
    Owner,
}

impl PageRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Viewer => "viewer",
            Self::Commenter => "commenter",
            Self::Editor => "editor",
            Self::Owner => "owner",
        }
    }
}

/// Quyết định quyền dựa trên trạng thái PostgreSQL trong giao dịch hiện hành.
pub async fn effective_role(
    db: &mut PgConnection,
    page: i64,
    user: i64,
) -> Result<Option<PageRole>, ApiError> {
    let role: Option<String> = sqlx::query_scalar("SELECT effective_role($1,$2)::text")
        .bind(page)
        .bind(user)
        .fetch_one(db)
        .await?;
    match role.as_deref() {
        Some("owner") => Ok(Some(PageRole::Owner)),
        Some("editor") => Ok(Some(PageRole::Editor)),
        Some("commenter") => Ok(Some(PageRole::Commenter)),
        Some("viewer") => Ok(Some(PageRole::Viewer)),
        None => Ok(None),
        Some(_) => Err(ApiError::Database(sqlx::Error::Protocol(
            "Vai trò trang không hợp lệ".into(),
        ))),
    }
}

/// Kiểm quyền trên một trang **đang sống**. Trang trong thùng rác coi như không có (NotFound) với
/// mọi đường đọc, sửa, chia sẻ, xuất, duyệt, AI… — giống cây trang, tìm kiếm và thông báo. Chỉ
/// khôi phục và xoá vĩnh viễn được chạm tới trang trong thùng rác, qua
/// [`authorize_including_trash`].
pub async fn authorize(
    db: &mut PgConnection,
    page: i64,
    user: i64,
    minimum: PageRole,
) -> Result<PageRole, ApiError> {
    let role = authorize_including_trash(db, page, user, minimum).await?;
    let live: Option<bool> = sqlx::query_scalar("SELECT deleted_at IS NULL FROM pages WHERE id = $1")
        .bind(page)
        .fetch_optional(&mut *db)
        .await?;
    if live != Some(true) {
        return Err(ApiError::NotFound);
    }
    Ok(role)
}

/// Như [`authorize`] nhưng nhận cả trang trong thùng rác. Chỉ dành cho khôi phục, xoá vĩnh viễn.
pub async fn authorize_including_trash(
    db: &mut PgConnection,
    page: i64,
    user: i64,
    minimum: PageRole,
) -> Result<PageRole, ApiError> {
    let role = effective_role(db, page, user)
        .await?
        .ok_or(ApiError::NotFound)?;
    if role < minimum {
        return Err(ApiError::Forbidden);
    }
    Ok(role)
}

/// Gỡ thành viên, thu hồi cấp quyền và ghi từng lần chuyển chủ trong cùng giao dịch.
pub(crate) async fn remove_member(
    tx: &mut Transaction<'_, Postgres>,
    workspace: i64,
    actor: i64,
    departing: i64,
) -> Result<(), ApiError> {
    let db = &mut **tx;
    let admin: Option<bool> = sqlx::query_scalar(
        "SELECT role = 'admin' FROM workspace_members WHERE workspace_id = $1 AND user_id = $2 FOR UPDATE",
    ).bind(workspace).bind(actor).fetch_optional(&mut *db).await?;
    match admin {
        None => return Err(ApiError::NotFound),
        Some(false) => return Err(ApiError::Forbidden),
        Some(true) if actor == departing => return Err(ApiError::InvalidInput),
        Some(true) => {}
    }
    let removed =
        sqlx::query("DELETE FROM workspace_members WHERE workspace_id = $1 AND user_id = $2")
            .bind(workspace)
            .bind(departing)
            .execute(&mut *db)
            .await?;
    if removed.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }

    sqlx::query(
        "WITH removed AS (
            DELETE FROM page_permissions acl USING pages p
            WHERE p.id = acl.page_id AND p.workspace_id = $1 AND acl.user_id = $2
            RETURNING acl.page_id, acl.role
        ), transferred AS (
            INSERT INTO page_permissions (page_id, user_id, role)
            SELECT page_id, $3, 'owner' FROM removed WHERE role = 'owner'
            ON CONFLICT (page_id, user_id) DO UPDATE SET role = EXCLUDED.role
            RETURNING page_id
        )
        INSERT INTO permission_audit_logs (workspace_id, page_id, previous_owner_id, actor_id, new_owner_id)
        SELECT $1, page_id, $2, $3, $3 FROM transferred",
    ).bind(workspace).bind(departing).bind(actor).execute(db).await?;
    Ok(())
}

/// Quyền chung đang áp dụng cho trang: của chính nó, hoặc của trang tổ tiên gần nhất mà nó thừa
/// hưởng (đi lên chừng nào còn thừa hưởng và tầng đó chưa đặt quyền chung). Trả kèm trang nguồn.
pub(crate) const GENERAL_ACCESS_SQL: &str = "
    WITH RECURSIVE chain AS (
        SELECT id, title, parent_id, inherit_permissions, member_role, 0 AS depth
          FROM pages WHERE id = $1
        UNION ALL
        SELECT p.id, p.title, p.parent_id, p.inherit_permissions, p.member_role, c.depth + 1
          FROM chain c JOIN pages p ON p.id = c.parent_id
         WHERE c.inherit_permissions AND c.member_role IS NULL AND c.depth < 200
    )
    SELECT member_role::text, id, title FROM chain
     WHERE member_role IS NOT NULL ORDER BY depth LIMIT 1";

/// Giữ đúng ai mở được trang khi đổi chỗ nó trong cây (gọi **trước** khi đổi `parent_id`):
///
/// * ra cấp ngoài cùng: quyền chung đang thừa hưởng được chép thành quyền chung của chính trang,
///   nên trang đang mở cho cả không gian vẫn mở, trang đang hạn chế vẫn hạn chế;
/// * vào trong một trang khác (và trang vẫn thừa hưởng): bỏ quyền chung riêng của nó để theo
///   trang cha mới, như Notion.
pub(crate) async fn keep_access_on_move(
    db: &mut PgConnection,
    page: i64,
    to_root: bool,
) -> Result<(), ApiError> {
    if to_root {
        let general: Option<(String, i64, String)> = sqlx::query_as(GENERAL_ACCESS_SQL)
            .bind(page)
            .fetch_optional(&mut *db)
            .await?;
        sqlx::query("UPDATE pages SET member_role = $2::text::page_role WHERE id = $1")
            .bind(page)
            .bind(general.map(|(role, _, _)| role))
            .execute(&mut *db)
            .await?;
    } else {
        sqlx::query("UPDATE pages SET member_role = NULL WHERE id = $1 AND inherit_permissions")
            .bind(page)
            .execute(&mut *db)
            .await?;
    }
    Ok(())
}
