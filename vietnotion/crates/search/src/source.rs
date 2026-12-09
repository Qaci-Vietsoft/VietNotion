use crate::page::PageDocument;

/// Nguồn tài liệu để dựng chỉ mục.
///
/// Nhóm trang đang làm song song và sẽ cắm nguồn thật (đọc từ PostgreSQL) vào sau bằng cách
/// cài trait này; vì vậy crate `search` không được phụ thuộc vào bảng cơ sở dữ liệu nào.
///
/// Trait đồng bộ, trả về toàn bộ danh sách trang hiện có mỗi lần gọi, vì chỉ mục được dựng
/// lại theo lô (xem `KeywordIndex::build`) chứ không truy vấn nguồn cho từng từ khóa. Nguồn
/// thật sẽ chạy truy vấn bất đồng bộ của nó trước (ví dụ theo một vòng định kỳ), gom kết quả
/// vào bộ nhớ, rồi mới cài trait này trên phần đã gom — cách đó khớp với yêu cầu "nội dung
/// mới tìm được trong vòng 60 giây" ở đợt sau.
pub trait PageSource: Send + Sync {
    fn pages(&self) -> Vec<PageDocument>;
}

/// Bản cài trong bộ nhớ, dùng cho test: giữ sẵn một danh sách trang cố định.
#[derive(Debug, Clone, Default)]
pub struct InMemoryPageSource {
    pages: Vec<PageDocument>,
}

impl InMemoryPageSource {
    pub fn new(pages: Vec<PageDocument>) -> Self {
        Self { pages }
    }
}

impl PageSource for InMemoryPageSource {
    fn pages(&self) -> Vec<PageDocument> {
        self.pages.clone()
    }
}
