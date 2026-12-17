use axum::{
    body::Bytes,
    extract::{Path, Query, State},
    http::HeaderMap,
    routing::{on, MethodFilter},
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::{PgConnection, PgPool};

use crate::{
    permissions::{authorize, remove_member, PageRole},
    ApiError, AppState,
};

#[derive(Clone, Copy)]
enum PageOperation {
    Read,
    Blocks,
    EditBlock,
    Comments,
    AddComment,
    Grant,
    Revoke,
    Permissions,
    SetInheritance,
    SetGeneralAccess,
    Export,
    Backlinks,
}

impl PageOperation {
    fn required_role(self) -> PageRole {
        match self {
            Self::Read | Self::Blocks | Self::Comments | Self::Export | Self::Backlinks => {
                PageRole::Viewer
            }
            Self::AddComment => PageRole::Commenter,
            Self::EditBlock => PageRole::Editor,
            Self::Grant
            | Self::Revoke
            | Self::Permissions
            | Self::SetInheritance
            | Self::SetGeneralAccess => {
                PageRole::Owner
            }
        }
    }
}

#[derive(Clone, Copy)]
enum Operation {
    Page(PageOperation),
    Members,
    AddMember,
    Search,
    Ask,
    RemoveMember,
}

struct DataRoute {
    method: MethodFilter,
    path: &'static str,
    operation: Operation,
}

const fn page(method: MethodFilter, path: &'static str, operation: PageOperation) -> DataRoute {
    DataRoute {
        method,
        path,
        operation: Operation::Page(operation),
    }
}

const DATA_ROUTES: &[DataRoute] = &[
    page(MethodFilter::GET, "/api/pages/:page", PageOperation::Read),
    page(
        MethodFilter::GET,
        "/api/pages/:page/blocks",
        PageOperation::Blocks,
    ),
    page(
        MethodFilter::PATCH,
        "/api/pages/:page/blocks/:block",
        PageOperation::EditBlock,
    ),
    page(
        MethodFilter::GET,
        "/api/pages/:page/comments",
        PageOperation::Comments,
    ),
    page(
        MethodFilter::POST,
        "/api/pages/:page/comments",
        PageOperation::AddComment,
    ),
    page(
        MethodFilter::PUT,
        "/api/pages/:page/permissions/:user",
        PageOperation::Grant,
    ),
    page(
        MethodFilter::DELETE,
        "/api/pages/:page/permissions/:user",
        PageOperation::Revoke,
    ),
    page(
        MethodFilter::GET,
        "/api/pages/:page/permissions",
        PageOperation::Permissions,
    ),
    page(
        MethodFilter::PUT,
        "/api/pages/:page/inheritance",
        PageOperation::SetInheritance,
    ),
    page(
        MethodFilter::PUT,
        "/api/pages/:page/general-access",
        PageOperation::SetGeneralAccess,
    ),
    page(
        MethodFilter::GET,
        "/api/pages/:page/export",
        PageOperation::Export,
    ),
    page(
        MethodFilter::GET,
        "/api/pages/:page/backlinks",
        PageOperation::Backlinks,
    ),
    DataRoute {
        method: MethodFilter::GET,
        path: "/api/search",
        operation: Operation::Search,
    },
    DataRoute {
        method: MethodFilter::GET,
        path: "/api/ask",
        operation: Operation::Ask,
    },
    DataRoute {
        method: MethodFilter::DELETE,
        path: "/api/workspaces/:workspace/members/:user",
        operation: Operation::RemoveMember,
    },
    DataRoute {
        method: MethodFilter::GET,
        path: "/api/workspaces/:workspace/members",
        operation: Operation::Members,
    },
    DataRoute {
        method: MethodFilter::POST,
        path: "/api/workspaces/:workspace/members",
        operation: Operation::AddMember,
    },
];

pub(crate) fn router() -> Router<AppState> {
    DATA_ROUTES.iter().fold(Router::new(), |router, route| {
        let operation = route.operation;
        router.route(
            route.path,
            on(route.method, move |state, headers, path, query, body| {
                dispatch(operation, state, headers, path, query, body)
            }),
        )
    })
}

#[derive(Deserialize)]
struct Ids {
    page: Option<i64>,
    block: Option<i64>,
    user: Option<i64>,
    workspace: Option<i64>,
}

#[derive(Deserialize)]
struct NewMember {
    subject: String,
    role: String,
}

#[derive(Deserialize)]
struct Inheritance {
    inherit: bool,
}

/// Quyền chung của trang cho mọi thành viên không gian; `None` là "chỉ người được mời".
#[derive(Deserialize)]
struct GeneralAccess {
    role: Option<PageRole>,
}


/// Vai trò trong không gian, dùng chung cho hai đường thành viên. Người ngoài nhận
/// `NotFound` chứ không phải `Forbidden`, để không lộ sự tồn tại của không gian.
async fn member_role(db: &mut PgConnection, workspace: i64, user: i64) -> Result<String, ApiError> {
    sqlx::query_scalar("SELECT role FROM workspace_members WHERE workspace_id=$1 AND user_id=$2")
        .bind(workspace)
        .bind(user)
        .fetch_optional(db)
        .await?
        .ok_or(ApiError::NotFound)
}

#[derive(Deserialize)]
struct SearchQuery {
    q: Option<String>,
}

async fn dispatch(
    operation: Operation,
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(ids): Path<Ids>,
    Query(query): Query<SearchQuery>,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let edited_page = ids.page;
    let pool: &PgPool = state.db.as_ref().ok_or(ApiError::Unavailable)?;
    let mut tx = pool.begin().await?;
    // Cùng ảnh chụp dữ liệu cho quyền và nội dung, kể cả khi quyền đổi đồng thời.
    sqlx::query("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE")
        .execute(&mut *tx)
        .await?;
    let data = match operation {
        Operation::Page(operation) => {
            let id = ids.page.ok_or(ApiError::NotFound)?;
            let mut page =
                AuthorizedPage::open(&mut tx, id, user, operation.required_role()).await?;
            page.run(operation, ids, &body).await?
        }
        Operation::Search | Operation::Ask => {
            let matches = retrieve(&mut tx, user, query.q.as_deref().unwrap_or_default()).await?;
            if matches!(operation, Operation::Ask) {
                json!({"answer": matches.first().and_then(|page| page["excerpt"].as_str()).unwrap_or("Không tìm thấy"), "sources": matches})
            } else {
                json!({"count": matches.len(), "results": matches})
            }
        }
        Operation::Members => {
            let workspace = ids.workspace.ok_or(ApiError::NotFound)?;
            // Chỉ thành viên mới thấy danh sách; người ngoài không gian nhận NotFound. Khách (người
            // ngoài được mời xem một trang) chỉ thấy chính mình: không lộ email cả công ty.
            let role = member_role(&mut tx, workspace, user).await?;
            json!(
                sqlx::query_scalar::<_, Value>(
                    "SELECT jsonb_build_object('id',u.id,'subject',u.subject,'role',m.role)
                     FROM workspace_members m JOIN users u ON u.id = m.user_id
                     WHERE m.workspace_id = $1 AND ($2 <> 'guest' OR u.id = $3) ORDER BY u.id",
                )
                .bind(workspace)
                .bind(&role)
                .bind(user)
                .fetch_all(&mut *tx)
                .await?
            )
        }
        Operation::AddMember => {
            let workspace = ids.workspace.ok_or(ApiError::NotFound)?;
            if member_role(&mut tx, workspace, user).await? != "admin" {
                return Err(ApiError::Forbidden);
            }
            let input: NewMember = decode(&body)?;
            if input.role != "admin" && input.role != "member" {
                return Err(ApiError::InvalidInput);
            }
            // Nhận cả định danh đầy đủ lẫn tên người dùng gõ ở màn đăng nhập ("An" cho
            // "dev:An"); định danh khớp đúng được ưu tiên. Người chưa đăng nhập lần nào thì
            // chưa có tài khoản để thêm.
            let name = input.subject.trim();
            let (target, subject): (i64, String) = sqlx::query_as(
                "SELECT id, subject FROM users WHERE subject = $1 OR subject = 'dev:' || $1
                 ORDER BY subject = $1 DESC LIMIT 1",
            )
            .bind(name)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(ApiError::NotFound)?;
            let added = sqlx::query(
                "INSERT INTO workspace_members VALUES ($1,$2,$3)
                 ON CONFLICT (workspace_id, user_id) DO NOTHING",
            )
            .bind(workspace)
            .bind(target)
            .bind(&input.role)
            .execute(&mut *tx)
            .await?;
            if added.rows_affected() == 0 {
                return Err(ApiError::InvalidInput);
            }
            json!({"id": target, "subject": subject, "role": input.role})
        }
        Operation::RemoveMember => {
            let workspace = ids.workspace.ok_or(ApiError::NotFound)?;
            let departing = ids.user.ok_or(ApiError::NotFound)?;
            remove_member(&mut tx, workspace, user, departing).await?;
            Value::Null
        }
    };
    tx.commit().await?;
    // Đường sửa khối cũ (API, MCP) cũng là một lần sửa nội dung: vào lịch sử, tới người đang mở.
    if let (Operation::Page(PageOperation::EditBlock), Some(page)) = (operation, edited_page) {
        crate::pages::blocks::content_changed(&state, page, user).await;
    }
    Ok(Json(data))
}

struct AuthorizedPage<'a> {
    db: &'a mut PgConnection,
    id: i64,
    user: i64,
    role: PageRole,
}

