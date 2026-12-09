use std::collections::{HashMap, HashSet};

use crate::access::PageAccessFilter;
use crate::page::{PageDocument, PageId};
use crate::source::PageSource;
use crate::tokenize::{accented_terms, folded_terms};

struct IndexedPage {
    page_id: PageId,
    folded_terms: HashSet<String>,
    accented_terms: HashSet<String>,
}

fn index_document(document: &PageDocument) -> IndexedPage {
    let combined = format!("{} {}", document.title, document.body);
    IndexedPage {
        page_id: document.page_id,
        folded_terms: folded_terms(&combined).into_iter().collect(),
        accented_terms: accented_terms(&combined).into_iter().collect(),
    }
}

/// Một kết quả khớp từ khóa, đã chấm điểm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SearchHit {
    pub page_id: PageId,
    pub score: f64,
}

/// Chỉ mục từ khóa tiếng Việt, đánh hai trường cho mỗi trang: bỏ dấu và giữ dấu.
///
/// Chấm điểm (xem [`KeywordIndex::search`]): mỗi từ khóa truy vấn khớp ở trường bỏ dấu cho
/// 1 điểm; nếu từ đó còn khớp đúng dạng có dấu ở trường giữ dấu thì cộng thêm 1 điểm nữa.
/// Vì một từ chỉ khớp được trường giữ dấu khi nó cũng khớp trường bỏ dấu (bỏ dấu của một
/// từ có dấu chính là từ đó), tài liệu khớp đúng dấu luôn được điểm cao hơn hoặc bằng tài
/// liệu chỉ khớp phần bỏ dấu với cùng số từ khớp — không bao giờ thấp hơn. Đây là cách cho
/// điểm tối giản cho đợt chỉ làm khớp từ khóa (8.1, 8.2); BM25 thật và việc gộp với vector
/// bằng RRF thuộc đợt sau (8.3), theo `design.md`.
pub struct KeywordIndex {
    pages: HashMap<PageId, IndexedPage>,
}

impl KeywordIndex {
    /// Dựng chỉ mục từ toàn bộ tài liệu mà `source` trả về.
    pub fn build(source: &dyn PageSource) -> Self {
        let pages = source
            .pages()
            .iter()
            .map(|document| {
                let indexed = index_document(document);
                (indexed.page_id, indexed)
            })
            .collect();
        Self { pages }
    }

    /// Tìm theo từ khóa, lọc quyền trước khi chấm điểm.
    ///
    /// `filter` được gọi cho từng trang trong chỉ mục trước khi trang đó được chấm điểm —
    /// trang bị `filter` từ chối không bao giờ được tính điểm hay đưa vào danh sách trả về,
    /// nên số lượng kết quả cũng không hở ra sự tồn tại của một trang ngoài quyền. Trả về
    /// tối đa `limit` kết quả, điểm cao xếp trước; cùng điểm thì `page_id` nhỏ xếp trước để
    /// thứ tự ổn định.
    pub fn search(
        &self,
        query: &str,
        filter: &dyn PageAccessFilter,
        limit: usize,
    ) -> Vec<SearchHit> {
        let query_folded = folded_terms(query);
        let query_accented = accented_terms(query);

        let mut hits: Vec<SearchHit> = self
            .pages
            .values()
            .filter(|page| filter.is_allowed(page.page_id))
            .filter_map(|page| score(page, &query_folded, &query_accented).map(|score| SearchHit {
                page_id: page.page_id,
                score,
            }))
            .collect();

        hits.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap()
                .then_with(|| a.page_id.cmp(&b.page_id))
        });
        hits.truncate(limit);
        hits
    }
}

fn score(page: &IndexedPage, query_folded: &[String], query_accented: &[String]) -> Option<f64> {
    let folded_matches = query_folded
        .iter()
        .filter(|term| page.folded_terms.contains(*term))
        .count();
    if folded_matches == 0 {
        return None;
    }
    let accented_matches = query_accented
        .iter()
        .filter(|term| page.accented_terms.contains(*term))
        .count();
    Some((folded_matches + accented_matches) as f64)
}
