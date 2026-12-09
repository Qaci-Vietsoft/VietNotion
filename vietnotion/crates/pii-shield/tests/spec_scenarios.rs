#![allow(non_snake_case)]

use pii_shield::dataset::synthetic_dataset;
use pii_shield::eval::evaluate;
use pii_shield::{Match, PiiKind, PiiShield, ShieldError, ShieldSession, UncertainRecognizer};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

#[test]
fn ai_pii_shield__ngu_canh_lay_tu_tai_lieu_co_dinh_danh() {
    let shield = PiiShield::new();
    let mut session = ShieldSession::new();
    let doc_context = "Trích từ hồ sơ nhân sự: số căn cước 001301012345 được cấp tại Hà Nội.";

    let masked = shield.mask(&mut session, doc_context).unwrap();

    assert!(!masked.contains("001301012345"));
    assert!(masked.contains("[CCCD_1]"));
}

#[test]
fn ai_pii_shield__dinh_danh_nam_trong_cau_hoi() {
    let shield = PiiShield::new();
    let mut session = ShieldSession::new();
    let question = "Hãy soạn tin nhắn nhắc lịch hẹn tới số 0912345678 giúp tôi.";

    let masked = shield.mask(&mut session, question).unwrap();

    assert!(!masked.contains("0912345678"));
    assert!(masked.contains("[SDT_1]"));
}

#[test]
fn ai_pii_shield__nhieu_loai_trong_mot_doan() {
    let shield = PiiShield::new();
    let mut session = ShieldSession::new();
    let text = "Khách hàng dùng CCCD 079201009876, SĐT 0908112233 và biển số 30A-123.45.";

    let masked = shield.mask(&mut session, text).unwrap();

    assert!(!masked.contains("079201009876"));
    assert!(!masked.contains("0908112233"));
    assert!(!masked.contains("30A-123.45"));
    assert!(masked.contains("[CCCD_1]"));
    assert!(masked.contains("[SDT_1]"));
    assert!(masked.contains("[BSX_1]"));
}

#[test]
fn ai_pii_shield__so_doc_bang_chu() {
    let shield = PiiShield::new();
    let mut session = ShieldSession::new();
    let text = "Số điện thoại liên hệ là không chín một hai ba bốn năm sáu bảy tám.";

    let masked = shield.mask(&mut session, text).unwrap();

    assert!(!masked.contains("không chín một hai"));
    assert!(masked.contains("[SDT_1]"));
}

#[test]
fn ai_pii_shield__day_so_bi_tach() {
    let shield = PiiShield::new();
    let mut session = ShieldSession::new();
    let text = "Căn cước của tôi là 001301. Phần còn lại là 012345.";

    let masked = shield.mask(&mut session, text).unwrap();

    assert!(!masked.contains("001301"));
    assert!(!masked.contains("012345"));
    assert!(masked.contains("[CCCD_1]"));
}

#[test]
fn ai_pii_shield__ten_viet_khong_dau() {
    let shield = PiiShield::new();
    let mut session = ShieldSession::new();
    let text = "vui long chuyen ho so cho nguyen van an truoc cuoi ngay.";

    let masked = shield.mask(&mut session, text).unwrap();

    assert!(!masked.contains("nguyen van an"));
    assert!(masked.contains("[TEN_1]"));
}

#[test]
fn ai_pii_shield__mot_nguoi_xuat_hien_nhieu_lan() {
    let shield = PiiShield::new();
    let mut session = ShieldSession::new();

    let p1 = shield
        .mask(&mut session, "Đoạn 1: Nguyễn Văn An phụ trách thiết kế.")
        .unwrap();
    let p2 = shield
        .mask(&mut session, "Đoạn 2: Nguyễn Văn An gửi báo cáo tuần.")
        .unwrap();
    let p3 = shield
        .mask(&mut session, "Đoạn 3: Phản hồi gửi lại cho Nguyễn Văn An.")
        .unwrap();

    assert!(p1.contains("[TEN_1]"));
    assert!(p2.contains("[TEN_1]"));
    assert!(p3.contains("[TEN_1]"));
    assert_eq!(session.entry_count(), 1);
}

#[test]
fn ai_pii_shield__hai_nguoi_khac_nhau() {
    let shield = PiiShield::new();
    let mut session = ShieldSession::new();
    let text = "Nguyễn Văn An và Trần Thị Bình cùng tham gia đánh giá.";

    let masked = shield.mask(&mut session, text).unwrap();

    assert!(!masked.contains("Nguyễn Văn An"));
    assert!(!masked.contains("Trần Thị Bình"));
    assert!(masked.contains("[TEN_1]"));
    assert!(masked.contains("[TEN_2]"));
}

