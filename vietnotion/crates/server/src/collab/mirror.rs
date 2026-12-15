//! Giữ hai kho nội dung của một trang khớp nhau.
//!
//! * `page_blocks` là **gốc**: trình soạn thảo, tìm kiếm, Copilot, xuất tệp, lịch sử phiên bản
//!   đều đọc từ đây. Mỗi khối có kiểu (tiêu đề, danh sách, mã…) và thuộc tính.
//! * Tài liệu thời gian thực (CRDT, `page_crdt_docs`) chỉ biết trang là một chuỗi chữ, mỗi dòng
//!   một đoạn — được dựng từ `page_blocks` nối bằng `\n`.
//!
//! Trước đây hai kho chỉ đi một chiều lúc mở tài liệu, nên sửa qua kênh thời gian thực không tới
//! được trình soạn thảo (và ngược lại). Ở đây:
//!
//! * [`plan`] tính cách chép một lần sửa chữ của CRDT về các khối: chỉ đụng tới vùng dòng thực sự
//!   đổi (phần đầu và phần cuối giống nhau giữ nguyên), khối giữ kiểu và thuộc tính;
//! * [`mirror_text`] áp kế hoạch đó vào `page_blocks`;
//! * [`refresh_document`] làm chiều ngược lại sau khi trình soạn thảo lưu.

use std::sync::Arc;

use sqlx::PgPool;

use super::doc::{paragraphs, Event};
use crate::{ApiError, AppState};

/// Một bước sửa `page_blocks`.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// Đổi chữ của khối, giữ kiểu và thuộc tính.
    Update { id: i64, content: String },
    /// Xoá khối.
    Delete { id: i64 },
    /// Thêm một đoạn văn ngay sau khối `after` (hoặc đầu trang khi `None`), thứ tự `rank` trong
    /// số các đoạn thêm liền nhau.
    Insert { after: Option<i64>, rank: usize, content: String },
}

/// Kế hoạch chép chữ mới `text` về các khối `blocks` (`(id, nội dung)` theo thứ tự trang).
pub fn plan(blocks: &[(i64, String)], text: &str) -> Vec<Step> {
    // Mỗi khối chiếm một hay nhiều dòng (khối mã nhiều dòng).
    let mut owner = Vec::new();
    let mut old = Vec::new();
    for (index, (_, content)) in blocks.iter().enumerate() {
        for line in content.split('\n') {
            owner.push(index);
            old.push(line.to_string());
        }
    }
    let new = paragraphs(text);
    if old == new {
        return Vec::new();
    }
    let (n_old, n_new) = (old.len(), new.len());
    let prefix = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
    let room = n_old.min(n_new) - prefix;
    let suffix = old.iter().rev().zip(new.iter().rev()).take(room).take_while(|(a, b)| a == b).count();

    // Dòng cũ đã đổi: [prefix, n_old - suffix). Mở rộng ra trọn khối: [first, last) theo khối.
    let (changed_start, changed_end) = (prefix, n_old - suffix);
    let (first, last) = if changed_start < changed_end {
        (owner[changed_start], owner[changed_end - 1] + 1)
    } else if changed_start > 0 && changed_start < n_old && owner[changed_start - 1] == owner[changed_start] {
        // Chen dòng vào giữa một khối nhiều dòng: khối đó bị đụng.
        (owner[changed_start], owner[changed_start] + 1)
    } else {
        // Chen dòng giữa hai khối: không khối nào bị đụng.
        let at = if changed_start < n_old { owner[changed_start] } else { blocks.len() };
        (at, at)
    };
    // Khoảng dòng cũ mà các khối bị đụng chiếm, và khoảng dòng mới thay vào đó.
    let line_start = owner.iter().position(|&o| o >= first).unwrap_or(n_old);
    let line_end = owner.iter().position(|&o| o >= last).unwrap_or(n_old);
    let middle: Vec<String> = new[line_start..n_new - (n_old - line_end)].to_vec();
    let touched: Vec<i64> = blocks[first..last].iter().map(|(id, _)| *id).collect();
    let before = if first == 0 { None } else { Some(blocks[first - 1].0) };

    let mut steps = Vec::new();
    let single_line = blocks[first..last].iter().all(|(_, c)| !c.contains('\n'));
    if !single_line {
        // Khối nhiều dòng (mã…): dồn cả vùng đổi vào khối đầu, giữ kiểu của nó.
        let mut ids = touched.into_iter();
        if let Some(id) = ids.next() {
            steps.push(Step::Update { id, content: middle.join("\n") });
        }
        steps.extend(ids.map(|id| Step::Delete { id }));
        return steps;
    }
    // Khối một dòng: dòng thứ i của vùng đổi vào khối thứ i, dư thì thêm đoạn, thiếu thì xoá.
    let mut anchor = before;
    let mut rank = 0;
    for index in 0..middle.len().max(touched.len()) {
        match (touched.get(index), middle.get(index)) {
            (Some(&id), Some(line)) => {
                if blocks.iter().find(|(b, _)| *b == id).map(|(_, c)| c) != Some(line) {
                    steps.push(Step::Update { id, content: line.clone() });
                }
                anchor = Some(id);
                rank = 0;
            }
            (Some(&id), None) => steps.push(Step::Delete { id }),
            (None, Some(line)) => {
                steps.push(Step::Insert { after: anchor, rank, content: line.clone() });
                rank += 1;
            }
            (None, None) => {}
        }
    }
    steps
}

