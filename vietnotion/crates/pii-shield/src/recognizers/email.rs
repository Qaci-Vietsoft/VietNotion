use crate::kind::PiiKind;
use crate::matched::Match;
use regex::Regex;
use std::sync::OnceLock;

fn email_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"\b[A-Za-z0-9._%+\-]+@[A-Za-z0-9.\-]+\.[A-Za-z]{2,}\b")
            .expect("mẫu email hợp lệ")
    })
}

/// Tìm các địa chỉ thư điện tử trong văn bản gốc.
pub(crate) fn find_email(original: &str) -> Vec<Match> {
    email_regex()
        .find_iter(original)
        .map(|m| Match::single(PiiKind::Email, m.range(), m.as_str()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_standard_email() {
        let matches = find_email("Liên hệ qua an.nguyen@example.vn để biết thêm.");
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].value, "an.nguyen@example.vn");
    }

    #[test]
    fn recognizes_multiple_emails() {
        let matches = find_email("Gửi tới hoa_le99@vidu.com và support@congty.vn.");
        assert_eq!(matches.len(), 2);
        assert_eq!(matches[0].value, "hoa_le99@vidu.com");
        assert_eq!(matches[1].value, "support@congty.vn");
    }
}
