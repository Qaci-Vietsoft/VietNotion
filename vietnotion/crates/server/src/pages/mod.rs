//! Nhóm chức năng `pages` đợt MVP: cây trang, soạn thảo theo khối, liên kết giữa các trang,
//! mẫu trang và nhúng nội dung ngoài.
//!
//! Mọi route trong module này mở trang qua [`Ctx::open`], tức là đi qua đúng một hàm quyết định
//! quyền dùng chung ([`crate::permissions::authorize`]). Trạng thái thùng rác không phải là quyền
//! mà là sự tồn tại của trang, nên được kiểm riêng sau khi quyền đã được quyết định.

use axum::{
    extract::DefaultBodyLimit,
    http::HeaderMap,
    routing::{delete, get, patch, post},
    Router,
};
use serde::Deserialize;
use sqlx::{PgConnection, Postgres, Transaction};

use crate::{
    permissions::PageRole,
    ApiError, AppState,
};

mod attachments;
pub(crate) mod blocks;
pub mod canvas;
pub mod code;
mod copy;
pub mod diagram;
pub mod embeds;
pub mod handwriting;
mod links;
mod markdown;
mod notion_import;
pub mod math;
pub mod plantuml;
pub mod ssrf;
mod templates;
mod tree;

pub use embeds::{FetchError, FetchedPage, UnconfiguredFetcher, UrlFetcher};
pub use plantuml::Renderer as PlantUmlRenderer;
pub use ssrf::{Resolver, SystemResolver};

/// Giới hạn kích thước tệp được công bố trước cho người dùng (25 MiB).
pub const MAX_ATTACHMENT_BYTES: usize = 26_214_400;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/pages/:page/children", post(tree::create_child))
        .route("/api/pages/:page/title", patch(tree::rename))
        .route("/api/pages/:page/tree", get(tree::subtree))
        .route("/api/pages/:page/move", post(tree::move_page))
        .route("/api/pages/:page/trash", delete(tree::trash))
        .route("/api/pages/:page/restore", post(tree::restore))
        .route("/api/pages/:page/purge", delete(tree::purge))
        .route(
            "/api/pages/:page/content",
            get(blocks::list).post(blocks::create),
        )
        .route(
            "/api/pages/:page/content/:block",
            patch(blocks::update).delete(blocks::remove),
        )
        .route(
            "/api/pages/:page/content/:block/move",
            post(blocks::move_block),
        )
        .route("/api/pages/:page/content/:block/raw", get(blocks::raw))
        .route(
            "/api/pages/:page/attachments/limits",
            get(attachments::limits),
        )
        .route(
            "/api/pages/:page/attachments",
            post(attachments::upload)
                .route_layer(DefaultBodyLimit::max(MAX_ATTACHMENT_BYTES + 4096)),
        )
        .route("/api/attachments/:attachment", get(attachments::download))
        .route(
            "/api/pages/:page/links",
            get(links::outgoing).post(links::create),
        )
        .route("/api/pages/:page/copy", post(copy::copy_page))
        .route("/api/pages/:page/template", post(templates::mark))
        .route("/api/workspaces/:workspace/templates", get(templates::list))
        .route("/api/workspaces/:workspace/templates/starter", post(templates::add_starters))
        .route("/api/workspaces/:workspace/templates/notion", post(notion_import::import_link))
        .route("/api/pages/:page/instantiate", post(templates::instantiate))
        .route("/api/pages/:page/embeds", post(embeds::create))
        .route("/api/pages/:page/diagrams/render", post(diagram::render))
        .route(
            "/api/workspaces/:workspace/diagram-settings",
            get(diagram::settings).put(diagram::configure),
        )
        .route("/api/renderers", get(diagram::renderer_list))
        .route("/api/pages/:page/markdown", get(markdown::export))
}

