use crate::error::ShieldError;
use crate::kind::PiiKind;
use regex::Regex;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::OnceLock;

fn placeholder_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"\[(?:CCCD|MST|BHXH|SDT|BSX|EMAIL|TEN)_\d+\]").expect("mẫu chỗ giữ hợp lệ")
    })
}

/// Bảng ánh xạ chỗ giữ cho một phiên làm việc.
///
/// Bảng chỉ nằm trong bộ nhớ của phiên, không ghi ra đĩa, không in vào log, và tự động
/// bị xoá sạch khi phiên kết thúc (qua [`ShieldSession::end`] hoặc khi rơi khỏi phạm vi).
#[derive(Debug)]
pub struct ShieldSession {
    active: bool,
    forward: HashMap<(PiiKind, String), String>,
    reverse: HashMap<String, String>,
    counters: HashMap<PiiKind, usize>,
    /// Chuỗi có dạng chỗ giữ đã nằm sẵn trong văn bản gốc (ví dụ trang hướng dẫn viết
    /// "Đã che: [SDT_1]"). Không cấp trùng, để khi khôi phục không biến chữ có sẵn đó thành số thật.
    reserved: HashSet<String>,
}

impl Default for ShieldSession {
    fn default() -> Self {
        Self::new()
    }
}

impl ShieldSession {
    /// Tạo một phiên làm việc mới với bảng ánh xạ trống trong bộ nhớ.
    pub fn new() -> Self {
        Self {
            active: true,
            forward: HashMap::new(),
            reverse: HashMap::new(),
            counters: HashMap::new(),
            reserved: HashSet::new(),
        }
    }

    /// Phiên còn đang hoạt động hay đã kết thúc.
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Số lượng định danh khác nhau đã được ánh xạ trong phiên hiện tại.
    pub fn entry_count(&self) -> usize {
        self.reverse.len()
    }

    /// Lấy chỗ giữ nhất quán cho `(kind, value)` trong phiên. Nếu giá trị đã từng gặp
    /// trong phiên thì trả về đúng chỗ giữ cũ; nếu chưa thì cấp chỗ giữ mới.
    pub(crate) fn placeholder_for(
        &mut self,
        kind: PiiKind,
        value: &str,
    ) -> Result<String, ShieldError> {
        if !self.active {
            return Err(ShieldError::new("phiên làm việc", "phiên đã kết thúc"));
        }

        let key = (kind, canonical_key(kind, value));
        if let Some(existing) = self.forward.get(&key) {
            return Ok(existing.clone());
        }

        let placeholder = loop {
            let next_idx = self
                .counters
                .entry(kind)
                .and_modify(|c| *c += 1)
                .or_insert(1);
            let candidate = format!("[{}_{}]", kind.placeholder_tag(), *next_idx);
            if !self.reserved.contains(&candidate) {
                break candidate;
            }
        };

        self.forward.insert(key, placeholder.clone());
        self.reverse.insert(placeholder.clone(), value.to_string());
        Ok(placeholder)
    }

    /// Khôi phục các chỗ giữ đã biết trong `text` về lại giá trị gốc.
    ///
    /// Những chỗ giữ lạ (do mô hình tự bịa và không có trong bảng ánh xạ của phiên) được
    /// giữ nguyên, tuyệt đối không để lộ bất kỳ giá trị nào.
    pub fn restore(&self, text: &str) -> Result<String, ShieldError> {
        if !self.active {
            return Err(ShieldError::new(
                "phiên làm việc",
                "phiên đã kết thúc, bảng ánh xạ không còn khả dụng",
            ));
        }

        let re = placeholder_regex();
        let mut out = String::with_capacity(text.len());
        let mut last_end = 0;

        for m in re.find_iter(text) {
            out.push_str(&text[last_end..m.start()]);
            if let Some(original) = self.reverse.get(m.as_str()) {
                out.push_str(original);
            } else {
                out.push_str(m.as_str());
            }
            last_end = m.end();
        }
        out.push_str(&text[last_end..]);
        Ok(out)
    }

    /// Ghi nhận các chuỗi có dạng chỗ giữ nằm sẵn trong `text` để không cấp trùng.
    pub(crate) fn reserve_literals(&mut self, text: &str) {
        for found in placeholder_regex().find_iter(text) {
            if !self.reverse.contains_key(found.as_str()) {
                self.reserved.insert(found.as_str().to_string());
            }
        }
    }

