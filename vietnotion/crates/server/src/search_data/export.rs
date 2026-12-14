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

use std::io::Write as _;

use axum::{
    extract::{Path, State},
    http::{header, HeaderMap},
    response::{IntoResponse, Response},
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
    Router::new()
        .route("/api/pages/:page/export/:format", get(export))
        .route("/api/workspaces/:workspace/export", get(export_workspace))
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
              WHERE t.depth < $3 AND p.deleted_at IS NULL
         )
         SELECT t.id, t.parent_id, t.title,
                effective_role(t.id, $2) IS NOT NULL AS visible,
                -- Theo vị trí, không theo id: khối chèn lên đầu trang có id lớn hơn nhưng
                -- phải đứng đầu trong bản xuất.
                ARRAY(SELECT b.content FROM page_blocks b
                       WHERE b.page_id = t.id ORDER BY b.position, b.id) AS blocks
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
    rewrite_links_with(text, |page| {
        included.contains(&page).then(|| format!("#page-{page}"))
    })
}

/// Như [`rewrite_links`], nhưng nơi đến của liên kết trang do `target` quyết (bản xuất nhiều
/// tệp trỏ tới tệp `.md` của trang thay vì một mỏ neo trong cùng tệp).
fn rewrite_links_with(text: &str, target: impl Fn(i64) -> Option<String>) -> String {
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
        let Some((link, after_link)) = after_label.split_once(')') else {
            output.push('[');
            rest = &candidate[1..];
            continue;
        };
        match link
            .strip_prefix("/pages/")
            .and_then(|id| id.parse().ok())
            .and_then(&target)
        {
            Some(destination) => output.push_str(&format!("[{label}]({destination})")),
            // Liên kết tới trang không có trong bản xuất — hoặc tới chỗ nào khác — chỉ còn chữ.
            None => output.push_str(label),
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

// ---------------------------------------------------------------------------------------------
// Xuất toàn bộ không gian (NOT-14.1, X-1)
// ---------------------------------------------------------------------------------------------

/// Thư mục chứa tệp đính kèm trong tệp nén.
const ATTACHMENT_DIR: &str = "_tep_dinh_kem";

/// Một trang của không gian, đọc kèm kết luận quyền của người xuất.
#[derive(sqlx::FromRow)]
struct WorkspaceRow {
    id: i64,
    parent_id: Option<i64>,
    title: String,
    visible: bool,
    blocks: Vec<String>,
    /// Ô của hàng bảng dữ liệu ("Tên: giá trị · …"); `None` với trang thường.
    cells: Option<String>,
}

/// Tên tệp an toàn trên mọi hệ điều hành, vẫn giữ dấu tiếng Việt.
fn file_name(title: &str) -> String {
    let cleaned: String = title
        .chars()
        .map(|c| {
            if c.is_control() || "/\\:*?\"<>|".contains(c) {
                '-'
            } else {
                c
            }
        })
        .collect();
    let cleaned = cleaned.trim().trim_matches('.').trim();
    let cut: String = cleaned.chars().take(80).collect();
    if cut.is_empty() {
        "Trang không tên".into()
    } else {
        cut
    }
}

/// Đường dẫn tương đối từ tệp `from` tới tệp `to` (cả hai tính từ gốc tệp nén).
fn relative(from: &str, to: &str) -> String {
    let depth = from.matches('/').count();
    let mut out = "../".repeat(depth);
    out.push_str(
        &to.split('/')
            .map(encode_segment)
            .collect::<Vec<_>>()
            .join("/"),
    );
    out
}

/// Mã hoá phần đường dẫn cho liên kết Markdown: dấu cách và ngoặc làm hỏng cú pháp liên kết.
fn encode_segment(segment: &str) -> String {
    segment
        .chars()
        .map(|c| match c {
            ' ' => "%20".to_string(),
            '(' => "%28".to_string(),
            ')' => "%29".to_string(),
            '#' => "%23".to_string(),
            '%' => "%25".to_string(),
            _ => c.to_string(),
        })
        .collect()
}

/// Một trang đã xếp chỗ trong tệp nén.
struct Placed<'a> {
    row: &'a WorkspaceRow,
    /// Đường dẫn tệp `.md` của trang.
    path: String,
    depth: usize,
}

/// Xếp mỗi trang **được xem** vào một tệp: trang con nằm trong thư mục mang tên trang cha.
/// Trang mà người xuất không xem được bị bỏ hẳn, kể cả tên (không thành tên thư mục): trang con
/// xem được của nó được đưa lên dưới tổ tiên gần nhất xem được, hoặc lên gốc.
fn place(rows: &[WorkspaceRow]) -> Vec<Placed<'_>> {
    let by_id: HashMap<i64, &WorkspaceRow> = rows.iter().map(|row| (row.id, row)).collect();
    let visible_parent = |row: &WorkspaceRow| -> Option<i64> {
        let mut cursor = row.parent_id;
        let mut guard = 0;
        while let Some(id) = cursor {
            let parent = by_id.get(&id)?;
            if parent.visible {
                return Some(id);
            }
            cursor = parent.parent_id;
            guard += 1;
            if guard > MAX_DEPTH {
                return None;
            }
        }
        None
    };
    let mut children: HashMap<Option<i64>, Vec<&WorkspaceRow>> = HashMap::new();
    for row in rows.iter().filter(|row| row.visible) {
        children.entry(visible_parent(row)).or_default().push(row);
    }
    let mut placed = Vec::new();
    let mut stack: Vec<(Option<i64>, String, usize)> = vec![(None, String::new(), 0)];
    while let Some((parent, folder, depth)) = stack.pop() {
        let Some(list) = children.get(&parent) else {
            continue;
        };
        let mut taken: HashSet<String> = HashSet::new();
        for row in list {
            let mut name = file_name(&row.title);
            if !taken.insert(name.to_lowercase()) {
                name = format!("{name} ({})", row.id);
                taken.insert(name.to_lowercase());
            }
            let path = format!("{folder}{name}.md");
            stack.push((Some(row.id), format!("{folder}{name}/"), depth + 1));
            placed.push(Placed { row, path, depth });
        }
    }
    placed.sort_by(|a, b| a.path.cmp(&b.path));
    placed
}

