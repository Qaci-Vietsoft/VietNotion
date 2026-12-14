//! Nhập một mẫu Notion công khai từ link thành **mẫu** của không gian (nhóm "Từ Notion").
//!
//! `POST /api/workspaces/:workspace/templates/notion` với `{"url": "..."}`. Link có thể là trang
//! công khai (`*.notion.site/...`, `notion.so/...`) hoặc trang giới thiệu trong thư viện
//! (`notion.com/templates/<tên>`). Việc đọc mạng nằm trọn ở [`crate::notion_link`]; tệp này chỉ
//! chuyển dữ liệu đã đọc thành khối, trang con và bảng dữ liệu rồi ghi vào cơ sở dữ liệu.
//!
//! Phần không chuyển được (nhúng lạ, nội dung bên trong từng hàng của bảng…) không làm hỏng cả lần
//! nhập: nó vào danh sách `skipped` trả về cho người dùng.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use axum::{
    body::Bytes,
    extract::{Path, State},
    http::HeaderMap,
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};

use super::{decode, Ctx, Ids};
use crate::notion_link::{gallery_slug, page_id_in_path, NotionClient, NotionError, NotionId};
use crate::{ApiError, AppState};

/// Nhóm của mẫu nhập từ Notion trong thư viện mẫu.
pub const CATEGORY: &str = "Từ Notion";
const MAX_PAGES: usize = 40;
const MAX_DATABASES: usize = 15;
const MAX_ROWS: usize = 200;
const MAX_DEPTH: usize = 3;
/// Số hàng đầu của mỗi bảng được đọc cả nội dung bên trong (mỗi hàng là một lần đọc).
const MAX_ROW_BODIES: usize = 15;
const TIME_BUDGET: Duration = Duration::from_secs(60);

// ---------------------------------------------------------------------------------------------
// Dạng trung gian
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub kind: &'static str,
    pub content: String,
    pub props: Value,
    pub children: Vec<Block>,
}

impl Block {
    fn new(kind: &'static str, content: impl Into<String>, props: Value) -> Self {
        Self { kind, content: content.into(), props, children: Vec::new() }
    }
}

/// Trang con hay bảng dữ liệu nằm trong trang, theo thứ tự xuất hiện.
#[derive(Debug, Clone, PartialEq)]
pub enum ChildRef {
    Page(String),
    Database {
        block: String,
        collection: String,
        view: Option<String>,
        space: Option<String>,
        title: String,
        /// Thứ tự cột của chế độ xem trên Notion (mã thuộc tính); lược đồ tự nó không có thứ tự.
        order: Vec<String>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Converted {
    pub title: String,
    pub icon: Option<String>,
    pub blocks: Vec<Block>,
    pub children: Vec<ChildRef>,
    pub skipped: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    pub title: String,
    /// (tên cột, kiểu cột VietNotion)
    pub columns: Vec<(String, &'static str)>,
    /// (tên hàng, giá trị từng cột theo thứ tự `columns`)
    pub rows: Vec<(String, Vec<Option<Value>>)>,
    /// Mã Notion của từng hàng (cùng thứ tự `rows`), để đọc nội dung bên trong.
    pub row_ids: Vec<String>,
    /// Nội dung bên trong đã đọc được của một số hàng, theo vị trí hàng.
    pub bodies: HashMap<usize, Vec<Block>>,
    pub skipped: Vec<String>,
}

#[derive(Debug)]
pub enum Node {
    Page { page: Converted, children: Vec<Node> },
    Database(Table),
}

// ---------------------------------------------------------------------------------------------
// Đọc bản ghi Notion
// ---------------------------------------------------------------------------------------------

/// Bản ghi trong `recordMap`: Notion bọc giá trị một hoặc hai lớp `value`.
fn record<'a>(map: &'a Value, table: &str, id: &str) -> Option<&'a Value> {
    let outer = map.get(table)?.get(id)?.get("value")?;
    match outer.get("value") {
        Some(inner) if inner.get("id").is_some() => Some(inner),
        _ => Some(outer),
    }
}

/// Chữ thuần của một thuộc tính chữ giàu định dạng (bỏ định dạng).
fn plain(rich: Option<&Value>) -> String {
    let Some(parts) = rich.and_then(Value::as_array) else { return String::new() };
    let mut out = String::new();
    for part in parts {
        let text = part.get(0).and_then(Value::as_str).unwrap_or_default();
        let marks = part.get(1).and_then(Value::as_array);
        if text == "‣" {
            if let Some(date) = marks.and_then(|m| m.iter().find(|mark| mark.get(0).and_then(Value::as_str) == Some("d"))) {
                out.push_str(date.get(1).and_then(|d| d.get("start_date")).and_then(Value::as_str).unwrap_or_default());
            }
            continue;
        }
        out.push_str(text);
    }
    out
}

/// Chữ giàu định dạng → Markdown (đậm, nghiêng, gạch, mã, liên kết, ngày, công thức).
fn rich(value: Option<&Value>, titles: &HashMap<String, String>) -> String {
    let Some(parts) = value.and_then(Value::as_array) else { return String::new() };
    let mut out = String::new();
    for part in parts {
        let mut text = part.get(0).and_then(Value::as_str).unwrap_or_default().to_string();
        let marks: &[Value] = part.get(1).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);
        let mark = |name: &str| marks.iter().find(|mark| mark.get(0).and_then(Value::as_str) == Some(name));
        if text == "‣" {
            text = if let Some(date) = mark("d") {
                date.get(1).and_then(|d| d.get("start_date")).and_then(Value::as_str).unwrap_or_default().to_string()
            } else if let Some(page) = mark("p") {
                let id = page.get(1).and_then(Value::as_str).unwrap_or_default();
                titles.get(id).cloned().unwrap_or_else(|| "trang".into())
            } else {
                String::new()
            };
            out.push_str(&text);
            continue;
        }
        if let Some(equation) = mark("e") {
            out.push_str(&format!("${}$", equation.get(1).and_then(Value::as_str).unwrap_or_default()));
            continue;
        }
        if text.trim().is_empty() {
            out.push_str(&text);
            continue;
        }
        if mark("c").is_some() {
            text = format!("`{text}`");
        }
        if mark("b").is_some() {
            text = format!("**{text}**");
        }
        if mark("i").is_some() {
            text = format!("*{text}*");
        }
        if mark("s").is_some() {
            text = format!("~~{text}~~");
        }
        if let Some(link) = mark("a").and_then(|m| m.get(1)).and_then(Value::as_str) {
            if link.starts_with("http") {
                text = format!("[{text}]({link})");
            }
        }
        out.push_str(&text);
    }
    out
}

