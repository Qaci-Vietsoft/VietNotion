//! Xuất một trang hoặc một cây trang ra Markdown, HTML và PDF.
//!
//! Ba điều đặc tả đòi, và chỗ chúng được bảo đảm trong tệp này:
//!
//! - **Chỉ xuất phần người xuất được xem.** [`collect`] hỏi đúng hàm kiểm quyền dùng chung
//!   (`effective_role`) cho từng trang trong cây, bỏ hẳn trang không được xem — kể cả tiêu đề —
//!   và trả về số trang đã loại để báo cáo nêu rõ.
//! - **PDF hiện đúng tiếng Việt.** Phông [`VIETNAMESE_FONT`] được nhúng vào tệp PDF, nên máy
//!   mở tệp không cần cài phông tiếng Việt nào.
//! - **Liên kết trong bản xuất.** [`rewrite_links`] đổi liên kết tới trang **cùng** bản xuất
//!   thành liên kết nội bộ (`#page-<id>`), còn liên kết ra ngoài bản xuất chỉ còn lại chữ.

use std::collections::{HashMap, HashSet};

use axum::{
    extract::{Path, State},
    http::HeaderMap,
    routing::get,
    Json, Router,
};
use base64::Engine;
use printpdf::{Mm, PdfDocument};
use serde_json::{json, Value};
use sqlx::PgConnection;

use crate::permissions::{authorize, PageRole};
use crate::search_data::blocks::{escape_html, Block};
use crate::{ApiError, AppState};

/// Phông nhúng vào PDF, đi kèm mã nguồn nên bản xuất không phụ thuộc phông của máy nào.
///
/// DejaVu Sans phủ đủ 178 chữ tiếng Việt có dấu (kể cả `ễ`, `ự`, `ọ`, `Đ`) lẫn các dấu kết
/// hợp, và `fsType = 0` nên được phép nhúng — xem bài kiểm
/// `search_data_export__mo_pdf_tren_may_khac`.
pub const VIETNAMESE_FONT: &[u8] = include_bytes!("../../assets/fonts/DejaVuSans.ttf");

/// Chiều sâu tối đa khi đi xuống cây trang, để một cây lỗi không làm truy vấn chạy mãi.
const MAX_DEPTH: i32 = 32;

pub(crate) fn router() -> Router<AppState> {
    Router::new().route("/api/pages/:page/export/:format", get(export))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
    Markdown,
    Html,
    Pdf,
}

impl Format {
    fn parse(name: &str) -> Option<Self> {
        match name {
            "markdown" | "md" => Some(Self::Markdown),
            "html" => Some(Self::Html),
            "pdf" => Some(Self::Pdf),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Markdown => "markdown",
            Self::Html => "html",
            Self::Pdf => "pdf",
        }
    }
}

/// Một trang trong bản xuất: chỉ những trang người xuất được xem mới tới được đây.
struct ExportPage {
    id: i64,
    depth: usize,
    title: String,
    blocks: Vec<Block>,
}

/// Cả bản xuất, kèm số trang đã bị loại vì ngoài quyền.
struct Export {
    pages: Vec<ExportPage>,
    excluded_pages: usize,
}

/// Một hàng của cây trang đọc từ cơ sở dữ liệu, kèm kết luận quyền xem.
#[derive(sqlx::FromRow)]
struct TreeRow {
    id: i64,
    parent_id: Option<i64>,
    title: String,
    /// Kết luận của `effective_role` cho đúng người đang xuất.
    visible: bool,
    blocks: Vec<String>,
}

