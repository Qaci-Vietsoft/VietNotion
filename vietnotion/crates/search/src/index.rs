use std::collections::HashMap;

use crate::access::PageAccessFilter;
use crate::page::{PageDocument, PageId};
use crate::source::PageSource;
use crate::tokenize::{accented_segments, folded_segments};

/// Tham số BM25 quen dùng: `k1` điều tiết độ bão hòa tần số, `b` độ chuẩn hóa theo độ dài.
const K1: f64 = 1.2;
const B: f64 = 0.75;

/// Trọng số của trường giữ dấu so với trường bỏ dấu.
///
/// Một từ chỉ khớp được trường giữ dấu khi nó cũng khớp trường bỏ dấu, nên phần cộng thêm
/// này luôn không âm và tài liệu khớp đúng dấu không bao giờ xếp dưới tài liệu chỉ khớp
/// phần bỏ dấu với cùng cấu trúc — đúng yêu cầu "xếp tài liệu khớp đúng dấu lên trước".
const ACCENT_WEIGHT: f64 = 0.6;

/// Trọng số của bigram âm tiết liền nhau.
///
/// Tiếng Việt viết rời từng âm tiết, nên "học máy" chỉ khác "học ... máy" ở chỗ hai âm tiết
/// đứng cạnh nhau. Lập chỉ mục thêm bigram rồi cho bigram trọng số lớn hơn unigram là cách
/// để cụm liền nhau xếp trên cụm rải rác mà không phải lưu vị trí từng từ.
const PHRASE_WEIGHT: f64 = 2.5;

/// Một trang đã tách từ: dãy âm tiết bỏ dấu, dãy âm tiết giữ dấu và các bigram của hai dãy.
struct IndexedPage {
    page_id: PageId,
    folded: Postings,
    accented: Postings,
    folded_bigrams: Postings,
    accented_bigrams: Postings,
    /// Độ dài tài liệu tính theo số âm tiết bỏ dấu; dùng để chuẩn hóa BM25.
    length: f64,
}

/// Tần số xuất hiện của từng khóa trong một tài liệu.
type Postings = HashMap<String, f64>;

/// Cách lấy một trong bốn trường khóa của trang.
type Field = fn(&IndexedPage) -> &Postings;

/// Một trường khi chấm điểm: khóa truy vấn của trường, cách lấy trường đó ra khỏi trang, và
/// trọng số của trường trong tổng điểm.
struct ScoredField<'a> {
    query_terms: &'a [String],
    field: Field,
    weight: f64,
}

fn count(terms: &[String]) -> Postings {
    let mut postings = Postings::new();
    for term in terms {
        *postings.entry(term.clone()).or_insert(0.0) += 1.0;
    }
    postings
}

/// Ghép từng cặp âm tiết liền nhau **trong cùng một đoạn** thành một khóa duy nhất. Dấu câu
/// đã chia đoạn từ trước, nên hai âm tiết ở hai bên dấu câu không thành cụm.
fn bigrams(segments: &[Vec<String>]) -> Vec<String> {
    segments
        .iter()
        .flat_map(|segment| segment.windows(2))
        .map(|pair| format!("{} {}", pair[0], pair[1]))
        .collect()
}

fn terms(segments: &[Vec<String>]) -> Vec<String> {
    segments.iter().flatten().cloned().collect()
}

fn index_document(document: &PageDocument) -> IndexedPage {
    // Tiêu đề được nối trước nội dung bằng một dấu ngắt câu để không sinh ra cụm giả giữa âm
    // tiết cuối tiêu đề và âm tiết đầu nội dung.
    let combined = format!("{} . {}", document.title, document.body);
    let folded = folded_segments(&combined);
    let accented = accented_segments(&combined);
    IndexedPage {
        page_id: document.page_id,
        length: terms(&folded).len() as f64,
        folded_bigrams: count(&bigrams(&folded)),
        accented_bigrams: count(&bigrams(&accented)),
        folded: count(&terms(&folded)),
        accented: count(&terms(&accented)),
    }
}

/// Một kết quả khớp từ khóa, đã chấm điểm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SearchHit {
    pub page_id: PageId,
    pub score: f64,
}

