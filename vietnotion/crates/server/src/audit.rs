//! Nhật ký kiểm toán (NOT-20.1): ai xem, sửa, chia sẻ, xuất trang nào và lúc nào.
//!
//! Ghi bằng **một lớp trung gian cho cả router** thay vì thêm lời gọi vào từng tuyến: mỗi tuyến mới
//! sau này không thể quên ghi, và bảng ánh xạ "yêu cầu → sự kiện" nằm ở một chỗ để rà soát. Lớp này
//! chỉ ghi khi tuyến trả thành công; ghi hỏng thì bỏ qua, không làm hỏng yêu cầu của người dùng.
//!
//! Xem và sửa được gộp theo (người, trang, loại) trong một khoảng thời gian, nếu không mỗi lần tự
//! lưu sẽ thành một dòng và nhật ký ngập trong tiếng ồn.

use axum::{
    body::{to_bytes, Body},
    extract::{Path, Query, Request, State},
    http::{header, HeaderMap, HeaderValue, Method},
    middleware::Next,
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgPool;

use crate::{ApiError, AppState};

/// Khoảng gộp các lần xem / sửa liên tiếp của cùng một người trên cùng một trang.
const COALESCE_MINUTES: i32 = 10;
const MAX_PAGE: i64 = 200;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/workspaces/:workspace/audit", get(list))
        .route("/api/workspaces/:workspace/audit/export", get(export_csv))
}

/// Một sự kiện sắp ghi.
#[derive(Debug, PartialEq)]
pub struct Event {
    pub action: &'static str,
    /// Trang liên quan; `None` với sự kiện cấp không gian.
    pub page: Option<i64>,
    /// Không gian, khi đường dẫn đã nêu sẵn (nếu không sẽ tra từ trang).
    pub workspace: Option<i64>,
    /// Gộp các lần liên tiếp (xem, sửa) thay vì mỗi lần một dòng.
    pub coalesce: bool,
    pub detail: Value,
}

fn event(action: &'static str, page: Option<i64>) -> Event {
    Event { action, page, workspace: None, coalesce: false, detail: json!({}) }
}

