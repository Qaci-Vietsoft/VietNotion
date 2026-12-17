//! Tầng truy xuất: chỉ mục từ khóa tiếng Việt trong bộ nhớ, lọc quyền **trước** khi truy xuất.
//!
//! Trình tự của một lần tìm:
//!
//! 1. Lấy tập trang người dùng được xem bằng đúng hàm kiểm quyền dùng chung
//!    (`effective_role` trong PostgreSQL, gọi qua [`crate::permissions`]).
//! 2. Đưa tập đó vào [`search::PageAccessFilter`]; `KeywordIndex::search` gọi bộ lọc trước khi
//!    dựng thống kê `idf` và trước khi chấm điểm bất kỳ trang nào.
//! 3. Chỉ những trang còn lại mới được chấm điểm, mới vào số đếm và mới được lấy tiêu đề.
//!
//! Nhờ thứ tự đó, trang ngoài quyền không lộ ra qua tiêu đề, đoạn trích, thứ hạng hay số đếm.
//!
//! Chỉ mục nằm trong bộ nhớ và được dựng lại khi quá [`INDEX_REFRESH_INTERVAL`], nên nội dung
//! vừa sửa vào được kết quả trong vòng 60 giây; việc dựng lại chỉ đọc cơ sở dữ liệu nên không
//! chặn thao tác soạn thảo. Trang trong thùng rác (`deleted_at`, cùng cột cây trang dùng) và trang
//! mẫu không vào chỉ mục: mẫu là khuôn để tạo trang, không phải tài liệu để tìm hay để Copilot đọc.
//!
//! Khớp ngữ nghĩa, gộp RRF và tín hiệu PageRank thuộc đợt Beta của `vietnamese-search`, không
//! làm ở đây.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::{
    extract::{Path, Query, State},
    http::HeaderMap,
    routing::get,
    Json, Router,
};
use search::{InMemoryPageSource, KeywordIndex, PageDocument, PageId};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgConnection;

use crate::search_data::blocks::{self, blocks_json_sql, StoredBlock};
use crate::{ApiError, AppState};

/// Khoảng thời gian tối đa giữa hai lần dựng lại chỉ mục.
///
/// Đặc tả đòi nội dung vừa sửa tìm được "trong vòng 60 giây"; để dành chỗ cho thời gian dựng
/// chỉ mục, khoảng làm mới đặt ngắn hơn hẳn mốc đó.
pub const INDEX_REFRESH_INTERVAL: Duration = Duration::from_secs(30);

/// Số kết quả trả về khi người gọi không nêu giới hạn.
const DEFAULT_LIMIT: usize = 20;
const MAX_LIMIT: usize = 100;

pub(crate) fn router() -> Router<AppState> {
    Router::new().route("/api/workspaces/:workspace/search", get(search))
}

struct CachedIndex {
    index: Arc<KeywordIndex>,
    built_at: Instant,
    /// Dấu nội dung của không gian lúc dựng (số trang, lần sửa cuối): đổi là dựng lại ngay.
    stamp: (i64, i64),
}

/// Chỉ mục của từng không gian, kèm thời điểm dựng để biết khi nào phải dựng lại.
///
/// Chỉ mục chứa **mọi** trang của không gian, không phụ thuộc người đang tìm; quyền được áp ở
/// từng lần tìm, nên một chỉ mục dùng chung không thể làm lộ trang ngoài quyền.
pub struct SearchIndexes {
    cached: Mutex<HashMap<i64, CachedIndex>>,
    refresh_interval: Duration,
}

impl Default for SearchIndexes {
    fn default() -> Self {
        Self::new(INDEX_REFRESH_INTERVAL)
    }
}

impl SearchIndexes {
    pub fn new(refresh_interval: Duration) -> Self {
        Self {
            cached: Mutex::new(HashMap::new()),
            refresh_interval,
        }
    }

    fn fresh(&self, workspace: i64, stamp: (i64, i64)) -> Option<Arc<KeywordIndex>> {
        let cached = self.cached.lock().expect("chỉ mục tìm kiếm");
        cached
            .get(&workspace)
            .filter(|entry| entry.stamp == stamp && entry.built_at.elapsed() < self.refresh_interval)
            .map(|entry| Arc::clone(&entry.index))
    }

    fn store(&self, workspace: i64, index: KeywordIndex, stamp: (i64, i64)) -> Arc<KeywordIndex> {
        let index = Arc::new(index);
        let mut cached = self.cached.lock().expect("chỉ mục tìm kiếm");
        cached.insert(
            workspace,
            CachedIndex {
                index: Arc::clone(&index),
                built_at: Instant::now(),
                stamp,
            },
        );
        index
    }