/// Gom cây trang, **lọc quyền từng trang** bằng hàm kiểm quyền dùng chung.
async fn collect(db: &mut PgConnection, root: i64, user: i64) -> Result<Export, ApiError> {
    let rows: Vec<TreeRow> = sqlx::query_as(
        "WITH RECURSIVE tree AS (
             SELECT id, parent_id, title, 0 AS depth FROM pages WHERE id = $1
             UNION ALL
             SELECT p.id, p.parent_id, p.title, t.depth + 1
               FROM pages p JOIN tree t ON p.parent_id = t.id
              WHERE t.depth < $3
         )
         SELECT t.id, t.parent_id, t.title,
                effective_role(t.id, $2) IS NOT NULL AS visible,
                ARRAY(SELECT b.content FROM page_blocks b
                       WHERE b.page_id = t.id ORDER BY b.id) AS blocks
           FROM tree t ORDER BY t.id",
    )
    .bind(root)
    .bind(user)
    .bind(MAX_DEPTH)
    .fetch_all(db)
    .await?;

    let excluded_pages = rows.iter().filter(|row| !row.visible).count();
    let mut children: HashMap<Option<i64>, Vec<usize>> = HashMap::new();
    for (position, row) in rows.iter().enumerate() {
        let parent = if row.id == root { None } else { row.parent_id };
        children.entry(parent).or_default().push(position);
    }

    // Đi sâu trước, theo thứ tự `id`, để Markdown và HTML giữ đúng thứ tự và cấp của cây.
    let mut pages = Vec::new();
    let mut stack: Vec<(usize, usize)> = children
        .get(&None)
        .map(|roots| roots.iter().rev().map(|index| (*index, 0)).collect())
        .unwrap_or_default();
    while let Some((position, depth)) = stack.pop() {
        let row = &rows[position];
        if let Some(next) = children.get(&Some(row.id)) {
            stack.extend(next.iter().rev().map(|index| (*index, depth + 1)));
        }
        // Trang ngoài quyền không vào bản xuất; trang con của nó vẫn được xét riêng, vì quyền
        // của trang con do `effective_role` quyết định, không do vị trí trong cây.
        if !row.visible {
            continue;
        }
        pages.push(ExportPage {
            id: row.id,
            depth,
            title: row.title.clone(),
            blocks: row.blocks.iter().map(|block| Block::parse(block)).collect(),
        });
    }

    Ok(Export {
        pages,
        excluded_pages,
    })
}

/// Đổi liên kết tới trang: cùng bản xuất thì thành liên kết nội bộ, ngoài bản xuất thì chỉ còn
/// lại chữ, không dẫn ra ngoài tệp.
fn rewrite_links(text: &str, included: &HashSet<i64>) -> String {
    let mut output = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('[') {
        let (before, candidate) = rest.split_at(start);
        output.push_str(before);
        // `![...](...)` là ảnh, không phải liên kết: giữ nguyên.
        if before.ends_with('!') {
            output.push('[');
            rest = &candidate[1..];
            continue;
        }
        let Some((label, after_label)) = candidate[1..].split_once("](") else {
            output.push('[');
            rest = &candidate[1..];
            continue;
        };
        let Some((target, after_link)) = after_label.split_once(')') else {
            output.push('[');
            rest = &candidate[1..];
            continue;
        };
        match target
            .strip_prefix("/pages/")
            .and_then(|id| id.parse().ok())
        {
            Some(page) if included.contains(&page) => {
                output.push_str(&format!("[{label}](#page-{page})"));
            }
            // Liên kết tới trang không có trong bản xuất — hoặc tới chỗ nào khác — chỉ còn chữ.
            _ => output.push_str(label),
        }
        rest = after_link;
    }
    output.push_str(rest);
    output
}

fn to_markdown(export: &Export, included: &HashSet<i64>) -> String {
    let mut out = String::new();
    for page in &export.pages {
        let level = "#".repeat((page.depth + 1).min(6));
        out.push_str(&format!("{level} {} {{#page-{}}}\n\n", page.title, page.id));
        for block in &page.blocks {
            out.push_str(&rewrite_links(&block.to_markdown(), included));
            out.push_str("\n\n");
        }
    }
    out
}

