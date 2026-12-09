//! Kiểm cách xếp hạng ở những cảnh dễ làm nó lật ngược, chứ không chỉ ở cảnh thuận lợi của
//! đặc tả: tài liệu đúng dấu nhưng dài, tài liệu rải rác nhưng ngắn, và tài liệu rải rác nhắc
//! lại từ khóa nhiều lần. Chuẩn hóa độ dài của BM25 kéo ngược ba cảnh này, nên chúng là chỗ
//! trọng số khớp đúng dấu và trọng số cụm liền nhau phải đủ nặng.

use search::{AllowAll, InMemoryPageSource, KeywordIndex, PageDocument, PageId};

fn page(id: i64, body: &str) -> PageDocument {
    PageDocument {
        page_id: PageId(id),
        title: String::new(),
        body: body.to_string(),
    }
}

fn ranked(pages: Vec<PageDocument>, query: &str) -> Vec<i64> {
    KeywordIndex::build(&InMemoryPageSource::new(pages))
        .search(query, &AllowAll, 10)
        .iter()
        .map(|hit| hit.page_id.0)
        .collect()
}

#[test]
fn an_accented_match_wins_even_when_the_document_is_much_longer() {
    let long = format!("Hà Nội {}", "thành phố nghìn năm văn hiến ".repeat(20));
    assert_eq!(
        ranked(vec![page(1, &long), page(2, "Ha Noi")], "Hà Nội"),
        vec![1, 2]
    );
}

#[test]
fn an_adjacent_phrase_wins_even_when_the_scattered_document_is_much_shorter() {
    let long = format!("Giới thiệu học máy {}", "nội dung phụ thêm ".repeat(20));
    assert_eq!(
        ranked(vec![page(1, &long), page(2, "máy và học")], "học máy"),
        vec![1, 2]
    );
}

#[test]
fn an_adjacent_phrase_once_beats_the_same_syllables_repeated_apart() {
    let scattered = "học rất nhiều. máy rất nhiều. học thêm. máy thêm. học nữa. máy nữa.";
    assert_eq!(
        ranked(
            vec![
                page(1, "chương một giới thiệu học máy ứng dụng"),
                page(2, scattered),
            ],
            "học máy"
        ),
        vec![1, 2]
    );
}

#[test]
fn punctuation_between_two_syllables_does_not_count_as_a_phrase() {
    // "học, máy" không phải cụm; tài liệu có cụm thật phải xếp trên.
    assert_eq!(
        ranked(
            vec![
                page(1, "môn học, máy tính và nhiều thứ khác"),
                page(2, "môn học máy và nhiều thứ khác"),
            ],
            "học máy"
        ),
        vec![2, 1]
    );
}
