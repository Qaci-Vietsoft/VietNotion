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
use printpdf::{
    Mm, Op, ParsedFont, PdfDocument, PdfFontHandle, PdfPage, PdfSaveOptions, Point, Pt, TextItem,
};
use serde_json::{json, Value};
use sqlx::PgConnection;

use crate::permissions::{authorize, PageRole};
use crate::search_data::blocks::{
    self, blocks_json_sql, escape_html, safe_url, tree, Block, Group, Node, StoredBlock,
};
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
    blocks: Vec<Node>,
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
    /// Khối của trang **kèm kiểu và thuộc tính**, đã sắp theo `(position, id)`.
    blocks: sqlx::types::Json<Vec<StoredBlock>>,
}

/// Gom cây trang, **lọc quyền từng trang** bằng hàm kiểm quyền dùng chung.
async fn collect(db: &mut PgConnection, root: i64, user: i64) -> Result<Export, ApiError> {
    let rows: Vec<TreeRow> = sqlx::query_as(&format!(
        "WITH RECURSIVE tree AS (
             SELECT id, parent_id, title, 0 AS depth FROM pages WHERE id = $1
             UNION ALL
             SELECT p.id, p.parent_id, p.title, t.depth + 1
               FROM pages p JOIN tree t ON p.parent_id = t.id
              WHERE t.depth < $3 AND p.deleted_at IS NULL
         )
         SELECT t.id, t.parent_id, t.title,
                effective_role(t.id, $2) IS NOT NULL AS visible,
                CASE WHEN effective_role(t.id, $2) IS NOT NULL
                     THEN {} ELSE '[]'::jsonb END AS blocks
           FROM tree t ORDER BY t.id",
        blocks_json_sql("t.id")
    ))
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
            blocks: tree(&row.blocks),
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
        // Đúng bộ chuyển khối → Markdown mà tìm kiếm dùng.
        let body = blocks::markdown(&page.blocks, &|text| rewrite_links(text, included));
        if !body.is_empty() {
            out.push_str(&body);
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
        nodes_html(&mut out, &page.blocks, included);
    }
    out.push_str("</body>\n</html>\n");
    out
}

fn group_open(group: Group) -> &'static str {
    match group {
        Group::None => "",
        Group::Bulleted => "<ul>\n",
        Group::Numbered => "<ol>\n",
        Group::Table => "<table>\n",
    }
}

fn group_close(group: Group) -> &'static str {
    match group {
        Group::None => "",
        Group::Bulleted => "</ul>\n",
        Group::Numbered => "</ol>\n",
        Group::Table => "</table>\n",
    }
}

/// Một dãy khối anh em thành HTML: mục danh sách liền nhau chung một `<ul>`/`<ol>`, hàng bảng
/// liền nhau chung một `<table>`; khối con nằm trong `<li>` hoặc trong `<details>` của cha.
fn nodes_html(out: &mut String, nodes: &[Node], included: &HashSet<i64>) {
    let numbers = blocks::numbering(nodes);
    let mut group = Group::None;
    for (index, (node, number)) in nodes.iter().zip(numbers).enumerate() {
        let wanted = node.block.group();
        if wanted != group {
            out.push_str(group_close(group));
            if wanted == Group::Numbered && number > 1 {
                out.push_str(&format!("<ol start=\"{number}\">\n"));
            } else {
                out.push_str(group_open(wanted));
            }
            group = wanted;
        }
        // Hàng bảng đứng ngay trên hàng gạch là hàng tiêu đề.
        let header = matches!(
            nodes.get(index + 1).map(|next| &next.block),
            Some(Block::TableSeparator(_))
        );
        let (open, close) = block_html(&node.block, header, included);
        out.push_str(&open);
        if !node.children.is_empty() {
            if wanted != Group::None || matches!(node.block, Block::Toggle { .. }) {
                out.push('\n');
            }
            nodes_html(out, &node.children, included);
        }
        out.push_str(&close);
    }
    out.push_str(group_close(group));
}

