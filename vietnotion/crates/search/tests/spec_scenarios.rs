#![allow(non_snake_case)]

use search::{AllowAll, InMemoryPageSource, KeywordIndex, PageDocument, PageId};

fn page(id: i64, title: &str, body: &str) -> PageDocument {
    PageDocument {
        page_id: PageId(id),
        title: title.to_string(),
        body: body.to_string(),
    }
}

#[test]
fn search_data_vietnamese_search__truy_van_khong_dau() {
    let source = InMemoryPageSource::new(vec![page(1, "Thủ đô", "Hà Nội là thủ đô của Việt Nam.")]);
    let index = KeywordIndex::build(&source);

    let hits = index.search("ha noi", &AllowAll, 10);

    assert!(hits.iter().any(|hit| hit.page_id == PageId(1)));
}

#[test]
fn search_data_vietnamese_search__chu_d_khong_dau() {
    let source = InMemoryPageSource::new(vec![page(1, "Miền Trung", "Đà Nẵng là thành phố biển.")]);
    let index = KeywordIndex::build(&source);

    let hits = index.search("da nang", &AllowAll, 10);

    assert!(hits.iter().any(|hit| hit.page_id == PageId(1)));
}

#[test]
fn search_data_vietnamese_search__truy_van_co_dau_duoc_uu_tien_dung_dau() {
    let source = InMemoryPageSource::new(vec![
        page(1, "Có dấu", "Hà Nội có nhiều hồ đẹp."),
        page(2, "Khong dau", "Ha Noi co nhieu ho dep."),
    ]);
    let index = KeywordIndex::build(&source);

    let hits = index.search("Hà Nội", &AllowAll, 10);

    let rank_of = |id: i64| hits.iter().position(|hit| hit.page_id == PageId(id));
    let rank_accented = rank_of(1).expect("tài liệu có dấu phải nằm trong kết quả");
    let rank_unaccented = rank_of(2).expect("tài liệu không dấu phải nằm trong kết quả");
    assert!(
        rank_accented < rank_unaccented,
        "tài liệu khớp đúng dấu phải xếp trên tài liệu chỉ khớp phần bỏ dấu"
    );
}

#[test]
fn search_filters_disallowed_pages_before_scoring_so_result_count_never_leaks() {
    let source = InMemoryPageSource::new(vec![
        page(1, "Công khai", "Báo cáo ngân sách quý ba."),
        page(2, "Riêng tư", "Báo cáo ngân sách quý ba."),
    ]);
    let index = KeywordIndex::build(&source);
    let allowed: std::collections::HashSet<PageId> = [PageId(1)].into_iter().collect();

    let hits = index.search("ngan sach", &allowed, 10);

    assert_eq!(hits.len(), 1, "trang ngoài quyền không được góp vào số đếm kết quả");
    assert_eq!(hits[0].page_id, PageId(1));
}
