//! Lớp nhận dạng cuối cùng cho những đoạn mà các lớp phía trước chưa chắc chắn.
//!
//! Ba lớp đầu (chuẩn hoá giữ vị trí, khớp mẫu có cấu trúc, từ điển tên người và thư điện
//! tử) đã xử lý phần lớn các dạng viết biến dạng: số đọc bằng chữ được `vn-text` đưa về
//! chữ số, dãy số bị tách qua hai câu được ghép lại, tên không dấu được tra từ điển sau
//! khi gấp dấu. Lớp này nhận phần còn lại: những đoạn *có khả năng* là định danh nhưng
//! không khớp hẳn một quy tắc nào — số điện thoại viết kèm mã quốc gia, hay một tên người
//! mà họ không nằm trong từ điển.

use crate::error::ShieldError;
use crate::kind::PiiKind;
use crate::matched::{Match, overlaps_any};
use crate::recognizers::{
    WordToken, is_given_name, is_middle_name, is_plain_space_between, is_surname, tokenize_words,
};
use std::ops::Range;

/// Giao diện cho lớp nhận dạng cuối cùng (mô hình nhỏ chạy tại chỗ xử lý những đoạn mà
/// các lớp khớp mẫu và từ điển phía trước chưa chắc chắn).
///
/// Bản mặc định là [`LocalSpanModel`]; [`NoopUncertainRecognizer`] dùng khi cần tắt hẳn
/// lớp này trong kiểm thử.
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

/// Ngưỡng điểm để chấp nhận một đoạn không chắc chắn là định danh.
const ACCEPT_THRESHOLD: f32 = 0.65;

/// Những từ thường đứng ngay trước tên một người trong văn bản hành chính tiếng Việt.
/// Dạng đã gấp dấu (bỏ dấu, viết thường).
const NAME_TRIGGERS: &[&str] = &[
    "anh", "chi", "ong", "ba", "em", "co", "chu", "bac", "thay", "chau", "ngai", "cau", "di",
    "cho", "gui", "kinh", "nhan", "ten",
];

/// Mô hình nhỏ chạy **tại chỗ** cho các đoạn không chắc chắn.
///
/// Mô hình chấm điểm theo đặc trưng (ngữ cảnh đứng trước, hình dạng dãy số, từ điển bộ
/// phận tên, chữ hoa đầu từ) rồi chấp nhận đoạn nào vượt [`ACCEPT_THRESHOLD`]. Toàn bộ
/// phép tính nằm trong tiến trình, không gọi mạng và không ghi gì ra ngoài: một lớp che
/// không được phép tự mình trở thành đường rò rỉ.
#[derive(Debug, Default, Clone, Copy)]
pub struct LocalSpanModel;

impl UncertainRecognizer for LocalSpanModel {
    fn detect(&self, original: &str, existing: &[Match]) -> Result<Vec<Match>, ShieldError> {
        let claimed: Vec<Range<usize>> = existing.iter().flat_map(|m| m.ranges.clone()).collect();
        let mut out = Vec::new();
        out.extend(international_phones(original, &claimed));
        out.extend(names_after_trigger(original, &claimed));
        Ok(out)
    }
}

/// Số điện thoại viết kèm mã quốc gia (`+84 912 345 678`, `0084912345678`): lớp khớp mẫu
/// phía trước chỉ phân loại dãy 10 chữ số nên những dạng này rơi lại cho mô hình.
fn international_phones(original: &str, claimed: &[Range<usize>]) -> Vec<Match> {
    let bytes = original.as_bytes();
    let mut out = Vec::new();
    let mut idx = 0;

    while idx < bytes.len() {
        if !is_digit_start(original, idx) {
            idx += 1;
            continue;
        }
        // Gom một dãy chữ số có thể chứa dấu phân cách định dạng ngắn ở giữa.
        let start = idx;
        let mut end = idx;
        let mut digits = String::new();
        let mut cursor = idx;
        while cursor < bytes.len() {
            match bytes[cursor] {
                b'0'..=b'9' => {
                    digits.push(bytes[cursor] as char);
                    cursor += 1;
                    end = cursor;
                }
                b' ' | b'.' | b'-' if !digits.is_empty() => cursor += 1,
                _ => break,
            }
        }
        idx = cursor.max(start + 1);

        let range = start..end;
        if overlaps_any(claimed, &range) {
            continue;
        }
        let Some(score) = score_international_phone(original, start, &digits) else {
            continue;
        };
        if score < ACCEPT_THRESHOLD {
            continue;
        }
        out.push(Match::single(
            PiiKind::SoDienThoai,
            range.clone(),
            &original[range],
        ));
    }

    out
}

fn is_digit_start(original: &str, idx: usize) -> bool {
    original.as_bytes()[idx].is_ascii_digit()
        && original[..idx]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_ascii_digit())
}