/// Bảng ánh xạ duy nhất từ (phương thức, đường dẫn) sang sự kiện kiểm toán.
pub fn classify(method: &Method, path: &str) -> Option<Event> {
    let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
    let id = |s: &str| s.parse::<i64>().ok();
    let get = *method == Method::GET;
    match parts.as_slice() {
        ["api", "pages", page] if get => Some(Event { coalesce: true, ..event("view", id(page)) }),
        ["api", "pages", page, "content"] if get => Some(Event { coalesce: true, ..event("view", id(page)) }),
        ["api", "pages", page, "export", format] if get => {
            Some(Event { detail: json!({"format": format}), ..event("export", id(page)) })
        }
        ["api", "pages", page, "markdown"] if get => {
            Some(Event { detail: json!({"format": "markdown"}), ..event("export", id(page)) })
        }
        ["api", "workspaces", ws, "export"] if get => Some(Event {
            workspace: id(ws),
            detail: json!({"scope": "workspace"}),
            ..event("export", None)
        }),
        ["api", "pages", page, "content"] if *method == Method::POST => {
            Some(Event { coalesce: true, ..event("edit", id(page)) })
        }
        ["api", "pages", page, "content", _] if matches!(*method, Method::PATCH | Method::DELETE) => {
            Some(Event { coalesce: true, ..event("edit", id(page)) })
        }
        ["api", "pages", page, "content", _, "move"] if *method == Method::POST => {
            Some(Event { coalesce: true, ..event("edit", id(page)) })
        }
        ["api", "pages", page, "title"] if *method == Method::PATCH => Some(event("rename", id(page))),
        ["api", "databases", table, ..] if matches!(*method, Method::POST | Method::PATCH | Method::DELETE) => {
            Some(Event { coalesce: true, ..event("edit", id(table)) })
        }
        ["api", "pages", page, "database"] if *method == Method::POST => Some(event("edit", id(page))),
        ["api", "pages", page, "children"] if *method == Method::POST => Some(event("create", id(page))),
        ["api", "pages", page, "copy"] if *method == Method::POST => Some(event("create", id(page))),
        ["api", "pages", page, "instantiate"] if *method == Method::POST => Some(event("create", id(page))),
        ["api", "workspaces", ws, "templates", "notion"] if *method == Method::POST => Some(Event {
            workspace: id(ws),
            detail: json!({"source": "notion_link"}),
            ..event("import", None)
        }),
        ["api", "workspaces", ws, "pages"] if *method == Method::POST => {
            Some(Event { workspace: id(ws), ..event("create", None) })
        }
        ["api", "pages", page, "imports"] if *method == Method::POST => Some(event("import", id(page))),
        ["api", "pages", page, "move"] if *method == Method::POST => Some(event("move", id(page))),
        ["api", "pages", page, "trash"] if *method == Method::DELETE => Some(event("trash", id(page))),
        ["api", "pages", page, "restore"] if *method == Method::POST => Some(event("restore", id(page))),
        ["api", "pages", page, "purge"] if *method == Method::DELETE => Some(event("purge", id(page))),
        ["api", "pages", page, "collab", "comments"] if *method == Method::POST => Some(event("comment", id(page))),
        ["api", "pages", page, "collab", "mentions"] if *method == Method::POST => Some(event("comment", id(page))),
        ["api", "pages", page, "permissions", user] if matches!(*method, Method::PUT | Method::DELETE) => {
            Some(Event {
                detail: json!({"user": id(user), "change": if *method == Method::PUT { "grant" } else { "revoke" }}),
                ..event("share", id(page))
            })
        }
        ["api", "pages", page, "general-access"] if *method == Method::PUT => Some(Event {
            detail: json!({"change": "general_access"}),
            ..event("share", id(page))
        }),
        ["api", "pages", page, "inheritance"] if *method == Method::PUT => Some(Event {
            detail: json!({"change": "inheritance"}),
            ..event("share", id(page))
        }),
        ["api", "pages", page, "publication"] if *method == Method::POST => Some(event("publish", id(page))),
        ["api", "pages", page, "publication"] if *method == Method::DELETE => Some(event("unpublish", id(page))),
        ["api", "pages", page, "approval"] if *method == Method::POST => Some(event("approval_request", id(page))),
        ["api", "pages", page, "approval"] if *method == Method::DELETE => Some(event("approval_cancel", id(page))),
        ["api", "pages", page, "approval", "decision"] if *method == Method::POST => Some(event("approval_decision", id(page))),
        ["api", "workspaces", ws, "backups"] if *method == Method::POST => {
            Some(Event { workspace: id(ws), ..event("backup", None) })
        }
        ["api", "workspaces", ws, "backups", _, "restore"] if *method == Method::POST => {
            Some(Event { workspace: id(ws), ..event("backup_restore", None) })
        }
        ["api", "workspaces", ws, "backups", _] if *method == Method::DELETE => {
            Some(Event { workspace: id(ws), ..event("backup_delete", None) })
        }
        ["api", "workspaces", ws, "backups", _, "download"] if get => {
            Some(Event { workspace: id(ws), detail: json!({"scope": "backup"}), ..event("export", None) })
        }
        ["api", "pages", page, "inheritance"] if *method == Method::PUT => {
            Some(Event { detail: json!({"change": "inheritance"}), ..event("share", id(page)) })
        }
        ["api", "workspaces", ws, "invitations"] if *method == Method::POST => Some(Event {
            workspace: id(ws),
            detail: json!({"change": "invite"}),
            ..event("member", None)
        }),
        ["api", "pages", page, "invitations"] if *method == Method::POST => {
            Some(Event { detail: json!({"change": "invite"}), ..event("share", id(page)) })
        }
        ["api", "workspaces", ws, "members"] if *method == Method::POST => Some(Event {
            workspace: id(ws),
            detail: json!({"change": "add"}),
            ..event("member", None)
        }),
        ["api", "workspaces", ws, "members", user] if *method == Method::DELETE => Some(Event {
            workspace: id(ws),
            detail: json!({"change": "remove", "user": id(user)}),
            ..event("member", None)
        }),
        _ => None,
    }
}

