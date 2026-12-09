mod plate;
mod structured;

pub(crate) use plate::find_plate;
pub(crate) use structured::find_structured;

/// Lùi về một biên ký tự hợp lệ không vượt quá `idx`.
fn floor_char_boundary(s: &str, idx: usize) -> usize {
    let mut i = idx.min(s.len());
    while i > 0 && !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

/// Đoạn văn bản gốc đứng ngay trước vị trí `pos`, tối đa `window_bytes` byte, dùng để
/// tìm nhãn ngữ cảnh (ví dụ "mã số thuế:") đứng trước một dãy số.
pub(crate) fn context_before(original: &str, pos: usize, window_bytes: usize) -> &str {
    let end = floor_char_boundary(original, pos);
    let start = floor_char_boundary(original, end.saturating_sub(window_bytes));
    &original[start..end]
}

/// Đoạn ngữ cảnh có chứa một trong các từ khoá đã cho không, so sánh không phân biệt
/// dấu và chữ hoa/thường.
pub(crate) fn has_label(context: &str, keywords: &[&str]) -> bool {
    let folded = vn_text::fold_text(context);
    keywords.iter().any(|k| folded.contains(k))
}
