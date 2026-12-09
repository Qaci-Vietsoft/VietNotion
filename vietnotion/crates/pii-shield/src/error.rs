use std::fmt;

/// Lỗi của lớp che định danh. Khi lỗi xảy ra ở bất kỳ lớp nào, toàn bộ yêu cầu phải dừng
/// lại: không văn bản nào, che dở hay chưa che, được phép rời hệ thống.
#[derive(Debug)]
pub struct ShieldError {
    layer: &'static str,
    reason: String,
}

impl ShieldError {
    pub fn new(layer: &'static str, reason: impl Into<String>) -> Self {
        Self {
            layer,
            reason: reason.into(),
        }
    }

    /// Tên lớp đã gặp lỗi (ví dụ "nhận dạng không chắc chắn", "khớp mẫu").
    pub fn layer(&self) -> &'static str {
        self.layer
    }
}

impl fmt::Display for ShieldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "lớp che định danh gặp lỗi ở bước \"{}\": {}. Yêu cầu đã bị dừng, không có văn bản nào được gửi đi.",
            self.layer, self.reason
        )
    }
}

impl std::error::Error for ShieldError {}
