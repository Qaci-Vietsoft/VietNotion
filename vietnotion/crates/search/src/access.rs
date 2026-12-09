use std::collections::HashSet;

use crate::page::PageId;

/// Chỗ cắm bộ lọc quyền cho tầng truy xuất.
///
/// `KeywordIndex::search` nhận một tham chiếu tới trait này và gọi nó **trước** khi chấm
/// điểm bất kỳ tài liệu nào (xem `KeywordIndex::search`), không phải lọc danh sách kết quả
/// sau khi đã xếp hạng. Trang bị từ chối không được chấm điểm, không góp vào số đếm kết
/// quả, nên không có đường nào để một trang ngoài quyền làm lộ sự tồn tại của nó.
///
/// Nhóm phân quyền sẽ cắm một bản cài gọi hàm kiểm quyền chung (`effective_role`) vào đây;
/// crate này chưa nối vào phân quyền thật.
pub trait PageAccessFilter {
    fn is_allowed(&self, page_id: PageId) -> bool;
}

/// Cho phép truyền trực tiếp tập hợp trang được xem, tiện cho test.
impl PageAccessFilter for HashSet<PageId> {
    fn is_allowed(&self, page_id: PageId) -> bool {
        self.contains(&page_id)
    }
}

impl<T: PageAccessFilter + ?Sized> PageAccessFilter for &T {
    fn is_allowed(&self, page_id: PageId) -> bool {
        (*self).is_allowed(page_id)
    }
}

/// Bộ lọc cho phép mọi trang; chỉ dùng trong test hoặc khi nguồn tài liệu đã tự giới hạn
/// theo quyền trước đó. Không dùng bộ lọc này trên đường thật.
#[derive(Debug, Clone, Copy, Default)]
pub struct AllowAll;

impl PageAccessFilter for AllowAll {
    fn is_allowed(&self, _page_id: PageId) -> bool {
        true
    }
}