#[derive(Deserialize)]
struct Content {
    content: String,
}

impl<'a> AuthorizedPage<'a> {
    async fn open(
        db: &'a mut PgConnection,
        id: i64,
        user: i64,
        minimum: PageRole,
    ) -> Result<Self, ApiError> {
        let role = authorize(db, id, user, minimum).await?;
        Ok(Self { db, id, user, role })
    }

    async fn run(
        &mut self,
        operation: PageOperation,
        ids: Ids,
        body: &[u8],
    ) -> Result<Value, ApiError> {
        let db = &mut *self.db;
        let page = self.id;
        let result = match operation {
            PageOperation::Read => sqlx::query_scalar(
                "SELECT jsonb_build_object('id',id,'title',title,'role',$2::text,'workspace_id',workspace_id) FROM pages WHERE id=$1",
            ).bind(page).bind(self.role.as_str()).fetch_one(db).await?,
            PageOperation::Blocks => json!(sqlx::query_scalar::<_, Value>(
                "SELECT jsonb_build_object('id',id,'content',content) FROM page_blocks WHERE page_id=$1 ORDER BY id",
            ).bind(page).fetch_all(db).await?),
            PageOperation::EditBlock => {
                let input: Content = decode(body)?;
                sqlx::query_scalar(
                    "UPDATE page_blocks SET content=$3 WHERE page_id=$1 AND id=$2
                     RETURNING jsonb_build_object('id',id,'content',content)",
                ).bind(page).bind(ids.block).bind(input.content).fetch_optional(db).await?
                    .ok_or(ApiError::NotFound)?
            }
            PageOperation::Comments => json!(sqlx::query_scalar::<_, Value>(
                "SELECT jsonb_build_object('id',id,'author_id',author_id,'content',content)
                 FROM page_comments WHERE page_id=$1 ORDER BY id",
            ).bind(page).fetch_all(db).await?),
            PageOperation::AddComment => {
                let input: Content = decode(body)?;
                sqlx::query_scalar(
                    "INSERT INTO page_comments(page_id, author_id, content) VALUES($1,$2,$3)
                     RETURNING jsonb_build_object('id',id,'author_id',author_id,'content',content)",
                ).bind(page).bind(self.user).bind(input.content).fetch_one(db).await?
            }
            PageOperation::Grant => {
                let target = ids.user.ok_or(ApiError::NotFound)?;
                let role: PageRole = decode(body)?;
                self.change_grant(target, Some(role)).await?;
                Value::Null
            }
            PageOperation::Revoke => {
                let target = ids.user.ok_or(ApiError::NotFound)?;
                self.change_grant(target, None).await?;
                Value::Null
            }
            PageOperation::Permissions => {
                let (inherit, parent, parent_title, own): (bool, Option<i64>, Option<String>, Option<String>) =
                    sqlx::query_as(
                        "SELECT p.inherit_permissions, p.parent_id, parent.title, p.member_role::text
                           FROM pages p LEFT JOIN pages parent ON parent.id = p.parent_id
                          WHERE p.id = $1",
                    )
                    .bind(page)
                    .fetch_one(&mut *db)
                    .await?;
                let general: Option<(String, i64, String)> = sqlx::query_as(crate::permissions::GENERAL_ACCESS_SQL)
                    .bind(page)
                    .fetch_optional(&mut *db)
                    .await?;
                let grants: Vec<Value> = sqlx::query_scalar(
                    "SELECT jsonb_build_object('id',u.id,'subject',u.subject,'role',acl.role::text)
                     FROM page_permissions acl JOIN users u ON u.id = acl.user_id
                     WHERE acl.page_id = $1 ORDER BY u.id",
                )
                .bind(page)
                .fetch_all(&mut *db)
                .await?;
                // Những người mở được trang mà không nhờ quyền chung (cấp riêng ở đây hoặc ở trang
                // cha, và mọi khách), kèm nguồn: để hộp chia sẻ nói đúng ai thấy trang này.
                let people: Vec<Value> = sqlx::query_scalar(
                    "WITH general AS (SELECT $2::text::page_role AS role)
                     SELECT jsonb_build_object(
                              'id', u.id, 'subject', u.subject,
                              'role', effective_role($1, u.id)::text,
                              'guest', m.role = 'guest',
                              'explicit', acl.role IS NOT NULL)
                       FROM workspace_members m
                       JOIN pages p ON p.id = $1 AND p.workspace_id = m.workspace_id
                       JOIN users u ON u.id = m.user_id
                       CROSS JOIN general g
                       LEFT JOIN page_permissions acl ON acl.page_id = $1 AND acl.user_id = u.id
                      WHERE effective_role($1, u.id) IS NOT NULL
                        AND (m.role = 'guest' OR g.role IS NULL OR acl.role IS NOT NULL
                             OR effective_role($1, u.id) > g.role)
                      ORDER BY (effective_role($1, u.id)) DESC, u.id",
                )
                .bind(page)
                .bind(general.as_ref().map(|(role, _, _)| role.clone()))
                .fetch_all(&mut *db)
                .await?;
                let members: i64 = sqlx::query_scalar(
                    "SELECT count(*) FROM workspace_members m JOIN pages p ON p.workspace_id = m.workspace_id
                      WHERE p.id = $1 AND m.role <> 'guest'",
                )
                .bind(page)
                .fetch_one(&mut *db)
                .await?;
                json!({
                    "inherit": inherit,
                    "grants": grants,
                    "people": people,
                    "parent": parent.map(|id| json!({"id": id, "title": parent_title})),
                    "member_role": own,
                    "general": general.map(|(role, from, title)| json!({
                        "role": role,
                        "from_page_id": from,
                        "from_title": title,
                        "inherited": from != page,
                    })),
                    "member_count": members,
                })
            }
            PageOperation::SetGeneralAccess => {
                let input: GeneralAccess = decode(body)?;
                sqlx::query("UPDATE pages SET member_role = $2::text::page_role WHERE id = $1")
                    .bind(page)
                    .bind(input.role.map(PageRole::as_str))
                    .execute(&mut *db)
                    .await?;
                json!({"member_role": input.role.map(PageRole::as_str)})
            }
            PageOperation::SetInheritance => {
                let input: Inheritance = decode(body)?;
                if !input.inherit {
                    // Chụp lại quyền đang có hiệu lực trước khi cắt thừa hưởng. Thiếu bước
                    // này thì mọi người chỉ có quyền nhờ trang cha mất quyền ngay lập tức,
                    // kể cả người vừa bấm, và trang thành không ai mở được. Quyền chung thừa
                    // hưởng được chép thành quyền chung của trang; chỉ những ai có quyền cao hơn
                    // quyền chung (hoặc là khách) mới cần một bản ghi riêng.
                    let general: Option<(String, i64, String)> = sqlx::query_as(crate::permissions::GENERAL_ACCESS_SQL)
                        .bind(page)
                        .fetch_optional(&mut *db)
                        .await?;
                    let general = general.map(|(role, _, _)| role);
                    sqlx::query(
                        "INSERT INTO page_permissions (page_id, user_id, role)
                         SELECT $1, m.user_id, effective_role($1, m.user_id)
                         FROM workspace_members m
                         JOIN pages p ON p.id = $1 AND p.workspace_id = m.workspace_id
                         WHERE effective_role($1, m.user_id) IS NOT NULL
                           AND (m.role = 'guest' OR $2::text IS NULL
                                OR effective_role($1, m.user_id) > $2::text::page_role)
                         ON CONFLICT (page_id, user_id) DO NOTHING",
                    )
                    .bind(page)
                    .bind(&general)
                    .execute(&mut *db)
                    .await?;
                    sqlx::query(
                        "UPDATE pages SET member_role = COALESCE(member_role, $2::text::page_role) WHERE id = $1",
                    )
                    .bind(page)
                    .bind(&general)
                    .execute(&mut *db)
                    .await?;
                }
                sqlx::query("UPDATE pages SET inherit_permissions=$2 WHERE id=$1")
                    .bind(page)
                    .bind(input.inherit)
                    .execute(&mut *db)
                    .await?;
                json!({"inherit": input.inherit})
            }
            PageOperation::Export => self.export().await?,
            PageOperation::Backlinks => json!(sqlx::query_scalar::<_, Value>(
                "SELECT jsonb_build_object('id',p.id,'title',p.title)
                 FROM page_links l JOIN pages p ON p.id=l.source_id
                 WHERE l.target_id=$1 AND p.deleted_at IS NULL
                   AND effective_role(p.id,$2) IS NOT NULL ORDER BY p.id",
            ).bind(page).bind(self.user).fetch_all(db).await?),
        };
        Ok(result)
    }