    /// Chỉ mục còn hạn của không gian, dựng lại từ cơ sở dữ liệu nếu đã quá hạn.
    async fn index_for(
        &self,
        db: &mut PgConnection,
        workspace: i64,
    ) -> Result<Arc<KeywordIndex>, ApiError> {
        // Dấu nội dung: `pages.updated_at` đổi theo mọi lần sửa khối, ô, tên, thùng rác (trigger
        // ở di trú 0028). Vừa sửa xong là chỉ mục dựng lại, không phải chờ hết hạn.
        let stamp: (i64, i64) = sqlx::query_as(
            "SELECT count(*)::bigint,
                    coalesce((extract(epoch FROM max(updated_at)) * 1000000)::bigint, 0)
               FROM pages WHERE workspace_id = $1",
        )
        .bind(workspace)
        .fetch_one(&mut *db)
        .await?;
        if let Some(index) = self.fresh(workspace, stamp) {
            return Ok(index);
        }
        let documents = workspace_documents(db, workspace).await?;
        Ok(self.store(workspace, KeywordIndex::build(&documents), stamp))
    }
}

/// Hàng của bảng dữ liệu chiếu thành một dòng chữ có nhãn cột, ví dụ
/// `Trạng thái: Đang làm · Hạn (ngày): 2026-12-20 · Xong: không`.
///
/// Một biểu thức SQL tham chiếu `p.id` (trang của hàng), dùng chung cho chỉ mục tìm kiếm và khung
/// chat AI để hai đường thấy cùng một nội dung. Mỗi hàng là một trang con của trang bảng, nên quyền
/// đi theo đúng trang đó qua `effective_role` như mọi trang khác — không có đường riêng.
pub(crate) const ROW_CELLS_SQL: &str = "(SELECT string_agg(
        c.name
        || CASE c.kind::text WHEN 'date' THEN ' (ngày)' WHEN 'number' THEN ' (số)' ELSE '' END
        || ': '
        || CASE WHEN jsonb_typeof(v.value) = 'boolean'
                THEN CASE WHEN (v.value)::boolean THEN 'có' ELSE 'không' END
                ELSE v.value #>> '{}' END,
        ' · ' ORDER BY c.position, c.id)
     FROM db_cells v JOIN db_columns c ON c.id = v.column_id
     WHERE v.row_id = p.id AND c.kind::text NOT IN ('relation', 'person'))";

/// Mọi trang chưa bị bỏ vào thùng rác của một không gian, kèm chữ đưa vào chỉ mục.
///
/// Chữ đó là **Markdown của trang** dựng bằng đúng bộ chuyển mà bản xuất dùng
/// ([`blocks::searchable_text`]), đã gỡ dấu cú pháp. Nhờ vậy chữ chỉ nằm trong thuộc tính khối —
/// ngôn ngữ của khối mã, alt và chú thích của ảnh, tiêu đề khối nhúng — cũng tìm được.
async fn workspace_documents(
    db: &mut PgConnection,
    workspace: i64,
) -> Result<InMemoryPageSource, ApiError> {
    // Trang là một hàng của bảng dữ liệu thì thêm các ô của hàng (ROW_CELLS_SQL), để tìm theo
    // giá trị cột ra được hàng đó.
    type Row = (i64, String, sqlx::types::Json<Vec<StoredBlock>>, Option<String>);
    let rows: Vec<Row> = sqlx::query_as(&format!(
        "SELECT p.id, p.title, {}, {ROW_CELLS_SQL}
               FROM pages p
              WHERE p.workspace_id = $1
                AND p.deleted_at IS NULL AND NOT p.is_template",
        blocks_json_sql("p.id")
    ))
    .bind(workspace)
    .fetch_all(db)
    .await?;
    Ok(InMemoryPageSource::new(
        rows.into_iter()
            .map(|(id, title, stored, cells)| {
                let mut body = blocks::searchable_text(&blocks::tree(&stored));
                if let Some(cells) = cells.filter(|cells| !cells.is_empty()) {
                    if !body.is_empty() {
                        body.push('\n');
                    }
                    body.push_str(&cells);
                }
                PageDocument {
                    page_id: PageId(id),
                    title,
                    body,
                }
            })
            .collect(),
    ))
}

/// Tập trang người dùng được xem, lấy từ đúng hàm kiểm quyền dùng chung.
///
/// Một truy vấn SQL cho cả không gian, thay cho một lần gọi `effective_role` mỗi trang: vẫn là
/// cùng một hàm quyết định quyền, chỉ gọi theo lô. Hàm này chạy **trước** khi truy xuất.
pub(crate) async fn visible_pages(
    db: &mut PgConnection,
    workspace: i64,
    user: i64,
) -> Result<HashSet<PageId>, ApiError> {
    let ids: Vec<i64> = sqlx::query_scalar(
        // Lọc thùng rác ở đây nữa (không chỉ lúc dựng chỉ mục): chỉ mục giữ trong bộ nhớ tới 60
        // giây, trang vừa bỏ thùng rác không được chờ tới lần dựng lại mới biến mất.
        "SELECT p.id FROM pages p
          WHERE p.workspace_id = $1 AND p.deleted_at IS NULL AND NOT p.is_template
            AND effective_role(p.id, $2) IS NOT NULL",
    )
    .bind(workspace)
    .bind(user)
    .fetch_all(db)
    .await?;
    Ok(ids.into_iter().map(PageId).collect())
}

