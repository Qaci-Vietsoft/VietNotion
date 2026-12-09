use std::fmt;

/// Các loại định danh cá nhân mà lớp che nhận dạng, theo quy ước Việt Nam.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PiiKind {
    /// Số căn cước công dân.
    Cccd,
    /// Mã số thuế.
    MaSoThue,
    /// Số bảo hiểm xã hội.
    Bhxh,
    /// Số điện thoại.
    SoDienThoai,
    /// Biển số xe.
    BienSoXe,
    /// Địa chỉ thư điện tử.
    Email,
    /// Tên người.
    TenNguoi,
}

impl PiiKind {
    /// Toàn bộ các loại định danh mà hệ thống nhận dạng, theo thứ tự ổn định dùng cho
    /// báo cáo đo chất lượng.
    pub const ALL: [PiiKind; 7] = [
        PiiKind::Cccd,
        PiiKind::MaSoThue,
        PiiKind::Bhxh,
        PiiKind::SoDienThoai,
        PiiKind::BienSoXe,
        PiiKind::Email,
        PiiKind::TenNguoi,
    ];

    /// Nhãn ngắn dùng trong chỗ giữ, ví dụ `[CCCD_1]`.
    pub fn placeholder_tag(&self) -> &'static str {
        match self {
            PiiKind::Cccd => "CCCD",
            PiiKind::MaSoThue => "MST",
            PiiKind::Bhxh => "BHXH",
            PiiKind::SoDienThoai => "SDT",
            PiiKind::BienSoXe => "BSX",
            PiiKind::Email => "EMAIL",
            PiiKind::TenNguoi => "TEN",
        }
    }

    /// Tên tiếng Việt đầy đủ, dùng khi in báo cáo.
    pub fn display_name(&self) -> &'static str {
        match self {
            PiiKind::Cccd => "Số căn cước công dân",
            PiiKind::MaSoThue => "Mã số thuế",
            PiiKind::Bhxh => "Số bảo hiểm xã hội",
            PiiKind::SoDienThoai => "Số điện thoại",
            PiiKind::BienSoXe => "Biển số xe",
            PiiKind::Email => "Địa chỉ thư điện tử",
            PiiKind::TenNguoi => "Tên người",
        }
    }
}

impl fmt::Display for PiiKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.display_name())
    }
}
