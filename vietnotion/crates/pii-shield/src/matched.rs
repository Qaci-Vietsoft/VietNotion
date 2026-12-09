use crate::kind::PiiKind;
use std::ops::Range;

/// Một lần khớp định danh trong văn bản gốc.
///
/// `ranges` thường chỉ có một đoạn. Khi định danh bị viết tách (ví dụ một số căn cước
/// nằm ở hai câu liền nhau), nó có nhiều đoạn rời rạc; tất cả đều được che bằng cùng một
/// chỗ giữ. `value` là giá trị gốc đã ghép lại theo đúng thứ tự các đoạn, dùng làm khoá
/// nhất quán trong phiên và làm giá trị khôi phục.
#[derive(Debug, Clone)]
pub struct Match {
    pub kind: PiiKind,
    pub ranges: Vec<Range<usize>>,
    pub value: String,
}

impl Match {
    pub fn single(kind: PiiKind, range: Range<usize>, value: impl Into<String>) -> Self {
        Self {
            kind,
            ranges: vec![range],
            value: value.into(),
        }
    }
}

pub(crate) fn ranges_overlap(a: &Range<usize>, b: &Range<usize>) -> bool {
    a.start < b.end && b.start < a.end
}

pub(crate) fn overlaps_any(claimed: &[Range<usize>], range: &Range<usize>) -> bool {
    claimed.iter().any(|c| ranges_overlap(c, range))
}
