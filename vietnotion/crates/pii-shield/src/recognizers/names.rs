use crate::kind::PiiKind;
use crate::matched::Match;
use std::collections::HashSet;
use std::ops::Range;
use std::sync::OnceLock;

/// Danh sách họ phổ biến ở Việt Nam (đã bỏ dấu và viết thường).
const SURNAMES: &[&str] = &[
    "nguyen", "tran", "le", "pham", "hoang", "huynh", "phan", "vu", "vo", "dang", "bui", "do",
    "ho", "ngo", "duong", "ly", "dao", "doan", "vuong", "trinh", "dinh", "lam", "mai", "ta",
    "cao", "ha", "luu", "chu", "tang", "truong", "quach", "tong", "thai", "khong", "la", "to",
    "phung", "chau", "ton", "mac", "kieu", "trieu", "van", "luong", "nghiem", "mach", "thach",
];

/// Danh sách tên đệm phổ biến (đã bỏ dấu và viết thường).
const MIDDLE_NAMES: &[&str] = &[
    "van", "thi", "minh", "hoang", "gia", "duc", "huu", "quang", "thanh", "ngoc", "thu",
    "phuong", "anh", "bao", "cong", "dinh", "hai", "hong", "huy", "khanh", "kim", "manh", "my",
    "nhat", "phuc", "quoc", "son", "thao", "thien", "tien", "trong", "trung", "tuan", "tung",
    "xuan", "yen", "tan", "thai", "thang", "tri", "viet", "vinh", "hoai", "khac", "ngoc",
    "nhu", "phu", "si", "tuyet", "uy", "vu", "ba", "bich", "cat", "chi", "chau", "diep", "doan",
    "duy", "ha", "han", "hien", "hieu", "hoa", "hung", "huong", "khang", "khoa", "khoi", "kien",
    "lan", "linh", "loan", "long", "mai", "nam", "nga", "ngan", "nghia", "nguyen", "nhan",
    "nhi", "nhung", "ninh", "oanh", "phat", "phong", "phuong", "quan", "quyen", "quynh", "tam",
    "thao", "thi", "thien", "thinh", "thuy", "thu", "trang", "trinh", "truc", "truong", "tu",
    "uyen", "vy",
];

/// Danh sách tên gọi phổ biến ở Việt Nam (đã bỏ dấu và viết thường).
const GIVEN_NAMES: &[&str] = &[
    "an", "anh", "ba", "bach", "bao", "bay", "bich", "binh", "canh", "cat", "chau", "chi",
    "chien", "chinh", "chuong", "cong", "cuc", "cuong", "dai", "dan", "dao", "dat", "dien",
    "diep", "dinh", "doan", "dong", "duc", "dung", "duong", "duy", "giang", "giao", "ha", "hai",
    "han", "hanh", "hang", "hao", "hau", "hien", "hieu", "hoa", "hoai", "hoan", "hoang",
    "hong", "hue", "hung", "huy", "huyen", "huong", "huong", "khang", "khanh", "khoa", "khoi",
    "khue", "kien", "kiet", "kim", "ky", "lam", "lan", "lang", "le", "lien", "lieu", "linh",
    "loan", "loc", "loi", "long", "luan", "luong", "ly", "mai", "manh", "minh", "my", "nam",
    "nga", "ngan", "nghi", "nghia", "ngoc", "nguyen", "nguyet", "nhan", "nhat", "nhi", "nhu",
    "nhung", "ninh", "oanh", "phat", "phi", "phong", "phu", "phuc", "phuong", "phuong",
    "quang", "quan", "quoc", "quy", "quyen", "quynh", "sang", "son", "suong", "tai", "tam",
    "tan", "thach", "thai", "thang", "thanh", "thao", "the", "thi", "thien", "thinh", "thoa",
    "thoai", "thu", "thuan", "thuy", "thuong", "tien", "tin", "toan", "tong", "tram", "trang",
    "tri", "triet", "trieu", "trinh", "trong", "truc", "trung", "truong", "tu", "tuan", "tung",
    "tuyen", "tuyet", "uyen", "van", "viet", "vinh", "vu", "vuong", "vy", "xuan", "yen",
];

struct WordSets {
    surnames: HashSet<&'static str>,
    middle_names: HashSet<&'static str>,
    given_names: HashSet<&'static str>,
}

fn word_sets() -> &'static WordSets {
    static SETS: OnceLock<WordSets> = OnceLock::new();
    SETS.get_or_init(|| WordSets {
        surnames: SURNAMES.iter().copied().collect(),
        middle_names: MIDDLE_NAMES.iter().copied().collect(),
        given_names: GIVEN_NAMES.iter().copied().collect(),
    })
}

pub(crate) struct WordToken {
    pub(crate) range: Range<usize>,
    pub(crate) folded: String,
    pub(crate) starts_upper: bool,
}

fn is_word_continuation(ch: char) -> bool {
    ch.is_alphabetic()
        || matches!(
            ch,
            '\u{0300}'..='\u{036F}' | '\u{200B}' | '\u{200C}' | '\u{200D}' | '\u{FEFF}' | '\u{00AD}'
        )
}