    async fn change_grant(&mut self, target: i64, role: Option<PageRole>) -> Result<(), ApiError> {
        if target == self.user {
            return Err(ApiError::InvalidInput);
        }
        if let Some(role) = role {
            let updated = sqlx::query(
                "INSERT INTO page_permissions (page_id, user_id, role)
                 SELECT p.id, m.user_id, $3::page_role FROM pages p
                 JOIN workspace_members m ON m.workspace_id=p.workspace_id AND m.user_id=$2
                 WHERE p.id=$1
                 ON CONFLICT (page_id,user_id) DO UPDATE SET role=EXCLUDED.role",
            )
            .bind(self.id)
            .bind(target)
            .bind(role.as_str())
            .execute(&mut *self.db)
            .await?;
            if updated.rows_affected() == 0 {
                return Err(ApiError::NotFound);
            }
        } else {
            sqlx::query("DELETE FROM page_permissions WHERE page_id=$1 AND user_id=$2")
                .bind(self.id)
                .bind(target)
                .execute(&mut *self.db)
                .await?;
        }
        Ok(())
    }

    async fn export(&mut self) -> Result<Value, ApiError> {
        let pages = sqlx::query_scalar::<_, Value>(
            "WITH RECURSIVE visible AS (
                SELECT id, NULL::bigint AS parent_id, title FROM pages WHERE id=$1
                UNION
                SELECT p.id, p.parent_id, p.title FROM pages p JOIN visible v ON p.parent_id=v.id
                WHERE effective_role(p.id,$2) IS NOT NULL
            )
            SELECT jsonb_build_object('id',v.id,'parent_id',v.parent_id,'title',v.title,'blocks',
                ARRAY(SELECT b.content FROM page_blocks b WHERE b.page_id=v.id ORDER BY b.id))
            FROM visible v ORDER BY v.id",
        )
        .bind(self.id)
        .bind(self.user)
        .fetch_all(&mut *self.db)
        .await?;
        Ok(json!({"pages": pages}))
    }
}