#[derive(Deserialize)]
struct SearchParams {
    q: Option<String>,
    limit: Option<usize>,
}

/// Tìm theo từ khóa trong một không gian.
///
/// Người không phải thành viên không có trang nào được xem, nên nhận về danh sách rỗng chứ
/// không phải một thông báo nói rằng không gian đó tồn tại.
async fn search(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(workspace): Path<i64>,
    Query(params): Query<SearchParams>,
) -> Result<Json<Value>, ApiError> {
    let user = state.user(&headers).await?;
    let pool = state.db.as_ref().ok_or(ApiError::Unavailable)?;
    let limit = params.limit.unwrap_or(DEFAULT_LIMIT).min(MAX_LIMIT);
    let query = params.q.unwrap_or_default();

    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE")
        .execute(&mut *tx)
        .await?;
    let hits = retrieve(&state, &mut tx, workspace, user, &query, limit).await?;
    let results = describe(&mut tx, &hits, &query).await?;
    tx.commit().await?;

    Ok(Json(json!({"count": results.len(), "results": results})))
}

/// Tầng truy xuất dùng chung: tìm kiếm và hỏi đáp gọi cùng hàm này, nên hai đường luôn thấy
/// đúng một tập trang và xếp hạng theo đúng một cách.
pub(crate) async fn retrieve(
    state: &AppState,
    db: &mut PgConnection,
    workspace: i64,
    user: i64,
    query: &str,
    limit: usize,
) -> Result<Vec<search::SearchHit>, ApiError> {
    // Quyền trước, truy xuất sau: bộ lọc này đi vào `search` và được gọi trước khi chấm điểm.
    let allowed = visible_pages(db, workspace, user).await?;
    let index = state.search.index_for(db, workspace).await?;
    Ok(index.search(query, &allowed, limit))
}

/// Lấy tiêu đề và đoạn trích cho các trang đã qua bộ lọc quyền.
async fn describe(
    db: &mut PgConnection,
    hits: &[search::SearchHit],
    query: &str,
) -> Result<Vec<Value>, ApiError> {
    let mut results = Vec::with_capacity(hits.len());
    for hit in hits {
        let row: Option<(String, Option<String>)> = sqlx::query_as(
            "SELECT p.title, (SELECT b.content FROM page_blocks b
                               WHERE b.page_id = p.id ORDER BY b.id LIMIT 1)
               FROM pages p WHERE p.id = $1",
        )
        .bind(hit.page_id.0)
        .fetch_optional(&mut *db)
        .await?;
        let Some((title, excerpt)) = row else {
            continue;
        };
        // Đoạn khớp nhất trong trang (để bấm vào là tới đúng chỗ và nháy sáng); không có thì chỉ mở trang.
        let passage = crate::assistant::best_passage(&mut *db, hit.page_id.0, query).await;
        results.push(json!({
            "page_id": hit.page_id.0,
            "title": title,
            "excerpt": excerpt,
            "score": hit.score,
            "passage": passage,
        }));
    }
    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_is_refreshed_well_inside_the_sixty_second_budget() {
        assert!(
            INDEX_REFRESH_INTERVAL <= Duration::from_secs(60),
            "đặc tả đòi nội dung mới tìm được trong vòng 60 giây"
        );
    }

    #[test]
    fn a_cached_index_is_reused_until_content_changes_or_the_interval_passes() {
        let indexes = SearchIndexes::new(Duration::from_secs(30));
        let built = indexes.store(1, KeywordIndex::build(&InMemoryPageSource::default()), (3, 100));
        let reused = indexes
            .fresh(1, (3, 100))
            .expect("chỉ mục còn hạn, nội dung chưa đổi thì phải được dùng lại");
        assert!(Arc::ptr_eq(&built, &reused));
        assert!(indexes.fresh(1, (3, 101)).is_none(), "nội dung vừa đổi thì phải dựng lại ngay");
        assert!(indexes.fresh(1, (4, 100)).is_none(), "thêm hay xoá hẳn trang thì phải dựng lại ngay");

        let expiring = SearchIndexes::new(Duration::ZERO);
        expiring.store(1, KeywordIndex::build(&InMemoryPageSource::default()), (3, 100));
        assert!(
            expiring.fresh(1, (3, 100)).is_none(),
            "quá hạn làm mới thì phải dựng lại chỉ mục"
        );
    }
}