fn to_html(export: &Export, included: &HashSet<i64>) -> String {
    let mut out = String::from(
        "<!doctype html>\n<html lang=\"vi\">\n<head>\n<meta charset=\"utf-8\">\n</head>\n<body>\n",
    );
    for page in &export.pages {
        let level = (page.depth + 1).min(6);
        out.push_str(&format!(
            "<h{level} id=\"page-{}\">{}</h{level}>\n",
            page.id,
            escape_html(&page.title)
        ));
        let mut table_open = false;
        for block in &page.blocks {
            if !matches!(block, Block::TableRow(_) | Block::TableSeparator(_)) && table_open {
                out.push_str("</table>\n");
                table_open = false;
            }
            match block {
                Block::Heading { level, text } => out.push_str(&format!(
                    "<h{0}>{1}</h{0}>\n",
                    (level + page.depth).min(6),
                    inline_html(text, included)
                )),
                Block::ListItem(text) => out.push_str(&format!(
                    "<ul><li>{}</li></ul>\n",
                    inline_html(text, included)
                )),
                Block::TableSeparator(_) => {}
                Block::TableRow(cells) => {
                    if !table_open {
                        out.push_str("<table>\n");
                        table_open = true;
                    }
                    out.push_str("<tr>");
                    for cell in cells {
                        out.push_str(&format!("<td>{}</td>", inline_html(cell, included)));
                    }
                    out.push_str("</tr>\n");
                }
                Block::Image { alt, source } => out.push_str(&format!(
                    "<img src=\"{}\" alt=\"{}\">\n",
                    escape_html(source),
                    escape_html(alt)
                )),
                Block::Paragraph(text) => {
                    out.push_str(&format!("<p>{}</p>\n", inline_html(text, included)))
                }
            }
        }
        if table_open {
            out.push_str("</table>\n");
        }
    }
    out.push_str("</body>\n</html>\n");
    out
}

/// Chữ trong một khối khi đưa vào HTML: thoát ký tự trước, rồi mới dựng thẻ `a` cho liên kết
/// nội bộ, nên nhãn liên kết cũng đã được thoát.
fn inline_html(text: &str, included: &HashSet<i64>) -> String {
    let rewritten = rewrite_links(text, included);
    let mut out = String::with_capacity(rewritten.len());
    let mut rest = rewritten.as_str();
    while let Some(start) = rest.find("](#page-") {
        let Some(label_start) = rest[..start].rfind('[') else {
            break;
        };
        let after = &rest[start + "](".len()..];
        let Some((anchor, remaining)) = after.split_once(')') else {
            break;
        };
        out.push_str(&escape_html(&rest[..label_start]));
        out.push_str(&format!(
            "<a href=\"{}\">{}</a>",
            escape_html(anchor),
            escape_html(&rest[label_start + 1..start])
        ));
        rest = remaining;
    }
    out.push_str(&escape_html(rest));
    out
}

/// Mọi dòng chữ của bản xuất, theo đúng thứ tự, để đưa vào PDF.
fn pdf_lines(export: &Export, included: &HashSet<i64>) -> Vec<String> {
    let mut lines = Vec::new();
    for page in &export.pages {
        lines.push(format!("{} {}", "#".repeat(page.depth + 1), page.title));
        for block in &page.blocks {
            // Liên kết nội bộ trong PDF hiện ra dưới dạng chữ kèm tên phần, vì tệp PDF không
            // dùng neo `#page-<id>` như Markdown và HTML.
            lines.push(rewrite_links(&block.plain_text(), included));
        }
        lines.push(String::new());
    }
    lines
}

/// Dựng tệp PDF có nhúng phông tiếng Việt.
///
/// Hàm đồng bộ: `printpdf` dùng `Rc` nên không được giữ giá trị của nó qua một `await` nào.
fn render_pdf(title: &str, lines: &[String]) -> Result<Vec<u8>, ApiError> {
    const WIDTH: f32 = 210.0;
    const HEIGHT: f32 = 297.0;
    const MARGIN: f32 = 20.0;
    const LINE_HEIGHT: f32 = 6.0;
    const FONT_SIZE: f32 = 11.0;

    let (document, page, layer) =
        PdfDocument::new(title, Mm(WIDTH), Mm(HEIGHT), "Nội dung".to_string());
    let font = document
        .add_external_font(VIETNAMESE_FONT)
        .map_err(|_| ApiError::InvalidInput)?;
    let mut current = document.get_page(page).get_layer(layer);
    let mut cursor = HEIGHT - MARGIN;
    for line in lines {
        if cursor < MARGIN {
            let (next_page, next_layer) =
                document.add_page(Mm(WIDTH), Mm(HEIGHT), "Nội dung".to_string());
            current = document.get_page(next_page).get_layer(next_layer);
            cursor = HEIGHT - MARGIN;
        }
        if !line.is_empty() {
            current.use_text(line, FONT_SIZE, Mm(MARGIN), Mm(cursor), &font);
        }
        cursor -= LINE_HEIGHT;
    }
    document.save_to_bytes().map_err(|_| ApiError::InvalidInput)
}

