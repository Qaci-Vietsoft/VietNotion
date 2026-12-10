//! Tài liệu CRDT dùng chung cho một trang.
//!
//! Mỗi trang có đúng một `yrs::Doc` trong tiến trình, giữ toàn bộ nội dung trong một
//! `Text` gốc tên `body`; mỗi đoạn văn là một dòng. Vị trí của nhận xét được neo bằng
//! `StickyIndex` của chính CRDT, nên vẫn đúng chỗ khi có người chèn hay xóa chữ phía trên.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use sqlx::PgPool;
use tokio::sync::broadcast;
use yrs::updates::decoder::Decode;
use yrs::updates::encoder::Encode;
use yrs::{
    Assoc, Doc, GetString, IndexedSequence, ReadTxn, StateVector, StickyIndex, Text, TextRef,
    Transact, Update,
};

use crate::ApiError;

/// Tên kiểu gốc chứa nội dung trang.
pub const BODY: &str = "body";

/// Số thông điệp giữ lại cho một người nối chậm trước khi coi là mất đồng bộ.
const CHANNEL_CAPACITY: usize = 256;

/// Tạo tài liệu rỗng theo đúng cấu hình máy chủ dùng. Máy khách (kể cả bài kiểm) phải
/// dựng tài liệu bằng hàm này để chỉ số ký tự của hai bên trùng nhau.
pub fn new_doc() -> Doc {
    Doc::new()
}

/// Lấy kiểu gốc chứa nội dung của một tài liệu.
pub fn body_of(doc: &Doc) -> TextRef {
    doc.get_or_insert_text(BODY)
}

/// Cắt nội dung thành từng đoạn. Trang rỗng không có đoạn nào.
pub fn paragraphs(text: &str) -> Vec<String> {
    if text.is_empty() {
        return Vec::new();
    }
    text.split('\n').map(str::to_string).collect()
}

/// Khoảng byte của đoạn thứ `index`, tính trên chuỗi UTF-8 (yrs đếm offset theo byte).
pub fn paragraph_bounds(text: &str, index: usize) -> Option<(usize, usize)> {
    let mut start = 0usize;
    for (position, paragraph) in text.split('\n').enumerate() {
        let end = start + paragraph.len();
        if position == index {
            return Some((start, end));
        }
        start = end + 1;
    }
    None
}

/// Số thứ tự đoạn chứa vị trí byte `offset`.
pub fn paragraph_at(text: &str, offset: usize) -> usize {
    text.get(..offset.min(text.len()))
        .map(|prefix| prefix.matches('\n').count())
        .unwrap_or(0)
}

/// Vị trí con trỏ của một người đang mở trang.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Presence {
    pub user_id: i64,
    pub name: String,
    /// Vị trí neo của vùng chọn, tính theo byte trong `body`.
    pub anchor: usize,
    /// Đầu di động của vùng chọn; bằng `anchor` khi không chọn gì.
    pub head: usize,
    /// Số thứ tự đoạn chứa con trỏ, tiện cho giao diện.
    pub block: usize,
}

/// Thông điệp phát cho mọi người đang mở cùng một trang.
#[derive(Clone, Debug)]
pub enum Event {
    /// Thay đổi nội dung, đã mã hóa thành update v1 của yrs.
    Update {
        update: Arc<Vec<u8>>,
        author: i64,
        from: u64,
    },
    /// Toàn bộ danh sách con trỏ hiện có.
    Presence(Arc<Vec<Presence>>),
    /// Một người vừa rời trang.
    Left { user_id: i64, from: u64 },
}

/// Neo của một nhận xét: cặp vị trí tương đối đầu/cuối cùng với đoạn chữ đã neo.
#[derive(Clone, Debug)]
pub struct Anchor {
    pub start: Vec<u8>,
    pub end: Vec<u8>,
    pub text: String,
}

/// Vị trí neo sau khi quy chiếu về tài liệu hiện tại.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct ResolvedAnchor {
    pub start: usize,
    pub end: usize,
    pub block: usize,
    pub text: String,
}

