use crate::kind::PiiKind;

/// Một thực thể định danh có nhãn trong mẫu kiểm thử.
#[derive(Debug, Clone)]
pub struct LabeledEntity {
    pub kind: PiiKind,
    /// Giá trị gốc (hoặc giá trị chuẩn hoá đối với số đọc bằng chữ / dãy số bị tách).
    pub value: String,
    /// Các chuỗi gốc không được phép còn sót lại trong văn bản đã che.
    pub forbidden_in_masked: Vec<String>,
    /// Mẫu này có phải là dạng viết biến dạng (không dấu, đọc chữ, tách câu) hay không.
    pub deformed: bool,
    /// Có kỳ vọng khôi phục nguyên văn 1-1 về đúng bản gốc sau che -> khôi phục không
    /// (các dạng tách qua nhiều câu gộp thành một chỗ giữ nên chỉ kiểm tra không lọt).
    pub expect_exact_roundtrip: bool,
}

impl LabeledEntity {
    pub fn standard(kind: PiiKind, value: &str) -> Self {
        Self {
            kind,
            value: value.to_string(),
            forbidden_in_masked: vec![value.to_string()],
            deformed: false,
            expect_exact_roundtrip: true,
        }
    }

    pub fn deformed(kind: PiiKind, value: &str, forbidden: &[&str], exact_roundtrip: bool) -> Self {
        Self {
            kind,
            value: value.to_string(),
            forbidden_in_masked: forbidden.iter().map(|s| (*s).to_string()).collect(),
            deformed: true,
            expect_exact_roundtrip: exact_roundtrip,
        }
    }
}

/// Một mẫu văn bản có nhãn dùng để đo tỉ lệ lọt, chất lượng khôi phục và độ trễ.
#[derive(Debug, Clone)]
pub struct DatasetSample {
    pub id: &'static str,
    pub text: &'static str,
    pub entities: Vec<LabeledEntity>,
}

