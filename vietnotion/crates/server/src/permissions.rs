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

pub async fn authorize(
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