    /// Khôi phục theo rào chắn đầu ra: tên người trả về đầy đủ, định danh nhạy cảm (căn cước,
    /// số điện thoại, mã số thuế, BHXH, biển số, thư điện tử) chỉ trả về dạng che một phần.
    /// Trả kèm các loại đã bị che để giao diện báo cho người đọc.
    pub fn restore_guarded(&self, text: &str) -> Result<(String, BTreeSet<PiiKind>), ShieldError> {
        if !self.active {
            return Err(ShieldError::new(
                "phiên làm việc",
                "phiên đã kết thúc, bảng ánh xạ không còn khả dụng",
            ));
        }
        let mut withheld = BTreeSet::new();
        let out = placeholder_regex().replace_all(text, |found: &regex::Captures| {
            let token = &found[0];
            let Some(original) = self.reverse.get(token) else {
                return token.to_string();
            };
            let tag = token[1..].split('_').next().unwrap_or_default();
            match PiiKind::from_tag(tag) {
                Some(kind) if kind.is_sensitive() => {
                    withheld.insert(kind);
                    crate::guard::partial(kind, original)
                }
                _ => original.clone(),
            }
        });
        Ok((out.into_owned(), withheld))
    }

    /// Khôi phục có kiểm tra quyền truy cập nguồn chứa định danh.
    ///
    /// Nếu `authorized == false`, giữ nguyên các chỗ giữ để không lộ định danh cho người
    /// không có quyền xem nguồn.
    pub fn restore_if_authorized(
        &self,
        text: &str,
        authorized: bool,
    ) -> Result<String, ShieldError> {
        if !self.active {
            return Err(ShieldError::new(
                "phiên làm việc",
                "phiên đã kết thúc, bảng ánh xạ không còn khả dụng",
            ));
        }
        if !authorized {
            return Ok(text.to_string());
        }
        self.restore(text)
    }

    /// Kết thúc phiên làm việc và xoá toàn bộ bảng ánh xạ khỏi bộ nhớ.
    pub fn end(&mut self) {
        self.wipe();
    }

    fn wipe(&mut self) {
        self.active = false;
        self.forward.clear();
        self.forward.shrink_to_fit();
        self.reverse.clear();
        self.reverse.shrink_to_fit();
        self.counters.clear();
        self.reserved.clear();
    }
}

impl Drop for ShieldSession {
    fn drop(&mut self) {
        self.wipe();
    }
}

fn canonical_key(kind: PiiKind, value: &str) -> String {
    match kind {
        PiiKind::TenNguoi | PiiKind::Email => vn_text::fold_text(value),
        _ => value.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_value_gets_same_placeholder_and_different_values_get_distinct() {
        let mut session = ShieldSession::new();
        let p1 = session
            .placeholder_for(PiiKind::TenNguoi, "Nguyễn Văn An")
            .unwrap();
        let p2 = session
            .placeholder_for(PiiKind::TenNguoi, "Nguyễn Văn An")
            .unwrap();
        let p3 = session
            .placeholder_for(PiiKind::TenNguoi, "Trần Thị Bình")
            .unwrap();
        assert_eq!(p1, p2);
        assert_ne!(p1, p3);
    }

    #[test]
    fn unknown_placeholder_is_not_restored() {
        let mut session = ShieldSession::new();
        let _ = session
            .placeholder_for(PiiKind::Cccd, "001301012345")
            .unwrap();
        let restored = session
            .restore("Số của bạn là [CCCD_1] còn [CCCD_99] là giả.")
            .unwrap();
        assert_eq!(restored, "Số của bạn là 001301012345 còn [CCCD_99] là giả.");
    }

    #[test]
    fn placeholder_already_in_text_is_never_reused() {
        let shield = crate::PiiShield::new();
        let mut session = ShieldSession::new();
        let masked = shield
            .mask(&mut session, "Gọi 0912345678. Ví dụ đã che: (SĐT [SDT_1]).")
            .unwrap();
        assert!(masked.contains("[SDT_2]"), "{masked}");
        assert!(masked.contains("(SĐT [SDT_1])"), "{masked}");
        let restored = session.restore("Ví dụ: [SDT_1]; số thật [SDT_2]").unwrap();
        assert_eq!(restored, "Ví dụ: [SDT_1]; số thật 0912345678");
    }

    #[test]
    fn ended_session_wipes_mappings_and_refuses_restore() {
        let mut session = ShieldSession::new();
        let p = session
            .placeholder_for(PiiKind::Cccd, "001301012345")
            .unwrap();
        assert_eq!(session.entry_count(), 1);
        session.end();
        assert!(!session.is_active());
        assert_eq!(session.entry_count(), 0);
        assert!(session.restore(&p).is_err());
    }
}
