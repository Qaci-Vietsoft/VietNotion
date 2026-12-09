//! Tầng khớp từ khóa tiếng Việt, dùng chung cho tìm kiếm và hỏi đáp.
//!
//! Đợt này (đầu việc 8.1, 8.2) chỉ làm phần chỉ mục từ khóa hai trường (bỏ dấu và giữ dấu)
//! và cách cho điểm ưu tiên khớp đúng dấu. Chỉ mục vector, gộp bằng RRF, rerank và tín hiệu
//! PageRank thuộc đầu việc 8.3, chưa làm ở đây.
//!
//! Giao diện mở ra cho các nhóm khác dùng lại:
//! - [`PageSource`]: nhóm trang cắm nguồn tài liệu thật vào đây, thay cho [`InMemoryPageSource`].
//! - [`PageAccessFilter`]: nhóm phân quyền cắm bộ lọc quyền thật vào đây; tầng hỏi đáp dùng
//!   lại cùng giao diện này để áp cùng luật phân quyền như tìm kiếm.

mod access;
mod index;
mod page;
mod source;
mod tokenize;

pub use access::{AllowAll, PageAccessFilter};
pub use index::{KeywordIndex, SearchHit};
pub use page::{PageDocument, PageId};
pub use source::{InMemoryPageSource, PageSource};
