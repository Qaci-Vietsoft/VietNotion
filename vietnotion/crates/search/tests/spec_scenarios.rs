#![allow(non_snake_case)]

use search::{AllowAll, InMemoryPageSource, KeywordIndex, PageDocument, PageId};

fn page(id: i64, title: &str, body: &str) -> PageDocument {
    PageDocument {
        page_id: PageId(id),
        title: title.to_string(),
        body: body.to_string(),
    }
}

/// Thứ hạng của một trang trong danh sách kết quả, hoặc `None` nếu trang không có mặt.
fn rank(hits: &[search::SearchHit], id: i64) -> Option<usize> {
    hits.iter().position(|hit| hit.page_id == PageId(id))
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

    let rank_accented = rank(&hits, 1).expect("tài liệu có dấu phải nằm trong kết quả");
    let rank_unaccented = rank(&hits, 2).expect("tài liệu không dấu phải nằm trong kết quả");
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

    assert_eq!(
        hits.len(),
        1,
        "trang ngoài quyền không được góp vào số đếm kết quả"
    );
    assert_eq!(hits[0].page_id, PageId(1));
}

#[test]
fn search_data_vietnamese_search__cum_lien_nhau_xep_tren_cum_rai_rac() {
    let far_apart = format!(
        "Môn học này rất thú vị. {} Cuối cùng là một chiếc máy in cũ.",
        "Phần giữa nói về nhiều chuyện khác. ".repeat(5)
    );
    let source = InMemoryPageSource::new(vec![
        page(1, "Giáo trình", "Chương một giới thiệu học máy ứng dụng."),
        page(2, "Ghi chép", &far_apart),
    ]);
    let index = KeywordIndex::build(&source);

    let hits = index.search("học máy", &AllowAll, 10);

    let adjacent = rank(&hits, 1).expect("tài liệu chứa cụm liền nhau phải có trong kết quả");
    let scattered = rank(&hits, 2).expect("tài liệu chứa âm tiết rải rác phải có trong kết quả");
    assert!(
        adjacent < scattered,
        "cụm âm tiết liền nhau phải xếp trên cùng các âm tiết đó nằm rải rác: {hits:?}"
    );
}

#[test]
fn search_data_vietnamese_search__cum_ba_am_tiet() {
    let source = InMemoryPageSource::new(vec![
        page(
            1,
            "Tổng quan",
            "Báo cáo về trí tuệ nhân tạo trong giáo dục.",
        ),
        page(2, "Vật liệu", "Sợi nhân tạo dùng trong may mặc."),
    ]);
    let index = KeywordIndex::build(&source);

    let hits = index.search("trí tuệ nhân tạo", &AllowAll, 10);

    let full = rank(&hits, 1).expect("tài liệu chứa đủ cụm phải có trong kết quả");
    let partial = rank(&hits, 2).expect("tài liệu chứa một phần cụm vẫn có trong kết quả");
    assert!(
        full < partial,
        "cụm bốn âm tiết liền nhau phải xếp trên tài liệu chỉ chứa \"nhân tạo\": {hits:?}"
    );
}

#[test]
fn search_data_vietnamese_search__tim_ma_loi_hiem() {
    // `idf` của BM25 làm chuỗi mã chỉ xuất hiện một lần trong kho nặng hơn các từ phổ biến.
    let mut pages: Vec<PageDocument> = (1..=8)
        .map(|id| {
            page(
                id,
                "Nhật ký vận hành",
                "Hệ thống chạy bình thường, không có lỗi.",
            )
        })
        .collect();
    pages.push(page(
        9,
        "Sự cố",
        "Hệ thống trả về lỗi VN8842XZ khi lưu trang.",
    ));
    let index = KeywordIndex::build(&InMemoryPageSource::new(pages));

    let hits = index.search("lỗi VN8842XZ", &AllowAll, 10);

    assert_eq!(
        hits.first().map(|hit| hit.page_id),
        Some(PageId(9)),
        "trang chứa chuỗi mã hiếm phải xếp đầu: {hits:?}"
    );
}