/// Chấm điểm một dãy số là số điện thoại quốc tế Việt Nam. Trả về `None` khi dãy số
/// không có hình dạng nào đáng nghi.
fn score_international_phone(original: &str, start: usize, digits: &str) -> Option<f32> {
    let national = digits
        .strip_prefix("0084")
        .or_else(|| digits.strip_prefix("84"))?;
    if national.len() != 9 {
        return None;
    }
    if !matches!(national.as_bytes()[0], b'3' | b'5' | b'7' | b'8' | b'9') {
        return None;
    }

    let mut score = 0.5;
    if original[..start].ends_with('+') {
        score += 0.3;
    }
    if digits.starts_with("0084") {
        score += 0.3;
    }
    let context = crate::patterns::context_before(original, start, 24);
    if crate::patterns::has_label(context, &["dien thoai", "sdt", "hotline", "lien he", "goi"]) {
        score += 0.25;
    }
    Some(score)
}

/// Tên người đứng ngay sau một từ hô gọi hoặc từ chỉ người nhận, trong đó họ không nằm
/// trong từ điển họ phổ biến, hoặc tên hai từ viết hoàn toàn không dấu và không hoa —
/// hai trường hợp mà lớp từ điển phía trước cố ý không nhận để tránh bắt nhầm.
fn names_after_trigger(original: &str, claimed: &[Range<usize>]) -> Vec<Match> {
    let tokens = tokenize_words(original);
    let mut out = Vec::new();
    let mut local_claim: Vec<Range<usize>> = Vec::new();
    let mut i = 0;

    while i + 1 < tokens.len() {
        if !NAME_TRIGGERS.contains(&tokens[i].folded.as_str()) {
            i += 1;
            continue;
        }

        let mut accepted = None;
        let max_len = (tokens.len() - i - 1).min(4);
        for len in (2..=max_len).rev() {
            let slice = &tokens[i + 1..i + 1 + len];
            let Some(score) = score_name_span(original, &tokens[i], slice) else {
                continue;
            };
            if score < ACCEPT_THRESHOLD {
                continue;
            }
            let range = slice[0].range.start..slice[len - 1].range.end;
            if overlaps_any(claimed, &range) || overlaps_any(&local_claim, &range) {
                continue;
            }
            accepted = Some((len, range));
            break;
        }

        match accepted {
            Some((len, range)) => {
                local_claim.push(range.clone());
                out.push(Match::single(
                    PiiKind::TenNguoi,
                    range.clone(),
                    &original[range],
                ));
                i += len + 1;
            }
            None => i += 1,
        }
    }

    out
}

/// Chấm điểm một dãy từ là tên người. Trả về `None` nếu dãy từ không thể là tên.
fn score_name_span(original: &str, trigger: &WordToken, slice: &[WordToken]) -> Option<f32> {
    let len = slice.len();
    if !is_plain_space_between(original, &trigger.range, &slice[0].range) {
        return None;
    }
    if !slice
        .windows(2)
        .all(|w| is_plain_space_between(original, &w[0].range, &w[1].range))
    {
        return None;
    }
    // Từ cuối phải là một tên gọi có trong từ điển, và từ đầu phải là họ hoặc viết hoa:
    // đủ để loại những cụm từ thông thường như "cho ngân hàng".
    if !is_given_name(slice[len - 1].folded.as_str()) {
        return None;
    }
    let first_is_surname = is_surname(slice[0].folded.as_str());
    if !first_is_surname && !slice[0].starts_upper {
        return None;
    }
    if !slice[1..len - 1]
        .iter()
        .all(|t| is_middle_name(t.folded.as_str()) || t.starts_upper)
    {
        return None;
    }

    let mut score = 0.5;
    let honorific = !matches!(trigger.folded.as_str(), "cho" | "gui" | "nhan" | "ten");
    if honorific {
        score += 0.25;
    }
    if first_is_surname {
        score += 0.15;
    }
    if slice.iter().any(|t| t.starts_upper) {
        score += 0.15;
    }
    if len >= 3 {
        score += 0.1;
    }
    Some(score)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn detect(text: &str) -> Vec<Match> {
        LocalSpanModel.detect(text, &[]).unwrap()
    }

    #[test]
    fn catches_phone_written_with_country_code() {
        let hits = detect("Liên hệ +84 912 345 678 để xác nhận.");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].kind, PiiKind::SoDienThoai);
        assert_eq!(hits[0].value, "84 912 345 678");
    }

    #[test]
    fn catches_unaccented_lowercase_name_after_honorific() {
        let hits = detect("vui long gui ho so cho anh le hung truoc cuoi ngay.");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].kind, PiiKind::TenNguoi);
        assert_eq!(hits[0].value, "le hung");
    }

    #[test]
    fn catches_name_whose_surname_is_not_in_the_dictionary() {
        let hits = detect("Kính gửi ông Sềnh Văn Quý, hồ sơ đã nhận.");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].value, "Sềnh Văn Quý");
    }

    #[test]
    fn leaves_ordinary_phrases_alone() {
        for text in [
            "chuyển hồ sơ cho ngân hàng trước thứ hai",
            "gửi cho ba con một bản sao",
            "đặt lịch cho hà nội và thành phố khác",
            "giá vé là 84 nghìn đồng",
        ] {
            assert!(detect(text).is_empty(), "không được bắt nhầm: {text}");
        }
    }

    #[test]
    fn does_not_touch_spans_already_claimed_by_earlier_layers() {
        let text = "Liên hệ +84 912 345 678 ngay.";
        let existing = vec![Match::single(
            PiiKind::SoDienThoai,
            11..25,
            "84 912 345 678",
        )];
        assert!(LocalSpanModel.detect(text, &existing).unwrap().is_empty());
    }
}
