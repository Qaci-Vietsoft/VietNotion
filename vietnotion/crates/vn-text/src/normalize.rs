use crate::fold::fold_char;
use std::collections::HashMap;
use std::ops::Range;
use unicode_normalization::UnicodeNormalization;

/// Văn bản đã chuẩn hóa về dạng đối chiếu, cùng ánh xạ vị trí về văn bản gốc.
///
/// Dạng đối chiếu áp dụng theo thứ tự: dựng NFC, bỏ dấu, `đ` thành `d`, chữ thường, rồi
/// thay số đọc bằng chữ (đọc từng số, ví dụ "không một hai") thành chữ số. Mọi ký tự khác
/// (số, khoảng trắng, dấu câu) giữ nguyên để các lớp khớp mẫu phía sau còn thấy được ranh
/// giới câu và cách viết có định dạng.
///
/// Ánh xạ vị trí là một song ánh từng phần: mỗi ký tự trong `text()` ứng với một khoảng
/// byte liên tục, không chồng lấp trong `original()`, và các khoảng đó phủ kín toàn bộ
/// `original()` theo đúng thứ tự. Nhờ vậy một khoảng bất kỳ trong `text()` luôn quy được
/// về một khoảng liên tục trong văn bản gốc.
pub struct Normalized {
    original: String,
    text: String,
    origins: Vec<Range<usize>>,
    text_byte_offsets: Vec<usize>,
}

impl Normalized {
    /// Văn bản gốc, chưa đổi gì.
    pub fn original(&self) -> &str {
        &self.original
    }

    /// Văn bản ở dạng đối chiếu, dùng để khớp mẫu.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Số ký tự trong dạng đối chiếu.
    pub fn char_count(&self) -> usize {
        self.origins.len()
    }

    /// Quy một khoảng byte trong `text()` (phải nằm trên biên ký tự) về khoảng byte
    /// tương ứng trong `original()`.
    pub fn original_range_for_text_byte_range(&self, range: Range<usize>) -> Range<usize> {
        assert!(
            range.start < range.end,
            "khoảng rỗng không có ký tự nào để quy về văn bản gốc"
        );
        let start_char = self.char_index_at_byte(range.start);
        let end_char = self.char_index_at_byte(range.end);
        self.origins[start_char].start..self.origins[end_char - 1].end
    }

    fn char_index_at_byte(&self, byte_idx: usize) -> usize {
        self.text_byte_offsets
            .binary_search(&byte_idx)
            .unwrap_or_else(|insert_at| insert_at)
    }
}

/// Bảng số đọc bằng chữ, đọc từng số một (như khi đọc số điện thoại).
fn digit_word_table() -> HashMap<&'static str, char> {
    HashMap::from([
        ("khong", '0'),
        ("mot", '1'),
        ("hai", '2'),
        ("ba", '3'),
        ("bon", '4'),
        ("nam", '5'),
        ("sau", '6'),
        ("bay", '7'),
        ("tam", '8'),
        ("chin", '9'),
    ])
}

type Cell = (char, Range<usize>);

/// Chuẩn hóa `original` về dạng đối chiếu, giữ ánh xạ vị trí về văn bản gốc.
pub fn normalize(original: &str) -> Normalized {
    let mut cells: Vec<Cell> = Vec::with_capacity(original.len());
    for (byte_idx, c) in original.char_indices() {
        let orig_range = byte_idx..(byte_idx + c.len_utf8());
        match fold_char(c) {
            Some(folded) => cells.push((folded, orig_range)),
            None => {
                // Dấu kết hợp độc lập (văn bản chưa dựng NFC): gộp byte gốc của nó vào
                // ký tự đối chiếu đứng ngay trước, để không ký tự gốc nào bị bỏ sót.
                if let Some(last) = cells.last_mut() {
                    last.1.end = orig_range.end;
                } else {
                    cells.push((c, orig_range));
                }
            }
        }
    }

    let cells = substitute_digit_words(cells);

    let mut text = String::with_capacity(cells.len());
    let mut origins = Vec::with_capacity(cells.len());
    let mut text_byte_offsets = Vec::with_capacity(cells.len() + 1);
    text_byte_offsets.push(0);
    for (ch, range) in cells {
        text.push(ch);
        origins.push(range);
        text_byte_offsets.push(text.len());
    }

    Normalized {
        original: original.to_string(),
        text,
        origins,
        text_byte_offsets,
    }
}