/// Truy vấn đã tách thành bốn trường khóa, song song với bốn trường của tài liệu.
struct Query {
    folded: Vec<String>,
    accented: Vec<String>,
    folded_bigrams: Vec<String>,
    accented_bigrams: Vec<String>,
}

impl Query {
    fn parse(query: &str) -> Self {
        let folded = folded_segments(query);
        let accented = accented_segments(query);
        Self {
            folded_bigrams: bigrams(&folded),
            accented_bigrams: bigrams(&accented),
            folded: terms(&folded),
            accented: terms(&accented),
        }
    }

    fn is_empty(&self) -> bool {
        self.folded.is_empty()
    }
}

/// Chỉ mục từ khóa tiếng Việt: BM25 trên bốn trường của mỗi trang.
///
/// Bốn trường là bỏ dấu và giữ dấu, mỗi trường thêm một trường bigram âm tiết liền nhau.
/// Điểm của một trang là tổng BM25 của các khóa truy vấn khớp ở từng trường, trường giữ dấu
/// nhân [`ACCENT_WEIGHT`] và trường bigram nhân [`PHRASE_WEIGHT`]. Nhờ đó:
///
/// - gõ không dấu vẫn khớp, vì trường bỏ dấu khớp trước;
/// - khớp đúng dấu được cộng thêm, nên luôn xếp trên khớp bỏ dấu cùng cấu trúc;
/// - cụm âm tiết liền nhau khớp thêm ở trường bigram, nên xếp trên cùng các âm tiết đó nằm
///   rải rác;
/// - từ hiếm có `idf` lớn nên tài liệu chứa một chuỗi mã chỉ xuất hiện một lần xếp đầu.
///
/// Khớp ngữ nghĩa (vector), gộp bằng RRF, rerank và tín hiệu PageRank thuộc đợt Beta, chưa
/// làm ở đây; giao diện [`PageAccessFilter`] và [`PageSource`] đã đủ để chồng thêm.
pub struct KeywordIndex {
    pages: Vec<IndexedPage>,
}

/// Thống kê tập tài liệu (số tài liệu, độ dài trung bình, `df` từng khóa) tính **chỉ trên**
/// các trang người dùng được xem.
///
/// Tính `idf` trên cả kho sẽ để `df` của một từ chỉ nằm trong trang bị giới hạn ảnh hưởng
/// tới thứ tự kết quả, tức là rò rỉ sự tồn tại của trang đó qua đường thống kê. Vì vậy thống
/// kê được dựng sau khi lọc quyền, không phải trước.
struct Stats {
    count: f64,
    average_length: f64,
}

impl Stats {
    fn of(pages: &[&IndexedPage]) -> Self {
        let count = pages.len() as f64;
        let total: f64 = pages.iter().map(|page| page.length).sum();
        Self {
            count,
            average_length: if count == 0.0 { 0.0 } else { total / count },
        }
    }

    /// `idf` dạng cộng thêm 0.5 nên luôn dương, kể cả khi mọi tài liệu đều chứa khóa đó.
    fn idf(&self, document_frequency: f64) -> f64 {
        ((self.count - document_frequency + 0.5) / (document_frequency + 0.5) + 1.0).ln()
    }
}

/// `df` của từng khóa trong một trường, tính trên tập trang đã lọc quyền.
fn document_frequencies(pages: &[&IndexedPage], field: Field) -> Postings {
    let mut frequencies = Postings::new();
    for page in pages {
        for term in field(page).keys() {
            *frequencies.entry(term.clone()).or_insert(0.0) += 1.0;
        }
    }
    frequencies
}

impl KeywordIndex {
    /// Dựng chỉ mục từ toàn bộ tài liệu mà `source` trả về.
    pub fn build(source: &dyn PageSource) -> Self {
        Self {
            pages: source.pages().iter().map(index_document).collect(),
        }
    }

    /// Số trang đang có trong chỉ mục; dùng để theo dõi vòng làm mới chỉ mục.
    pub fn len(&self) -> usize {
        self.pages.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pages.is_empty()
    }