/// Gom cả không gian thành một tệp nén: mỗi trang một tệp Markdown theo cây, tệp đính kèm của
/// các trang đó, và `README.md` làm mục lục.
async fn export_workspace(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(workspace): Path<i64>,
) -> Result<Response, ApiError> {
    let user = state.user(&headers).await?;
    let pool = state.db.as_ref().ok_or(ApiError::Unavailable)?;
    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE")
        .execute(&mut *tx)
        .await?;
    // Người ngoài không gian không được biết không gian có tồn tại.
    let name: String = sqlx::query_scalar(
        "SELECT w.name FROM workspaces w
           JOIN workspace_members m ON m.workspace_id = w.id AND m.user_id = $2
          WHERE w.id = $1",
    )
    .bind(workspace)
    .bind(user)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::NotFound)?;

    let rows: Vec<WorkspaceRow> = sqlx::query_as(&format!(
        "SELECT p.id, p.parent_id, p.title,
                effective_role(p.id, $2) IS NOT NULL AS visible,
                ARRAY(SELECT b.content FROM page_blocks b
                       WHERE b.page_id = p.id ORDER BY b.position, b.id) AS blocks,
                {cells} AS cells
           FROM pages p
          WHERE p.workspace_id = $1 AND p.deleted_at IS NULL AND p.is_template = false
          ORDER BY p.id",
        cells = super::retrieval::ROW_CELLS_SQL,
    ))
    .bind(workspace)
    .bind(user)
    .fetch_all(&mut *tx)
    .await?;
    let visible: Vec<i64> = rows
        .iter()
        .filter(|row| row.visible)
        .map(|row| row.id)
        .collect();
    let attachments: Vec<(String, String, Vec<u8>)> = sqlx::query_as(
        "SELECT id::text, filename, bytes FROM attachments WHERE page_id = ANY($1) ORDER BY uploaded_at, id",
    )
    .bind(&visible)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let excluded = rows.len() - visible.len();
    let bytes = build_archive(&name, &rows, &attachments, excluded)?;
    let ascii = "vietnotion-khong-gian.zip";
    let encoded: String = file_name(&name)
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect();
    Ok((
        [
            (header::CONTENT_TYPE, "application/zip".to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{ascii}\"; filename*=UTF-8''{encoded}.zip"),
            ),
            (
                header::HeaderName::from_static("x-excluded-pages"),
                excluded.to_string(),
            ),
        ],
        bytes,
    )
        .into_response())
}

fn build_archive(
    workspace: &str,
    rows: &[WorkspaceRow],
    attachments: &[(String, String, Vec<u8>)],
    excluded: usize,
) -> Result<Vec<u8>, ApiError> {
    let placed = place(rows);
    let paths: HashMap<i64, &str> = placed.iter().map(|p| (p.row.id, p.path.as_str())).collect();
    let files: HashMap<&str, String> = attachments
        .iter()
        .map(|(id, filename, _)| {
            (
                id.as_str(),
                format!("{ATTACHMENT_DIR}/{}-{}", &id[..8], file_name(filename)),
            )
        })
        .collect();

    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let fail = |_| ApiError::Rejected("Không dựng được tệp nén".into());

    for page in &placed {
        let mut text = format!("# {}\n\n", page.row.title);
        if let Some(cells) = page.row.cells.as_deref().filter(|c| !c.is_empty()) {
            for cell in cells.split(" · ") {
                text.push_str(&format!("- {cell}\n"));
            }
            text.push('\n');
        }
        for raw in &page.row.blocks {
            let mut line = rewrite_links_with(&Block::parse(raw).to_markdown(), |id| {
                paths.get(&id).map(|to| relative(&page.path, to))
            });
            for (id, file) in &files {
                line = line.replace(
                    &format!("/api/attachments/{id}"),
                    &relative(&page.path, file),
                );
            }
            text.push_str(&line);
            text.push_str("\n\n");
        }
        zip.start_file(page.path.as_str(), options).map_err(fail)?;
        zip.write_all(text.as_bytes())
            .map_err(|_| ApiError::Rejected("Không ghi được tệp nén".into()))?;
    }
    for (id, _, bytes) in attachments {
        zip.start_file(files[id.as_str()].as_str(), options)
            .map_err(fail)?;
        zip.write_all(bytes)
            .map_err(|_| ApiError::Rejected("Không ghi được tệp nén".into()))?;
    }

    let mut index = format!(
        "# {workspace}\n\nBản xuất toàn bộ không gian từ VietNotion: {} trang, {} tệp đính kèm.\n",
        placed.len(),
        attachments.len()
    );
    if excluded > 0 {
        index.push_str(&format!(
            "\n{excluded} trang không có trong bản xuất vì bạn không có quyền xem.\n"
        ));
    }
    index.push_str("\n## Mục lục\n\n");
    for page in &placed {
        index.push_str(&format!(
            "{}- [{}]({})\n",
            "  ".repeat(page.depth),
            page.row.title,
            relative("README.md", &page.path)
        ));
    }
    zip.start_file("README.md", options).map_err(fail)?;
    zip.write_all(index.as_bytes())
        .map_err(|_| ApiError::Rejected("Không ghi được tệp nén".into()))?;
    Ok(zip.finish().map_err(fail)?.into_inner())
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