pub(crate) fn tokenize_words(original: &str) -> Vec<WordToken> {
    let mut tokens = Vec::new();
    let mut start: Option<usize> = None;

    for (idx, ch) in original.char_indices() {
        let in_word = if start.is_some() {
            is_word_continuation(ch)
        } else {
            ch.is_alphabetic()
        };
        if in_word {
            if start.is_none() {
                start = Some(idx);
            }
        } else if let Some(s) = start.take() {
            let slice = &original[s..idx];
            let starts_upper = slice.chars().next().is_some_and(|c| c.is_uppercase());
            tokens.push(WordToken {
                range: s..idx,
                folded: vn_text::fold_text(slice),
                starts_upper,
            });
        }
    }

    if let Some(s) = start {
        let slice = &original[s..];
        let starts_upper = slice.chars().next().is_some_and(|c| c.is_uppercase());
        tokens.push(WordToken {
            range: s..original.len(),
            folded: vn_text::fold_text(slice),
            starts_upper,
        });
    }

    tokens
}

/// Khoảng phân tách giữa hai từ trong một tên người chỉ được phép là khoảng trắng ngang.
pub(crate) fn is_plain_space_between(
    original: &str,
    a: &Range<usize>,
    b: &Range<usize>,
) -> bool {
    let gap = &original[a.end..b.start];
    !gap.is_empty() && gap.chars().all(|c| c == ' ' || c == '\t')
}

/// Từ này có nằm trong danh sách họ phổ biến không (dạng đã gấp dấu).
pub(crate) fn is_surname(folded: &str) -> bool {
    word_sets().surnames.contains(folded)
}

/// Từ này có nằm trong danh sách tên đệm phổ biến không (dạng đã gấp dấu).
pub(crate) fn is_middle_name(folded: &str) -> bool {
    word_sets().middle_names.contains(folded)
}

/// Từ này có nằm trong danh sách tên gọi phổ biến không (dạng đã gấp dấu).
pub(crate) fn is_given_name(folded: &str) -> bool {
    word_sets().given_names.contains(folded)
}

/// Bộ nhận dạng tên người cơ sở dựa trên danh sách họ, tên đệm và tên gọi Việt Nam.
///
/// Hoạt động trên cả tên có dấu và không dấu vì từng từ được đưa về dạng gấp dấu trước
/// khi tra từ điển, đồng thời giữ nguyên khoảng byte trên văn bản gốc.
pub(crate) fn find_names(original: &str) -> Vec<Match> {
    let sets = word_sets();
    let tokens = tokenize_words(original);
    let mut out = Vec::new();
    let mut i = 0;

    while i < tokens.len() {
        if !sets.surnames.contains(tokens[i].folded.as_str()) {
            i += 1;
            continue;
        }

        // Thử ghép dài nhất trước (4 từ -> 3 từ -> 2 từ): Họ + [Tên đệm...] + Tên.
        let mut matched_len: Option<usize> = None;
        let max_len = (tokens.len() - i).min(4);
        for len in (2..=max_len).rev() {
            let slice = &tokens[i..i + len];
            if !slice
                .windows(2)
                .all(|w| is_plain_space_between(original, &w[0].range, &w[1].range))
            {
                continue;
            }

            let middles_ok = slice[1..len - 1]
                .iter()
                .all(|t| sets.middle_names.contains(t.folded.as_str()));
            let given_ok = sets.given_names.contains(slice[len - 1].folded.as_str());
            if !middles_ok || !given_ok {
                continue;
            }

            // Nếu tên 2 từ viết thường hoàn toàn, tránh bắt nhầm cụm từ thông thường như
            // "lê bước" hay "cao tốc" — dù danh sách tên đã lọc hầu hết, vẫn ưu tiên
            // trường hợp có ít nhất một chữ hoa hoặc độ dài >= 3 từ.
            let any_upper = slice.iter().any(|t| t.starts_upper);
            if len == 2 && !any_upper {
                continue;
            }

            matched_len = Some(len);
            break;
        }

        if let Some(len) = matched_len {
            let range = tokens[i].range.start..tokens[i + len - 1].range.end;
            let value = &original[range.clone()];
            out.push(Match::single(PiiKind::TenNguoi, range, value));
            i += len;
        } else {
            i += 1;
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_accented_full_name() {
        let matches = find_names("Hồ sơ của Nguyễn Văn An đã được duyệt.");
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].value, "Nguyễn Văn An");
    }

    #[test]
    fn recognizes_unaccented_full_name() {
        let matches = find_names("gui tai lieu cho nguyen van an ngay hom nay.");
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].value, "nguyen van an");
    }

    #[test]
    fn recognizes_four_word_name() {
        let matches = find_names("Bà Trần Thị Thanh Mai phụ trách dự án.");
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].value, "Trần Thị Thanh Mai");
    }

    #[test]
    fn recognizes_two_word_capitalized_name() {
        let matches = find_names("Anh Lê Hùng sẽ tham gia.");
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].value, "Lê Hùng");
    }
}