/// Thay các từ đọc số (mỗi từ ứng với một chữ số) thành chữ số, giữ ánh xạ vị trí.
fn substitute_digit_words(cells: Vec<Cell>) -> Vec<Cell> {
    let table = digit_word_table();
    let mut out = Vec::with_capacity(cells.len());
    let mut i = 0;
    while i < cells.len() {
        if cells[i].0.is_alphabetic() {
            let mut j = i + 1;
            while j < cells.len() && cells[j].0.is_alphabetic() {
                j += 1;
            }
            let token: String = cells[i..j].iter().map(|(c, _)| *c).collect();
            if let Some(&digit) = table.get(token.as_str()) {
                let start = cells[i].1.start;
                let end = cells[j - 1].1.end;
                out.push((digit, start..end));
            } else {
                out.extend_from_slice(&cells[i..j]);
            }
            i = j;
        } else {
            out.push(cells[i].clone());
            i += 1;
        }
    }
    out
}

/// Dựng NFC cho văn bản, không giữ ánh xạ vị trí. Dùng khi chỉ cần văn bản đã dựng NFC
/// để hiển thị hay lưu lại, không cần khớp mẫu hay khôi phục vị trí.
pub fn to_nfc(text: &str) -> String {
    text.nfc().collect()
}

/// Dạng đối chiếu đầy đủ của văn bản (xem [`normalize`]), không kèm ánh xạ vị trí.
pub fn fold(text: &str) -> String {
    normalize(text).text().to_string()
}

/// Chỉ bỏ dấu, `đ` thành `d`, chữ thường — **không** thay số đọc bằng chữ thành chữ số.
///
/// PII Shield cần bước thay số đọc bằng chữ để bắt số căn cước viết bằng chữ, nhưng chỉ mục
/// tìm kiếm thì không: với [`fold`], "Việt Nam" thành "viet 5" và "năm học" thành "5 hoc",
/// làm các từ thường gặp lẫn vào nhau. Vì vậy tầng tìm kiếm dùng hàm này.
pub fn fold_diacritics(text: &str) -> String {
    text.chars().filter_map(fold_char).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_rebuilds_exact_original_for_accented_text() {
        let original = "Số căn cước của Nguyễn Văn A là 001301012345, sống ở Hà Nội.";
        let normalized = normalize(original);
        // Ghép lại toàn bộ khoảng gốc theo thứ tự phải cho đúng văn bản gốc, không lệch
        // một byte nào, kể cả qua các ký tự nhiều byte.
        let whole = normalized.original_range_for_text_byte_range(0..normalized.text().len());
        assert_eq!(&normalized.original()[whole], original);
    }

    #[test]
    fn strips_diacritics_and_dd_and_lowercases() {
        let normalized = normalize("Đà Nẵng");
        assert_eq!(normalized.text(), "da nang");
    }

    #[test]
    fn digit_words_become_digits() {
        // Khoảng trắng giữa các từ đọc số không bị xóa ở tầng này; việc ghép dãy số
        // cách nhau bởi dấu phân cách ngắn thuộc về `digits::digit_runs`.
        let normalized = normalize("không một hai ba");
        assert_eq!(normalized.text(), "0 1 2 3");
    }

    #[test]
    fn origins_partition_original_with_no_gap_or_overlap() {
        let original = "ạbc  Đẹp 123";
        let normalized = normalize(original);
        let mut cursor = 0usize;
        for origin in &normalized.origins {
            assert_eq!(
                origin.start, cursor,
                "khoảng gốc phải liên tục, không có lỗ hổng"
            );
            cursor = origin.end;
        }
        assert_eq!(cursor, original.len());
    }
}