/// Tài liệu của một trang cùng kênh phát và danh sách con trỏ.
pub struct PageDoc {
    doc: Doc,
    text: TextRef,
    events: broadcast::Sender<Event>,
    presence: Mutex<HashMap<u64, Presence>>,
}

impl PageDoc {
    fn from_state(state: &[u8]) -> Result<Self, ApiError> {
        let doc = new_doc();
        let text = body_of(&doc);
        if !state.is_empty() {
            let update = Update::decode_v1(state).map_err(|_| ApiError::InvalidInput)?;
            doc.transact_mut()
                .apply_update(update)
                .map_err(|_| ApiError::InvalidInput)?;
        }
        Ok(Self {
            doc,
            text,
            events: broadcast::channel(CHANNEL_CAPACITY).0,
            presence: Mutex::new(HashMap::new()),
        })
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.events.subscribe()
    }

    pub fn publish(&self, event: Event) {
        let _ = self.events.send(event);
    }

    /// Toàn bộ trạng thái tài liệu, dùng để đồng bộ lần đầu và để lưu xuống cơ sở dữ liệu.
    pub fn state(&self) -> Vec<u8> {
        self.doc
            .transact()
            .encode_state_as_update_v1(&StateVector::default())
    }

    pub fn content(&self) -> String {
        self.text.get_string(&self.doc.transact())
    }

    pub fn blocks(&self) -> Vec<String> {
        paragraphs(&self.content())
    }

    /// Gộp thay đổi của một máy khách. Trả về `true` nếu tài liệu thực sự đổi.
    pub fn apply(&self, update: &[u8]) -> Result<bool, ApiError> {
        let update = Update::decode_v1(update).map_err(|_| ApiError::InvalidInput)?;
        let before = self.doc.transact().state_vector();
        self.doc
            .transact_mut()
            .apply_update(update)
            .map_err(|_| ApiError::InvalidInput)?;
        Ok(self.doc.transact().state_vector() != before)
    }

    /// Thay toàn bộ nội dung, dùng khi khôi phục phiên bản cũ. Trả về update để phát đi.
    pub fn replace_content(&self, content: &str) -> Vec<u8> {
        let before = self.doc.transact().state_vector();
        {
            let mut txn = self.doc.transact_mut();
            let length = self.text.len(&txn);
            if length > 0 {
                self.text.remove_range(&mut txn, 0, length);
            }
            if !content.is_empty() {
                self.text.insert(&mut txn, 0, content);
            }
        }
        self.doc.transact().encode_diff_v1(&before)
    }

    /// Dựng neo cho khoảng `[start, end)` byte. Neo đầu dính vào ký tự bên phải, neo cuối
    /// dính vào ký tự bên trái, nên khi cả đoạn bị xóa thì hai neo chập vào nhau.
    pub fn anchor(&self, start: usize, end: usize) -> Option<Anchor> {
        let txn = self.doc.transact();
        let content = self.text.get_string(&txn);
        if end > content.len() || start > end {
            return None;
        }
        let begin = self.text.sticky_index(&txn, start as u32, Assoc::After)?;
        let finish = self.text.sticky_index(&txn, end as u32, Assoc::Before)?;
        Some(Anchor {
            start: begin.encode_v1(),
            end: finish.encode_v1(),
            text: content[start..end].to_string(),
        })
    }

    /// Quy chiếu neo về tài liệu hiện tại. `None` nghĩa là đoạn được neo đã mất.
    pub fn resolve(&self, start: &[u8], end: &[u8]) -> Option<ResolvedAnchor> {
        let txn = self.doc.transact();
        let begin = StickyIndex::decode_v1(start).ok()?;
        let finish = StickyIndex::decode_v1(end).ok()?;
        let start = begin.get_offset(&txn)?.index as usize;
        let end = finish.get_offset(&txn)?.index as usize;
        if end <= start {
            return None;
        }
        let content = self.text.get_string(&txn);
        let slice = content.get(start..end)?;
        Some(ResolvedAnchor {
            start,
            end,
            block: paragraph_at(&content, start),
            text: slice.to_string(),
        })
    }

