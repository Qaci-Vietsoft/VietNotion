//! Nhập từ Notion, Word, Markdown và CSV vào cấu trúc khối, chạy ở tiến trình nền.
//!
//! Đường đi của một lần nhập:
//!
//! 1. `POST /api/pages/:page/imports` — kiểm quyền **sửa** trang cha bằng hàm kiểm quyền dùng
//!    chung, rồi **đọc và kiểm tệp ngay trong yêu cầu**. Tệp nén độc hại bị từ chối ở đây, nên
//!    nó không bao giờ tới được tiến trình nền và không có trang nào được tạo.
//! 2. Trạng thái việc nhập nằm trong bảng `import_jobs`, không nằm trong phiên trình duyệt:
//!    đóng trình duyệt giữa chừng thì việc nhập vẫn chạy tiếp và tiến độ vẫn xem lại được.
//! 3. Việc ghi trang chạy ở `tokio::spawn`, nên yêu cầu trả về ngay và người dùng tiếp tục dùng
//!    được ứng dụng.
//! 4. CSV dừng ở bước xem trước: chỉ `POST .../confirm` mới ghi, `POST .../cancel` thì không
//!    hàng nào được tạo.
//! 5. Phần không chuyển được không làm hỏng cả lần nhập: nó vào `report.skipped` kèm lý do và
//!    vị trí trong nguồn.

use axum::{
    body::Bytes,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::{PgConnection, PgPool};

use crate::permissions::{authorize, PageRole};
use crate::search_data::archive::{self, ArchiveError};
use crate::{ApiError, AppState};

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route("/api/pages/:page/imports", post(start))
        .route("/api/imports/:job", get(progress))
        .route("/api/imports/:job/confirm", post(confirm))
        .route("/api/imports/:job/cancel", post(cancel))
}

enum ImportError {
    Api(ApiError),
    /// Tệp nén không an toàn: cả tệp bị từ chối, không ghi gì ra đĩa và không tạo trang nào.
    UnsafeArchive(ArchiveError),
    /// Nguồn không có nội dung nào chuyển được.
    NothingToImport,
    /// Định dạng nguồn không nằm trong bốn định dạng đã hỗ trợ.
    UnknownFormat,
    /// Việc nhập không còn ở bước xem trước.
    NotAwaitingPreview,
    /// Danh sách kiểu cột người dùng sửa không khớp với bản xem trước.
    PreviewMismatch,
}

impl From<ApiError> for ImportError {
    fn from(error: ApiError) -> Self {
        Self::Api(error)
    }
}

impl From<sqlx::Error> for ImportError {
    fn from(error: sqlx::Error) -> Self {
        Self::Api(ApiError::Database(error))
    }
}

impl IntoResponse for ImportError {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            Self::Api(error) => return error.into_response(),
            Self::UnsafeArchive(error) => (StatusCode::BAD_REQUEST, error.reason()),
            Self::NothingToImport => (
                StatusCode::BAD_REQUEST,
                "Nguồn không có nội dung nào chuyển được".to_string(),
            ),
            Self::UnknownFormat => (
                StatusCode::BAD_REQUEST,
                "Chỉ nhập được từ Notion, Word, Markdown và CSV".to_string(),
            ),
            Self::NotAwaitingPreview => (
                StatusCode::CONFLICT,
                "Việc nhập này không còn ở bước xem trước".to_string(),
            ),
            Self::PreviewMismatch => (
                StatusCode::BAD_REQUEST,
                "Danh sách kiểu cột không khớp bản xem trước".to_string(),
            ),
        };
        (status, Json(json!({"error": message}))).into_response()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
    Notion,
    Word,
    Markdown,
    Csv,
}

impl Format {
    fn parse(name: &str) -> Option<Self> {
        match name {
            "notion" => Some(Self::Notion),
            "word" => Some(Self::Word),
            "markdown" => Some(Self::Markdown),
            "csv" => Some(Self::Csv),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Notion => "notion",
            Self::Word => "word",
            Self::Markdown => "markdown",
            Self::Csv => "csv",
        }
    }
}

/// Một trang đã chuyển xong, chờ ghi vào cây trang.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedPage {
    pub title: String,
    /// Vị trí của trang cha trong cùng danh sách; `None` nghĩa là treo thẳng vào trang đích.
    pub parent: Option<usize>,
    pub blocks: Vec<String>,
}

/// Một mục trong nguồn mà hệ thống chưa chuyển được.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skipped {
    /// Vị trí trong nguồn: tên mục trong tệp nén, hoặc tên phần tử trong tài liệu.
    pub location: String,
    pub reason: String,
}