/// Tham số đường dẫn dùng chung: mỗi route chỉ có một phần, phần còn lại là `None`.
#[derive(Deserialize)]
pub(crate) struct Ids {
    pub page: Option<i64>,
    pub block: Option<i64>,
    pub workspace: Option<i64>,
    pub attachment: Option<String>,
}

impl Ids {
    pub(crate) fn page(&self) -> Result<i64, ApiError> {
        self.page.ok_or(ApiError::NotFound)
    }

    pub(crate) fn block(&self) -> Result<i64, ApiError> {
        self.block.ok_or(ApiError::NotFound)
    }
}

/// Trang có thể đang ở thùng rác hay không, tùy thao tác.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Trash {
    /// Chỉ trang đang hiện trong cây.
    Live,
    /// Chỉ trang đang ở thùng rác (khôi phục, xóa vĩnh viễn).
    Trashed,
}

pub(crate) struct PageRow {
    pub id: i64,
    pub workspace: i64,
    pub title: String,
    pub is_template: bool,
    #[allow(dead_code)]
    pub role: PageRole,
}

/// Một giao dịch kèm người dùng đã xác thực.
pub(crate) struct Ctx {
    tx: Transaction<'static, Postgres>,
    pub user: i64,
}

impl Ctx {
    pub(crate) async fn begin(state: &AppState, headers: &HeaderMap) -> Result<Self, ApiError> {
        let user = state.user(headers).await?;
        let tx = state.pool()?.begin().await?;
        Ok(Self { tx, user })
    }

    pub(crate) fn db(&mut self) -> &mut PgConnection {
        &mut self.tx
    }

    /// Mở một trang: quyền qua hàm dùng chung, rồi mới tới trạng thái thùng rác.
    pub(crate) async fn open(
        &mut self,
        page: i64,
        minimum: PageRole,
        trash: Trash,
    ) -> Result<PageRow, ApiError> {
        let user = self.user;
        // Ctx tự xử lý thùng rác theo `trash` (khôi phục, xoá vĩnh viễn cần trang trong thùng rác).
        let role = crate::permissions::authorize_including_trash(self.db(), page, user, minimum).await?;
        let row: (i64, String, bool, bool) = sqlx::query_as(
            "SELECT workspace_id, title, deleted_at IS NOT NULL, is_template
             FROM pages WHERE id = $1",
        )
        .bind(page)
        .fetch_optional(self.db())
        .await?
        .ok_or(ApiError::NotFound)?;
        let deleted = row.2;
        if (trash == Trash::Live) == deleted {
            return Err(ApiError::NotFound);
        }
        Ok(PageRow {
            id: page,
            workspace: row.0,
            title: row.1,
            is_template: row.3,
            role,
        })
    }

    /// Nối tiếp các thao tác sửa cây của cùng một không gian, để không có hai thao tác nào
    /// cùng kiểm tra chu trình trên dữ liệu đã cũ.
    pub(crate) async fn lock_tree(&mut self, workspace: i64) -> Result<(), ApiError> {
        sqlx::query("SELECT pg_advisory_xact_lock(417, $1::int)")
            .bind(workspace)
            .execute(self.db())
            .await?;
        Ok(())
    }

    pub(crate) async fn member_of(&mut self, workspace: i64) -> Result<(), ApiError> {
        let user = self.user;
        sqlx::query_scalar::<_, i32>(
            "SELECT 1 FROM workspace_members WHERE workspace_id = $1 AND user_id = $2",
        )
        .bind(workspace)
        .bind(user)
        .fetch_optional(self.db())
        .await?
        .ok_or(ApiError::NotFound)?;
        Ok(())
    }

    pub(crate) async fn commit(self) -> Result<(), ApiError> {
        self.tx.commit().await?;
        Ok(())
    }
}

pub(crate) fn decode<T: serde::de::DeserializeOwned>(body: &[u8]) -> Result<T, ApiError> {
    serde_json::from_slice(body).map_err(|_| ApiError::InvalidInput)
}
