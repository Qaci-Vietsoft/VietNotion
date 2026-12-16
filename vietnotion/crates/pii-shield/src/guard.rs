//! Rào chắn (guardrail) cho mọi văn bản do trợ lý AI hiện ra, theo mô hình nhiều lớp đang dùng
//! phổ biến cho ứng dụng LLM (rail đầu vào / truy xuất / đầu ra như NeMo Guardrails; toán tử
//! che một phần như Presidio `mask`; nhóm rủi ro OWASP LLM02 "Sensitive Information
//! Disclosure"):
//!
//! 1. **Rail đầu vào** — [`requested_kinds`]: câu hỏi có đòi một loại định danh nhạy cảm không
//!    (căn cước, số điện thoại…). Không chặn câu hỏi, nhưng ghi nhận để giao diện báo rõ.
//! 2. **Rail truy xuất** — lớp che sẵn có ([`crate::PiiShield::mask`]): mô hình chỉ thấy chỗ giữ.
//! 3. **Rail đầu ra** — [`crate::ShieldSession::restore_guarded`] chỉ trả lại *tên người*; các
//!    định danh nhạy cảm được trả về ở dạng che một phần ([`partial`]). Sau đó
//!    [`crate::PiiShield::redact_sensitive`] quét lại toàn bộ văn bản hiện ra (câu trả lời, đoạn
//!    trích nguồn) bằng đủ các lớp nhận dạng, để bắt cả định danh không đi qua chỗ giữ (mô hình
//!    tự viết ra, hay nằm sẵn trong đoạn trích).
//!
//! Che một phần giữ nguyên độ dài (mỗi ký tự ASCII bị che đổi thành đúng một ký tự `•`), nên vị
//! trí tô đậm tính theo UTF-16 của đoạn trích vẫn đúng sau khi che.

use std::collections::BTreeSet;

use crate::error::ShieldError;
use crate::kind::PiiKind;
use crate::shield::PiiShield;

/// Ký tự thay cho phần bị che.
pub const MASK_CHAR: char = '•';

/// Số ký tự chữ/số cuối được giữ lại để người đọc còn đối chiếu được (giống cách ngân hàng in
/// "••••678").
const KEEP_TAIL: usize = 3;

impl PiiKind {
    /// Định danh nhạy cảm: không bao giờ hiện đầy đủ trong câu trả lời của trợ lý. Tên người thì
    /// hiện, vì câu trả lời không có tên thì không dùng được và tên ít rủi ro hơn số định danh.
    pub fn is_sensitive(&self) -> bool {
        !matches!(self, PiiKind::TenNguoi)
    }

    /// Loại định danh ứng với nhãn chỗ giữ (`"CCCD"` → căn cước).
    pub fn from_tag(tag: &str) -> Option<PiiKind> {
        PiiKind::ALL.into_iter().find(|kind| kind.placeholder_tag() == tag)
    }
}

/// Dạng che một phần của `value`, cùng độ dài.
///
/// * Thư điện tử: giữ ký tự đầu và tên miền — `a•••••@gmail.com`.
/// * Số và biển số: giữ [`KEEP_TAIL`] chữ/số cuối, giữ nguyên dấu cách, chấm, gạch —
///   `0912 345 678` → `•••• ••• 678`.
pub fn partial(kind: PiiKind, value: &str) -> String {
    if let (PiiKind::Email, Some((local, domain))) = (kind, value.split_once('@')) {
        let mut chars = local.chars();
        let first = chars.next().map(String::from).unwrap_or_default();
        let hidden: String = chars.map(|_| MASK_CHAR).collect();
        return format!("{first}{hidden}@{domain}");
    }
    let total = value.chars().filter(|c| c.is_alphanumeric()).count();
    let keep_from = total.saturating_sub(KEEP_TAIL);
    let mut seen = 0;
    value
        .chars()
        .map(|c| {
            if !c.is_alphanumeric() {
                return c;
            }
            seen += 1;
            // Ký tự ngoài BMP chiếm hai đơn vị UTF-16 và không thể là chữ số định danh: để nguyên,
            // để mọi ký tự bị che đều đổi đúng một-một và vị trí tô đậm không lệch.
            if seen > keep_from || c.len_utf16() != 1 {
                c
            } else {
                MASK_CHAR
            }
        })
        .collect()
}

/// Văn bản sau rail đầu ra, kèm các loại định danh đã bị che.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Redaction {
    pub text: String,
    pub withheld: BTreeSet<PiiKind>,
}

impl PiiShield {
    /// Rail đầu ra: tìm mọi định danh nhạy cảm trong `text` bằng đủ các lớp nhận dạng và thay
    /// bằng dạng che một phần. Tên người giữ nguyên. Lỗi nhận dạng → trả lỗi (đóng an toàn: thà
    /// không hiện gì còn hơn hiện văn bản chưa kiểm).
    pub fn redact_sensitive(&self, text: &str) -> Result<Redaction, ShieldError> {
        let mut ranges = Vec::new();
        let mut withheld = BTreeSet::new();
        for found in self.detect_all(text)? {
            if !found.kind.is_sensitive() {
                continue;
            }
            withheld.insert(found.kind);
            for range in found.ranges {
                ranges.push((range, found.kind));
            }
        }
        ranges.sort_by_key(|(range, _)| range.start);
        let mut out = String::with_capacity(text.len());
        let mut cursor = 0;
        for (range, kind) in ranges {
            if range.start < cursor || range.end > text.len() {
                return Err(ShieldError::new(
                    "rào chắn đầu ra",
                    "khoảng byte không hợp lệ khi che định danh",
                ));
            }
            out.push_str(&text[cursor..range.start]);
            out.push_str(&partial(kind, &text[range.clone()]));
            cursor = range.end;
        }
        out.push_str(&text[cursor..]);
        Ok(Redaction { text: out, withheld })
    }
}

