//! Bộ tách từ tiếng Việt: tách văn bản thành các từ theo ranh giới chữ/số Unicode, giữ
//! nguyên các chữ có dấu (không dùng để bỏ dấu — việc đó thuộc `vn-text`).

/// Tách một chuỗi đã chuẩn hóa (chữ thường) thành các từ, bỏ khoảng trắng và dấu câu.
/// `char::is_alphanumeric` nhận diện đúng cả chữ cái tiếng Việt có dấu, nên "Hà Nội" tách
/// thành `["hà", "nội"]` chứ không đứt ở dấu thanh điệu.
fn split_words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_string)
        .collect()
}

/// Từ ở trường giữ dấu: dựng NFC rồi chữ thường, không bỏ dấu.
pub fn accented_terms(text: &str) -> Vec<String> {
    split_words(&vn_text::to_nfc(text).to_lowercase())
}

/// Từ ở trường bỏ dấu: dùng lại bộ chuẩn hóa của `vn-text` (bỏ dấu, `đ` thành `d`, chữ
/// thường), không viết lại bộ bỏ dấu thứ hai ở đây.
pub fn folded_terms(text: &str) -> Vec<String> {
    split_words(&vn_text::fold_text(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_accented_text_on_word_boundaries() {
        assert_eq!(accented_terms("Hà Nội, Việt Nam!"), vec!["hà", "nội", "việt", "nam"]);
    }

    #[test]
    fn folds_before_splitting() {
        assert_eq!(folded_terms("Đà Nẵng"), vec!["da", "nang"]);
    }
}