fn callout_level(color: Option<&str>) -> &'static str {
    match color.unwrap_or_default() {
        c if c.starts_with("red") || c.starts_with("pink") => "danger",
        c if c.starts_with("yellow") || c.starts_with("orange") || c.starts_with("brown") => "warning",
        c if c.starts_with("green") => "success",
        _ => "note",
    }
}

/// Đường dẫn tệp Notion (ảnh, tệp đính kèm) thành link mở được.
fn file_url(source: &str, block: &str) -> String {
    if source.starts_with("http") && !source.contains("secure.notion-static.com") && !source.contains("prod-files-secure") {
        return source.to_string();
    }
    let encoded: String = source
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect();
    format!("https://www.notion.so/image/{encoded}?table=block&id={block}")
}

struct Converter<'a> {
    map: &'a Value,
    titles: HashMap<String, String>,
    children: Vec<ChildRef>,
    skipped: Vec<String>,
    seen: HashSet<String>,
}

impl Converter<'_> {
    fn content_of(&self, block: &Value) -> Vec<String> {
        block
            .get("content")
            .and_then(Value::as_array)
            .map(|ids| ids.iter().filter_map(Value::as_str).map(str::to_string).collect())
            .unwrap_or_default()
    }

    fn title(&self, block: &Value) -> String {
        rich(block.pointer("/properties/title"), &self.titles)
    }

    /// Chuyển danh sách khối con; khối lồng (trừ trong khối gấp mở) được trải phẳng ngay sau cha.
    fn blocks(&mut self, ids: &[String], depth: usize) -> Vec<Block> {
        let mut out = Vec::new();
        let mut numbered = 0u64;
        for id in ids {
            if !self.seen.insert(id.clone()) {
                continue;
            }
            let Some(block) = record(self.map, "block", id).cloned() else { continue };
            if block.get("alive").and_then(Value::as_bool) == Some(false) {
                continue;
            }
            let kind = block.get("type").and_then(Value::as_str).unwrap_or_default().to_string();
            numbered = if kind == "numbered_list" { numbered + 1 } else { 0 };
            let text = self.title(&block);
            let nested = self.content_of(&block);
            match kind.as_str() {
                "text" => out.push(Block::new("paragraph", text, json!({}))),
                "header" | "sub_header" | "sub_sub_header" => {
                    let level = match kind.as_str() { "header" => 1, "sub_header" => 2, _ => 3 };
                    out.push(Block::new("heading", format!("{} {text}", "#".repeat(level)), json!({"level": level})));
                }
                "bulleted_list" => out.push(Block::new("bulleted_list", format!("- {text}"), json!({}))),
                "numbered_list" => out.push(Block::new("numbered_list", format!("- {text}"), json!({"index": numbered}))),
                "to_do" => {
                    let checked = plain(block.pointer("/properties/checked")) == "Yes";
                    out.push(Block::new("todo", format!("- {text}"), json!({"checked": checked})));
                }
                "quote" => out.push(Block::new("quote", format!("> {text}"), json!({}))),
                "callout" => {
                    // Notion mới để chữ của khung ghi chú ở các khối con; gom chữ của khối con dạng
                    // đoạn văn vào khung, khối con khác (danh sách, ảnh…) vẫn đứng ngay sau.
                    let mut text = text;
                    let mut rest = Vec::new();
                    for child in &nested {
                        let paragraph = record(self.map, "block", child)
                            .filter(|b| b.get("type").and_then(Value::as_str) == Some("text") && b.get("content").is_none());
                        match paragraph {
                            Some(b) => {
                                self.seen.insert(child.clone());
                                let line = rich(b.pointer("/properties/title"), &self.titles);
                                if !line.trim().is_empty() {
                                    if !text.is_empty() {
                                        text.push(' ');
                                    }
                                    text.push_str(&line);
                                }
                            }
                            None => rest.push(child.clone()),
                        }
                    }
                    let icon = block.pointer("/format/page_icon").and_then(Value::as_str).filter(|i| !i.starts_with("http") && i.chars().count() <= 4);
                    let content = icon.map_or(text.clone(), |icon| format!("{icon} {text}"));
                    let level = callout_level(block.pointer("/format/block_color").and_then(Value::as_str));
                    out.push(Block::new("callout", content, json!({"level": level})));
                    out.extend(self.blocks(&rest, depth + 1));
                    continue;
                }
                "divider" => out.push(Block::new("divider", "---", json!({}))),
                "code" => {
                    let language = plain(block.pointer("/properties/language")).to_lowercase();
                    let code = plain(block.pointer("/properties/title"));
                    out.push(Block::new("code", code, json!({"language": if language.is_empty() { "plain".into() } else { language }})));
                }
                "equation" => out.push(Block::new("math", plain(block.pointer("/properties/title")), json!({}))),
                "toggle" => {
                    let mut toggle = Block::new("toggle", text, json!({"collapsed": true}));
                    toggle.children = self.blocks(&nested, depth + 1).into_iter().map(|mut child| {
                        child.children.clear();
                        child
                    }).collect();
                    out.push(toggle);
                    continue;
                }
                "image" | "video" | "file" | "pdf" | "audio" | "bookmark" | "embed" => {
                    let source = block
                        .pointer("/format/display_source")
                        .and_then(Value::as_str)
                        .map(str::to_string)
                        .unwrap_or_else(|| plain(block.pointer("/properties/source")));
                    let link = plain(block.pointer("/properties/link"));
                    let url = if !link.is_empty() { link } else if source.is_empty() { String::new() } else { file_url(&source, id) };
                    let caption = plain(block.pointer("/properties/caption"));
                    let label = match kind.as_str() {
                        "image" => "Ảnh",
                        "video" => "Video",
                        "bookmark" => "Liên kết",
                        "embed" => "Nội dung nhúng",
                        _ => "Tệp",
                    };
                    if url.is_empty() {
                        self.skipped.push(format!("{label} không có địa chỉ"));
                    } else {
                        let name = if caption.is_empty() { label.to_string() } else { caption };
                        out.push(Block::new("paragraph", format!("[{name}]({url})"), json!({})));
                    }
                }
                "table" => {
                    let order: Vec<String> = block
                        .pointer("/format/table_block_column_order")
                        .and_then(Value::as_array)
                        .map(|cols| cols.iter().filter_map(Value::as_str).map(str::to_string).collect())
                        .unwrap_or_default();
                    for (row_index, row_id) in nested.iter().enumerate() {
                        self.seen.insert(row_id.clone());
                        let Some(row) = record(self.map, "block", row_id) else { continue };
                        let cells: Vec<String> = order
                            .iter()
                            .map(|col| rich(row.pointer(&format!("/properties/{col}")), &self.titles).replace('|', "\\|"))
                            .collect();
                        out.push(Block::new("table", format!("| {} |", cells.join(" | ")), json!({"row": row_index})));
                    }
                    continue;
                }
                "page" => {
                    self.children.push(ChildRef::Page(id.clone()));
                    continue;
                }
                "collection_view" | "collection_view_page" => {
                    let collection = block
                        .get("collection_id")
                        .or_else(|| block.pointer("/format/collection_pointer/id"))
                        .and_then(Value::as_str);
                    if let Some(collection) = collection {
                        // Chọn chế độ xem đầu tiên có danh sách cột (bỏ qua dạng "dashboard").
                        let views: Vec<&str> = block
                            .get("view_ids")
                            .and_then(Value::as_array)
                            .map(|ids| ids.iter().filter_map(Value::as_str).collect())
                            .unwrap_or_default();
                        let properties = |view: &str| -> Vec<String> {
                            let Some(format) = record(self.map, "collection_view", view).and_then(|v| v.get("format")) else { return Vec::new() };
                            ["table_properties", "list_properties", "board_properties", "gallery_properties"]
                                .iter()
                                .find_map(|key| format.get(*key).and_then(Value::as_array))
                                .map(|items| items.iter().filter_map(|item| item.get("property").and_then(Value::as_str)).map(str::to_string).collect())
                                .unwrap_or_default()
                        };
                        let chosen = views.iter().find(|view| !properties(view).is_empty()).or(views.first()).map(|view| view.to_string());
                        let order = chosen.as_deref().map(properties).unwrap_or_default();
                        let view = chosen;
                        let space = block.get("space_id").and_then(Value::as_str).map(str::to_string);
                        let title = record(self.map, "collection", collection)
                            .map(|c| plain(c.get("name")))
                            .filter(|name| !name.is_empty())
                            .unwrap_or_else(|| "Bảng dữ liệu".into());
                        self.children.push(ChildRef::Database { block: id.clone(), collection: collection.to_string(), view, space, title, order });
                    } else {
                        self.skipped.push("Bảng dữ liệu liên kết tới nơi khác".into());
                    }
                    continue;
                }
                "column_list" | "column" | "transclusion_container" | "transclusion_reference" | "transcription" => {}
                "link_to_page" | "alias" => {
                    let target = block.pointer("/format/alias_pointer/id").and_then(Value::as_str).unwrap_or_default();
                    let name = self.titles.get(target).cloned().unwrap_or_else(|| "trang khác".into());
                    out.push(Block::new("paragraph", format!("→ {name}"), json!({})));
                }
                "table_of_contents" | "breadcrumb" | "" => {}
                other => self.skipped.push(format!("Khối \"{other}\" chưa hỗ trợ")),
            }
            // Khối con của mục danh sách, cột, khối đồng bộ: trải phẳng ngay sau.
            if !nested.is_empty() && depth < 8 {
                out.extend(self.blocks(&nested, depth + 1));
            }
        }
        out
    }
}

