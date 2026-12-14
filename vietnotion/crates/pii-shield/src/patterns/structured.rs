use super::{context_before, has_label};
use crate::kind::PiiKind;
use crate::matched::{Match, overlaps_any};
use std::ops::Range;
use vn_text::{DigitRun, Normalized, digit_runs, digit_runs_across_sentences};

/// Khoảng ghép tối đa giữa hai đoạn số cách nhau bởi dấu phân cách ngắn trong cùng một
/// số (ví dụ "." hay "-" giữa các nhóm của một số điện thoại).
const MAX_FORMAT_GAP: usize = 1;

/// Khoảng ghép tối đa giữa hai đoạn số nằm ở hai câu liền nhau (dãy số bị tách).
const MAX_SENTENCE_GAP: usize = 60;

/// Độ dài ngữ cảnh (byte) xét trước một dãy số để tìm nhãn loại định danh.
const CONTEXT_WINDOW: usize = 30;

/// Khớp mẫu cho các định danh dạng số có cấu trúc: căn cước, mã số thuế, bảo hiểm xã
/// hội và số điện thoại. Cả bốn loại đều là dãy số, nên được xử lý cùng một lượt: ưu tiên
/// các dãy số trọn vẹn trong cùng một câu trước, rồi mới xét ghép qua hai câu cho các phần
/// chưa được nhận dạng.
pub(crate) fn find_structured(normalized: &Normalized) -> Vec<Match> {
    let original = normalized.original();
    let mut claimed: Vec<Range<usize>> = Vec::new();
    let mut out = Vec::new();

    for candidates in [
        digit_runs(normalized, MAX_FORMAT_GAP),
        digit_runs_across_sentences(normalized, MAX_SENTENCE_GAP),
    ] {
        accept_candidates(original, candidates, &mut claimed, &mut out);
    }

    out
}

fn accept_candidates(
    original: &str,
    mut candidates: Vec<DigitRun>,
    claimed: &mut Vec<Range<usize>>,
    out: &mut Vec<Match>,
) {
    // Ưu tiên ứng viên xuất hiện sớm hơn, và trong số các ứng viên cùng vị trí bắt đầu
    // thì ưu tiên ứng viên dài hơn (cách ghép đầy đủ nhất).
    candidates.sort_by(|a, b| {
        let a_start = a.parts.first().map_or(0, |r| r.start);
        let b_start = b.parts.first().map_or(0, |r| r.start);
        a_start
            .cmp(&b_start)
            .then(b.digit_count().cmp(&a.digit_count()))
    });

    for run in candidates {
        if run
            .parts
            .iter()
            .any(|p| overlaps_any(claimed, p) || !is_bounded_digits(original, p))
        {
            continue;
        }
        let Some(kind) = classify(original, &run) else {
            continue;
        };
        claimed.extend(run.parts.iter().cloned());

        // Nếu toàn bộ các đoạn nằm liền nhau trong cùng một câu (khoảng cách giữa các đoạn
        // chỉ là dấu phân cách ngắn hoặc khoảng trắng), gộp thành một khoảng liên tục để
        // khi khôi phục trả về nguyên văn 100% bản gốc.
        let is_contiguous_in_sentence = run
            .parts
            .windows(2)
            .all(|w| w[1].start.saturating_sub(w[0].end) <= MAX_FORMAT_GAP + 1);
        let (ranges, value) = if is_contiguous_in_sentence && !run.parts.is_empty() {
            let full = run.parts[0].start..run.parts[run.parts.len() - 1].end;
            let orig_val = original[full.clone()].to_string();
            (vec![full], orig_val)
        } else {
            (run.parts, run.digits)
        };

        out.push(Match {
            kind,
            ranges,
            value,
        });
    }
}

fn is_bounded_digits(original: &str, range: &Range<usize>) -> bool {
    let prev_alpha = original[..range.start]
        .chars()
        .next_back()
        .is_some_and(char::is_alphabetic);
    let next_alpha = original[range.end..]
        .chars()
        .next()
        .is_some_and(char::is_alphabetic);
    !prev_alpha && !next_alpha
}