/// Lớp trung gian: tra trang trước khi chạy tuyến (trang có thể biến mất sau, như `purge`), chạy tuyến,
/// rồi ghi nếu thành công.
pub async fn layer(State(state): State<AppState>, request: Request, next: Next) -> Response {
    let Some(event) = classify(request.method(), request.uri().path()) else {
        return next.run(request).await;
    };
    let Some(pool) = state.db.clone() else {
        return next.run(request).await;
    };
    let actor = state.user(request.headers()).await.ok();
    let method = request.method().clone();
    let path = request.uri().path().to_string();
    let lookup = match event.page {
        Some(page) => page_context(&pool, page).await,
        None => None,
    };
    let response = next.run(request).await;
    let Some(actor) = actor else { return response };
    if !response.status().is_success() {
        return response;
    }
    // Tạo trang ở cấp không gian / trang con: mã trang mới nằm trong phản hồi.
    let (response, created) = if event.action == "create" {
        read_created_id(response).await
    } else {
        (response, None)
    };
    let (workspace, title, page) = match (&lookup, event.workspace) {
        (Some((ws, title)), _) => (Some(*ws), title.clone(), event.page),
        (None, Some(ws)) => (Some(ws), None, event.page),
        (None, None) => (None, None, event.page),
    };
    let (page, title) = match created {
        Some(new) => (Some(new.0), Some(new.1).filter(|t| !t.is_empty()).or(title)),
        None => (page, title),
    };
    // Tên trang sau khi tuyến chạy (đổi tên thì nhật ký ghi tên mới); trang đã xoá hẳn thì giữ tên tra từ trước.
    let title = match page {
        Some(page) => page_context(&pool, page).await.and_then(|(_, fresh)| fresh).or(title),
        None => title,
    };
    if let Some(workspace) = workspace {
        let mut detail = event.detail.clone();
        if let Some(object) = detail.as_object_mut() {
            object.insert("method".into(), json!(method.as_str()));
            object.insert("path".into(), json!(path));
        }
        if let Err(error) = emit(&state, workspace, page, title.as_deref(), actor, event.action, &detail, event.coalesce).await {
            eprintln!("nhật ký kiểm toán: không ghi được sự kiện {}: {error}", event.action);
        }
    }
    response
}

async fn page_context(pool: &PgPool, page: i64) -> Option<(i64, Option<String>)> {
    sqlx::query_as::<_, (i64, String)>("SELECT workspace_id, title FROM pages WHERE id = $1")
        .bind(page)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()
        .map(|(ws, title)| (ws, Some(title)))
}

/// Đọc mã (và tên) trang vừa tạo từ phản hồi, rồi dựng lại phản hồi nguyên vẹn.
async fn read_created_id(response: Response) -> (Response, Option<(i64, String)>) {
    let (parts, body) = response.into_parts();
    match to_bytes(body, 1 << 20).await {
        Ok(bytes) => {
            let parsed: Option<Value> = serde_json::from_slice(&bytes).ok();
            let created = parsed.and_then(|v| {
                Some((v.get("id")?.as_i64()?, v.get("title").and_then(Value::as_str).unwrap_or("").to_string()))
            });
            (Response::from_parts(parts, Body::from(bytes)), created)
        }
        Err(_) => (Response::from_parts(parts, Body::empty()), None),
    }
}

/// Ghi một sự kiện kiểm toán và, nếu nó thật sự được ghi (không bị gộp), báo cho webhook của không gian.
#[allow(clippy::too_many_arguments)]
pub async fn emit(
    state: &AppState,
    workspace: i64,
    page: Option<i64>,
    title: Option<&str>,
    actor: i64,
    action: &str,
    detail: &Value,
    coalesce: bool,
) -> Result<bool, sqlx::Error> {
    let Some(pool) = state.db.as_ref() else { return Ok(false) };
    let written = record(pool, workspace, page, title, actor, action, detail, coalesce).await? > 0;
    if written {
        crate::webhooks::dispatch(state, workspace, page, title, actor, action, detail);
    }
    Ok(written)
}