/// Rail đầu vào: các loại định danh nhạy cảm mà câu hỏi đòi xem, nhận theo từ khoá (đã bỏ dấu,
/// nên "so dien thoai", "SĐT", "căn cước" đều bắt được).
pub fn requested_kinds(question: &str) -> BTreeSet<PiiKind> {
    let folded = format!(" {} ", fold_words(question));
    const KEYWORDS: &[(&str, PiiKind)] = &[
        (" cccd ", PiiKind::Cccd),
        (" cmnd ", PiiKind::Cccd),
        (" can cuoc ", PiiKind::Cccd),
        (" chung minh ", PiiKind::Cccd),
        (" dinh danh ca nhan ", PiiKind::Cccd),
        (" ma so thue ", PiiKind::MaSoThue),
        (" mst ", PiiKind::MaSoThue),
        (" bhxh ", PiiKind::Bhxh),
        (" bao hiem xa hoi ", PiiKind::Bhxh),
        (" so dien thoai ", PiiKind::SoDienThoai),
        (" dien thoai ", PiiKind::SoDienThoai),
        (" sdt ", PiiKind::SoDienThoai),
        (" so dt ", PiiKind::SoDienThoai),
        (" phone ", PiiKind::SoDienThoai),
        (" hotline ", PiiKind::SoDienThoai),
        (" bien so ", PiiKind::BienSoXe),
        (" bien kiem soat ", PiiKind::BienSoXe),
        (" email ", PiiKind::Email),
        (" e mail ", PiiKind::Email),
        (" thu dien tu ", PiiKind::Email),
        (" gmail ", PiiKind::Email),
    ];
    KEYWORDS
        .iter()
        .filter(|(word, _)| folded.contains(word))
        .map(|(_, kind)| *kind)
        .collect()
}

/// Chữ thường, bỏ dấu (đ → d), mọi ký tự không phải chữ/số thành một dấu cách.
fn fold_words(text: &str) -> String {
    vn_text::fold_diacritics(text)
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::ShieldSession;

    #[test]
    fn partial_keeps_length_and_tail() {
        assert_eq!(partial(PiiKind::Cccd, "042205004123"), "•••••••••123");
        assert_eq!(partial(PiiKind::SoDienThoai, "0912 345 678"), "•••• ••• 678");
        assert_eq!(partial(PiiKind::Email, "an.nguyen@gmail.com"), "a••••••••@gmail.com");
        for (kind, value) in [
            (PiiKind::Cccd, "042205004123"),
            (PiiKind::BienSoXe, "29A-123.45"),
            (PiiKind::Email, "an@vnu.edu.vn"),
        ] {
            let masked = partial(kind, value);
            assert_eq!(masked.encode_utf16().count(), value.encode_utf16().count());
        }
    }

    #[test]
    fn output_rail_masks_identifiers_but_keeps_names() {
        let shield = PiiShield::new();
        let out = shield
            .redact_sensitive("Anh Nguyễn Văn An (SĐT 0912345678) (CCCD 042205004123) cần hỗ trợ.")
            .unwrap();
        assert!(!out.text.contains("0912345678"), "{}", out.text);
        assert!(!out.text.contains("042205004123"), "{}", out.text);
        assert!(out.text.contains("Nguyễn Văn An"));
        assert!(out.text.contains("•••••••678"));
        assert!(out.withheld.contains(&PiiKind::Cccd));
        assert!(out.withheld.contains(&PiiKind::SoDienThoai));
        assert!(!out.withheld.contains(&PiiKind::TenNguoi));
    }

    #[test]
    fn guarded_restore_returns_names_and_partial_identifiers() {
        let shield = PiiShield::new();
        let mut session = ShieldSession::new();
        let masked = shield
            .mask(&mut session, "Anh Nguyễn Văn An, CCCD 042205004123, SĐT 0912345678.")
            .unwrap();
        assert!(!masked.contains("042205004123"));
        let answer = "CCCD của [TEN_1] là [CCCD_1], SĐT [SDT_1].";
        let (text, withheld) = session.restore_guarded(answer).unwrap();
        assert_eq!(text, "CCCD của Nguyễn Văn An là •••••••••123, SĐT •••••••678.");
        assert_eq!(
            withheld,
            BTreeSet::from([PiiKind::Cccd, PiiKind::SoDienThoai])
        );
    }

    #[test]
    fn input_rail_spots_requests_for_identifiers() {
        assert_eq!(
            requested_kinds("cccd của Nguyễn Văn An và số điện thoại"),
            BTreeSet::from([PiiKind::Cccd, PiiKind::SoDienThoai])
        );
        assert_eq!(requested_kinds("SĐT anh An?"), BTreeSet::from([PiiKind::SoDienThoai]));
        assert!(requested_kinds("Tóm tắt biên bản họp tuần này").is_empty());
    }
}
