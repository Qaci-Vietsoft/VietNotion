use crate::error::ShieldError;
use crate::matched::Match;

/// Giao diện cho lớp nhận dạng cuối cùng (mô hình nhỏ chạy tại chỗ xử lý những đoạn mà
/// các lớp khớp mẫu và từ điển phía trước chưa chắc chắn).
///
/// Bản mặc định [`NoopUncertainRecognizer`] luôn trả về rỗng để phần còn lại của hệ thống
/// hoạt động độc lập trước khi cắm mô hình thực.
pub trait UncertainRecognizer: Send + Sync {
    /// Nhận dạng thêm các định danh chưa được các lớp trước bắt. Nếu lớp này gặp lỗi,
    /// phải trả về `Err(ShieldError)` để toàn bộ yêu cầu dừng lại ngay lập tức.
    fn detect(&self, original: &str, existing: &[Match]) -> Result<Vec<Match>, ShieldError>;
}

/// Bản cài đặt rỗng cho lớp nhận dạng không chắc chắn: luôn trả về "không tìm thấy".
#[derive(Debug, Default, Clone, Copy)]
pub struct NoopUncertainRecognizer;

impl UncertainRecognizer for NoopUncertainRecognizer {
    fn detect(&self, _original: &str, _existing: &[Match]) -> Result<Vec<Match>, ShieldError> {
        Ok(Vec::new())
    }
}