fn classify(original: &str, run: &DigitRun) -> Option<PiiKind> {
    let first_start = run.parts.first()?.start;
    let context = context_before(original, first_start, CONTEXT_WINDOW);

    match run.digit_count() {
        12 => Some(PiiKind::Cccd),
        10 => {
            if has_label(context, &["mst", "ma so thue"]) {
                Some(PiiKind::MaSoThue)
            } else if has_label(context, &["bhxh", "bao hiem xa hoi"]) {
                Some(PiiKind::Bhxh)
            } else if is_phone_shaped(&run.digits)
                || has_label(context, &["dien thoai", "sdt", "hotline", "lien he", "goi"])
            {
                Some(PiiKind::SoDienThoai)
            } else {
                None
            }
        }
        _ => None,
    }
}

fn is_phone_shaped(digits: &str) -> bool {
    digits.len() == 10
        && digits.starts_with('0')
        && matches!(digits.as_bytes()[1], b'3' | b'5' | b'7' | b'8' | b'9')
}

#[cfg(test)]
mod tests {
    use super::*;
    use vn_text::normalize;

    #[test]
    fn recognizes_cccd_by_length() {
        let normalized = normalize("Số căn cước của tôi là 001301012345.");
        let matches = find_structured(&normalized);
        assert!(
            matches
                .iter()
                .any(|m| m.kind == PiiKind::Cccd && m.value == "001301012345")
        );
    }

    #[test]
    fn recognizes_phone_by_shape() {
        let normalized = normalize("Gọi cho tôi qua số 0912345678 nhé.");
        let matches = find_structured(&normalized);
        assert!(
            matches
                .iter()
                .any(|m| m.kind == PiiKind::SoDienThoai && m.value == "0912345678")
        );
    }

    #[test]
    fn recognizes_tax_code_by_label() {
        let normalized = normalize("Mã số thuế: 0312345678 của công ty.");
        let matches = find_structured(&normalized);
        assert!(
            matches
                .iter()
                .any(|m| m.kind == PiiKind::MaSoThue && m.value == "0312345678")
        );
    }

    #[test]
    fn recognizes_social_insurance_by_label() {
        let normalized = normalize("Số BHXH của chị ấy là 0112345678.");
        let matches = find_structured(&normalized);
        assert!(
            matches
                .iter()
                .any(|m| m.kind == PiiKind::Bhxh && m.value == "0112345678")
        );
    }

    #[test]
    fn recognizes_phone_written_as_spelled_out_digits() {
        let normalized = normalize("Số điện thoại là không chín một hai ba bốn năm sáu bảy tám.");
        let matches = find_structured(&normalized);
        assert!(matches.iter().any(|m| {
            m.kind == PiiKind::SoDienThoai && m.value == "không chín một hai ba bốn năm sáu bảy tám"
        }));
    }

    #[test]
    fn recognizes_cccd_split_across_two_sentences() {
        let normalized = normalize("Căn cước của tôi là 001301. Phần còn lại là 012345.");
        let matches = find_structured(&normalized);
        let hit = matches.iter().find(|m| m.kind == PiiKind::Cccd);
        assert!(hit.is_some(), "phải nhận ra dãy số bị tách qua hai câu");
        let hit = hit.unwrap();
        assert_eq!(hit.value, "001301012345");
        assert_eq!(
            hit.ranges.len(),
            2,
            "phải che cả hai phần của dãy số bị tách"
        );
    }

    #[test]
    fn does_not_merge_complete_phone_with_number_in_next_sentence() {
        let normalized = normalize("Gọi số 0908112233. Hẹn lúc 10 giờ.");
        let matches = find_structured(&normalized);
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].kind, PiiKind::SoDienThoai);
        assert_eq!(matches[0].value, "0908112233");
    }

    #[test]
    fn does_not_steal_digits_attached_to_plate_letter() {
        let normalized = normalize("SĐT 0908112233, email bao.pham@vidu.vn, xe 51G-456.78.");
        let matches = find_structured(&normalized);
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].kind, PiiKind::SoDienThoai);
        assert_eq!(matches[0].value, "0908112233");
    }
}