/// Chuyển một trang đã đọc (`recordMap` của `loadPageChunk`).
pub fn convert_page(map: &Value, page: &str) -> Option<Converted> {
    let root = record(map, "block", page)?;
    let mut titles = HashMap::new();
    if let Some(blocks) = map.get("block").and_then(Value::as_object) {
        for id in blocks.keys() {
            if let Some(block) = record(map, "block", id) {
                if block.get("type").and_then(Value::as_str) == Some("page") {
                    titles.insert(id.clone(), plain(block.pointer("/properties/title")));
                }
            }
        }
    }
    let mut converter = Converter { map, titles, children: Vec::new(), skipped: Vec::new(), seen: HashSet::new() };
    converter.seen.insert(page.to_string());
    let title = plain(root.pointer("/properties/title"));
    let icon = root
        .pointer("/format/page_icon")
        .and_then(Value::as_str)
        .filter(|icon| !icon.starts_with("http") && !icon.starts_with('/') && icon.chars().count() <= 4)
        .map(str::to_string);
    let ids = converter.content_of(root);
    let blocks = if root.get("type").and_then(Value::as_str) == Some("collection_view_page") {
        // Bản thân trang là một bảng dữ liệu.
        converter.blocks(&[page.to_string()], 0);
        converter.seen.remove(page);
        Vec::new()
    } else {
        converter.blocks(&ids, 0)
    };
    let title = if title.trim().is_empty() { "Mẫu từ Notion".to_string() } else { title.trim().to_string() };
    Some(Converted { title, icon, blocks, children: converter.children, skipped: converter.skipped })
}

