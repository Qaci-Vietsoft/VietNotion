//! Khu vực `search-data`: tìm kiếm tiếng Việt, nhập, xuất và đồng bộ ngoại tuyến.
//!
//! Bốn tính năng này dùng chung đúng một hàm kiểm quyền — [`crate::permissions::authorize`]
//! và [`crate::permissions::effective_role`] — chứ không tự kiểm lần nữa:
//!
//! - tìm kiếm lọc quyền **trước** khi truy xuất (xem [`retrieval`]);
//! - xuất chỉ gom những trang người xuất được xem (xem [`export`]);
//! - đồng bộ ngoại tuyến kiểm lại quyền từng thay đổi (xem [`offline`]);
//! - nhập kiểm quyền sửa trang cha trước khi xếp hàng việc nền (xem [`import`]).

use axum::Router;

use crate::AppState;

mod archive;
pub(crate) mod blocks;
pub mod export;
pub mod import;
pub mod offline;
pub mod retrieval;

/// Mọi route của khu vực `search-data`, gộp lại để `app()` chỉ cần một dòng `.merge`.
pub fn router() -> Router<AppState> {
    Router::new()
        .merge(retrieval::router())
        .merge(import::router())
        .merge(export::router())
        .merge(offline::router())
}