    /// Tìm theo từ khóa, lọc quyền **trước** khi chấm điểm.
    ///
    /// `filter` được gọi cho từng trang trong chỉ mục trước khi dựng thống kê và chấm điểm.
    /// Trang bị `filter` từ chối không góp vào `idf`, không được chấm điểm, không vào danh
    /// sách trả về, nên cả nội dung, tiêu đề, thứ tự lẫn số đếm kết quả đều không hở ra sự
    /// tồn tại của nó. Trả về tối đa `limit` kết quả, điểm cao xếp trước; cùng điểm thì
    /// `page_id` nhỏ xếp trước để thứ tự ổn định.
    pub fn search(
        &self,
        query: &str,
        filter: &dyn PageAccessFilter,
        limit: usize,
    ) -> Vec<SearchHit> {
        let query = Query::parse(query);
        if query.is_empty() {
            return Vec::new();
        }

        let visible: Vec<&IndexedPage> = self
            .pages
            .iter()
            .filter(|page| filter.is_allowed(page.page_id))
            .collect();
        let stats = Stats::of(&visible);

        let fields: [ScoredField<'_>; 4] = [
            ScoredField {
                query_terms: &query.folded,
                field: |page| &page.folded,
                weight: 1.0,
            },
            ScoredField {
                query_terms: &query.accented,
                field: |page| &page.accented,
                weight: ACCENT_WEIGHT,
            },
            ScoredField {
                query_terms: &query.folded_bigrams,
                field: |page| &page.folded_bigrams,
                weight: PHRASE_WEIGHT,
            },
            ScoredField {
                query_terms: &query.accented_bigrams,
                field: |page| &page.accented_bigrams,
                weight: PHRASE_WEIGHT * ACCENT_WEIGHT,
            },
        ];
        let frequencies: Vec<Postings> = fields
            .iter()
            .map(|scored| document_frequencies(&visible, scored.field))
            .collect();

        let mut hits: Vec<SearchHit> = visible
            .iter()
            .filter_map(|page| {
                let mut score = 0.0;
                // Trường bỏ dấu quyết định một trang có khớp hay không; các trường còn lại
                // chỉ nâng điểm, không tự mình đưa thêm trang vào kết quả.
                let mut matched = false;
                for (index, scored) in fields.iter().enumerate() {
                    let postings = (scored.field)(page);
                    for term in scored.query_terms.iter() {
                        let Some(&term_frequency) = postings.get(term) else {
                            continue;
                        };
                        if index == 0 {
                            matched = true;
                        }
                        let document_frequency = frequencies[index][term];
                        score += scored.weight
                            * stats.idf(document_frequency)
                            * bm25_term_frequency(term_frequency, page.length, &stats);
                    }
                }
                matched.then_some(SearchHit {
                    page_id: page.page_id,
                    score,
                })
            })
            .collect();

        hits.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.page_id.cmp(&b.page_id))
        });
        hits.truncate(limit);
        hits
    }
}

/// Phần tần số của BM25, đã chuẩn hóa theo độ dài tài liệu.
fn bm25_term_frequency(term_frequency: f64, length: f64, stats: &Stats) -> f64 {
    let normalized = if stats.average_length == 0.0 {
        1.0
    } else {
        1.0 - B + B * length / stats.average_length
    };
    term_frequency * (K1 + 1.0) / (term_frequency + K1 * normalized)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::access::AllowAll;
    use crate::source::InMemoryPageSource;

    fn document(id: i64, body: &str) -> PageDocument {
        PageDocument {
            page_id: PageId(id),
            title: String::new(),
            body: body.to_string(),
        }
    }

    #[test]
    fn title_and_body_do_not_form_a_bigram_across_the_boundary() {
        let page = index_document(&PageDocument {
            page_id: PageId(1),
            title: "học".into(),
            body: "máy".into(),
        });
        assert!(!page.folded_bigrams.contains_key("hoc may"));
    }

    #[test]
    fn empty_query_returns_nothing() {
        let source = InMemoryPageSource::new(vec![document(1, "Hà Nội")]);
        assert!(
            KeywordIndex::build(&source)
                .search("  ", &AllowAll, 10)
                .is_empty()
        );
    }

    #[test]
    fn a_page_matching_only_the_accented_field_is_never_invented_as_a_hit() {
        // Không có trang nào khớp trường bỏ dấu thì kết quả rỗng, dù trường khác có khớp.
        let source = InMemoryPageSource::new(vec![document(1, "ngân sách")]);
        assert!(
            KeywordIndex::build(&source)
                .search("doanh thu", &AllowAll, 10)
                .is_empty()
        );
    }
}
