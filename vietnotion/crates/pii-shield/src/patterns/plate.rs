use crate::kind::PiiKind;
use crate::matched::Match;
use regex::Regex;
use std::sync::OnceLock;

/// Biển số xe Việt Nam: hai số vùng, một hoặc hai chữ seri, có thể kèm một số seri phụ
/// (như với xe máy), rồi nhóm ba số và hai số cuối, ví dụ "30A-123.45" hay "59P1-234.56".
fn plate_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"\b\d{2}[A-Z]{1,2}\d?[-\s]?\d{3}[.\s]?\d{2}\b").expect("mẫu biển số hợp lệ")
    })
}

/// Khớp mẫu biển số xe trực tiếp trên văn bản gốc; biển số luôn có một chữ ở giữa nên
/// không cần qua bước chuẩn hóa tiếng Việt.
pub(crate) fn find_plate(original: &str) -> Vec<Match> {
    plate_regex()
        .find_iter(original)
        .map(|m| Match::single(PiiKind::BienSoXe, m.range(), m.as_str()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_car_plate() {
        let matches = find_plate("Xe mang biển số 30A-123.45 đỗ ở ngoài.");
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].value, "30A-123.45");
    }

    #[test]
    fn recognizes_motorbike_plate_with_series_digit() {
        let matches = find_plate("Biển số xe máy là 59P1-234.56 nhé.");
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].value, "59P1-234.56");
    }
}