/// Kết quả chuyển một tệp: phần chuyển được và phần không chuyển được.
#[derive(Debug, Default)]
pub struct Parsed {
    pub pages: Vec<ParsedPage>,
    pub skipped: Vec<Skipped>,
}

impl Parsed {
    fn report(&self) -> Value {
        json!({"skipped": self.skipped.iter().map(|item| json!({
            "location": item.location,
            "reason": item.reason,
        })).collect::<Vec<_>>()})
    }
}

// ---------------------------------------------------------------------------------------------
// Chuyển từng định dạng nguồn
// ---------------------------------------------------------------------------------------------

/// Bỏ mã định danh 32 chữ số hex Notion gắn vào cuối mỗi tên tệp.
fn clean_notion_title(stem: &str) -> String {
    let trimmed = stem.trim();
    if let Some((title, id)) = trimmed.rsplit_once(' ') {
        if id.len() == 32 && id.chars().all(|c| c.is_ascii_hexdigit()) {
            return title.trim().to_string();
        }
    }
    trimmed.to_string()
}

/// Chuyển một bản xuất Notion: mỗi `.md` là một trang, thư mục lồng nhau thành trang lồng nhau.
pub fn parse_notion(bytes: &[u8]) -> Result<Parsed, ArchiveError> {
    let entries = archive::open(bytes)?;
    let mut parsed = Parsed::default();
    // Khóa của một trang là đường dẫn đã bỏ đuôi `.md`; trang cha là thư mục chứa nó, mà Notion
    // đặt tên trùng với tệp `.md` của chính trang cha.
    let mut documents: Vec<(String, String)> = Vec::new();
    for entry in &entries {
        let Some(key) = entry.name.strip_suffix(".md") else {
            if !entry.name.ends_with('/') {
                parsed.skipped.push(Skipped {
                    location: entry.name.clone(),
                    reason: "Loại nội dung chưa hỗ trợ, chỉ nhập được trang Markdown".to_string(),
                });
            }
            continue;
        };
        let text = String::from_utf8_lossy(&entry.bytes).to_string();
        documents.push((key.to_string(), text));
    }
    // Trang cha phải đứng trước trang con, nên sắp theo chiều sâu của đường dẫn.
    documents.sort_by_key(|(key, _)| (key.matches('/').count(), key.clone()));

    for (key, text) in &documents {
        let parent = key.rsplit_once('/').and_then(|(directory, _)| {
            documents
                .iter()
                .position(|(candidate, _)| candidate == directory)
        });
        let stem = key.rsplit_once('/').map_or(key.as_str(), |(_, name)| name);
        let heading = text
            .lines()
            .find_map(|line| line.strip_prefix("# "))
            .map(str::trim);
        parsed.pages.push(ParsedPage {
            title: heading
                .map(str::to_string)
                .unwrap_or_else(|| clean_notion_title(stem)),
            parent,
            blocks: markdown_blocks(text, heading.is_some()),
        });
    }
    Ok(parsed)
}

/// Tách một tệp Markdown thành từng khối, bỏ dòng tiêu đề đã dùng làm tên trang.
///
/// Mỗi dòng không trống là một khối, trừ khối mã (```` ``` ````) và công thức (`$$`) nhiều dòng:
/// cả rào được giữ chung một khối để [`markdown_line_block`] nhận ra.
pub(crate) fn markdown_blocks(text: &str, skip_first_heading: bool) -> Vec<String> {
    let mut blocks = Vec::new();
    let mut skipped_heading = !skip_first_heading;
    let mut fence: Option<(&str, Vec<&str>)> = None;
    for line in text.lines() {
        let line = line.trim_end();
        if let Some((marker, lines)) = fence.as_mut() {
            lines.push(line);
            if line.trim() == *marker {
                blocks.push(lines.join("\n"));
                fence = None;
            }
            continue;
        }
        if line.trim().is_empty() {
            continue;
        }
        if !skipped_heading && line.starts_with("# ") {
            skipped_heading = true;
            continue;
        }
        if line.trim_start().starts_with("```") {
            fence = Some(("```", vec![line]));
            continue;
        }
        if line.trim() == "$$" {
            fence = Some(("$$", vec![line]));
            continue;
        }
        blocks.push(line.to_string());
    }
    // Rào không đóng: giữ nguyên các dòng, không mất chữ.
    if let Some((_, lines)) = fence {
        blocks.extend(lines.into_iter().map(str::to_string));
    }
    blocks
}