    pub fn set_presence(&self, connection: u64, presence: Presence) -> Arc<Vec<Presence>> {
        let mut guard = self.presence.lock().expect("khóa con trỏ");
        guard.insert(connection, presence);
        Self::snapshot(&guard)
    }

    pub fn clear_presence(&self, connection: u64) -> Arc<Vec<Presence>> {
        let mut guard = self.presence.lock().expect("khóa con trỏ");
        guard.remove(&connection);
        Self::snapshot(&guard)
    }

    fn snapshot(guard: &HashMap<u64, Presence>) -> Arc<Vec<Presence>> {
        let mut list: Vec<Presence> = guard.values().cloned().collect();
        list.sort_by_key(|entry| entry.user_id);
        Arc::new(list)
    }
}

/// Sổ tay các tài liệu đang mở, chia theo trang.
#[derive(Default)]
pub struct Registry {
    pages: Mutex<HashMap<i64, Arc<PageDoc>>>,
    connections: AtomicU64,
}

impl Registry {
    pub fn next_connection(&self) -> u64 {
        self.connections.fetch_add(1, Ordering::Relaxed)
    }

    /// Tài liệu đang mở của trang, nếu có, mà không chạm tới cơ sở dữ liệu.
    pub fn peek(&self, page: i64) -> Option<Arc<PageDoc>> {
        self.pages.lock().expect("khóa sổ tay").get(&page).cloned()
    }

    /// Mở tài liệu của một trang, nạp từ cơ sở dữ liệu lần đầu.
    ///
    /// Trang chưa từng được sửa qua kênh thời gian thực thì lấy nội dung khởi đầu từ
    /// `page_blocks` để hai đường vào không hiện hai nội dung khác nhau.
    pub async fn open(&self, pool: &PgPool, page: i64) -> Result<Arc<PageDoc>, ApiError> {
        if let Some(existing) = self.peek(page) {
            return Ok(existing);
        }
        let stored: Option<Vec<u8>> =
            sqlx::query_scalar("SELECT state FROM page_crdt_docs WHERE page_id = $1")
                .bind(page)
                .fetch_optional(pool)
                .await?;
        let doc = match stored {
            Some(state) => PageDoc::from_state(&state)?,
            None => {
                let blocks: Vec<String> = sqlx::query_scalar(
                    "SELECT content FROM page_blocks WHERE page_id = $1 ORDER BY position, id",
                )
                .bind(page)
                .fetch_all(pool)
                .await?;
                let doc = PageDoc::from_state(&[])?;
                if !blocks.is_empty() {
                    doc.replace_content(&blocks.join("\n"));
                }
                doc
            }
        };
        let doc = Arc::new(doc);
        let mut guard = self.pages.lock().expect("khóa sổ tay");
        Ok(guard.entry(page).or_insert(doc).clone())
    }
}

/// Lưu trạng thái tài liệu. Toàn bộ trạng thái được ghi lại nên lần nạp sau không cần phát lại log.
pub async fn persist(pool: &PgPool, page: i64, state: &[u8]) -> Result<(), ApiError> {
    sqlx::query(
        "INSERT INTO page_crdt_docs (page_id, state) VALUES ($1, $2)
         ON CONFLICT (page_id) DO UPDATE SET state = EXCLUDED.state, updated_at = now()",
    )
    .bind(page)
    .bind(state)
    .execute(pool)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paragraph_bounds_cover_each_line() {
        let text = "một\nhai\nba";
        assert_eq!(paragraph_bounds(text, 0), Some((0, 5)));
        assert_eq!(paragraph_bounds(text, 1), Some((6, 9)));
        assert_eq!(paragraph_bounds(text, 2), Some((10, 12)));
        assert_eq!(paragraph_bounds(text, 3), None);
    }

    #[test]
    fn paragraphs_of_an_empty_document_are_empty() {
        assert!(paragraphs("").is_empty());
        assert_eq!(paragraphs("a"), vec!["a".to_string()]);
    }
}
