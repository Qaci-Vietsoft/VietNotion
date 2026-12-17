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
    Any, Assoc, Doc, GetString, IndexedSequence, Map, Out, ReadTxn, StateVector, StickyIndex, Text,
    TextRef, Transact, Update,
};

use crate::ApiError;

/// Tên kiểu gốc chứa nội dung trang.
pub const BODY: &str = "body";

/// Kiểu `Map` phụ của tài liệu, giữ dấu nhận biết "đời" của tài liệu.
const META: &str = "meta";
const EPOCH: &str = "epoch";

/// Số thông điệp giữ lại cho một người nối chậm trước khi coi là mất đồng bộ.
const CHANNEL_CAPACITY: usize = 256;

static EPOCHS: AtomicU64 = AtomicU64::new(0);

/// Tạo tài liệu rỗng theo đúng cấu hình máy chủ dùng. Máy khách (kể cả bài kiểm) phải
/// dựng tài liệu bằng hàm này để chỉ số ký tự của hai bên trùng nhau.
pub fn new_doc() -> Doc {
    Doc::new()
}

/// Lấy kiểu gốc chứa nội dung của một tài liệu.
pub fn body_of(doc: &Doc) -> TextRef {
    doc.get_or_insert_text(BODY)
}

/// Phần giữa khác nhau của hai chuỗi: `(byte bắt đầu, số byte bị xoá, chữ chèn)`. Ranh giới luôn
/// nằm ở đầu một ký tự.
fn middle_change<'a>(from: &str, to: &'a str) -> (usize, usize, &'a str) {
    let mut start = from
        .bytes()
        .zip(to.bytes())
        .take_while(|(a, b)| a == b)
        .count();
    while !(from.is_char_boundary(start) && to.is_char_boundary(start)) {
        start -= 1;
    }
    let room = from.len().min(to.len()) - start;
    let mut end = from
        .bytes()
        .rev()
        .zip(to.bytes().rev())
        .take(room)
        .take_while(|(a, b)| a == b)
        .count();
    while !(from.is_char_boundary(from.len() - end) && to.is_char_boundary(to.len() - end)) {
        end -= 1;
    }
    (start, from.len() - start - end, &to[start..to.len() - end])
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
    /// Tài liệu nạp từ bản lưu cũ chưa có dấu đời nên vừa được gắn thêm.
    epoch_added: bool,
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
        let mut document = Self {
            doc,
            text,
            events: broadcast::channel(CHANNEL_CAPACITY).0,
            presence: Mutex::new(HashMap::new()),
            epoch_added: false,
        };
        document.epoch_added = document.ensure_epoch() && !state.is_empty();
        Ok(document)
    }

    /// "Đời" của tài liệu. Tài liệu dựng lại từ `page_blocks` (không còn bản lưu) là một đời mới
    /// dù chữ có thể giống hệt; máy khách còn giữ đời cũ mà gộp vào sẽ nhân đôi chữ, nên nó phải
    /// so dấu này lúc nối lại và bỏ bản cũ nếu khác.
    pub fn epoch(&self) -> String {
        let txn = self.doc.transact();
        txn.get_map(META)
            .and_then(|map| map.get(&txn, EPOCH))
            .and_then(|value| match value {
                Out::Any(Any::String(text)) => Some(text.to_string()),
                _ => None,
            })
            .unwrap_or_default()
    }

    /// Gắn dấu đời nếu chưa có. Trả về `true` khi vừa gắn (tài liệu lưu từ trước chưa có dấu).
    fn ensure_epoch(&self) -> bool {
        if !self.epoch().is_empty() {
            return false;
        }
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos())
            .unwrap_or_default();
        let counter = EPOCHS.fetch_add(1, Ordering::Relaxed);
        let meta = self.doc.get_or_insert_map(META);
        meta.insert(&mut self.doc.transact_mut(), EPOCH, format!("{nanos:x}-{counter:x}"));
        true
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

    /// Đưa nội dung về đúng `content`, dùng khi khôi phục phiên bản cũ và khi trình soạn thảo lưu.
    /// Trả về update để phát đi.
    ///
    /// Chỉ phần giữa hai chuỗi khác nhau bị thay (phần đầu và phần cuối giống nhau giữ nguyên).
    /// Xoá cả trang rồi chèn lại thì chữ một người khác đang gõ giữa chừng bị đẩy vào vùng đã xoá và
    /// trôi mất; thay đúng chỗ đổi thì chữ ở chỗ khác không bị đụng tới.
    pub fn replace_content(&self, content: &str) -> Vec<u8> {
        let before = self.doc.transact().state_vector();
        {
            let mut txn = self.doc.transact_mut();
            let current = self.text.get_string(&txn);
            let (start, remove, insert) = middle_change(&current, content);
            if remove > 0 {
                self.text.remove_range(&mut txn, start as u32, remove as u32);
            }
            if !insert.is_empty() {
                self.text.insert(&mut txn, start as u32, insert);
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
            Some(state) => {
                let doc = PageDoc::from_state(&state)?;
                // Bản lưu từ trước khi có dấu đời: lưu lại để các lần mở sau thấy cùng một dấu.
                if doc.epoch_added {
                    persist(pool, page, &doc.state()).await?;
                }
                doc
            }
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
    fn middle_change_keeps_the_common_ends_on_char_boundaries() {
        assert_eq!(middle_change("abc", "abc"), (3, 0, ""));
        // "một hai" → "một ba hai": chèn "ba " sau "một " (byte 5, vì `ộ` và `ọ`... đếm theo byte).
        let (start, remove, insert) = middle_change("một hai", "một ba hai");
        assert_eq!((remove, insert), (0, "ba "));
        assert!("một hai".is_char_boundary(start));
    }

    #[test]
    fn replacing_content_keeps_a_concurrent_edit_elsewhere() {
        // Máy chủ thay nội dung (như lúc trình soạn thảo lưu một thay đổi cấu trúc) trong khi
        // một máy khách vừa gõ ở đầu trang: chữ vừa gõ không được trôi mất.
        let server = PageDoc::from_state(&[]).unwrap();
        server.replace_content("Đoạn một\nĐoạn hai");
        let client = new_doc();
        let text = body_of(&client);
        client
            .transact_mut()
            .apply_update(Update::decode_v1(&server.state()).unwrap())
            .unwrap();
        let before = client.transact().state_vector();
        text.insert(&mut client.transact_mut(), 0, "XY ");
        let typed = client.transact().encode_diff_v1(&before);

        let replaced = server.replace_content("Đoạn một\nĐoạn hai\nĐoạn ba");
        server.apply(&typed).unwrap();
        client
            .transact_mut()
            .apply_update(Update::decode_v1(&replaced).unwrap())
            .unwrap();
        assert_eq!(server.content(), "XY Đoạn một\nĐoạn hai\nĐoạn ba");
        assert_eq!(text.get_string(&client.transact()), server.content());
    }

    #[test]
    fn every_document_carries_a_stable_epoch() {
        let fresh = PageDoc::from_state(&[]).unwrap();
        let epoch = fresh.epoch();
        assert!(!epoch.is_empty());
        let reloaded = PageDoc::from_state(&fresh.state()).unwrap();
        assert_eq!(reloaded.epoch(), epoch, "nạp lại từ bản lưu thì giữ nguyên đời");
        assert_ne!(PageDoc::from_state(&[]).unwrap().epoch(), epoch, "dựng mới thì đời mới");
    }

    #[test]
    fn paragraphs_of_an_empty_document_are_empty() {
        assert!(paragraphs("").is_empty());
        assert_eq!(paragraphs("a"), vec!["a".to_string()]);
    }
}
