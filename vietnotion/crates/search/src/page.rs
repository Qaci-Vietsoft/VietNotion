/// Định danh trang, dùng chung giữa nguồn tài liệu và kết quả tìm kiếm.
///
/// Giữ nguyên kiểu `i64` để khớp với cột khóa chính của bảng `pages` phía server, nhưng
/// crate này không phụ thuộc vào `vietnotion-server` hay bất kỳ bảng cơ sở dữ liệu nào.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PageId(pub i64);

/// Một trang cần đánh chỉ mục: tiêu đề và nội dung dạng văn bản thuần.
///
/// Nhóm trang chịu trách nhiệm trích nội dung khối (block) ra văn bản thuần trước khi đưa
/// vào đây; crate này không biết gì về cấu trúc khối.
#[derive(Debug, Clone)]
pub struct PageDocument {
    pub page_id: PageId,
    pub title: String,
    pub body: String,
}
