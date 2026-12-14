use crate::normalize::Normalized;
use std::ops::Range;

/// Một dãy số, có thể được ghép lại từ nhiều đoạn rời rạc trong văn bản gốc (ví dụ khi
/// số bị tách bởi dấu phân cách định dạng hoặc bị tách qua nhiều câu).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DigitRun {
    pub digits: String,
    /// Các khoảng byte trong văn bản gốc hợp thành dãy số này, theo đúng thứ tự.
    pub parts: Vec<Range<usize>>,
}

impl DigitRun {
    pub fn digit_count(&self) -> usize {
        self.digits.len()
    }
}

fn raw_digit_runs(normalized: &Normalized) -> Vec<(Range<usize>, String)> {
    let text = normalized.text();
    let mut runs = Vec::new();
    let mut start: Option<usize> = None;
    let mut last_end = 0usize;
    for (idx, c) in text.char_indices() {
        if c.is_ascii_digit() {
            if start.is_none() {
                start = Some(idx);
            }
            last_end = idx + c.len_utf8();
        } else if let Some(s) = start.take() {
            runs.push((s..last_end, text[s..last_end].to_string()));
        }
    }
    if let Some(s) = start {
        runs.push((s..last_end, text[s..last_end].to_string()));
    }
    runs
}

fn has_sentence_boundary(gap: &str) -> bool {
    let mut chars = gap.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\n' {
            return true;
        }
        if matches!(c, '.' | '?' | '!') && chars.peek().is_some_and(|next| next.is_whitespace()) {
            return true;
        }
    }
    false
}

fn merge_runs(
    normalized: &Normalized,
    max_gap: usize,
    require_sentence_boundary: bool,
) -> Vec<DigitRun> {
    let raw = raw_digit_runs(normalized);
    let text = normalized.text();
    let mut merged: Vec<(Range<usize>, DigitRun)> = Vec::new();

    for (text_range, digits) in raw {
        let original_range = normalized.original_range_for_text_byte_range(text_range.clone());
        let mut appended = false;
        if let Some((last_text_range, last_run)) = merged.last_mut() {
            let gap_len = text_range.start.saturating_sub(last_text_range.end);
            let gap_str = &text[last_text_range.end..text_range.start];
            let boundary_ok = !require_sentence_boundary || has_sentence_boundary(gap_str);
            if gap_len <= max_gap && boundary_ok {
                last_run.digits.push_str(&digits);
                last_run.parts.push(original_range.clone());
                *last_text_range = text_range.clone();
                appended = true;
            }
        }
        if !appended {
            merged.push((
                text_range,
                DigitRun {
                    digits,
                    parts: vec![original_range],
                },
            ));
        }
    }

    merged.into_iter().map(|(_, run)| run).collect()
}

/// Các dãy số trong văn bản, ghép qua những dấu phân cách định dạng ngắn (khoảng trắng,
/// chấm, gạch ngang) cách nhau không quá `max_format_gap` ký tự đối chiếu. Dùng để nhận
/// một số được viết có định dạng như "0912.345.678" là một dãy số duy nhất.
pub fn digit_runs(normalized: &Normalized, max_format_gap: usize) -> Vec<DigitRun> {
    merge_runs(normalized, max_format_gap, false)
}

/// Các dãy số đã ghép qua ranh giới câu: chỉ ghép hai đoạn số cách nhau không quá
/// `max_gap` ký tự đối chiếu, và đoạn cách giữa chúng phải chứa dấu kết câu thật sự
/// (`.` / `?` / `!` theo sau bởi khoảng trắng, hoặc xuống dòng). Dùng để bắt một định
/// danh dạng số bị tách làm hai phần nằm ở hai câu liền nhau mà không ghép nhầm qua dấu
/// chấm trong địa chỉ email hay tên miền.
pub fn digit_runs_across_sentences(normalized: &Normalized, max_gap: usize) -> Vec<DigitRun> {
    merge_runs(normalized, max_gap, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::normalize::normalize;

    #[test]
    fn merges_digits_separated_by_formatting_dots() {
        let normalized = normalize("Gọi 0912.345.678 giúp tôi.");
        let runs = digit_runs(&normalized, 1);
        let full = runs.iter().find(|r| r.digits == "0912345678");
        assert!(
            full.is_some(),
            "phải ghép được số có định dạng bằng dấu chấm"
        );
    }

    #[test]
    fn merges_digits_split_across_two_sentences() {
        let normalized = normalize("Căn cước của tôi là 001301. Phần còn lại là 012345.");
        let runs = digit_runs_across_sentences(&normalized, 40);
        let joined = runs.iter().find(|r| r.digits == "001301012345");
        assert!(
            joined.is_some(),
            "phải ghép được dãy số bị tách qua hai câu"
        );
        assert_eq!(joined.unwrap().parts.len(), 2);
    }

    #[test]
    fn does_not_join_unrelated_numbers_without_sentence_boundary() {
        let normalized = normalize("Giá 500 nghìn, số phòng 102");
        let runs = digit_runs_across_sentences(&normalized, 40);
        assert!(runs.iter().all(|r| r.digits != "500102"));
    }

    #[test]
    fn does_not_treat_dot_inside_email_as_sentence_boundary() {
        let normalized = normalize("Số 0908112233, email bao.pham@vidu.vn, số 51");
        let runs = digit_runs_across_sentences(&normalized, 60);
        assert!(runs.iter().all(|r| r.digits != "090811223351"));
    }
}