/// **Phân tích Markdown đi vào**: một khối của tệp nhập → `(block_type, content, props)` để ghi.
///
/// Đây là nơi duy nhất còn đọc dấu Markdown để đoán loại khối, và chỉ dùng lúc nhập. Sau khi
/// ghi, khối đọc ra qua `blocks::Block::from_stored` theo đúng `block_type`/`props`, như mọi khối
/// khác. `content` giữ hình dạng mà trình soạn thảo web viết (`# Tiêu đề`, `- Mục`, `> Trích`),
/// nên trang nhập vào mở trong trình soạn thảo cũng đúng.
///
/// Ảnh Markdown (`![a](url)`) giữ là đoạn văn: khối ảnh phải trỏ vào kho tệp, mà ảnh trong tệp
/// nhập chưa được tải lên đó.
pub fn markdown_line_block(block: &str) -> (&'static str, String, Value) {
    let line = block.trim();
    if let Some(rest) = line.strip_prefix("```") {
        let (info, body) = rest.split_once('\n').unwrap_or((rest, ""));
        let code = body
            .strip_suffix("```")
            .unwrap_or(body)
            .trim_end_matches('\n');
        let language = if info.trim().is_empty() {
            "plain"
        } else {
            info.trim()
        };
        return ("code", code.to_string(), json!({"language": language}));
    }
    if let Some(inner) = line
        .strip_prefix("$$")
        .and_then(|rest| rest.strip_suffix("$$"))
        .filter(|inner| !inner.trim().is_empty())
    {
        return ("math", inner.trim().to_string(), json!({}));
    }
    let hashes = line.chars().take_while(|c| *c == '#').count();
    if (1..=6).contains(&hashes) && line[hashes..].starts_with(' ') {
        return ("heading", line.to_string(), json!({"level": hashes}));
    }
    for (marker, checked) in [("- [x] ", true), ("- [X] ", true), ("- [ ] ", false)] {
        if let Some(text) = line.strip_prefix(marker) {
            return ("todo", format!("- {text}"), json!({"checked": checked}));
        }
    }
    if line == "---" || line == "***" || line == "___" {
        return ("divider", "---".to_string(), json!({}));
    }
    for marker in ["- ", "* ", "+ "] {
        if let Some(text) = line.strip_prefix(marker) {
            return ("bulleted_list", format!("- {text}"), json!({}));
        }
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    if digits > 0 {
        if let Some(text) = line[digits..].strip_prefix(". ") {
            let index: u64 = line[..digits].parse().unwrap_or(1);
            return (
                "numbered_list",
                format!("- {text}"),
                json!({"index": index}),
            );
        }
    }
    if line.starts_with('>') {
        return ("quote", line.to_string(), json!({}));
    }
    if line.starts_with('|') && line.ends_with('|') && line.len() > 1 {
        return ("table", line.to_string(), json!({}));
    }
    ("paragraph", block.to_string(), json!({}))
}

pub fn parse_markdown(bytes: &[u8], source_name: &str) -> Parsed {
    let text = String::from_utf8_lossy(bytes);
    let heading = text
        .lines()
        .find_map(|line| line.strip_prefix("# "))
        .map(str::trim);
    Parsed {
        pages: vec![ParsedPage {
            title: heading
                .map(str::to_string)
                .unwrap_or_else(|| source_name.trim_end_matches(".md").to_string()),
            parent: None,
            blocks: markdown_blocks(&text, heading.is_some()),
        }],
        skipped: Vec::new(),
    }
}

/// Chuyển một tệp Word: tiêu đề, danh sách và bảng thành khối tương ứng.
///
/// `.docx` là một tệp nén, nên nó đi qua đúng bộ mở phòng vệ như bản xuất Notion.
pub fn parse_word(bytes: &[u8], source_name: &str) -> Result<Parsed, ArchiveError> {
    use quick_xml::events::Event;

    let entries = archive::open(bytes)?;
    let Some(document) = entries
        .iter()
        .find(|entry| entry.name == "word/document.xml")
    else {
        return Ok(Parsed {
            pages: Vec::new(),
            skipped: vec![Skipped {
                location: source_name.to_string(),
                reason: "Tệp Word không có word/document.xml".to_string(),
            }],
        });
    };

    let mut reader = quick_xml::Reader::from_reader(document.bytes.as_slice());
    reader.config_mut().trim_text(false);
    let mut blocks: Vec<String> = Vec::new();
    let mut skipped: Vec<Skipped> = Vec::new();
    let mut text = String::new();
    let mut style: Option<String> = None;
    let mut in_list = false;
    let mut in_table = false;
    let mut row: Vec<String> = Vec::new();
    let mut first_row_of_table = true;
    let mut buffer = Vec::new();
    loop {
        match reader.read_event_into(&mut buffer) {
            Ok(Event::Eof) | Err(_) => break,
            Ok(Event::Start(element)) => match element.local_name().as_ref() {
                "tbl" => {
                    in_table = true;
                    first_row_of_table = true;
                }
                "tc" => text.clear(),
                "p" => {
                    if !in_table {
                        text.clear();
                        style = None;
                        in_list = false;
                    }
                }
                "numPr" => in_list = true,
                "drawing" | "object" => skipped.push(Skipped {
                    location: format!(
                        "{source_name}:w:{}",
                        element.local_name().as_ref()
                    ),
                    reason: "Hình vẽ và đối tượng nhúng chưa hỗ trợ".to_string(),
                }),
                _ => {}
            },
            Ok(Event::Empty(element)) => {
                if element.local_name().as_ref() == "pStyle" {
                    style = element
                        .try_get_attribute("w:val")
                        .ok()
                        .flatten()
                        .map(|value| value
                                .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                                .map(|v| v.into_owned())
                                .unwrap_or_default());
                }
                if matches!(element.local_name().as_ref(), "drawing" | "object") {
                    skipped.push(Skipped {
                        location: format!(
                            "{source_name}:w:{}",
                            element.local_name().as_ref()
                        ),
                        reason: "Hình vẽ và đối tượng nhúng chưa hỗ trợ".to_string(),
                    });
                }
            }
            Ok(Event::Text(content)) => {
                text.push_str(&content.xml10_content());
            }
            // quick-xml mới tách thực thể (&amp;, &#233;...) thành sự kiện riêng.
            Ok(Event::GeneralRef(reference)) => match reference.resolve_char_ref() {
                Ok(Some(character)) => text.push(character),
                _ => {
                    if let Some(resolved) = quick_xml::escape::resolve_predefined_entity(&reference)
                    {
                        text.push_str(resolved);
                    }
                }
            },
            Ok(Event::End(element)) => match element.local_name().as_ref() {
                "tc" => row.push(text.trim().to_string()),
                "tr" => {
                    blocks.push(format!("| {} |", row.join(" | ")));
                    if first_row_of_table {
                        blocks.push(format!("| {} |", vec!["---"; row.len().max(1)].join(" | ")));
                        first_row_of_table = false;
                    }
                    row.clear();
                }
                "tbl" => in_table = false,
                "p" if !in_table => {
                    let line = text.trim();
                    if !line.is_empty() {
                        blocks.push(match heading_level(style.as_deref()) {
                            Some(level) => format!("{} {line}", "#".repeat(level)),
                            None if in_list => format!("- {line}"),
                            None => line.to_string(),
                        });
                    }
                    text.clear();
                }
                _ => {}
            },
            Ok(_) => {}
        }
        buffer.clear();
    }

    Ok(Parsed {
        pages: vec![ParsedPage {
            title: source_name.trim_end_matches(".docx").to_string(),
            parent: None,
            blocks,
        }],
        skipped,
    })
}

fn heading_level(style: Option<&str>) -> Option<usize> {
    let style = style?;
    let digits = style
        .strip_prefix("Heading")
        .or(style.strip_prefix("heading"))?;
    digits
        .trim()
        .parse::<usize>()
        .ok()
        .map(|level| level.clamp(1, 6))
}

// ---------------------------------------------------------------------------------------------
// CSV: đoán kiểu cột, cho người dùng sửa, chỉ ghi sau khi xác nhận
// ---------------------------------------------------------------------------------------------

/// Kiểu của một cột CSV. Đoán sai thì người dùng sửa lại ở bước xem trước.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ColumnKind {
    Text,
    Number,
    Date,
}

