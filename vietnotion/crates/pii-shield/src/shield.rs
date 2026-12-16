use crate::error::ShieldError;
use crate::matched::{Match, overlaps_any};
use crate::patterns::{find_plate, find_structured};
use crate::recognizers::{find_email, find_names};
use crate::session::ShieldSession;
use crate::uncertain::{LocalSpanModel, UncertainRecognizer};
use std::ops::Range;

/// Lớp che định danh cá nhân nhiều tầng theo đúng thứ tự thiết kế:
/// 1. Chuẩn hoá văn bản giữ ánh xạ vị trí (`vn-text`).
/// 2. Khớp mẫu cho các định danh có cấu trúc (căn cước, mã số thuế, bảo hiểm xã hội,
///    số điện thoại, biển số xe).
/// 3. Bộ nhận dạng có sẵn cho thư điện tử và tên người.
/// 4. Lớp nhận dạng không chắc chắn (`UncertainRecognizer`).
///
/// Khi bất kỳ lớp nào trả về lỗi, toàn bộ yêu cầu dừng ngay và trả về `Err(ShieldError)`.
pub struct PiiShield {
    uncertain: Box<dyn UncertainRecognizer>,
}

impl Default for PiiShield {
    fn default() -> Self {
        Self::new()
    }
}

impl PiiShield {
    /// Khởi tạo lớp che với mô hình nhỏ chạy tại chỗ cho các đoạn không chắc chắn.
    pub fn new() -> Self {
        Self {
            uncertain: Box::new(LocalSpanModel),
        }
    }

    /// Khởi tạo lớp che với một bộ nhận dạng không chắc chắn tuỳ chỉnh (ví dụ mô hình nhỏ
    /// chạy tại chỗ hoặc bộ giả lập lỗi trong kiểm thử).
    pub fn with_uncertain(uncertain: Box<dyn UncertainRecognizer>) -> Self {
        Self { uncertain }
    }

    /// Che toàn bộ định danh trong `text` và trả về văn bản đã che cùng bảng ánh xạ cập
    /// nhật trong `session`.
    pub fn mask(&self, session: &mut ShieldSession, text: &str) -> Result<String, ShieldError> {
        if !session.is_active() {
            return Err(ShieldError::new("phiên làm việc", "phiên đã kết thúc"));
        }

        let matches = self.detect_all(text)?;
        session.reserve_literals(text);
        apply_matches(session, text, &matches)
    }

    /// Chạy đầy đủ các lớp nhận dạng theo đúng thứ tự, trả về danh sách các lần khớp không
    /// chồng lấp, đã sắp xếp theo thứ tự xuất hiện.
    pub fn detect_all(&self, text: &str) -> Result<Vec<Match>, ShieldError> {
        let normalized = vn_text::normalize(text);

        // Lớp 2: khớp mẫu có cấu trúc (số & biển số xe).
        let mut candidates = find_structured(&normalized);
        candidates.extend(find_plate(text));

        // Lớp 3: thư điện tử và tên người.
        candidates.extend(find_email(text));
        candidates.extend(find_names(text));

        let mut merged = deduplicate_overlapping(candidates);

        // Lớp 4: mô hình nhỏ / nhận dạng không chắc chắn. Nếu lỗi -> dừng hẳn yêu cầu.
        let extra = self.uncertain.detect(text, &merged)?;
        if !extra.is_empty() {
            merged.extend(extra);
            merged = deduplicate_overlapping(merged);
        }

        Ok(merged)
    }

    /// Khôi phục các chỗ giữ trong `text` về giá trị gốc theo bảng ánh xạ của `session`.
    pub fn restore(&self, session: &ShieldSession, text: &str) -> Result<String, ShieldError> {
        session.restore(text)
    }
}

fn deduplicate_overlapping(candidates: Vec<Match>) -> Vec<Match> {
    let mut claimed: Vec<Range<usize>> = Vec::new();
    let mut accepted = Vec::new();

    for m in candidates {
        if m.ranges.is_empty() || m.ranges.iter().any(|r| overlaps_any(&claimed, r)) {
            continue;
        }
        claimed.extend(m.ranges.iter().cloned());
        accepted.push(m);
    }

    accepted
}

fn apply_matches(
    session: &mut ShieldSession,
    original: &str,
    matches: &[Match],
) -> Result<String, ShieldError> {
    if matches.is_empty() {
        return Ok(original.to_string());
    }

    // Trải phẳng các đoạn cần thay thế (một Match có thể có nhiều đoạn nếu bị tách qua câu)
    // nhưng tất cả các đoạn của cùng một Match dùng chung một chỗ giữ.
    let mut replacements: Vec<(Range<usize>, String)> = Vec::new();
    for m in matches {
        let placeholder = session.placeholder_for(m.kind, &m.value)?;
        for range in &m.ranges {
            replacements.push((range.clone(), placeholder.clone()));
        }
    }

    replacements.sort_by_key(|(r, _)| r.start);

    let mut out = String::with_capacity(original.len());
    let mut cursor = 0;
    for (range, placeholder) in replacements {
        if range.start < cursor || range.end > original.len() {
            return Err(ShieldError::new(
                "ánh xạ vị trí",
                "khoảng byte không hợp lệ hoặc chồng lấp khi thay chỗ giữ",
            ));
        }
        out.push_str(&original[cursor..range.start]);
        out.push_str(&placeholder);
        cursor = range.end;
    }
    out.push_str(&original[cursor..]);
    Ok(out)
}