/// Một khối thành HTML thật: thẻ đúng nghĩa cho từng loại, chữ đã thoát ký tự. Trả về phần mở
/// và phần đóng, để khối con (nếu có) nằm giữa.
///
/// Thẻ bao của danh sách và bảng do [`nodes_html`] lo, nên ở đây chỉ có `li` và `tr`.
fn block_html(block: &Block, header: bool, included: &HashSet<i64>) -> (String, String) {
    let inline = |text: &str| inline_html(text, included);
    let whole = |html: String| (html, String::new());
    match block {
        Block::Paragraph(text) => whole(format!("<p>{}</p>\n", inline(text))),
        Block::Heading { level, text } => whole(format!("<h{level}>{}</h{level}>\n", inline(text))),
        Block::BulletedList(text) | Block::NumberedList { text, .. } => {
            (format!("<li>{}", inline(text)), "</li>\n".into())
        }
        Block::Todo { checked, text } => {
            let checked = if *checked { " checked" } else { "" };
            (
                format!(
                    "<li class=\"todo\"><input type=\"checkbox\" disabled{checked}> {}",
                    inline(text)
                ),
                "</li>\n".into(),
            )
        }
        Block::Toggle { collapsed, text } => {
            let open = if *collapsed { "" } else { " open" };
            (
                format!("<details{open}><summary>{}</summary>", inline(text)),
                "</details>\n".into(),
            )
        }
        Block::Quote(text) => whole(format!(
            "<blockquote><p>{}</p></blockquote>\n",
            inline(text)
        )),
        // Mã nguồn không qua bước viết lại liên kết: trong mã, `[a](b)` là mã, không phải liên kết.
        Block::Code { language, text } => whole(format!(
            "<pre><code class=\"language-{}\">{}</code></pre>\n",
            escape_html(language),
            escape_html(text)
        )),
        Block::Divider => whole("<hr>\n".to_string()),
        Block::Image {
            alt,
            source,
            caption,
            extracted,
        } => {
            let image = format!(
                "<img src=\"{}\" alt=\"{}\">",
                escape_html(safe_url(source)),
                escape_html(alt)
            );
            let mut html = if caption.is_empty() {
                format!("{image}\n")
            } else {
                format!(
                    "<figure>{image}<figcaption>{}</figcaption></figure>\n",
                    escape_html(caption)
                )
            };
            push_extracted(&mut html, extracted);
            whole(html)
        }
        Block::TableRow(cells) => {
            let tag = if header { "th" } else { "td" };
            let mut row = String::from("<tr>");
            for cell in cells {
                row.push_str(&format!("<{tag}>{}</{tag}>", inline(cell)));
            }
            row.push_str("</tr>\n");
            whole(row)
        }
        // Hàng gạch ngang chỉ có nghĩa trong Markdown; trong HTML nó không thành hàng nào.
        Block::TableSeparator(_) => whole(String::new()),
        // MathML: trình duyệt dựng công thức mà tệp xuất không cần script hay phông ngoài. LaTeX
        // không dựng được thì giữ nguyên văn (đã thoát HTML) để không mất chữ.
        Block::Math(latex) => whole(match crate::pages::math::to_mathml(latex) {
            Ok(mathml) => format!("<div class=\"math\">{mathml}</div>\n"),
            Err(_) => format!(
                "<div class=\"math math-error\"><code>{}</code></div>\n",
                escape_html(latex)
            ),
        }),
        Block::Callout { level, text } => whole(format!(
            "<aside class=\"callout callout-{}\"><p>{}</p></aside>\n",
            escape_html(level),
            inline(text)
        )),
        Block::Embed { label, source } => whole(format!(
            "<p class=\"embed\"><a href=\"{}\">{}</a></p>\n",
            escape_html(safe_url(source)),
            escape_html(label)
        )),
        Block::Attachment {
            name,
            source,
            extracted,
        } => {
            let mut html = format!(
                "<p class=\"attachment\"><a href=\"{}\">{}</a></p>\n",
                escape_html(safe_url(source)),
                escape_html(name)
            );
            push_extracted(&mut html, extracted);
            whole(html)
        }
    }
}