/// Chép chữ hiện tại của tài liệu thời gian thực về `page_blocks`.
pub async fn mirror_text(pool: &PgPool, page: i64, text: &str) -> Result<(), ApiError> {
    let mut tx = pool.begin().await?;
    let rows: Vec<(i64, String, f64, Option<i64>)> = sqlx::query_as(
        "SELECT id, content, position, parent_block_id FROM page_blocks
          WHERE page_id = $1 ORDER BY position, id FOR UPDATE",
    )
    .bind(page)
    .fetch_all(&mut *tx)
    .await?;
    let blocks: Vec<(i64, String)> = rows.iter().map(|(id, content, _, _)| (*id, content.clone())).collect();
    for step in plan(&blocks, text) {
        match step {
            Step::Update { id, content } => {
                sqlx::query("UPDATE page_blocks SET content = $2 WHERE id = $1")
                    .bind(id)
                    .bind(content)
                    .execute(&mut *tx)
                    .await?;
            }
            Step::Delete { id } => {
                sqlx::query("DELETE FROM page_blocks WHERE id = $1").bind(id).execute(&mut *tx).await?;
            }
            Step::Insert { after, rank, content } => {
                // Chen giữa khối `after` và khối kế tiếp; cùng cha với `after`.
                let at = after.and_then(|id| rows.iter().position(|row| row.0 == id));
                let (low, parent) = at.map_or((0.0, None), |i| (rows[i].2, rows[i].3));
                let high = at.map_or(rows.first(), |i| rows.get(i + 1)).map_or(low + 1024.0, |row| row.2);
                let high = if high > low { high } else { low + 1024.0 };
                let position = low + (high - low) * (rank as f64 + 1.0) / 64.0;
                sqlx::query(
                    "INSERT INTO page_blocks (page_id, content, block_type, parent_block_id, position)
                     VALUES ($1, $2, 'paragraph', $3, $4)",
                )
                .bind(page)
                .bind(content)
                .bind(parent)
                .bind(position)
                .execute(&mut *tx)
                .await?;
            }
        }
    }
    tx.commit().await?;
    Ok(())
}

/// Sau khi trình soạn thảo lưu: đưa tài liệu thời gian thực về đúng `page_blocks`. Đang có người
/// mở thì thay nội dung và phát cho họ; không ai mở thì bỏ bản lưu cũ để lần mở sau dựng lại.
pub async fn refresh_document(state: &AppState, pool: &PgPool, page: i64, author: i64) -> Result<(), ApiError> {
    let texts: Vec<String> =
        sqlx::query_scalar("SELECT content FROM page_blocks WHERE page_id = $1 ORDER BY position, id")
            .bind(page)
            .fetch_all(pool)
            .await?;
    let text = texts.join("\n");
    match state.collab.peek(page) {
        Some(document) if document.content() != text => {
            let update = document.replace_content(&text);
            super::doc::persist(pool, page, &document.state()).await?;
            // Người đang mở trang (kể cả trình soạn thảo chỉ nghe) biết có người vừa lưu và là ai:
            // trình soạn thảo của họ kéo bản mới về khi rảnh tay.
            document.publish(Event::Update { update: Arc::new(update), author, from: u64::MAX });
        }
        Some(_) => {}
        None => {
            sqlx::query("DELETE FROM page_crdt_docs WHERE page_id = $1").bind(page).execute(pool).await?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blocks(items: &[(i64, &str)]) -> Vec<(i64, String)> {
        items.iter().map(|(id, c)| (*id, c.to_string())).collect()
    }

    #[test]
    fn sua_trong_mot_dong_chi_doi_dung_khoi_do() {
        let b = blocks(&[(1, "Tiêu đề"), (2, "Đoạn hai"), (3, "Đoạn ba")]);
        assert_eq!(plan(&b, "Tiêu đề\nĐoạn hai cũ\nĐoạn ba"), vec![Step::Update { id: 2, content: "Đoạn hai cũ".into() }]);
        assert!(plan(&b, "Tiêu đề\nĐoạn hai\nĐoạn ba").is_empty());
    }

    #[test]
    fn them_va_xoa_dong() {
        let b = blocks(&[(1, "Một"), (2, "Hai")]);
        assert_eq!(plan(&b, "Một\nChen\nHai"), vec![Step::Insert { after: Some(1), rank: 0, content: "Chen".into() }]);
        assert_eq!(plan(&b, "Hai"), vec![Step::Delete { id: 1 }]);
        assert_eq!(plan(&b, "Một"), vec![Step::Delete { id: 2 }]);
        assert_eq!(plan(&[], "Mới"), vec![Step::Insert { after: None, rank: 0, content: "Mới".into() }]);
    }

    #[test]
    fn khoi_nhieu_dong_giu_nguyen_khoi() {
        let b = blocks(&[(1, "Mở đầu"), (2, "fn a() {\n  1\n}"), (3, "Kết")]);
        assert_eq!(
            plan(&b, "Mở đầu\nfn a() {\n  2\n}\nKết"),
            vec![Step::Update { id: 2, content: "fn a() {\n  2\n}".into() }]
        );
    }
}
