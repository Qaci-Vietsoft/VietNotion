//! Vùng `collaboration`: sửa đồng thời theo thời gian thực, nhận xét neo theo đoạn văn,
//! thông báo nhắc tên và lịch sử phiên bản.
//!
//! Mọi đường vào ở đây đều quyết định quyền bằng `crate::permissions`, kể cả kênh
//! WebSocket (lúc nối và trong lúc đang mở).

pub mod comments;
pub mod doc;
pub mod mirror;
pub mod notify;
pub mod versions;
pub mod ws;

use axum::routing::{get, post};
use axum::Router;

use crate::AppState;

pub use doc::{new_doc, Registry, BODY};
pub use notify::{deliver_pending, spawn_worker, Delivery};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/pages/:page/collab/ws", get(ws::connect))
        .route(
            "/api/pages/:page/collab/comments",
            get(comments::list).post(comments::create),
        )
        .route(
            "/api/pages/:page/collab/comments/:comment/resolution",
            post(comments::resolve),
        )
        .route(
            "/api/pages/:page/collab/mention-candidates",
            get(comments::candidates),
        )
        .route("/api/pages/:page/collab/versions", get(versions::list))
        .route(
            "/api/pages/:page/collab/versions/diff",
            get(versions::compare),
        )
        .route(
            "/api/pages/:page/collab/versions/:version/restore",
            post(versions::restore),
        )
        .route("/api/pages/:page/collab/mentions", post(notify::mention_in_page))
        .route("/api/notifications", get(notify::list))
        .route("/api/notifications/:notification", get(notify::open))
}