/// Chuyển kết quả `queryCollection` thành bảng: cột theo lược đồ, hàng theo thứ tự chế độ xem.
pub fn convert_table(reply: &Value, collection: &str, fallback_title: &str, order: &[String]) -> Table {
    let map = reply.get("recordMap").unwrap_or(&Value::Null);
    let mut skipped = Vec::new();
    let Some(schema_owner) = record(map, "collection", collection) else {
        return Table {
            title: fallback_title.into(),
            columns: Vec::new(),
            rows: Vec::new(),
            row_ids: Vec::new(),
            bodies: HashMap::new(),
            skipped: vec!["Không đọc được lược đồ bảng".into()],
        };
    };
    let title = Some(plain(schema_owner.get("name"))).filter(|t| !t.trim().is_empty()).unwrap_or_else(|| fallback_title.to_string());
    let schema = schema_owner.get("schema").and_then(Value::as_object).cloned().unwrap_or_default();
    // (mã thuộc tính, kiểu Notion) theo thứ tự lược đồ, bỏ cột tên (là tên hàng).
    let mut columns: Vec<(String, String, &'static str)> = Vec::new();
    let mut names = HashSet::new();
    for (key, property) in &schema {
        let notion_kind = property.get("type").and_then(Value::as_str).unwrap_or_default();
        if notion_kind == "title" {
            continue;
        }
        let kind = match notion_kind {
            "number" => "number",
            "checkbox" => "checkbox",
            "date" | "created_time" | "last_edited_time" => "date",
            "select" | "status" => "select",
            "text" | "multi_select" | "url" | "email" | "phone_number" | "formula" | "rollup" | "person" | "relation"
            | "created_by" | "last_edited_by" | "file" | "auto_increment_id" => "text",
            other => {
                skipped.push(format!("Cột kiểu \"{other}\" chưa hỗ trợ"));
                continue;
            }
        };
        let mut name: String = property.get("name").and_then(Value::as_str).unwrap_or("Cột").trim().chars().take(120).collect();
        if name.is_empty() {
            name = "Cột".into();
        }
        while !names.insert(name.clone()) {
            name.push('*');
        }
        columns.push((key.clone(), name, kind));
    }
    // Xếp cột theo chế độ xem của Notion; cột không có trong chế độ xem đứng cuối.
    columns.sort_by_key(|(key, _, _)| order.iter().position(|item| item == key).unwrap_or(usize::MAX));
    let ids: Vec<String> = reply
        .pointer("/result/reducerResults/collection_group_results/blockIds")
        .or_else(|| reply.pointer("/result/blockIds"))
        .and_then(Value::as_array)
        .map(|ids| ids.iter().filter_map(Value::as_str).map(str::to_string).collect())
        .unwrap_or_default();
    let mut rows = Vec::new();
    let mut row_ids = Vec::new();
    for id in ids.iter().take(MAX_ROWS) {
        let Some(row) = record(map, "block", id) else { continue };
        row_ids.push(id.clone());
        let properties = row.get("properties").cloned().unwrap_or(Value::Null);
        let name = plain(properties.get("title"));
        let values = columns
            .iter()
            .map(|(key, _, kind)| {
                let value = properties.get(key);
                let text = plain(value);
                match *kind {
                    "number" => text.trim().replace(',', "").parse::<f64>().ok().map(|n| json!(n)),
                    "checkbox" => Some(json!(text == "Yes")),
                    "date" => {
                        let date = value
                            .and_then(Value::as_array)
                            .and_then(|parts| parts.iter().find_map(|part| part.pointer("/1/0/1/start_date")))
                            .and_then(Value::as_str)
                            .map(str::to_string)
                            .or_else(|| (text.len() >= 10).then(|| text[..10].to_string()));
                        date.filter(|d| d.len() == 10).map(|d| json!(d))
                    }
                    _ => (!text.trim().is_empty()).then(|| json!(text.trim())),
                }
            })
            .collect();
        rows.push((name, values));
    }
    if ids.len() > MAX_ROWS {
        skipped.push(format!("Chỉ nhập {MAX_ROWS} hàng đầu của bảng \"{title}\""));
    }
    if rows.len() > MAX_ROW_BODIES {
        skipped.push(format!("Bảng \"{title}\": chỉ nhập nội dung bên trong của {MAX_ROW_BODIES} hàng đầu, các hàng sau chỉ có giá trị cột"));
    }
    Table {
        title,
        columns: columns.into_iter().map(|(_, name, kind)| (name, kind)).collect(),
        rows,
        row_ids,
        bodies: HashMap::new(),
        skipped,
    }
}

// ---------------------------------------------------------------------------------------------
// Đọc cả cây từ Notion
// ---------------------------------------------------------------------------------------------

struct Budget {
    pages: usize,
    databases: usize,
    started: Instant,
    skipped: Vec<String>,
}

impl Budget {
    fn out_of_time(&self) -> bool {
        self.started.elapsed() > TIME_BUDGET
    }
}

fn notion_error(error: NotionError) -> ApiError {
    match error {
        NotionError::NotFound => ApiError::Rejected(
            "Không đọc được trang Notion này. Hãy chắc trang đã bật \"Share to web\" (công khai), hoặc dùng link trang mẫu trên notion.com/templates.".into(),
        ),
        NotionError::Unavailable(reason) => ApiError::Rejected(format!("Không kết nối được tới Notion: {reason}")),
    }
}

async fn fetch_page(client: &NotionClient, id: &NotionId, depth: usize, budget: &mut Budget) -> Result<Node, ApiError> {
    let map = client.load_page(id).await.map_err(notion_error)?;
    budget.pages += 1;
    let page = convert_page(&map, id.as_str()).ok_or_else(|| notion_error(NotionError::NotFound))?;
    let mut children = Vec::new();
    for child in &page.children {
        if budget.out_of_time() {
            budget.skipped.push("Hết thời gian đọc, phần còn lại của mẫu chưa được nhập".into());
            break;
        }
        match child {
            ChildRef::Page(child_id) => {
                if depth >= MAX_DEPTH || budget.pages >= MAX_PAGES {
                    budget.skipped.push(format!("Trang con \"{}\" (quá sâu hoặc quá nhiều trang)", page_title(&map, child_id)));
                    continue;
                }
                let Some(child_id) = NotionId::parse(child_id) else { continue };
                match Box::pin(fetch_page(client, &child_id, depth + 1, budget)).await {
                    Ok(node) => children.push(node),
                    Err(_) => budget.skipped.push(format!("Trang con \"{}\" không đọc được", page_title(&map, child_id.as_str()))),
                }
            }
            ChildRef::Database { collection, view, space, title, order, .. } => {
                if budget.databases >= MAX_DATABASES {
                    budget.skipped.push(format!("Bảng \"{title}\" (quá nhiều bảng)"));
                    continue;
                }
                let ids = (
                    NotionId::parse(collection),
                    view.as_deref().and_then(NotionId::parse),
                    space.as_deref().and_then(NotionId::parse),
                );
                let (Some(collection_id), Some(view), Some(space)) = ids else {
                    budget.skipped.push(format!("Bảng \"{title}\" thiếu thông tin chế độ xem"));
                    continue;
                };
                budget.databases += 1;
                match client.query_collection(&collection_id, &view, &space, MAX_ROWS + 1).await {
                    Ok(reply) => {
                        let mut table = convert_table(&reply, collection_id.as_str(), title, order);
                        for (index, row_id) in table.row_ids.clone().iter().enumerate().take(MAX_ROW_BODIES) {
                            if budget.out_of_time() {
                                break;
                            }
                            let Some(row_id) = NotionId::parse(row_id) else { continue };
                            if let Ok(map) = client.load_page(&row_id).await {
                                if let Some(body) = convert_page(&map, row_id.as_str()) {
                                    if !body.blocks.is_empty() {
                                        table.bodies.insert(index, body.blocks);
                                    }
                                    table.skipped.extend(body.skipped);
                                }
                            }
                        }
                        children.push(Node::Database(table));
                    }
                    Err(_) => budget.skipped.push(format!("Bảng \"{title}\" không đọc được")),
                }
            }
        }
    }
    Ok(Node::Page { page, children })
}

fn page_title(map: &Value, id: &str) -> String {
    record(map, "block", id).map(|b| plain(b.pointer("/properties/title"))).unwrap_or_default()
}

// ---------------------------------------------------------------------------------------------
// Ghi vào cơ sở dữ liệu
// ---------------------------------------------------------------------------------------------

struct Written {
    pages: usize,
    databases: usize,
}

async fn insert_page(ctx: &mut Ctx, workspace: i64, parent: Option<i64>, title: &str, category: Option<&str>) -> Result<i64, ApiError> {
    let user = ctx.user;
    let title: String = title.chars().take(500).collect();
    Ok(sqlx::query_scalar(
        "INSERT INTO pages(workspace_id, parent_id, title, created_by, is_template, template_category)
         VALUES ($1, $2, $3, $4, true, $5) RETURNING id",
    )
    .bind(workspace)
    .bind(parent)
    .bind(&title)
    .bind(user)
    .bind(category)
    .fetch_one(ctx.db())
    .await?)
}

async fn insert_block(ctx: &mut Ctx, page: i64, block: &Block, position: usize, parent: Option<i64>) -> Result<i64, ApiError> {
    // Khối nào máy chủ không nhận (thiếu tham chiếu, kiểu lạ) thì giữ chữ dưới dạng đoạn văn.
    let (kind, props) = match super::blocks::normalize(block.kind, &block.content, &block.props) {
        Ok(props) => (block.kind, props),
        Err(_) => ("paragraph", json!({})),
    };
    Ok(sqlx::query_scalar(
        "INSERT INTO page_blocks(page_id, block_type, content, props, position, parent_block_id)
         VALUES ($1, $2, $3, $4, $5, $6) RETURNING id",
    )
    .bind(page)
    .bind(kind)
    .bind(&block.content)
    .bind(&props)
    .bind(position as f64)
    .bind(parent)
    .fetch_one(ctx.db())
    .await?)
}

async fn write_blocks(ctx: &mut Ctx, page: i64, blocks: &[Block]) -> Result<(), ApiError> {
    if blocks.is_empty() {
        insert_block(ctx, page, &Block::new("paragraph", "", json!({})), 0, None).await?;
    }
    for (position, block) in blocks.iter().enumerate() {
        let block_id = insert_block(ctx, page, block, position, None).await?;
        for (child_position, child) in block.children.iter().enumerate() {
            insert_block(ctx, page, child, child_position, Some(block_id)).await?;
        }
    }
    Ok(())
}

async fn write_table(ctx: &mut Ctx, workspace: i64, parent: i64, table: &Table) -> Result<(), ApiError> {
    let user = ctx.user;
    let page = insert_page(ctx, workspace, Some(parent), &table.title, None).await?;
    sqlx::query("INSERT INTO db_tables(page_id) VALUES ($1)").bind(page).execute(ctx.db()).await?;
    let mut column_ids = Vec::new();
    for (position, (name, kind)) in table.columns.iter().enumerate() {
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO db_columns(table_id, name, kind, position) VALUES ($1, $2, $3::db_column_kind, $4) RETURNING id",
        )
        .bind(page)
        .bind(name)
        .bind(kind)
        .bind(position as i32)
        .fetch_one(ctx.db())
        .await?;
        column_ids.push(id);
    }
    sqlx::query("INSERT INTO db_views(table_id, name, kind) VALUES ($1, 'Bảng', 'table')")
        .bind(page)
        .execute(ctx.db())
        .await?;
    for (position, (title, values)) in table.rows.iter().enumerate() {
        let title: String = title.chars().take(500).collect();
        let row: i64 = sqlx::query_scalar(
            "INSERT INTO pages(workspace_id, parent_id, title, created_by, is_template)
             VALUES ($1, $2, $3, $4, true) RETURNING id",
        )
        .bind(workspace)
        .bind(page)
        .bind(&title)
        .bind(user)
        .fetch_one(ctx.db())
        .await?;
        sqlx::query("INSERT INTO db_rows(page_id, table_id, position) VALUES ($1, $2, $3)")
            .bind(row)
            .bind(page)
            .bind(position as f64 + 1.0)
            .execute(ctx.db())
            .await?;
        match table.bodies.get(&position) {
            Some(body) => write_blocks(ctx, row, body).await?,
            None => {
                sqlx::query("INSERT INTO page_blocks(page_id, content) VALUES ($1, '')").bind(row).execute(ctx.db()).await?;
            }
        }
        for (column, value) in column_ids.iter().zip(values) {
            if let Some(value) = value {
                sqlx::query("INSERT INTO db_cells(row_id, column_id, value) VALUES ($1, $2, $3)")
                    .bind(row)
                    .bind(column)
                    .bind(value)
                    .execute(ctx.db())
                    .await?;
            }
        }
    }
    Ok(())
}