#[allow(clippy::too_many_arguments)]
pub async fn record(
    pool: &PgPool,
    workspace: i64,
    page: Option<i64>,
    title: Option<&str>,
    actor: i64,
    action: &str,
    detail: &Value,
    coalesce: bool,
) -> Result<u64, sqlx::Error> {
    let result = sqlx::query(
        "INSERT INTO audit_events (workspace_id, page_id, page_title, actor_id, action, detail)
         SELECT $1, $2, $3, $4, $5, $6
          WHERE NOT ($7 AND EXISTS (
                SELECT 1 FROM audit_events
                 WHERE workspace_id = $1 AND actor_id = $4 AND action = $5
                   AND page_id IS NOT DISTINCT FROM $2
                   AND occurred_at > now() - make_interval(mins => $8)))",
    )
    .bind(workspace)
    .bind(page)
    .bind(title)
    .bind(actor)
    .bind(action)
    .bind(detail)
    .bind(coalesce)
    .bind(COALESCE_MINUTES)
    .execute(pool)
    .await?;
    Ok(result.rows_affected())
}

// ---------------------------------------------------------------------------- đọc

#[derive(Deserialize, Default)]
struct Filter {
    limit: Option<i64>,
    /// Chỉ lấy sự kiện cũ hơn mã này (phân trang).
    before: Option<i64>,
    actor: Option<i64>,
    page: Option<i64>,
    action: Option<String>,
}

/// Chỉ quản trị viên của không gian xem được nhật ký; người ngoài không biết không gian có tồn tại.
async fn require_admin(pool: &PgPool, workspace: i64, user: i64) -> Result<(), ApiError> {
    let role: Option<String> =
        sqlx::query_scalar("SELECT role FROM workspace_members WHERE workspace_id = $1 AND user_id = $2")
            .bind(workspace)
            .bind(user)
            .fetch_optional(pool)
            .await?;
    match role.as_deref() {
        Some("admin") => Ok(()),
        Some(_) => Err(ApiError::Forbidden),
        None => Err(ApiError::NotFound),
    }
}

const SELECT: &str = "SELECT e.id, e.page_id, e.page_title, e.actor_id, u.subject, e.action, e.detail,
        to_char(e.occurred_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
   FROM audit_events e JOIN users u ON u.id = e.actor_id
  WHERE e.workspace_id = $1
    AND ($2::bigint IS NULL OR e.id < $2)
    AND ($3::bigint IS NULL OR e.actor_id = $3)
    AND ($4::bigint IS NULL OR e.page_id = $4)
    AND ($5::text IS NULL OR e.action = $5)
  ORDER BY e.id DESC LIMIT $6";

type Row = (i64, Option<i64>, Option<String>, i64, String, String, Value, String);

async fn fetch(pool: &PgPool, workspace: i64, filter: &Filter, limit: i64) -> Result<Vec<Row>, ApiError> {
    Ok(sqlx::query_as(SELECT)
        .bind(workspace)
        .bind(filter.before)
        .bind(filter.actor)
        .bind(filter.page)
        .bind(filter.action.as_deref())
        .bind(limit)
        .fetch_all(pool)
        .await?)
}

/// Tên người dùng để hiện: bỏ tiền tố của tài khoản phát triển (`dev:An` → `An`).
fn person(subject: &str) -> &str {
    subject.strip_prefix("dev:").unwrap_or(subject)
}

async fn list(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(workspace): Path<i64>,
    Query(filter): Query<Filter>,
) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let pool = state.db.as_ref().ok_or(ApiError::Unavailable)?;
    require_admin(pool, workspace, user).await?;
    let limit = filter.limit.unwrap_or(50).clamp(1, MAX_PAGE);
    let rows = fetch(pool, workspace, &filter, limit + 1).await?;
    let more = rows.len() as i64 > limit;
    let events: Vec<Value> = rows
        .into_iter()
        .take(limit as usize)
        .map(|(id, page, title, actor, subject, action, detail, at)| {
            json!({"id": id, "page_id": page, "page_title": title, "actor_id": actor,
                   "actor": person(&subject), "action": action, "detail": detail, "at": at})
        })
        .collect();
    let next = if more { events.last().and_then(|e| e["id"].as_i64()) } else { None };
    Ok(Json(json!({"events": events, "next_before": next})))
}