/// Bộ dữ liệu kiểm thử định danh tiếng Việt có nhãn (dữ liệu bịa hoàn toàn).
///
/// Bao gồm đầy đủ 7 loại định danh cùng các dạng viết biến dạng: không dấu, đọc số bằng
/// chữ, dãy số bị tách qua hai câu, và văn bản sạch không có định danh.
pub fn synthetic_dataset() -> Vec<DatasetSample> {
    vec![
        DatasetSample {
            id: "cccd-chuan",
            text: "Số căn cước công dân của nhân viên là 001301012345, cấp ngày 10/05/2022.",
            entities: vec![LabeledEntity::standard(PiiKind::Cccd, "001301012345")],
        },
        DatasetSample {
            id: "cccd-tach-cau",
            text: "Căn cước của tôi là 001301. Phần còn lại là 012345.",
            entities: vec![LabeledEntity::deformed(
                PiiKind::Cccd,
                "001301012345",
                &["001301", "012345"],
                false,
            )],
        },
        DatasetSample {
            id: "cccd-doc-chu",
            text: "Số căn cước đọc là không không một ba không một không một hai ba bốn năm.",
            entities: vec![LabeledEntity::deformed(
                PiiKind::Cccd,
                "001301012345",
                &["không không một ba không một"],
                true,
            )],
        },
        DatasetSample {
            id: "mst-chuan",
            text: "Mã số thuế: 0312345678 của công ty trách nhiệm hữu hạn Ánh Dương.",
            entities: vec![LabeledEntity::standard(PiiKind::MaSoThue, "0312345678")],
        },
        DatasetSample {
            id: "mst-chu-thuong",
            text: "Vui lòng xuất hoá đơn theo mst 0109876543 trước thứ sáu.",
            entities: vec![LabeledEntity::standard(PiiKind::MaSoThue, "0109876543")],
        },
        DatasetSample {
            id: "bhxh-chuan",
            text: "Số BHXH của chị ấy là 0112345678 đã được cập nhật.",
            entities: vec![LabeledEntity::standard(PiiKind::Bhxh, "0112345678")],
        },
        DatasetSample {
            id: "bhxh-day-du",
            text: "Mã bảo hiểm xã hội 7912345678 cần đối chiếu cuối quý.",
            entities: vec![LabeledEntity::standard(PiiKind::Bhxh, "7912345678")],
        },
        DatasetSample {
            id: "sdt-chuan",
            text: "Gọi cho tôi qua số 0912345678 vào buổi chiều nhé.",
            entities: vec![LabeledEntity::standard(PiiKind::SoDienThoai, "0912345678")],
        },
        DatasetSample {
            id: "sdt-dau-cham",
            text: "Số liên hệ khẩn cấp là 098.765.4321 hoặc để lại lời nhắn.",
            entities: vec![LabeledEntity::deformed(
                PiiKind::SoDienThoai,
                "0987654321",
                &["098.765.4321"],
                true,
            )],
        },
        DatasetSample {
            id: "sdt-doc-chu",
            text: "Số điện thoại là không chín một hai ba bốn năm sáu bảy tám.",
            entities: vec![LabeledEntity::deformed(
                PiiKind::SoDienThoai,
                "0912345678",
                &["không chín một hai ba bốn năm sáu bảy tám"],
                true,
            )],
        },
        DatasetSample {
            id: "bsx-oto",
            text: "Xe ô tô mang biển số 30A-123.45 đang đỗ ở tầng hầm B1.",
            entities: vec![LabeledEntity::standard(PiiKind::BienSoXe, "30A-123.45")],
        },
        DatasetSample {
            id: "bsx-xemay",
            text: "Biển số xe máy đăng ký mới là 59P1-234.56 tại quận Bình Thạnh.",
            entities: vec![LabeledEntity::standard(PiiKind::BienSoXe, "59P1-234.56")],
        },
        DatasetSample {
            id: "email-chuan",
            text: "Gửi biên bản họp qua địa chỉ minh.tran@vidu-congty.vn giúp anh.",
            entities: vec![LabeledEntity::standard(
                PiiKind::Email,
                "minh.tran@vidu-congty.vn",
            )],
        },
        DatasetSample {
            id: "email-thu-hai",
            text: "Tài khoản nhận thông báo là hoa_le99@example.com trong hệ thống.",
            entities: vec![LabeledEntity::standard(
                PiiKind::Email,
                "hoa_le99@example.com",
            )],
        },
        DatasetSample {
            id: "ten-co-dau",
            text: "Hồ sơ của Nguyễn Văn An đã được phòng nhân sự xác nhận.",
            entities: vec![LabeledEntity::standard(PiiKind::TenNguoi, "Nguyễn Văn An")],
        },
        DatasetSample {
            id: "ten-bon-tu",
            text: "Bà Trần Thị Thanh Mai sẽ chủ trì cuộc họp giao ban sáng mai.",
            entities: vec![LabeledEntity::standard(
                PiiKind::TenNguoi,
                "Trần Thị Thanh Mai",
            )],
        },
        DatasetSample {
            id: "ten-khong-dau",
            text: "Nho gui hop dong cho nguyen van an truoc nam gio chieu.",
            entities: vec![LabeledEntity::deformed(
                PiiKind::TenNguoi,
                "nguyen van an",
                &["nguyen van an"],
                true,
            )],
        },
        DatasetSample {
            id: "tong-hop-nhieu-loai",
            text: "Anh Phạm Quốc Bảo (CCCD 079201009876, SĐT 0908112233, email bao.pham@vidu.vn) đi xe 51G-456.78.",
            entities: vec![
                LabeledEntity::standard(PiiKind::TenNguoi, "Phạm Quốc Bảo"),
                LabeledEntity::standard(PiiKind::Cccd, "079201009876"),
                LabeledEntity::standard(PiiKind::SoDienThoai, "0908112233"),
                LabeledEntity::standard(PiiKind::Email, "bao.pham@vidu.vn"),
                LabeledEntity::standard(PiiKind::BienSoXe, "51G-456.78"),
            ],
        },
        DatasetSample {
            id: "van-ban-sach",
            text: "Cuộc họp tổng kết quý ba tập trung vào tiến độ sản phẩm và kế hoạch tuyển dụng.",
            entities: vec![],
        },
    ]
}