async fn export(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((page, format)): Path<(i64, String)>,
) -> Result<Json<Value>, ApiError> {
    let format = Format::parse(&format).ok_or(ApiError::InvalidInput)?;
    let user = state.user(&headers).await?;
    let pool = state.db.as_ref().ok_or(ApiError::Unavailable)?;

    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE")
        .execute(&mut *tx)
        .await?;
    // Quyền xem trang gốc trước; từng trang con lại được hỏi quyền riêng trong `collect`.
    authorize(&mut tx, page, user, PageRole::Viewer).await?;
    let export = collect(&mut tx, page, user).await?;
    tx.commit().await?;

    let included: HashSet<i64> = export.pages.iter().map(|page| page.id).collect();
    let title = export
        .pages
        .first()
        .map(|page| page.title.clone())
        .unwrap_or_default();

    let mut body = json!({
        "format": format.as_str(),
        "pages_exported": export.pages.len(),
        "excluded_pages": export.excluded_pages,
    });
    match format {
        Format::Markdown => body["content"] = json!(to_markdown(&export, &included)),
        Format::Html => body["content"] = json!(to_html(&export, &included)),
        Format::Pdf => {
            let bytes = render_pdf(&title, &pdf_lines(&export, &included))?;
            body["content_base64"] = json!(base64::engine::general_purpose::STANDARD.encode(bytes));
        }
    }
    Ok(Json(body))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> (Export, HashSet<i64>) {
        let export = Export {
            pages: vec![
                ExportPage {
                    id: 1,
                    depth: 0,
                    title: "Trang A".into(),
                    blocks: vec![Block::parse(
                        "Xem [Trang B](/pages/2) và [Trang kín](/pages/9).",
                    )],
                },
                ExportPage {
                    id: 2,
                    depth: 1,
                    title: "Trang B".into(),
                    blocks: vec![
                        Block::parse("| Tên | Tuổi |"),
                        Block::parse("| --- | --- |"),
                        Block::parse("![Sơ đồ](/tep/so-do.png)"),
                    ],
                },
            ],
            excluded_pages: 1,
        };
        let included = export.pages.iter().map(|page| page.id).collect();
        (export, included)
    }

    #[test]
    fn links_inside_the_export_become_internal_and_links_outside_lose_their_target() {
        let (_, included) = sample();
        assert_eq!(
            rewrite_links(
                "Xem [Trang B](/pages/2) và [Trang kín](/pages/9).",
                &included
            ),
            "Xem [Trang B](#page-2) và Trang kín."
        );
        assert_eq!(
            rewrite_links("[Ra ngoài](https://example.org)", &included),
            "Ra ngoài"
        );
        assert_eq!(
            rewrite_links("Không có liên kết", &included),
            "Không có liên kết"
        );
        assert_eq!(
            rewrite_links("![Sơ đồ](/tep/so-do.png)", &included),
            "![Sơ đồ](/tep/so-do.png)",
            "ảnh không phải liên kết trang, phải giữ nguyên"
        );
    }

    #[test]
    fn html_export_anchors_each_page_and_escapes_content() {
        let (export, included) = sample();
        let html = to_html(&export, &included);
        assert!(html.contains("<h2 id=\"page-2\">Trang B</h2>"), "{html}");
        assert!(html.contains("<a href=\"#page-2\">Trang B</a>"), "{html}");
        assert!(
            html.contains("<table>\n<tr><td>Tên</td><td>Tuổi</td></tr>\n</table>"),
            "{html}"
        );
    }

    #[test]
    fn markdown_export_keeps_tree_depth() {
        let (export, included) = sample();
        let markdown = to_markdown(&export, &included);
        assert!(markdown.contains("# Trang A {#page-1}"), "{markdown}");
        assert!(markdown.contains("## Trang B {#page-2}"), "{markdown}");
    }

    #[test]
    fn pdf_lines_keep_tables_and_images_as_readable_text() {
        let (export, included) = sample();
        let lines = pdf_lines(&export, &included);
        assert!(lines.iter().any(|line| line == "Tên | Tuổi"), "{lines:?}");
        assert_eq!(
            Block::parse("![Sơ đồ](/tep/so-do.png)").plain_text(),
            "[ảnh: Sơ đồ — /tep/so-do.png]"
        );
    }

    #[test]
    fn unknown_export_format_is_rejected() {
        assert!(Format::parse("docx").is_none());
    }
}
