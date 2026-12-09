//! Bộ tách từ tiếng Việt: tách văn bản thành các âm tiết theo ranh giới chữ/số Unicode, giữ
//! nguyên các chữ có dấu (không dùng để bỏ dấu — việc đó thuộc `vn-text`).
//!
//! Ngoài danh sách âm tiết, bộ tách còn trả về **đoạn**: dãy âm tiết không bị dấu câu chen
//! vào. Chỉ các âm tiết trong cùng một đoạn mới được coi là liền nhau, nên "học, máy" hay
//! "hồ đẹp. Hà Nội" không sinh ra cụm giả.

/// Tách một chuỗi đã chuẩn hóa (chữ thường) thành từng đoạn âm tiết liền nhau.
///
/// Dấu câu — mọi ký tự không phải chữ/số và không phải khoảng trắng — kết thúc một đoạn;
/// khoảng trắng chỉ ngăn hai âm tiết trong cùng đoạn. `char::is_alphanumeric` nhận diện đúng
/// cả chữ cái tiếng Việt có dấu, nên "Hà Nội" tách thành `["hà", "nội"]` chứ không đứt ở dấu
/// thanh điệu.
fn split_segments(text: &str) -> Vec<Vec<String>> {
    text.split(|c: char| !c.is_alphanumeric() && !c.is_whitespace())
        .map(|segment| {
            segment
                .split_whitespace()
                .map(str::to_string)
                .collect::<Vec<String>>()
        })
        .filter(|words| !words.is_empty())
        .collect()
}

fn flatten(segments: Vec<Vec<String>>) -> Vec<String> {
    segments.into_iter().flatten().collect()
}

/// Đoạn âm tiết ở trường giữ dấu: dựng NFC rồi chữ thường, không bỏ dấu.
pub fn accented_segments(text: &str) -> Vec<Vec<String>> {
    split_segments(&vn_text::to_nfc(text).to_lowercase())
}

/// Đoạn âm tiết ở trường bỏ dấu: dùng lại bộ bỏ dấu của `vn-text` (bỏ dấu, `đ` thành `d`,
/// chữ thường), không viết lại bộ bỏ dấu thứ hai ở đây.
///
/// Dùng [`vn_text::fold_diacritics`] chứ không phải `fold_text`: bước thay số đọc bằng chữ
/// thành chữ số của `fold_text` cần cho PII Shield nhưng sai với chỉ mục tìm kiếm, vì nó
/// biến "Việt Nam" thành "viet 5".
pub fn folded_segments(text: &str) -> Vec<Vec<String>> {
    split_segments(&vn_text::fold_diacritics(text))
}

/// Âm tiết ở trường giữ dấu, bỏ ranh giới đoạn.
pub fn accented_terms(text: &str) -> Vec<String> {
    flatten(accented_segments(text))
}

/// Âm tiết ở trường bỏ dấu, bỏ ranh giới đoạn.
pub fn folded_terms(text: &str) -> Vec<String> {
    flatten(folded_segments(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_accented_text_on_word_boundaries() {
        assert_eq!(
            accented_terms("Hà Nội, Việt Nam!"),
            vec!["hà", "nội", "việt", "nam"]
        );
    }

    #[test]
    fn folds_before_splitting() {
        assert_eq!(folded_terms("Đà Nẵng"), vec!["da", "nang"]);
    }

    #[test]
    fn punctuation_ends_a_segment_but_a_space_does_not() {
        assert_eq!(
            folded_segments("học máy, học sâu"),
            vec![vec!["hoc", "may"], vec!["hoc", "sau"]]
        );
    }
}