impl ColumnKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Number => "number",
            Self::Date => "date",
        }
    }

    /// Giá trị một ô sau khi áp kiểu cột.
    ///
    /// Cột chữ giữ nguyên từng ký tự, nên số 0 ở đầu của số điện thoại không mất. Cột số thì
    /// giá trị đi qua kiểu số, và đó chính là chỗ số 0 ở đầu bị mất — lý do đặc tả đòi người
    /// dùng sửa được kiểu cột **trước** khi nhập.
    pub fn render(self, value: &str) -> String {
        match self {
            Self::Text | Self::Date => value.to_string(),
            Self::Number => match value.trim().parse::<f64>() {
                Ok(number) if number.fract() == 0.0 => format!("{number:.0}"),
                Ok(number) => number.to_string(),
                Err(_) => value.to_string(),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Column {
    pub name: String,
    pub kind: ColumnKind,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Table {
    pub columns: Vec<Column>,
    pub rows: Vec<Vec<String>>,
}

fn split_csv_line(line: &str) -> Vec<String> {
    let mut cells = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut characters = line.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '"' if quoted && characters.peek() == Some(&'"') => {
                cell.push('"');
                characters.next();
            }
            '"' => quoted = !quoted,
            ',' if !quoted => cells.push(std::mem::take(&mut cell)),
            other => cell.push(other),
        }
    }
    cells.push(cell);
    cells
        .into_iter()
        .map(|cell| cell.trim().to_string())
        .collect()
}

fn guess_kind(values: &[String]) -> ColumnKind {
    let filled: Vec<&String> = values.iter().filter(|value| !value.is_empty()).collect();
    if filled.is_empty() {
        return ColumnKind::Text;
    }
    if filled.iter().all(|value| is_iso_date(value)) {
        return ColumnKind::Date;
    }
    if filled.iter().all(|value| value.parse::<f64>().is_ok()) {
        return ColumnKind::Number;
    }
    ColumnKind::Text
}

fn is_iso_date(value: &str) -> bool {
    let parts: Vec<&str> = value.split('-').collect();
    parts.len() == 3
        && parts[0].len() == 4
        && parts
            .iter()
            .all(|part| part.chars().all(|c| c.is_ascii_digit()))
}

/// Đọc CSV và đoán kiểu từng cột. Chưa ghi gì — bước ghi là `confirm`.
pub fn parse_csv(bytes: &[u8]) -> Table {
    let text = String::from_utf8_lossy(bytes);
    let mut lines = text.lines().filter(|line| !line.trim().is_empty());
    let Some(header) = lines.next() else {
        return Table::default();
    };
    let names = split_csv_line(header);
    let rows: Vec<Vec<String>> = lines
        .map(|line| {
            let mut cells = split_csv_line(line);
            cells.resize(names.len(), String::new());
            cells
        })
        .collect();
    let columns = names
        .iter()
        .enumerate()
        .map(|(index, name)| {
            let values: Vec<String> = rows.iter().map(|row| row[index].clone()).collect();
            Column {
                name: name.clone(),
                kind: guess_kind(&values),
            }
        })
        .collect();
    Table { columns, rows }
}

/// Dựng khối bảng từ CSV, theo kiểu cột người dùng đã xác nhận.
pub fn csv_blocks(table: &Table, kinds: &[ColumnKind]) -> Vec<String> {
    let mut blocks = vec![
        format!(
            "| {} |",
            table
                .columns
                .iter()
                .map(|column| column.name.clone())
                .collect::<Vec<_>>()
                .join(" | ")
        ),
        format!(
            "| {} |",
            vec!["---"; table.columns.len().max(1)].join(" | ")
        ),
    ];
    for row in &table.rows {
        let cells: Vec<String> = row
            .iter()
            .enumerate()
            .map(|(index, value)| {
                kinds
                    .get(index)
                    .copied()
                    .unwrap_or(ColumnKind::Text)
                    .render(value)
            })
            .collect();
        blocks.push(format!("| {} |", cells.join(" | ")));
    }
    blocks
}

// ---------------------------------------------------------------------------------------------
// Đường HTTP và tiến trình nền
// ---------------------------------------------------------------------------------------------

#[derive(Deserialize)]
struct StartParams {
    format: String,
    name: Option<String>,
}

#[derive(Deserialize, Default)]
struct ConfirmBody {
    /// Kiểu cột người dùng sửa lại; bỏ trống thì dùng đúng kiểu hệ thống đã đoán.
    columns: Option<Vec<ColumnKind>>,
}

async fn start(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(page): Path<i64>,
    Query(params): Query<StartParams>,
    body: Bytes,
) -> Result<(StatusCode, Json<Value>), ImportError> {
    let format = Format::parse(&params.format).ok_or(ImportError::UnknownFormat)?;
    let source_name = params.name.unwrap_or_else(|| "khong-ten".to_string());
    let user = state.user(&headers).await?;
    let pool = state.db.as_ref().ok_or(ApiError::Unavailable)?.clone();

    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE")
        .execute(&mut *tx)
        .await?;
    // Ghi trang con cần quyền sửa trang cha, lấy từ hàm kiểm quyền dùng chung.
    authorize(&mut tx, page, user, PageRole::Editor).await?;
    let workspace: i64 = sqlx::query_scalar("SELECT workspace_id FROM pages WHERE id = $1")
        .bind(page)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;

    // Đọc và kiểm tệp **trước** khi xếp hàng việc nền: tệp nén độc hại bị từ chối ngay, nên
    // không có việc nền nào được tạo và không trang nào được ghi.
    if format == Format::Csv {
        let table = parse_csv(&body);
        if table.columns.is_empty() {
            return Err(ImportError::NothingToImport);
        }
        let preview = json!({
            "columns": table.columns.iter().map(|column| json!({
                "name": column.name,
                "kind": column.kind.as_str(),
            })).collect::<Vec<_>>(),
            "rows": table.rows.len(),
            "sample": table.rows.iter().take(5).collect::<Vec<_>>(),
        });
        let job = insert_job(
            &pool,
            workspace,
            page,
            user,
            format,
            &source_name,
            "pending_preview",
            table.rows.len() as i32,
            Some(&body),
            Some(&preview),
            &json!({"skipped": []}),
        )
        .await?;
        return Ok((
            StatusCode::ACCEPTED,
            Json(json!({
                "id": job,
                "status": "pending_preview",
                "preview": preview,
            })),
        ));
    }

    let parsed = match format {
        Format::Notion => parse_notion(&body).map_err(ImportError::UnsafeArchive)?,
        Format::Word => parse_word(&body, &source_name).map_err(ImportError::UnsafeArchive)?,
        Format::Markdown => parse_markdown(&body, &source_name),
        Format::Csv => unreachable!("CSV đã trả về ở trên"),
    };
    if parsed.pages.is_empty() {
        return Err(ImportError::NothingToImport);
    }

    let job = insert_job(
        &pool,
        workspace,
        page,
        user,
        format,
        &source_name,
        "running",
        parsed.pages.len() as i32,
        None,
        None,
        &parsed.report(),
    )
    .await?;

    // Tiến trình nền: yêu cầu trả về ngay, và việc nhập không phụ thuộc vào trình duyệt còn mở
    // hay không.
    let total = parsed.pages.len();
    tokio::spawn(async move {
        let _ = apply(pool, job, workspace, page, user, parsed.pages).await;
    });

    Ok((
        StatusCode::ACCEPTED,
        Json(json!({"id": job, "status": "running", "total_items": total})),
    ))
}

#[allow(clippy::too_many_arguments)]
async fn insert_job(
    pool: &PgPool,
    workspace: i64,
    parent: i64,
    user: i64,
    format: Format,
    source_name: &str,
    status: &str,
    total: i32,
    payload: Option<&[u8]>,
    preview: Option<&Value>,
    report: &Value,
) -> Result<i64, ImportError> {
    Ok(sqlx::query_scalar(
        "INSERT INTO import_jobs
             (workspace_id, parent_page_id, requested_by, source_format, source_name,
              status, total_items, payload, preview, report)
         VALUES ($1,$2,$3,$4,$5,$6::import_status,$7,$8,$9,$10) RETURNING id",
    )
    .bind(workspace)
    .bind(parent)
    .bind(user)
    .bind(format.as_str())
    .bind(source_name)
    .bind(status)
    .bind(total)
    .bind(payload)
    .bind(preview)
    .bind(report)
    .fetch_one(pool)
    .await?)
}

/// Ghi các trang đã chuyển vào cây trang, cập nhật tiến độ sau từng trang.
async fn apply(
    pool: PgPool,
    job: i64,
    workspace: i64,
    parent: i64,
    user: i64,
    pages: Vec<ParsedPage>,
) -> Result<(), sqlx::Error> {
    let mut created: Vec<i64> = Vec::with_capacity(pages.len());
    for (index, page) in pages.iter().enumerate() {
        let parent_id = page
            .parent
            .and_then(|at| created.get(at).copied())
            .unwrap_or(parent);
        let result: Result<i64, sqlx::Error> = sqlx::query_scalar(
            "INSERT INTO pages (workspace_id, parent_id, title, inherit_permissions, created_by)
             VALUES ($1,$2,$3,true,$4) RETURNING id",
        )
        .bind(workspace)
        .bind(parent_id)
        .bind(&page.title)
        .bind(user)
        .fetch_one(&pool)
        .await;
        let id = match result {
            Ok(id) => id,
            Err(error) => {
                sqlx::query(
                    "UPDATE import_jobs SET status='failed', error=$2, updated_at=now()
                      WHERE id=$1",
                )
                .bind(job)
                .bind(error.to_string())
                .execute(&pool)
                .await?;
                return Err(error);
            }
        };
        created.push(id);
        if !page.blocks.is_empty() {
            // Ghi khối **có kiểu**: bản xuất và tìm kiếm đọc theo `block_type`/`props`, không
            // đoán lại từ chữ.
            let (mut types, mut contents, mut props) = (Vec::new(), Vec::new(), Vec::new());
            for block in &page.blocks {
                let (block_type, content, block_props) = markdown_line_block(block);
                types.push(block_type.to_string());
                contents.push(content);
                props.push(block_props);
            }
            sqlx::query(
                "INSERT INTO page_blocks (page_id, block_type, content, props, position)
                 SELECT $1, t.block_type, t.content, t.props, t.ord - 1
                   FROM unnest($2::text[], $3::text[], $4::jsonb[])
                        WITH ORDINALITY AS t(block_type, content, props, ord)
                 ORDER BY t.ord",
            )
            .bind(id)
            .bind(&types)
            .bind(&contents)
            .bind(&props)
            .execute(&pool)
            .await?;
        }
        sqlx::query("UPDATE import_jobs SET done_items=$2, updated_at=now() WHERE id=$1")
            .bind(job)
            .bind(index as i32 + 1)
            .execute(&pool)
            .await?;
    }
    sqlx::query("UPDATE import_jobs SET status='done', payload=NULL, updated_at=now() WHERE id=$1")
        .bind(job)
        .execute(&pool)
        .await?;
    Ok(())
}

/// Trạng thái và tiến độ của một việc nhập, đọc từ `import_jobs`.
#[derive(sqlx::FromRow)]
struct JobRow {
    status: String,
    total_items: i32,
    done_items: i32,
    report: Value,
    preview: Option<Value>,
    error: Option<String>,
}

/// Một việc nhập còn giữ nội dung tệp, đọc để chạy tiếp sau bước xem trước.
#[derive(sqlx::FromRow)]
struct PendingRow {
    status: String,
    workspace_id: i64,
    parent_page_id: Option<i64>,
    source_name: String,
    payload: Option<Vec<u8>>,
}

/// Tiến độ và báo cáo của một việc nhập, chỉ cho chính người đã yêu cầu.
async fn progress(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(job): Path<i64>,
) -> Result<Json<Value>, ImportError> {
    let user = state.user(&headers).await?;
    let pool = state.db.as_ref().ok_or(ApiError::Unavailable)?;
    let row: Option<JobRow> = sqlx::query_as(
        "SELECT status::text AS status, total_items, done_items, report, preview, error
           FROM import_jobs WHERE id = $1 AND requested_by = $2",
    )
    .bind(job)
    .bind(user)
    .fetch_optional(pool)
    .await?;
    let Some(row) = row else {
        return Err(ApiError::NotFound.into());
    };
    Ok(Json(json!({
        "id": job,
        "status": row.status,
        "total_items": row.total_items,
        "done_items": row.done_items,
        "report": row.report,
        "preview": row.preview,
        "error": row.error,
    })))
}

/// Một việc nhập đang chờ xem trước, đã khóa để sửa trạng thái.
struct PendingJob {
    workspace: i64,
    parent: i64,
    name: String,
    payload: Vec<u8>,
}

async fn lock_pending(
    db: &mut PgConnection,
    job: i64,
    user: i64,
) -> Result<PendingJob, ImportError> {
    let row: Option<PendingRow> = sqlx::query_as(
        "SELECT status::text AS status, workspace_id, parent_page_id, source_name, payload
           FROM import_jobs WHERE id = $1 AND requested_by = $2 FOR UPDATE",
    )
    .bind(job)
    .bind(user)
    .fetch_optional(db)
    .await?;
    match row {
        None => Err(ApiError::NotFound.into()),
        Some(row) if row.status != "pending_preview" => Err(ImportError::NotAwaitingPreview),
        Some(row) => Ok(PendingJob {
            workspace: row.workspace_id,
            parent: row.parent_page_id.ok_or(ApiError::NotFound)?,
            name: row.source_name,
            payload: row.payload.unwrap_or_default(),
        }),
    }
}

/// Xác nhận bản xem trước CSV: chỉ bước này mới tạo hàng.
async fn confirm(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(job): Path<i64>,
    body: Option<Json<ConfirmBody>>,
) -> Result<Json<Value>, ImportError> {
    let user = state.user(&headers).await?;
    let pool = state.db.as_ref().ok_or(ApiError::Unavailable)?.clone();
    let overrides = body.map(|Json(body)| body).unwrap_or_default().columns;

    let mut tx = pool.begin().await?;
    let pending = lock_pending(&mut tx, job, user).await?;
    // Quyền sửa trang cha được kiểm lại ở đây, chứ không tin vào lần kiểm ở bước xem trước.
    authorize(&mut tx, pending.parent, user, PageRole::Editor).await?;

    let table = parse_csv(&pending.payload);
    let kinds: Vec<ColumnKind> = match overrides {
        Some(kinds) if kinds.len() != table.columns.len() => {
            return Err(ImportError::PreviewMismatch)
        }
        Some(kinds) => kinds,
        None => table.columns.iter().map(|column| column.kind).collect(),
    };
    let pages = vec![ParsedPage {
        title: pending.name.trim_end_matches(".csv").to_string(),
        parent: None,
        blocks: csv_blocks(&table, &kinds),
    }];
    sqlx::query("UPDATE import_jobs SET status='running', updated_at=now() WHERE id=$1")
        .bind(job)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    apply(pool, job, pending.workspace, pending.parent, user, pages)
        .await
        .map_err(ApiError::Database)?;
    Ok(Json(json!({"id": job, "status": "done"})))
}

/// Hủy ở bước xem trước: không hàng nào được tạo.
async fn cancel(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(job): Path<i64>,
) -> Result<Json<Value>, ImportError> {
    let user = state.user(&headers).await?;
    let pool = state.db.as_ref().ok_or(ApiError::Unavailable)?;
    let mut tx = pool.begin().await?;
    lock_pending(&mut tx, job, user).await?;
    sqlx::query(
        "UPDATE import_jobs SET status='cancelled', payload=NULL, updated_at=now() WHERE id=$1",
    )
    .bind(job)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({"id": job, "status": "cancelled"})))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notion_titles_lose_the_trailing_identifier() {
        assert_eq!(
            clean_notion_title("Ghi chú họp 0123456789abcdef0123456789abcdef"),
            "Ghi chú họp"
        );
        assert_eq!(clean_notion_title("Ghi chú họp"), "Ghi chú họp");
    }

    #[test]
    fn csv_columns_are_guessed_and_a_text_column_keeps_the_leading_zero() {
        let table = parse_csv("Tên,Số điện thoại,Ngày\nLan,0912345678,2026-12-10\n".as_bytes());
        assert_eq!(table.columns[0].kind, ColumnKind::Text);
        assert_eq!(
            table.columns[1].kind,
            ColumnKind::Number,
            "cột số điện thoại bị đoán là số — đúng cảnh đặc tả nêu"
        );
        assert_eq!(table.columns[2].kind, ColumnKind::Date);
        assert_eq!(ColumnKind::Text.render("0912345678"), "0912345678");
        assert_eq!(ColumnKind::Number.render("0912345678"), "912345678");
    }

    #[test]
    fn quoted_csv_cells_keep_their_commas() {
        assert_eq!(
            split_csv_line("\"Hà Nội, Việt Nam\",2"),
            vec!["Hà Nội, Việt Nam".to_string(), "2".to_string()]
        );
    }

    #[test]
    fn word_heading_styles_become_heading_levels() {
        assert_eq!(heading_level(Some("Heading2")), Some(2));
        assert_eq!(heading_level(Some("Normal")), None);
        assert_eq!(heading_level(None), None);
    }

    #[test]
    fn incoming_markdown_lines_become_typed_blocks() {
        assert_eq!(
            markdown_line_block("## Mục tiêu"),
            ("heading", "## Mục tiêu".to_string(), json!({"level": 2}))
        );
        assert_eq!(
            markdown_line_block("- [x] Đã gửi"),
            ("todo", "- Đã gửi".to_string(), json!({"checked": true}))
        );
        assert_eq!(
            markdown_line_block("3. Bước ba"),
            (
                "numbered_list",
                "- Bước ba".to_string(),
                json!({"index": 3})
            )
        );
        assert_eq!(markdown_line_block("---").0, "divider");
        assert_eq!(markdown_line_block("> Trích").0, "quote");
        assert_eq!(markdown_line_block("| a | b |").0, "table");
        assert_eq!(
            markdown_line_block("![ảnh](https://x/y.png)").0,
            "paragraph"
        );
        assert_eq!(markdown_line_block("#hashtag").0, "paragraph");
    }

    #[test]
    fn fenced_code_and_display_math_stay_one_block() {
        let blocks = markdown_blocks(
            "# Tên\n\n```rust\nfn main() {\n\n}\n```\n$$\nE = mc^2\n$$\nSau.",
            true,
        );
        assert_eq!(blocks.len(), 3, "{blocks:?}");
        assert_eq!(
            markdown_line_block(&blocks[0]),
            (
                "code",
                "fn main() {\n\n}".to_string(),
                json!({"language": "rust"})
            )
        );
        assert_eq!(
            markdown_line_block(&blocks[1]),
            ("math", "E = mc^2".to_string(), json!({}))
        );
        assert_eq!(blocks[2], "Sau.");
    }
}
