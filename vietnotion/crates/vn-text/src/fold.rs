use unicode_normalization::UnicodeNormalization;

/// Các dấu kết hợp (combining marks) tiếng Việt: 5 dấu thanh điệu và 3 dấu mũ/trăng/râu
/// (kể cả khi văn bản ở dạng NFD tách rời hoàn toàn).
const COMBINING_VIETNAMESE_MARKS: [char; 8] = [
    '\u{0300}', '\u{0301}', '\u{0303}', '\u{0309}', '\u{0323}', '\u{0302}', '\u{0306}', '\u{031B}',
];

fn is_combining_or_invisible_mark(c: char) -> bool {
    COMBINING_VIETNAMESE_MARKS.contains(&c)
        || matches!(
            c,
            '\u{200B}' | '\u{200C}' | '\u{200D}' | '\u{FEFF}' | '\u{00AD}'
        )
}

/// Gấp một ký tự gốc về dạng đối chiếu: bỏ dấu, `đ`/`Đ` thành `d`, chữ thường.
///
/// Trả về `None` khi `c` là dấu kết hợp độc lập (văn bản NFD) hoặc ký tự vô hình dùng
/// để che mắt (zero-width); byte gốc của nó được gộp vào ký tự đối chiếu đứng ngay trước
/// để không làm đứt dãy số hay từ khi đối chiếu.
pub(crate) fn fold_char(c: char) -> Option<char> {
    if is_combining_or_invisible_mark(c) {
        return None;
    }
    if c == 'đ' || c == 'Đ' {
        return Some('d');
    }
    let base = std::iter::once(c)
        .nfd()
        .find(|ch| !is_combining_or_invisible_mark(*ch))
        .unwrap_or(c);
    Some(base.to_lowercase().next().unwrap_or(base))
}

#[cfg(test)]
mod tests {
    use super::fold_char;

    #[test]
    fn fold_vowel_with_tone_and_quality_mark() {
        assert_eq!(fold_char('ấ'), Some('a'));
        assert_eq!(fold_char('Ấ'), Some('a'));
        assert_eq!(fold_char('ệ'), Some('e'));
        assert_eq!(fold_char('ữ'), Some('u'));
    }

    #[test]
    fn fold_dd_stroke() {
        assert_eq!(fold_char('đ'), Some('d'));
        assert_eq!(fold_char('Đ'), Some('d'));
    }

    #[test]
    fn fold_plain_ascii_is_lowercased() {
        assert_eq!(fold_char('A'), Some('a'));
        assert_eq!(fold_char('5'), Some('5'));
    }

    #[test]
    fn standalone_combining_mark_has_no_output() {
        assert_eq!(fold_char('\u{0301}'), None);
        assert_eq!(fold_char('\u{0302}'), None);
        assert_eq!(fold_char('\u{200B}'), None);
    }
}