async fn write_node(
    ctx: &mut Ctx,
    workspace: i64,
    parent: Option<i64>,
    node: &Node,
    written: &mut Written,
    skipped: &mut Vec<String>,
) -> Result<Option<i64>, ApiError> {
    match node {
        Node::Database(table) => {
            let Some(parent) = parent else { return Ok(None) };
            write_table(ctx, workspace, parent, table).await?;
            written.databases += 1;
            skipped.extend(table.skipped.iter().cloned());
            Ok(None)
        }
        Node::Page { page, children } => {
            let title = match (&page.icon, parent) {
                (Some(icon), None) => format!("{icon} {}", page.title),
                _ => page.title.clone(),
            };
            let category = parent.is_none().then_some(CATEGORY);
            let id = insert_page(ctx, workspace, parent, &title, category).await?;
            written.pages += 1;
            skipped.extend(page.skipped.iter().cloned());
            write_blocks(ctx, id, &page.blocks).await?;
            for child in children {
                Box::pin(write_node(ctx, workspace, Some(id), child, written, skipped)).await?;
            }
            Ok(Some(id))
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Đường API
// ---------------------------------------------------------------------------------------------

#[derive(Deserialize)]
struct ImportLink {
    url: String,
}

/// Mã trang Notion trong link người dùng dán; link thư viện mẫu thì trả tên mẫu để tra tiếp.
pub enum LinkTarget {
    Page(NotionId),
    Gallery(String),
}

pub fn parse_link(url: &str) -> Option<LinkTarget> {
    let url = url.trim();
    let without_scheme = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://")).unwrap_or(url);
    let (host, path) = without_scheme.split_once('/').unwrap_or((without_scheme, ""));
    let host = host.to_ascii_lowercase();
    let notion_host = host == "notion.so" || host.ends_with(".notion.so") || host.ends_with(".notion.site")
        || host == "notion.com" || host == "www.notion.com";
    if !notion_host {
        // Dán thẳng mã trang cũng được.
        return NotionId::parse(url).map(LinkTarget::Page);
    }
    let path = path.split(['?', '#']).next().unwrap_or_default().trim_end_matches('/');
    if let Some(rest) = path.strip_prefix("templates/").or_else(|| path.split_once("/templates/").map(|(_, r)| r)) {
        // notion.com/templates/<tên>, có thể kèm tiền tố ngôn ngữ (vi-vn/templates/...).
        let slug = rest.split('/').next().unwrap_or_default();
        return gallery_slug(slug).map(|s| LinkTarget::Gallery(s.to_string()));
    }
    page_id_in_path(path).map(LinkTarget::Page)
}

/// `POST /api/workspaces/:workspace/templates/notion` — nhập một mẫu Notion công khai từ link.
pub(crate) async fn import_link(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(ids): Path<Ids>,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    let workspace = ids.workspace.ok_or(ApiError::NotFound)?;
    let input: ImportLink = decode(&body)?;
    let target = parse_link(&input.url).ok_or_else(|| {
        ApiError::Rejected("Link không phải trang Notion. Dán link trang mẫu trên notion.com/templates hoặc link trang công khai (notion.site).".into())
    })?;
    // Kiểm tư cách thành viên trước khi ra mạng, rồi đóng giao dịch trong lúc đọc Notion.
    {
        let mut ctx = Ctx::begin(&state, &headers).await?;
        ctx.member_of(workspace).await?;
        ctx.commit().await?;
    }
    let client = NotionClient::new().map_err(notion_error)?;
    let root = match target {
        LinkTarget::Page(id) => id,
        LinkTarget::Gallery(slug) => client.gallery_page_id(&slug).await.map_err(|error| match error {
            NotionError::NotFound => ApiError::Rejected(
                "Mẫu này không có bản công khai để nhập (có thể là mẫu trả phí). Hãy mở mẫu, bấm \"Duplicate\"/xem trước rồi dán link trang notion.site.".into(),
            ),
            other => notion_error(other),
        })?,
    };
    let mut budget = Budget { pages: 0, databases: 0, started: Instant::now(), skipped: Vec::new() };
    let tree = fetch_page(&client, &root, 0, &mut budget).await?;

    let mut ctx = Ctx::begin(&state, &headers).await?;
    ctx.member_of(workspace).await?;
    let mut written = Written { pages: 0, databases: 0 };
    let mut skipped = budget.skipped;
    let template = write_node(&mut ctx, workspace, None, &tree, &mut written, &mut skipped).await?.ok_or(ApiError::NotFound)?;
    ctx.commit().await?;
    let title = match &tree {
        Node::Page { page, .. } => page.title.clone(),
        Node::Database(table) => table.title.clone(),
    };
    skipped.sort();
    skipped.dedup();
    Ok(Json(json!({
        "template": template,
        "title": title,
        "pages": written.pages,
        "databases": written.databases,
        "skipped": skipped,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(id: &str, kind: &str, title: Value, content: &[&str], extra: Value) -> (String, Value) {
        let mut value = json!({"id": id, "type": kind, "alive": true, "properties": {"title": title}, "content": content});
        if let (Some(target), Some(extra)) = (value.as_object_mut(), extra.as_object()) {
            for (k, v) in extra {
                target.insert(k.clone(), v.clone());
            }
        }
        (id.to_string(), json!({"value": {"value": value, "role": "reader"}}))
    }

    fn map(blocks: Vec<(String, Value)>) -> Value {
        json!({"block": blocks.into_iter().collect::<serde_json::Map<_, _>>()})
    }

    #[test]
    fn khoi_notion_thanh_khoi_vietnotion() {
        let m = map(vec![
            block("root", "page", json!([["Họp nhóm"]]), &["h", "p", "b", "n1", "n2", "t", "q", "c", "d", "tg", "child", "img"], json!({"format": {"page_icon": "📋"}})),
            block("h", "sub_header", json!([["Mục tiêu"]]), &[], json!({})),
            block("p", "text", json!([["Đậm", [["b"]]], [" và "], ["link", [["a", "https://vi.wikipedia.org"]]]]), &[], json!({})),
            block("b", "bulleted_list", json!([["Ý một"]]), &["bb"], json!({})),
            block("bb", "bulleted_list", json!([["Ý con"]]), &[], json!({})),
            block("n1", "numbered_list", json!([["Bước 1"]]), &[], json!({})),
            block("n2", "numbered_list", json!([["Bước 2"]]), &[], json!({})),
            block("t", "to_do", json!([["Xong"]]), &[], json!({"properties": {"title": [["Xong"]], "checked": [["Yes"]]}})),
            block("q", "quote", json!([["Trích"]]), &[], json!({})),
            block("c", "callout", json!([["Lưu ý"]]), &[], json!({"format": {"page_icon": "💡", "block_color": "yellow_background"}})),
            block("d", "divider", json!(null), &[], json!({})),
            block("tg", "toggle", json!([["Chi tiết"]]), &["tgc"], json!({})),
            block("tgc", "text", json!([["Bên trong"]]), &[], json!({})),
            block("child", "page", json!([["Trang con"]]), &[], json!({})),
            block("img", "image", json!(null), &[], json!({"format": {"display_source": "https://example.com/a.png"}})),
        ]);
        let page = convert_page(&m, "root").unwrap();
        assert_eq!(page.title, "Họp nhóm");
        assert_eq!(page.icon.as_deref(), Some("📋"));
        let kinds: Vec<(&str, &str)> = page.blocks.iter().map(|b| (b.kind, b.content.as_str())).collect();
        assert_eq!(
            kinds,
            vec![
                ("heading", "## Mục tiêu"),
                ("paragraph", "**Đậm** và [link](https://vi.wikipedia.org)"),
                ("bulleted_list", "- Ý một"),
                ("bulleted_list", "- Ý con"),
                ("numbered_list", "- Bước 1"),
                ("numbered_list", "- Bước 2"),
                ("todo", "- Xong"),
                ("quote", "> Trích"),
                ("callout", "💡 Lưu ý"),
                ("divider", "---"),
                ("toggle", "Chi tiết"),
                ("paragraph", "[Ảnh](https://example.com/a.png)"),
            ]
        );
        assert_eq!(page.blocks[5].props, json!({"index": 2}));
        assert_eq!(page.blocks[6].props, json!({"checked": true}));
        assert_eq!(page.blocks[8].props, json!({"level": "warning"}));
        assert_eq!(page.blocks[10].children[0].content, "Bên trong");
        assert_eq!(page.children, vec![ChildRef::Page("child".into())]);
    }

    #[test]
    fn bang_notion_thanh_cot_va_hang() {
        let reply = json!({
            "result": {"reducerResults": {"collection_group_results": {"blockIds": ["r1", "r2"]}}},
            "recordMap": {
                "collection": {"col": {"value": {"value": {"id": "col", "name": [["Cuộc họp"]], "schema": {
                    "title": {"name": "Tên", "type": "title"},
                    "a": {"name": "Ngày", "type": "date"},
                    "b": {"name": "Loại", "type": "select"},
                    "c": {"name": "Xong", "type": "checkbox"},
                    "d": {"name": "Số", "type": "number"},
                }}}}},
                "block": {
                    "r1": {"value": {"value": {"id": "r1", "properties": {
                        "title": [["Họp tuần"]],
                        "a": [["‣", [["d", {"type": "date", "start_date": "2026-07-25"}]]]],
                        "b": [["Planning"]], "c": [["Yes"]], "d": [["3"]],
                    }}}},
                    "r2": {"value": {"value": {"id": "r2", "properties": {"title": [["Họp tháng"]]}}}},
                },
            },
        });
        let table = convert_table(&reply, "col", "Bảng", &["c".into(), "a".into()]);
        assert_eq!(table.title, "Cuộc họp");
        // Theo thứ tự chế độ xem (Xong, Ngày), cột ngoài chế độ xem đứng sau.
        assert_eq!(&table.columns[..2], &[("Xong".to_string(), "checkbox"), ("Ngày".to_string(), "date")]);
        assert_eq!(table.columns.len(), 4);
        assert_eq!(table.rows.len(), 2);
        let first: HashMap<&str, Option<Value>> =
            table.columns.iter().map(|(name, _)| name.as_str()).zip(table.rows[0].1.iter().cloned()).collect();
        assert_eq!(first["Ngày"], Some(json!("2026-07-25")));
        assert_eq!(first["Loại"], Some(json!("Planning")));
        assert_eq!(first["Xong"], Some(json!(true)));
        assert_eq!(first["Số"], Some(json!(3.0)));
        assert_eq!(table.rows[1].0, "Họp tháng");
    }

    #[test]
    fn link_hop_le_va_khong_hop_le() {
        assert!(matches!(parse_link("https://www.notion.com/templates/1-1-meeting-agenda"), Some(LinkTarget::Gallery(s)) if s == "1-1-meeting-agenda"));
        assert!(matches!(parse_link("https://www.notion.com/vi-vn/templates/weekly-planner?x=1"), Some(LinkTarget::Gallery(s)) if s == "weekly-planner"));
        assert!(matches!(parse_link("https://abc.notion.site/Mau-3a194c5b3e62802db163e204bba04ce6"), Some(LinkTarget::Page(_))));
        // Link không thuộc Notion không bao giờ được gọi tới.
        assert!(parse_link("http://169.254.169.254/latest/meta-data").is_none());
        assert!(parse_link("https://evil.example/templates/x").is_none());
    }
}