/// Chữ lấy từ bên trong ảnh/tệp (xem [`blocks::media_text`]), nếu có.
fn push_extracted(html: &mut String, extracted: &Option<String>) {
    if let Some(text) = extracted.as_deref().filter(|text| !text.trim().is_empty()) {
        html.push_str(&format!(
            "<p class=\"extracted\">{}</p>\n",
            escape_html(text.trim())
        ));
    }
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

/// Một dòng của tệp PDF: chữ, cỡ chữ và độ thụt.
#[derive(Debug, Clone, PartialEq)]
struct PdfLine {
    text: String,
    size: f32,
    indent: usize,
}

const BODY_SIZE: f32 = 11.0;

/// Cỡ chữ của tiêu đề theo cấp: tiêu đề to hơn hẳn chữ thường, cấp càng cao càng to.
fn heading_size(level: usize) -> f32 {
    match level {
        1 => 20.0,
        2 => 16.0,
        3 => 14.0,
        _ => 12.5,
    }
}

/// Mọi dòng chữ của bản xuất, theo đúng thứ tự, để đưa vào PDF.
fn pdf_lines(export: &Export, included: &HashSet<i64>) -> Vec<PdfLine> {
    let mut lines = Vec::new();
    for page in &export.pages {
        lines.push(PdfLine {
            text: page.title.clone(),
            size: heading_size(page.depth + 1),
            indent: 0,
        });
        nodes_pdf(&mut lines, &page.blocks, 0, included);
        lines.push(PdfLine {
            text: String::new(),
            size: BODY_SIZE,
            indent: 0,
        });
    }
    lines
}

fn nodes_pdf(lines: &mut Vec<PdfLine>, nodes: &[Node], indent: usize, included: &HashSet<i64>) {
    for (node, number) in nodes.iter().zip(blocks::numbering(nodes)) {
        let size = match node.block {
            Block::Heading { level, .. } => heading_size(level),
            _ => BODY_SIZE,
        };
        // Liên kết nội bộ trong PDF hiện ra dưới dạng chữ, vì tệp PDF không dùng neo
        // `#page-<id>` như Markdown và HTML.
        let text = match &node.block {
            // Công thức thành chữ Unicode đọc được (`x²`, `α`, `(a)/(b)`) thay vì LaTeX thô.
            Block::Math(latex) => crate::pages::math::to_text(latex),
            block => block.plain_text(number, &|text| rewrite_links(text, included)),
        };
        // Khối mã và công thức nhiều dòng: mỗi dòng là một dòng chữ trong tệp PDF.
        lines.extend(text.split('\n').map(|line| PdfLine {
            text: line.to_string(),
            size,
            indent,
        }));
        nodes_pdf(lines, &node.children, indent + 1, included);
    }
}

/// Dựng tệp PDF có nhúng phông tiếng Việt.
fn render_pdf(title: &str, lines: &[PdfLine]) -> Result<Vec<u8>, ApiError> {
    const WIDTH: f32 = 210.0;
    const HEIGHT: f32 = 297.0;
    const MARGIN: f32 = 20.0;
    const INDENT: f32 = 6.0;
    /// Một điểm chữ tính ra milimét, để khoảng dòng giãn theo cỡ chữ.
    const PT_TO_MM: f32 = 0.3528;

    let font = ParsedFont::from_bytes(VIETNAMESE_FONT, 0, &mut Vec::new())
        .ok_or(ApiError::InvalidInput)?;
    let mut document = PdfDocument::new(title);
    let font_id = document.add_font(&font);

    let mut pages: Vec<PdfPage> = Vec::new();
    let mut ops: Vec<Op> = Vec::new();
    let mut cursor = HEIGHT - MARGIN;
    for line in lines {
        let height = line.size * PT_TO_MM * 1.5;
        if cursor - height < MARGIN {
            pages.push(PdfPage::new(Mm(WIDTH), Mm(HEIGHT), std::mem::take(&mut ops)));
            cursor = HEIGHT - MARGIN;
        }
        cursor -= height;
        if !line.text.is_empty() {
            let x = MARGIN + INDENT * line.indent as f32;
            // Mỗi dòng một đoạn văn bản riêng: `SetTextCursor` là dịch tương đối trong đoạn,
            // còn ngay sau `StartTextSection` thì là vị trí tuyệt đối trên trang.
            ops.push(Op::StartTextSection);
            ops.push(Op::SetFont {
                font: PdfFontHandle::External(font_id.clone()),
                size: Pt(line.size),
            });
            ops.push(Op::SetTextCursor {
                pos: Point::new(Mm(x), Mm(cursor)),
            });
            ops.push(Op::ShowText {
                items: vec![TextItem::Text(line.text.clone())],
            });
            ops.push(Op::EndTextSection);
        }
    }
    pages.push(PdfPage::new(Mm(WIDTH), Mm(HEIGHT), ops));
    // Không nén và không tối ưu: giữ nguyên hành vi của bản printpdf cũ (phông nhúng đủ, dãy mã
    // hình đọc thẳng được trong tệp) để bản xuất kiểm lại được từng chữ có dấu.
    let options = PdfSaveOptions {
        optimize: false,
        ..PdfSaveOptions::default()
    };
    Ok(document
        .with_pages(pages)
        .save(&options, &mut Vec::new()))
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
    blocks: sqlx::types::Json<Vec<StoredBlock>>,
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
                {blocks} AS blocks,
                {cells} AS cells
           FROM pages p
          WHERE p.workspace_id = $1 AND p.deleted_at IS NULL AND p.is_template = false
          ORDER BY p.id",
        blocks = blocks_json_sql("p.id"),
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
        // Cùng bộ chuyển khối → Markdown với bản xuất từng trang, nên kiểu khối, danh sách lồng
        // và thứ tự theo vị trí giữ nguyên; chỉ khác cách viết lại liên kết sang đường dẫn tương đối.
        let mut body = blocks::markdown(&blocks::tree(&page.row.blocks), &|text| {
            rewrite_links_with(text, |id| paths.get(&id).map(|to| relative(&page.path, to)))
        });
        for (id, file) in &files {
            body = body.replace(&format!("/api/attachments/{id}"), &relative(&page.path, file));
        }
        if !body.is_empty() {
            text.push_str(&body);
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
    use serde_json::json;

    fn stored(id: i64, block_type: &str, content: &str, props: Value) -> StoredBlock {
        StoredBlock {
            id,
            parent_block_id: None,
            block_type: block_type.into(),
            content: content.into(),
            props,
        }
    }

    /// Khối dựng như cơ sở dữ liệu giữ: kiểu và thuộc tính, không phải chữ đã đánh dấu sẵn.
    fn sample() -> (Export, HashSet<i64>) {
        let export = Export {
            pages: vec![
                ExportPage {
                    id: 1,
                    depth: 0,
                    title: "Trang A".into(),
                    blocks: tree(&[
                        stored(
                            1,
                            "paragraph",
                            "Xem [Trang B](/pages/2) và [Trang kín](/pages/9).",
                            json!({}),
                        ),
                        stored(2, "heading", "Mục tiêu", json!({"level": 2})),
                        stored(3, "todo", "Việc đã xong", json!({"checked": true})),
                        stored(4, "todo", "Việc <chưa> làm", json!({"checked": false})),
                        stored(5, "numbered_list", "Một", json!({})),
                        stored(6, "numbered_list", "Hai", json!({})),
                        stored(7, "code", "if a < b {}", json!({"language": "rust"})),
                    ]),
                },
                ExportPage {
                    id: 2,
                    depth: 1,
                    title: "Trang B".into(),
                    blocks: tree(&[
                        stored(8, "table", "| Tên | Tuổi |", json!({"row": 0})),
                        stored(9, "table", "| --- | --- |", json!({"separator": true})),
                        stored(10, "image", "![Sơ đồ](/tep/so-do.png)", json!({})),
                    ]),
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
        assert!(html.contains("<h2>Mục tiêu</h2>"), "{html}");
        assert!(
            html.contains(
                "<ul>\n<li class=\"todo\"><input type=\"checkbox\" disabled checked> Việc đã xong</li>\n\
                 <li class=\"todo\"><input type=\"checkbox\" disabled> Việc &lt;chưa&gt; làm</li>\n</ul>"
            ),
            "{html}"
        );
        assert!(
            html.contains("<ol>\n<li>Một</li>\n<li>Hai</li>\n</ol>"),
            "{html}"
        );
        assert!(
            html.contains("<pre><code class=\"language-rust\">if a &lt; b {}</code></pre>"),
            "{html}"
        );
        assert!(
            html.contains("<table>\n<tr><th>Tên</th><th>Tuổi</th></tr>\n</table>"),
            "{html}"
        );
    }

    #[test]
    fn markdown_export_keeps_tree_depth() {
        let (export, included) = sample();
        let markdown = to_markdown(&export, &included);
        assert!(markdown.contains("# Trang A {#page-1}"), "{markdown}");
        assert!(markdown.contains("## Trang B {#page-2}"), "{markdown}");
        assert!(
            markdown.contains(
                "## Mục tiêu\n\n- [x] Việc đã xong\n- [ ] Việc <chưa> làm\n\n1. Một\n2. Hai"
            ),
            "{markdown}"
        );
        assert!(markdown.contains("```rust\nif a < b {}\n```"), "{markdown}");
    }

    fn math_export(latex: &str) -> Export {
        Export {
            pages: vec![ExportPage {
                id: 1,
                depth: 0,
                title: "Toán".into(),
                blocks: tree(&[stored(1, "math", latex, json!({}))]),
            }],
            excluded_pages: 0,
        }
    }

    #[test]
    fn html_export_renders_math_as_mathml_and_keeps_broken_latex_as_text() {
        let included: HashSet<i64> = [1].into();
        let html = to_html(&math_export(r"\frac{a}{b} < c"), &included);
        assert!(html.contains("<math"), "{html}");
        assert!(html.contains("<mfrac"), "{html}");
        assert!(!html.contains("$$"), "{html}");
        // LaTeX hỏng không làm vỡ tệp: giữ nguyên văn, đã thoát HTML.
        let broken = to_html(&math_export(r"\frac{a}{b < c"), &included);
        assert!(broken.contains("math-error"), "{broken}");
        assert!(broken.contains("&lt; c"), "{broken}");
    }

    #[test]
    fn pdf_font_has_the_math_glyphs_the_converter_emits() {
        let face = ttf_parser::Face::parse(VIETNAMESE_FONT, 0).unwrap();
        let sample = "αβγπΩ∑∏∫∞∂≤≥≠≈√×·±→⇒∈∪∩⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻ⁿ₀₁₂₃₄₅₆₇₈₉₊₋ₓ";
        let missing: Vec<char> = sample
            .chars()
            .filter(|c| face.glyph_index(*c).is_none())
            .collect();
        assert!(missing.is_empty(), "phông thiếu: {missing:?}");
    }

    #[test]
    fn pdf_lines_show_math_as_readable_unicode() {
        let included: HashSet<i64> = [1].into();
        let lines = pdf_lines(&math_export(r"E = mc^2 + \frac{\alpha}{2}"), &included);
        let texts: Vec<&str> = lines.iter().map(|line| line.text.as_str()).collect();
        assert!(texts.contains(&"E = mc² + (α)/(2)"), "{texts:?}");
    }

    #[test]
    fn pdf_file_carries_the_math_glyphs_through_printpdf() {
        let included: HashSet<i64> = [1].into();
        let lines = pdf_lines(&math_export(r"E = mc^2 + \frac{\alpha}{2}"), &included);
        let bytes = render_pdf("Toán", &lines).unwrap();
        assert!(bytes.starts_with(b"%PDF"));
        // Dãy mã hình của công thức đã đổi sang chữ Unicode có nguyên trong tệp PDF.
        let face = ttf_parser::Face::parse(VIETNAMESE_FONT, 0).unwrap();
        let expected: String = "mc² + (α)/(2)"
            .chars()
            .map(|c| format!("{:04X}", face.glyph_index(c).unwrap().0))
            .collect();
        let haystack = String::from_utf8_lossy(&bytes).to_uppercase();
        assert!(haystack.contains(&expected), "thiếu dãy mã hình {expected}");
    }

    #[test]
    fn pdf_lines_keep_tables_and_images_as_readable_text() {
        let (export, included) = sample();
        let lines = pdf_lines(&export, &included);
        let texts: Vec<&str> = lines.iter().map(|line| line.text.as_str()).collect();
        assert!(texts.contains(&"Tên | Tuổi"), "{texts:?}");
        assert!(
            texts.contains(&"[ảnh: Sơ đồ — /tep/so-do.png]"),
            "{texts:?}"
        );
    }

    #[test]
    fn pdf_lines_set_headings_apart_and_mark_todos() {
        let (export, included) = sample();
        let lines = pdf_lines(&export, &included);
        let line = |text: &str| {
            lines
                .iter()
                .find(|line| line.text == text)
                .unwrap_or_else(|| panic!("thiếu {text}: {lines:?}"))
        };
        assert!(line("Mục tiêu").size > line("☑ Việc đã xong").size);
        assert!(line("Trang A").size > line("Mục tiêu").size);
        assert_eq!(line("☐ Việc <chưa> làm").size, BODY_SIZE);
        assert!(lines.iter().any(|line| line.text == "1. Một"));
        // Dấu ô vuông và dấu chấm đầu dòng có hình trong phông nhúng, không thành ô trống.
        let face = ttf_parser::Face::parse(VIETNAMESE_FONT, 0).unwrap();
        for symbol in ['☑', '☐', '•', '▸', '│', '─'] {
            assert!(face.glyph_index(symbol).is_some(), "phông thiếu {symbol}");
        }
    }

    #[test]
    fn unknown_export_format_is_rejected() {
        assert!(Format::parse("docx").is_none());
    }
}

/// Bản chụp một trang để xuất bản công khai: chỉ trang này (không kèm trang con), HTML không có ảnh
/// (ảnh nằm sau quyền đăng nhập nên người ngoài không tải được), và chữ thuần để kiểm tra PII.
pub(crate) struct Snapshot {
    pub title: String,
    pub body_html: String,
    pub text: String,
    /// Markdown của trang (cùng bộ chuyển với bản xuất), cho cổng MCP.
    pub markdown: String,
}

/// Bỏ mọi thẻ `<img ...>`.
fn strip_images(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(start) = rest.find("<img") {
        out.push_str(&rest[..start]);
        match rest[start..].find('>') {
            Some(end) => rest = &rest[start + end + 1..],
            None => return out,
        }
    }
    out.push_str(rest);
    out
}

pub(crate) async fn snapshot(db: &mut PgConnection, page: i64, user: i64) -> Result<Snapshot, ApiError> {
    let export = collect(db, page, user).await?;
    let root = export.pages.into_iter().next().ok_or(ApiError::NotFound)?;
    let single = Export { pages: vec![root], excluded_pages: 0 };
    let included: HashSet<i64> = single.pages.iter().map(|page| page.id).collect();
    let html = to_html(&single, &included);
    let body = html
        .split_once("<body>\n")
        .and_then(|(_, rest)| rest.rsplit_once("</body>"))
        .map(|(inside, _)| inside.to_string())
        .unwrap_or_default();
    let root = &single.pages[0];
    Ok(Snapshot {
        title: root.title.clone(),
        body_html: strip_images(&body),
        text: format!("{}\n{}", root.title, blocks::searchable_text(&root.blocks)),
        markdown: to_markdown(&single, &included),
    })
}

#[cfg(test)]
mod snapshot_tests {
    use super::strip_images;

    #[test]
    fn images_are_dropped_but_text_around_them_stays() {
        assert_eq!(strip_images("<p>a <img src=\"/api/attachments/3\" alt=\"x\"> b</p>"), "<p>a  b</p>");
        assert_eq!(strip_images("<p>không có ảnh</p>"), "<p>không có ảnh</p>");
        assert_eq!(strip_images("<img src=1><img src=2>"), "");
    }
}