#[test]
fn ai_pii_shield__ket_qua_chua_cho_giu() {
    let shield = PiiShield::new();
    let mut session = ShieldSession::new();
    let input = "Liên hệ Phạm Quốc Bảo qua số 0912345678.";
    let masked = shield.mask(&mut session, input).unwrap();
    assert_eq!(masked, "Liên hệ [TEN_1] qua số [SDT_1].");

    let llm_output = "Đã ghi nhận: sẽ gọi [TEN_1] theo số [SDT_1] vào sáng mai.";
    let restored = shield.restore(&session, llm_output).unwrap();
    assert_eq!(
        restored,
        "Đã ghi nhận: sẽ gọi Phạm Quốc Bảo theo số 0912345678 vào sáng mai."
    );

    // Người không có quyền xem nguồn không được khôi phục giá trị gốc.
    let unauthorized = session.restore_if_authorized(llm_output, false).unwrap();
    assert_eq!(unauthorized, llm_output);
}

#[test]
fn ai_pii_shield__cho_giu_la_trong_ket_qua() {
    let shield = PiiShield::new();
    let mut session = ShieldSession::new();
    let _masked = shield
        .mask(&mut session, "Số căn cước là 001301012345.")
        .unwrap();

    let llm_output = "Xác nhận [CCCD_1], ngoài ra mô hình tự bịa [CCCD_99] và [TEN_42].";
    let restored = shield.restore(&session, llm_output).unwrap();

    assert_eq!(
        restored,
        "Xác nhận 001301012345, ngoài ra mô hình tự bịa [CCCD_99] và [TEN_42]."
    );
}

#[test]
fn ai_pii_shield__phien_ket_thuc() {
    let shield = PiiShield::new();
    let mut session = ShieldSession::new();
    let masked = shield
        .mask(&mut session, "Hồ sơ của Lê Minh Tuấn, CCCD 001301012345.")
        .unwrap();
    assert!(session.entry_count() == 2);

    session.end();

    assert!(!session.is_active());
    assert_eq!(session.entry_count(), 0);
    assert!(shield.restore(&session, &masked).is_err());
    assert!(shield.mask(&mut session, "văn bản mới").is_err());
}

#[test]
fn ai_pii_shield__van_ban_co_dau_va_ky_tu_nhieu_byte() {
    let shield = PiiShield::new();
    let mut session = ShieldSession::new();
    let original = "Kính gửi anh Nguyễn Văn An — đề nghị đối chiếu mã số thuế: 0312345678 và biển số 59P1-234.56 trước 17 giờ hôm nay!";

    let masked = shield.mask(&mut session, original).unwrap();
    assert_ne!(masked, original);
    assert!(!masked.contains("Nguyễn Văn An"));
    assert!(!masked.contains("0312345678"));
    assert!(!masked.contains("59P1-234.56"));

    let restored = shield.restore(&session, &masked).unwrap();
    assert_eq!(restored, original);
}

#[test]
fn ai_pii_shield__chay_bo_kiem_thu() {
    let shield = PiiShield::new();
    let samples = synthetic_dataset();
    let report = evaluate(&shield, &samples, 5).unwrap();

    assert_eq!(report.total_samples, samples.len());
    assert_eq!(report.overall_leak_rate(), 0.0);
    assert_eq!(
        report.roundtrip_exact, report.roundtrip_eligible,
        "mọi mẫu đủ điều kiện phải khôi phục nguyên văn chính xác 100%"
    );
    for kind in PiiKind::ALL {
        let metrics = report.per_kind.get(&kind).expect("đủ mọi loại định danh");
        assert!(metrics.total > 0, "loại {kind} phải có mẫu kiểm thử");
        assert_eq!(metrics.leaked, 0, "loại {kind} không được lọt");
    }

    let rendered = report.to_string();
    assert!(rendered.contains("Tỉ lệ lọt"));
    assert!(rendered.contains("Độ trễ trung bình"));
    assert!(rendered.contains("Khôi phục nguyên văn chính xác"));
}

struct BrokenUncertainLayer;

impl UncertainRecognizer for BrokenUncertainLayer {
    fn detect(&self, _original: &str, _existing: &[Match]) -> Result<Vec<Match>, ShieldError> {
        Err(ShieldError::new(
            "nhận dạng không chắc chắn",
            "không thể nạp mô hình tại chỗ",
        ))
    }
}

#[test]
fn ai_pii_shield__thanh_phan_nhan_dang_khong_chay_duoc() {
    let shield = PiiShield::with_uncertain(Box::new(BrokenUncertainLayer));
    let mut session = ShieldSession::new();
    let bytes_sent = Arc::new(AtomicUsize::new(0));
    let raw_prompt = "Gửi cho Nguyễn Văn An số CCCD 001301012345.";

    // Mô phỏng đường gửi ra mô hình ngôn ngữ ngoài: chỉ gửi khi lớp che thành công.
    let send_result: Result<(), ShieldError> = (|| {
        let masked = shield.mask(&mut session, raw_prompt)?;
        bytes_sent.fetch_add(masked.len(), Ordering::SeqCst);
        Ok(())
    })();

    let err = send_result.expect_err("lớp che hỏng phải dừng toàn bộ yêu cầu");
    assert_eq!(
        bytes_sent.load(Ordering::SeqCst),
        0,
        "không được phép có byte nào rời hệ thống khi lớp che lỗi"
    );
    let msg = err.to_string();
    assert!(msg.contains("không có văn bản nào được gửi đi"));
}