fn decode<T: serde::de::DeserializeOwned>(body: &[u8]) -> Result<T, ApiError> {
    serde_json::from_slice(body).map_err(|_| ApiError::InvalidInput)
}

async fn retrieve(db: &mut PgConnection, user: i64, query: &str) -> Result<Vec<Value>, ApiError> {
    // Tìm kiếm và hỏi đáp dùng cùng tập trang đã lọc quyền trước khi so khớp.
    Ok(sqlx::query_scalar(
        "WITH visible AS MATERIALIZED (
            SELECT p.id, p.title FROM pages p
            JOIN workspace_members m ON m.workspace_id=p.workspace_id AND m.user_id=$1
            WHERE effective_role(p.id,$1) IS NOT NULL
        )
        SELECT jsonb_build_object('id',v.id,'title',v.title,'excerpt',COALESCE(match.content,v.title))
        FROM visible v
        LEFT JOIN LATERAL (
            SELECT b.content FROM page_blocks b WHERE b.page_id=v.id
            AND strpos(lower(b.content),lower($2)) > 0 ORDER BY b.id LIMIT 1
        ) match ON true
        WHERE strpos(lower(v.title),lower($2)) > 0 OR match.content IS NOT NULL
        ORDER BY v.id",
    ).bind(user).bind(query).fetch_all(db).await?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::Body,
        http::{Method, Request, StatusCode},
    };
    use tower::ServiceExt;

    #[tokio::test]
    async fn each_registered_data_route_requires_an_authenticated_request() {
        let app = crate::app(AppState::new(None));
        for route in DATA_ROUTES {
            let method = match route.method {
                MethodFilter::GET => Method::GET,
                MethodFilter::PATCH => Method::PATCH,
                MethodFilter::POST => Method::POST,
                MethodFilter::PUT => Method::PUT,
                MethodFilter::DELETE => Method::DELETE,
                _ => panic!("Chưa kiểm phương thức cho {}", route.path),
            };
            let uri = route
                .path
                .split('/')
                .map(|part| if part.starts_with(':') { "1" } else { part })
                .collect::<Vec<_>>()
                .join("/");
            let request = Request::builder()
                .method(method)
                .uri(uri)
                .body(Body::empty())
                .unwrap();
            let response = app.clone().oneshot(request).await.unwrap();
            assert_eq!(
                response.status(),
                StatusCode::SERVICE_UNAVAILABLE,
                "{}",
                route.path
            );
        }
    }

    #[test]
    fn app_registers_data_routes_only_through_the_shared_dispatcher() {
        // So khớp cấu trúc đăng ký để phát hiện route, router lồng hoặc fallback mới đi tắt.
        // `assistant::router()` (khung chat AI) đã được xét: phạm vi trang qua `authorize`, phạm
        // vi rộng qua `retrieve` → `visible_pages` → `effective_role`; xem tests/assistant_chat.rs.
        // Bốn router đợt 3 cũng đã được xét, mỗi handler tự kiểm quyền (không đi qua dispatcher này):
        //   audit     — quản trị không gian (tests/audit_log.rs); lớp `audit::layer` chỉ GHI, không đọc nội dung.
        //   publish   — chủ trang qua `authorize(Owner)`; `/api/public/:token` cố ý không đăng nhập và chỉ
        //               phục vụ bản chụp đã qua kiểm tra PII, sau mật khẩu băm argon2id và hạn dùng nếu chủ trang đặt, có khoá khi thử sai liên tục (tests/publish_page.rs).
        //   approvals — `authorize` theo vai trò, người duyệt do chỉ định (tests/approvals.rs).
        //   backups   — quản trị không gian (tests/backups.rs).
        //   tokens    — chỉ phiên đăng nhập thật; lớp `tokens::layer` chặn token `read` ghi và chặn token tự quản lý
        //               token (tests/api_tokens.rs).
        //   clip      — ghi qua `integrations::create_page` (kiểm quyền sửa trang cha / tư cách thành viên) và
        //               token quyền ghi; CORS mở có chủ ý vì xác thực bằng tiêu đề, không phải cookie.
        //   mcp       — mọi công cụ đi qua `authorize` / `retrieve`; chữ trả ra đã qua lớp che PII.
        //   webhooks  — quản trị không gian; đường ra mạng duy nhất của nó được chốt bằng no_bypass.rs.
        //   lớp `usage::layer` chỉ ĐẾM (ngày · người · tính năng) sau khi tuyến đã chạy, không đọc nội dung
        //               và không đổi phản hồi (tests/usage_stats.rs).
        let source = include_str!("lib.rs");
        let app_builder = source
            .split_once("pub fn app(")
            .unwrap()
            .1
            .split_once("\n}")
            .unwrap()
            .0;
        let compact = |code: &str| code.split_whitespace().collect::<String>();
        assert_eq!(
            compact(app_builder),
            compact(
                r#"state: AppState) -> Router {
                Router::new()
                    .route("/api/health", get(health))
                    .route("/api/auth/login", post(auth::login))
                    .route("/api/auth/me", get(auth::current))
                    .route("/api/auth/logout", post(auth::logout))
                    .merge(data::router())
                    .merge(assistant::router())
                    .merge(writing::router())
                    .merge(search_data::router())
                    .merge(pages::router())
                    .merge(databases::router())
                    .merge(collab::router())
                    .merge(workspaces::router())
                    .merge(audit::router())
                    .merge(publish::router())
                    .merge(approvals::router())
                    .merge(backups::router())
                    .merge(tokens::router())
                    .merge(clip::router())
                    .merge(mcp::router())
                    .merge(webhooks::router())
                    .fallback_service(ServeDir::new(STATIC_DIR))
                    .layer(axum::middleware::from_fn_with_state(state.clone(), audit::layer))
                    .layer(axum::middleware::from_fn_with_state(state.clone(), usage::layer))
                    .layer(axum::middleware::from_fn_with_state(state.clone(), tokens::layer))
                    .layer(axum::middleware::from_fn(clip::cors_layer))
                    .with_state(state)"#
            ),
        );
        let source = include_str!("data.rs");
        let router_builder = source
            .split_once("pub(crate) fn router()")
            .unwrap()
            .1
            .split_once("\n}")
            .unwrap()
            .0;
        assert_eq!(
            compact(router_builder),
            compact(
                "-> Router<AppState> {
                    DATA_ROUTES.iter().fold(Router::new(), |router, route| {
                        let operation = route.operation;
                        router.route(
                            route.path,
                            on(route.method, move |state, headers, path, query, body| {
                                dispatch(operation, state, headers, path, query, body)
                            }),
                        )
                    })"
            )
        );
    }
}