/// Ô CSV: bọc ngoặc kép, và chặn công thức bảng tính (`=`, `+`, `-`, `@`) — tên trang do người dùng
/// đặt có thể là `=HYPERLINK(...)`, mở bằng Excel sẽ chạy.
fn csv_cell(text: &str) -> String {
    let safe = if text.starts_with(['=', '+', '-', '@', '\t', '\r']) { format!("'{text}") } else { text.to_string() };
    format!("\"{}\"", safe.replace('"', "\"\""))
}

async fn export_csv(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(workspace): Path<i64>,
    Query(filter): Query<Filter>,
) -> Result<Response, ApiError> {
    let user = state.user(&headers).await?;
    let pool = state.db.as_ref().ok_or(ApiError::Unavailable)?;
    require_admin(pool, workspace, user).await?;
    // Tối đa 50 000 dòng mỗi lần tải.
    let rows = fetch(pool, workspace, &filter, 50_000).await?;
    let mut out = String::from("\u{feff}Thời điểm (UTC),Người thực hiện,Hành động,Mã trang,Tên trang,Chi tiết\r\n");
    for (_, page, title, _, subject, action, detail, at) in rows {
        out.push_str(&format!(
            "{},{},{},{},{},{}\r\n",
            csv_cell(&at),
            csv_cell(person(&subject)),
            csv_cell(&action),
            page.map(|p| p.to_string()).unwrap_or_default(),
            csv_cell(title.as_deref().unwrap_or("")),
            csv_cell(&detail.to_string()),
        ));
    }
    let mut response = out.into_response();
    response.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("text/csv; charset=utf-8"));
    response.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment; filename=\"nhat-ky-kiem-toan.csv\""),
    );
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn act(method: Method, path: &str) -> Option<&'static str> {
        classify(&method, path).map(|e| e.action)
    }

    #[test]
    fn requests_map_to_the_events_the_spec_asks_for() {
        assert_eq!(act(Method::GET, "/api/pages/7/content"), Some("view"));
        assert_eq!(act(Method::PATCH, "/api/pages/7/content/3"), Some("edit"));
        assert_eq!(act(Method::PUT, "/api/pages/7/permissions/2"), Some("share"));
        assert_eq!(act(Method::GET, "/api/pages/7/export/pdf"), Some("export"));
        assert_eq!(act(Method::GET, "/api/workspaces/1/export"), Some("export"));
        assert_eq!(act(Method::DELETE, "/api/pages/7/trash"), Some("trash"));
        assert_eq!(act(Method::POST, "/api/databases/7/rows"), Some("edit"));
        assert_eq!(act(Method::POST, "/api/workspaces/1/invitations"), Some("member"));
        assert_eq!(act(Method::POST, "/api/pages/7/invitations"), Some("share"));
        assert_eq!(act(Method::GET, "/api/invitations"), None);
        assert_eq!(act(Method::POST, "/api/workspaces/1/templates/notion"), Some("import"));
    }

    #[test]
    fn reading_the_audit_log_and_unrelated_routes_are_not_logged() {
        assert_eq!(act(Method::GET, "/api/workspaces/1/audit"), None);
        assert_eq!(act(Method::GET, "/api/notifications"), None);
        assert_eq!(act(Method::GET, "/api/workspaces/1/pages"), None);
        assert_eq!(act(Method::POST, "/api/auth/login"), None);
    }

    #[test]
    fn views_and_edits_coalesce_but_sharing_never_does() {
        assert!(classify(&Method::GET, "/api/pages/7/content").unwrap().coalesce);
        assert!(classify(&Method::PATCH, "/api/pages/7/content/3").unwrap().coalesce);
        assert!(!classify(&Method::PUT, "/api/pages/7/permissions/2").unwrap().coalesce);
        assert!(!classify(&Method::GET, "/api/pages/7/export/pdf").unwrap().coalesce);
    }

    #[test]
    fn csv_cells_cannot_become_spreadsheet_formulas() {
        assert_eq!(csv_cell("=HYPERLINK(\"x\")"), "\"'=HYPERLINK(\"\"x\"\")\"");
        assert_eq!(csv_cell("-1+1"), "\"'-1+1\"");
        assert_eq!(csv_cell("Báo cáo, quý 4"), "\"Báo cáo, quý 4\"");
    }
}
