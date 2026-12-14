//! **Bộ chuyển khối → Markdown duy nhất** của hệ thống.
//!
//! Markdown là dạng văn bản chuẩn của mọi trang: xuất (Markdown, HTML, PDF), tìm kiếm và đường
//! `/api/pages/:page/markdown` đều đọc khối qua đúng tệp này, nên không có hai cách hiểu một
//! khối.
//!
//! Đầu vào là **đúng những gì cơ sở dữ liệu giữ**: `page_blocks.block_type`, `content`, `props`
//! (xem [`StoredBlock`] và [`blocks_json_sql`]). Loại khối không bao giờ được đoán lại từ chữ.
//! Trình soạn thảo web có viết kèm dấu Markdown nhẹ vào `content` (`# Tiêu đề`, `- Mục`,
//! `> Trích`), còn API nhận cả nội dung trần kèm `props`; [`Block::from_stored`] gỡ dấu thừa đó
//! để hai đường vào ra cùng một khối.
//!
//! Phân tích Markdown **đi vào** (nhập tệp) là việc khác, nằm ở `import.rs`
//! (`markdown_line_block`): nó chỉ quyết định `block_type`/`props` lúc ghi, rồi từ đó trở đi khối
//! đi qua đúng đường này.
//!
//! Quy ước Markdown cho từng loại khối:
//!
//! | loại            | Markdown                                                       |
//! |-----------------|----------------------------------------------------------------|
//! | `heading`       | `#`×`props.level`                                              |
//! | `bulleted_list` | `- chữ`                                                        |
//! | `numbered_list` | `1. chữ`, đánh số liên tiếp trong một dãy                      |
//! | `todo`          | `- [x] chữ` / `- [ ] chữ` theo `props.checked`                 |
//! | `quote`         | `> chữ`                                                        |
//! | `code`          | rào ```` ```ngôn-ngữ ```` theo `props.language`                |
//! | `math`          | `$$ … $$`                                                      |
//! | `divider`       | `---`                                                          |
//! | `image`         | `![alt](nguồn "chú thích")`                                    |
//! | `table`         | giữ nguyên hàng `\| a \| b \|`, các hàng liền nhau không cách dòng |
//! | `callout`       | trích dẫn có nhãn cảnh báo kiểu GitHub: `> [!WARNING]`         |
//! | `toggle`        | `<details><summary>chữ</summary> … khối con … </details>`      |
//! | `embed`         | liên kết `[tiêu đề](url)`                                      |
//! | `attachment`    | liên kết `[tên tệp](nguồn)`                                    |
//!
//! Chữ **bên trong** ảnh và tệp (OCR, chép lời) cắm vào đúng một chỗ: [`media_text`].

use serde_json::Value;

// ---------------------------------------------------------------------------------------------
// Khối đã lưu → khối đã biết loại
// ---------------------------------------------------------------------------------------------

/// Một hàng `page_blocks` đúng như cơ sở dữ liệu giữ, đọc qua [`blocks_json_sql`].
#[derive(Debug, Clone, serde::Deserialize)]
pub struct StoredBlock {
    pub id: i64,
    pub parent_block_id: Option<i64>,
    pub block_type: String,
    pub content: String,
    #[serde(default)]
    pub props: Value,
}

/// Biểu thức SQL trả về mọi khối của trang `page` dưới dạng một mảng JSON các [`StoredBlock`],
/// sắp theo `(position, id)` — đúng thứ tự trình soạn thảo hiện.
///
/// Mọi nơi đọc khối để dựng Markdown dùng chung biểu thức này, nên không nơi nào lỡ quên
/// `block_type` hay `props` như bản xuất cũ.
pub fn blocks_json_sql(page: &str) -> String {
    format!(
        "coalesce((SELECT jsonb_agg(jsonb_build_object(
                          'id', b.id,
                          'parent_block_id', b.parent_block_id,
                          'block_type', b.block_type,
                          'content', b.content,
                          'props', b.props)
                      ORDER BY b.position, b.id)
                     FROM page_blocks b WHERE b.page_id = {page}),
                  '[]'::jsonb)"
    )
}

/// Một khối đã biết loại, đủ để kết xuất ra Markdown, HTML và PDF.
///
/// Danh sách bám `crate::pages::blocks::BLOCK_TYPES`; `attachment` đã có chỗ sẵn dù lược đồ
/// hiện chưa nhận kiểu đó.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    Paragraph(String),
    Heading {
        level: usize,
        text: String,
    },
    BulletedList(String),
    NumberedList {
        /// Số bắt đầu, chỉ có nghĩa ở mục đầu của một dãy; các mục sau đếm tiếp.
        start: Option<u64>,
        text: String,
    },
    Todo {
        checked: bool,
        text: String,
    },
    /// Khối gấp mở. Nội dung bên trong nằm ở các khối con.
    Toggle {
        collapsed: bool,
        text: String,
    },
    Quote(String),
    Code {
        language: String,
        text: String,
    },
    Divider,
    Image {
        alt: String,
        source: String,
        caption: String,
        /// Chữ đọc được từ chính tấm ảnh, lấy qua [`media_text`].
        extracted: Option<String>,
    },
    /// Một hàng bảng; các hàng liền nhau được gom lại khi kết xuất.
    TableRow(Vec<String>),
    /// Hàng gạch ngang phân cách tiêu đề bảng với phần thân, kèm số cột để dựng lại đúng.
    TableSeparator(usize),
    Math(String),
    Callout {
        level: String,
        text: String,
    },
    Embed {
        label: String,
        source: String,
    },
    Attachment {
        name: String,
        source: String,
        /// Chữ đọc được từ chính tệp (chép lời, trích văn bản), lấy qua [`media_text`].
        extracted: Option<String>,
    },
}

/// **Điểm cắm duy nhất** cho chữ nằm *bên trong* ảnh, tệp đính kèm, chữ viết tay và video.
///
/// Hôm nay chưa có OCR hay chép lời nên hàm luôn trả `None`, và ảnh/tệp chỉ đóng góp alt, chú
/// thích và tên tệp. Khi có bộ OCR/chép lời, kết quả của nó (lưu theo `props.attachment`) được
/// trả ra ở đây; Markdown, HTML, PDF và chỉ mục tìm kiếm tự nhận thêm phần chữ đó mà không phải
/// sửa nơi nào khác.
pub fn media_text(_block_type: &str, _props: &Value) -> Option<String> {
    None
}

fn prop_str<'a>(props: &'a Value, key: &str) -> Option<&'a str> {
    props
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

/// Gỡ dấu đầu dòng mà trình soạn thảo web viết kèm, để nội dung chỉ còn phần chữ.
fn strip_marker(content: &str, markers: &[&str]) -> String {
    let trimmed = content.trim();
    for marker in markers {
        if let Some(rest) = trimmed.strip_prefix(marker) {
            return rest.trim_start().to_string();
        }
    }
    trimmed.to_string()
}

/// Gỡ dấu `#` đầu dòng, trả về cả số dấu đã gỡ để suy ra cấp khi `props` không nói.
fn strip_hashes(content: &str) -> (Option<usize>, String) {
    let trimmed = content.trim();
    let hashes = trimmed.chars().take_while(|c| *c == '#').count();
    if hashes == 0 || hashes > 6 {
        return (None, trimmed.to_string());
    }
    match trimmed[hashes..].strip_prefix(' ') {
        Some(text) => (Some(hashes), text.trim().to_string()),
        None => (None, trimmed.to_string()),
    }
}

/// Gỡ `1. ` hoặc `12) ` đầu dòng của danh sách có số (trình soạn thảo web viết `- `).
fn strip_number(content: &str) -> String {
    let trimmed = content.trim();
    let digits = trimmed.chars().take_while(char::is_ascii_digit).count();
    if digits > 0 {
        let rest = &trimmed[digits..];
        if let Some(text) = rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") ")) {
            return text.trim_start().to_string();
        }
    }
    strip_marker(trimmed, &["- ", "* ", "+ "])
}

/// `![alt](nguồn)` → `(alt, nguồn)`.
fn parse_image_markdown(content: &str) -> Option<(String, String)> {
    let rest = content.trim().strip_prefix("![")?;
    let (alt, rest) = rest.split_once("](")?;
    let source = rest.strip_suffix(')')?;
    Some((alt.to_string(), source.to_string()))
}

/// Tệp trong kho tệp → đường dẫn tải về.
fn attachment_source(props: &Value) -> Option<String> {
    prop_str(props, "attachment").map(|id| format!("/api/attachments/{id}"))
}

fn table_block(content: &str) -> Block {
    let cells: Vec<String> = content
        .trim()
        .trim_matches('|')
        .split('|')
        .map(|cell| cell.trim().to_string())
        .collect();
    let separator = cells
        .iter()
        .all(|cell| !cell.is_empty() && cell.chars().all(|c| c == '-' || c == ':'));
    if separator {
        Block::TableSeparator(cells.len())
    } else {
        Block::TableRow(cells)
    }
}

impl Block {
    /// Dựng một khối từ đúng những gì cơ sở dữ liệu giữ: kiểu, nội dung và thuộc tính.
    pub fn from_stored(block_type: &str, content: &str, props: &Value) -> Self {
        match block_type {
            "heading" => {
                let (from_text, text) = strip_hashes(content);
                let level = props
                    .get("level")
                    .and_then(Value::as_u64)
                    .map(|level| level as usize)
                    .or(from_text)
                    .unwrap_or(1)
                    .clamp(1, 6);
                Block::Heading { level, text }
            }
            "bulleted_list" => Block::BulletedList(strip_marker(content, &["- ", "* ", "+ "])),
            "numbered_list" => Block::NumberedList {
                start: props.get("index").and_then(Value::as_u64),
                text: strip_number(content),
            },
            "todo" => Block::Todo {
                checked: props
                    .get("checked")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                text: strip_marker(content, &["- [x] ", "- [X] ", "- [ ] ", "- ", "* "]),
            },
            "toggle" => Block::Toggle {
                collapsed: props
                    .get("collapsed")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                text: content.trim().to_string(),
            },
            "quote" => Block::Quote(strip_marker(content, &["> ", ">"])),
            "code" => Block::Code {
                language: prop_str(props, "language").unwrap_or("plain").to_string(),
                text: content.trim_end().to_string(),
            },
            "divider" => Block::Divider,
            // Sơ đồ Mermaid/PlantUML: Markdown giữ nguyên mã nguồn trong khối rào có tên engine,
            // đúng dạng các trình đọc Markdown khác hiểu được.
            "diagram" => Block::Code {
                language: prop_str(props, "engine").unwrap_or("mermaid").to_string(),
                text: content.trim_end().to_string(),
            },
            "image" => {
                let parsed = parse_image_markdown(content);
                let alt = prop_str(props, "alt")
                    .map(str::to_string)
                    .or_else(|| parsed.as_ref().map(|(alt, _)| alt.clone()))
                    .unwrap_or_else(|| content.trim().to_string());
                let source = attachment_source(props)
                    .or_else(|| parsed.map(|(_, source)| source))
                    .or_else(|| prop_str(props, "src").map(str::to_string))
                    .unwrap_or_default();
                Block::Image {
                    alt,
                    source,
                    caption: prop_str(props, "caption").unwrap_or_default().to_string(),
                    extracted: media_text(block_type, props),
                }
            }
            "table" => table_block(content),
            "math" => Block::Math(
                prop_str(props, "latex")
                    .unwrap_or(content.trim())
                    .to_string(),
            ),
            "callout" => Block::Callout {
                level: prop_str(props, "level").unwrap_or("note").to_string(),
                text: content.trim().to_string(),
            },
            "embed" => {
                let source = prop_str(props, "url").unwrap_or(content.trim()).to_string();
                Block::Embed {
                    label: prop_str(props, "title")
                        .map(str::to_string)
                        .or_else(|| Some(content.trim().to_string()).filter(|c| !c.is_empty()))
                        .unwrap_or_else(|| source.clone()),
                    source,
                }
            }
            "attachment" => Block::Attachment {
                name: prop_str(props, "name")
                    .or_else(|| prop_str(props, "filename"))
                    .unwrap_or(content.trim())
                    .to_string(),
                source: attachment_source(props)
                    .or_else(|| prop_str(props, "url").map(str::to_string))
                    .unwrap_or_default(),
                extracted: media_text(block_type, props),
            },
            // `paragraph` và kiểu lạ (khối của một đợt sau): giữ nguyên chữ, không mất nội dung.
            _ => Block::Paragraph(content.trim().to_string()),
        }
    }

    /// Markdown của riêng khối này (không kèm khối con). `number` là số thứ tự đã tính cho mục
    /// danh sách có số. `inline` viết lại phần chữ người dùng gõ (liên kết); mã nguồn, công thức
    /// và đường dẫn không đi qua nó.
    fn markdown(&self, number: u64, inline: &dyn Fn(&str) -> String) -> String {
        match self {
            Block::Paragraph(text) => inline(text),
            Block::Heading { level, text } => format!("{} {}", "#".repeat(*level), inline(text)),
            Block::BulletedList(text) => format!("- {}", inline(text)),
            Block::NumberedList { text, .. } => format!("{number}. {}", inline(text)),
            Block::Todo { checked, text } => {
                let mark = if *checked { "x" } else { " " };
                format!("- [{mark}] {}", inline(text))
            }
            Block::Toggle { collapsed, text } => {
                let open = if *collapsed { "" } else { " open" };
                format!(
                    "<details{open}><summary>{}</summary>",
                    escape_html(&inline(text))
                )
            }
            Block::Quote(text) => prefix_lines(&inline(text), "> "),
            Block::Code { language, text } => {
                let info = if language == "plain" { "" } else { language };
                format!("```{info}\n{text}\n```")
            }
            Block::Divider => "---".to_string(),
            Block::Image {
                alt,
                source,
                caption,
                extracted,
            } => {
                let title = if caption.is_empty() {
                    String::new()
                } else {
                    format!(" \"{}\"", caption.replace('"', "'"))
                };
                with_extracted(
                    format!("![{}]({source}{title})", alt.replace(']', "\\]")),
                    extracted,
                )
            }
            Block::TableRow(cells) => format!(
                "| {} |",
                cells
                    .iter()
                    .map(|cell| inline(cell))
                    .collect::<Vec<_>>()
                    .join(" | ")
            ),
            Block::TableSeparator(columns) => {
                format!("| {} |", vec!["---"; (*columns).max(1)].join(" | "))
            }
            Block::Math(latex) => format!("$$\n{latex}\n$$"),
            Block::Callout { level, text } => prefix_lines(
                &format!("[!{}]\n{}", callout_alert(level), inline(text)),
                "> ",
            ),
            Block::Embed { label, source } => link(label, source),
            Block::Attachment {
                name,
                source,
                extracted,
            } => with_extracted(link(name, source), extracted),
        }
    }

    /// Chữ thuần của khối, cho PDF. Có thể nhiều dòng (khối mã, công thức).
    pub fn plain_text(&self, number: u64, inline: &dyn Fn(&str) -> String) -> String {
        match self {
            Block::Paragraph(text) | Block::Heading { text, .. } => inline(text),
            Block::BulletedList(text) => format!("• {}", inline(text)),
            Block::NumberedList { text, .. } => format!("{number}. {}", inline(text)),
            Block::Todo { checked, text } => {
                let mark = if *checked { '☑' } else { '☐' };
                format!("{mark} {}", inline(text))
            }
            Block::Toggle { text, .. } => format!("▸ {}", inline(text)),
            Block::Quote(text) => prefix_lines(&inline(text), "│ "),
            Block::Code { language, text } => {
                format!("[mã {language}]\n{}", prefix_lines(text, "    "))
            }
            Block::Divider => "─".repeat(40),
            Block::Image {
                alt,
                source,
                caption,
                extracted,
            } => {
                let caption = if caption.is_empty() {
                    String::new()
                } else {
                    format!(" — {caption}")
                };
                with_extracted(format!("[ảnh: {alt}{caption} — {source}]"), extracted)
            }
            Block::TableRow(cells) => cells
                .iter()
                .map(|cell| inline(cell))
                .collect::<Vec<_>>()
                .join(" | "),
            Block::TableSeparator(columns) => "-".repeat(columns * 4),
            Block::Math(latex) => format!("$$ {latex} $$"),
            Block::Callout { level, text } => {
                format!("[{}] {}", callout_label(level), inline(text))
            }
            Block::Embed { label, source } => format!("[nhúng: {label} — {source}]"),
            Block::Attachment {
                name,
                source,
                extracted,
            } => with_extracted(format!("[tệp: {name} — {source}]"), extracted),
        }
    }

    /// Nhóm liền mạch: các khối cùng nhóm đứng cạnh nhau thành **một** danh sách / bảng.
    pub fn group(&self) -> Group {
        match self {
            Block::BulletedList(_) | Block::Todo { .. } => Group::Bulleted,
            Block::NumberedList { .. } => Group::Numbered,
            Block::TableRow(_) | Block::TableSeparator(_) => Group::Table,
            _ => Group::None,
        }
    }
}

/// Nhóm các khối liền nhau dùng chung một thẻ bao (danh sách, bảng).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    None,
    Bulleted,
    Numbered,
    Table,
}

fn link(label: &str, source: &str) -> String {
    if source.is_empty() {
        label.to_string()
    } else {
        format!("[{label}]({source})")
    }
}

fn with_extracted(rendered: String, extracted: &Option<String>) -> String {
    match extracted {
        Some(text) if !text.trim().is_empty() => format!("{rendered}\n\n{}", text.trim()),
        _ => rendered,
    }
}

/// Nhãn tiếng Việt của từng mức khối nhấn mạnh, dùng cho PDF.
fn callout_label(level: &str) -> &'static str {
    match level {
        "warning" => "Cảnh báo",
        "danger" => "Nguy hiểm",
        "success" => "Hoàn thành",
        _ => "Lưu ý",
    }
}

/// Mức khối nhấn mạnh → loại cảnh báo của Markdown kiểu GitHub (`> [!WARNING]`).
fn callout_alert(level: &str) -> &'static str {
    match level {
        "warning" => "WARNING",
        "danger" => "CAUTION",
        "success" => "TIP",
        _ => "NOTE",
    }
}

/// Thêm tiền tố vào mọi dòng của một đoạn nhiều dòng.
fn prefix_lines(text: &str, prefix: &str) -> String {
    text.split('\n')
        .map(|line| format!("{prefix}{line}"))
        .collect::<Vec<_>>()
        .join("\n")
}

// ---------------------------------------------------------------------------------------------
// Cây khối
// ---------------------------------------------------------------------------------------------

/// Một khối cùng các khối con của nó (`parent_block_id`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub block: Block,
    pub children: Vec<Node>,
}

/// Dựng cây khối từ các hàng đã sắp theo `(position, id)`. Khối có cha không còn trên trang
/// được coi như khối ngoài cùng, để không mất nội dung.
pub fn tree(rows: &[StoredBlock]) -> Vec<Node> {
    use std::collections::{HashMap, HashSet};
    let ids: HashSet<i64> = rows.iter().map(|row| row.id).collect();
    let mut children: HashMap<Option<i64>, Vec<&StoredBlock>> = HashMap::new();
    for row in rows {
        let parent = row.parent_block_id.filter(|parent| ids.contains(parent));
        children.entry(parent).or_default().push(row);
    }
    fn build(
        parent: Option<i64>,
        children: &HashMap<Option<i64>, Vec<&StoredBlock>>,
        depth: usize,
    ) -> Vec<Node> {
        children
            .get(&parent)
            .map(|rows| {
                rows.iter()
                    .map(|row| Node {
                        block: Block::from_stored(&row.block_type, &row.content, &row.props),
                        // Chặn vòng lặp cha–con lỗi: quá sâu thì thôi không đi xuống nữa.
                        children: if depth < 32 {
                            build(Some(row.id), children, depth + 1)
                        } else {
                            Vec::new()
                        },
                    })
                    .collect()
            })
            .unwrap_or_default()
    }
    build(None, &children, 0)
}

/// Số thứ tự của từng khối trong một dãy anh em: mục danh sách có số đếm tiếp nhau, bắt đầu từ
/// `props.index` của mục đầu dãy.
pub fn numbering(nodes: &[Node]) -> Vec<u64> {
    let mut numbers = Vec::with_capacity(nodes.len());
    let mut previous: Option<u64> = None;
    for node in nodes {
        let number = match (&node.block, previous) {
            (Block::NumberedList { .. }, Some(previous)) => previous + 1,
            (Block::NumberedList { start, .. }, None) => start.unwrap_or(1).max(1),
            _ => 0,
        };
        previous = matches!(node.block, Block::NumberedList { .. }).then_some(number);
        numbers.push(number);
    }
    numbers
}

// ---------------------------------------------------------------------------------------------
// Markdown của cả trang
// ---------------------------------------------------------------------------------------------

/// Markdown của một dãy khối (cả cây con). `inline` viết lại phần chữ người dùng gõ.
pub fn markdown(nodes: &[Node], inline: &dyn Fn(&str) -> String) -> String {
    let numbers = numbering(nodes);
    let mut out = String::new();
    let mut previous: Option<Group> = None;
    for (node, number) in nodes.iter().zip(numbers) {
        let group = node.block.group();
        if let Some(previous) = previous {
            // Hàng bảng và mục danh sách liền nhau không được cách dòng, nếu không bảng vỡ và
            // danh sách tách đôi.
            out.push_str(if previous == group && group != Group::None {
                "\n"
            } else {
                "\n\n"
            });
        }
        previous = Some(group);
        out.push_str(&node.block.markdown(number, inline));
        if node.children.is_empty() {
            if matches!(node.block, Block::Toggle { .. }) {
                out.push_str("</details>");
            }
            continue;
        }
        let inner = markdown(&node.children, inline);
        match &node.block {
            Block::Toggle { .. } => {
                out.push_str("\n\n");
                out.push_str(&inner);
                out.push_str("\n\n</details>");
            }
            // Khối con của mục danh sách thụt vào đúng bề rộng dấu đầu dòng, thành danh sách lồng.
            Block::BulletedList(_) | Block::Todo { .. } | Block::NumberedList { .. } => {
                let width = if matches!(node.block, Block::NumberedList { .. }) {
                    format!("{number}. ").len()
                } else {
                    2
                };
                out.push('\n');
                out.push_str(&indent(&inner, width));
            }
            _ => {
                out.push_str("\n\n");
                out.push_str(&inner);
            }
        }
    }
    out
}

fn indent(text: &str, width: usize) -> String {
    let pad = " ".repeat(width);
    text.split('\n')
        .map(|line| {
            if line.is_empty() {
                String::new()
            } else {
                format!("{pad}{line}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

// ---------------------------------------------------------------------------------------------
// Markdown → chữ để đánh chỉ mục
// ---------------------------------------------------------------------------------------------

/// Chữ đưa vào chỉ mục tìm kiếm của một trang: **chính Markdown của trang** (qua [`markdown`]),
/// gỡ hết dấu cú pháp.
///
/// Nhờ đi cùng đường với bản xuất, mọi thứ bản xuất có thì tìm được: chữ trong việc cần làm,
/// ngôn ngữ của khối mã, alt và chú thích của ảnh, tiêu đề của khối nhúng, và sau này chữ từ
/// [`media_text`].
pub fn searchable_text(nodes: &[Node]) -> String {
    strip_markdown(&markdown(nodes, &|text| text.to_string()))
}

/// Gỡ dấu cú pháp Markdown (`#`, `-`, `[x]`, `>`, `|`, `---`, rào mã, `$$`, đích liên kết,
/// thẻ `<details>`), chỉ giữ chữ người đọc thấy. Bên trong rào mã giữ nguyên từng dòng.
pub fn strip_markdown(markdown: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut in_fence = false;
    for raw in markdown.lines() {
        let line = raw.trim();
        if let Some(info) = line.strip_prefix("```") {
            in_fence = !in_fence;
            // Ngôn ngữ của khối mã là chữ tìm được ("rust", "python").
            if in_fence && !info.trim().is_empty() {
                out.push(info.trim().to_string());
            }
            continue;
        }
        if in_fence {
            out.push(raw.to_string());
            continue;
        }
        let stripped = strip_line(line);
        if !stripped.is_empty() {
            out.push(stripped);
        }
    }
    out.join("\n")
}

fn strip_line(line: &str) -> String {
    let mut line = line;
    // Trích dẫn (cả lồng nhau) và nhãn cảnh báo kiểu GitHub.
    while let Some(rest) = line.strip_prefix('>') {
        line = rest.trim_start();
    }
    if line.starts_with("[!") && line.ends_with(']') {
        return String::new();
    }
    if line == "$$" || line == "</details>" {
        return String::new();
    }
    // Đường kẻ và hàng gạch của bảng.
    if !line.is_empty()
        && line
            .chars()
            .all(|c| matches!(c, '-' | '|' | ':' | ' ' | '*' | '_'))
    {
        return String::new();
    }
    let hashes = line.chars().take_while(|c| *c == '#').count();
    if (1..=6).contains(&hashes) && line[hashes..].starts_with(' ') {
        line = line[hashes..].trim_start();
    }
    for marker in ["- [x] ", "- [X] ", "- [ ] ", "- ", "* ", "+ "] {
        if let Some(rest) = line.strip_prefix(marker) {
            line = rest;
            break;
        }
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    if digits > 0 && line[digits..].starts_with(". ") {
        line = &line[digits + 2..];
    }
    let mut text = strip_inline(line);
    let summary = text
        .strip_prefix("<details open><summary>")
        .or_else(|| text.strip_prefix("<details><summary>"));
    if let Some(rest) = summary {
        let rest = rest
            .trim_end_matches("</details>")
            .trim_end_matches("</summary>");
        text = unescape_html(rest);
    }
    // Ô bảng: `|` thành dấu ngắt câu, để hai ô kề nhau không thành một cụm từ giả.
    if text.starts_with('|') {
        text = text
            .trim_matches('|')
            .split('|')
            .map(str::trim)
            .filter(|cell| !cell.is_empty())
            .collect::<Vec<_>>()
            .join("; ");
    }
    text.trim().to_string()
}

/// Ngược của [`escape_html`], cho dòng tóm tắt của khối gấp mở.
fn unescape_html(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

/// Liên kết và ảnh chỉ còn phần chữ (`[nhãn](đích)` → `nhãn`, `![alt](nguồn "chú thích")` →
/// `alt chú thích`); bỏ dấu nhấn mạnh `**`, `*`, `` ` `` để chúng không cắt đôi cụm từ.
fn strip_inline(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(start) = rest.find('[') {
        let (before, candidate) = rest.split_at(start);
        let image = before.ends_with('!');
        out.push_str(if image {
            &before[..before.len() - 1]
        } else {
            before
        });
        let parsed = candidate[1..].split_once("](").and_then(|(label, after)| {
            after
                .split_once(')')
                .map(|(target, remaining)| (label, target, remaining))
        });
        match parsed {
            Some((label, target, remaining)) => {
                out.push_str(label);
                // Chú thích ảnh nằm trong ngoặc kép sau đường dẫn.
                if let Some((_, title)) = target.split_once(" \"") {
                    out.push_str(" . ");
                    out.push_str(title.trim_end_matches('"'));
                }
                rest = remaining;
            }
            None => {
                if image {
                    out.push('!');
                }
                out.push('[');
                rest = &candidate[1..];
            }
        }
    }
    out.push_str(rest);
    out.replace("**", "").replace(['*', '`'], "")
}

// ---------------------------------------------------------------------------------------------
// Dùng chung cho HTML
// ---------------------------------------------------------------------------------------------

/// Thoát các ký tự có nghĩa trong HTML. Nội dung khối là văn bản người dùng gõ, nên phải thoát
/// trước khi ghép vào tệp HTML.
pub fn escape_html(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            other => escaped.push(other),
        }
    }
    escaped
}

/// Đường dẫn an toàn để đặt vào `href`/`src`: chỉ nhận đường dẫn trong ứng dụng hoặc
/// `http(s)`/`mailto`, nên `javascript:` và các lược đồ khác không vào được tệp HTML.
pub fn safe_url(url: &str) -> &str {
    let trimmed = url.trim();
    let safe = (trimmed.starts_with('/') && !trimmed.starts_with("//"))
        || trimmed.starts_with('#')
        || trimmed.starts_with("http://")
        || trimmed.starts_with("https://")
        || trimmed.starts_with("mailto:");
    if safe {
        trimmed
    } else {
        ""
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn plain(text: &str) -> String {
        text.to_string()
    }

    fn block(block_type: &str, content: &str, props: Value) -> Block {
        Block::from_stored(block_type, content, &props)
    }

    fn row(
        id: i64,
        parent: Option<i64>,
        block_type: &str,
        content: &str,
        props: Value,
    ) -> StoredBlock {
        StoredBlock {
            id,
            parent_block_id: parent,
            block_type: block_type.into(),
            content: content.into(),
            props,
        }
    }

    fn md(rows: &[StoredBlock]) -> String {
        markdown(&tree(rows), &plain)
    }

    #[test]
    fn stored_type_and_props_decide_the_block_kind() {
        assert_eq!(
            block("heading", "Tiêu đề cấp hai", json!({"level": 2})),
            Block::Heading {
                level: 2,
                text: "Tiêu đề cấp hai".into()
            }
        );
        assert_eq!(
            block("todo", "Việc đã xong", json!({"checked": true})),
            Block::Todo {
                checked: true,
                text: "Việc đã xong".into()
            }
        );
        // Văn bản trông như tiêu đề nhưng lưu là đoạn văn thì vẫn là đoạn văn: không đoán.
        assert_eq!(
            block("paragraph", "# không phải tiêu đề", json!({})),
            Block::Paragraph("# không phải tiêu đề".into())
        );
        assert_eq!(
            block("image", "", json!({"attachment": "abc", "alt": "Sơ đồ"})),
            Block::Image {
                alt: "Sơ đồ".into(),
                source: "/api/attachments/abc".into(),
                caption: String::new(),
                extracted: None,
            }
        );
        assert_eq!(
            block("table", "| --- | --- |", json!({"separator": true})),
            Block::TableSeparator(2)
        );
    }

    #[test]
    fn a_heading_stays_a_heading_whether_or_not_the_text_carries_markers() {
        let bare = block("heading", "Tiêu đề cấp hai", json!({"level": 2}));
        let marked = block("heading", "## Tiêu đề cấp hai", json!({"level": 2}));
        assert_eq!(bare, marked);
        assert_eq!(
            md(&[row(1, None, "bulleted_list", "- Việc một", json!({}))]),
            "- Việc một"
        );
        assert_eq!(
            md(&[row(1, None, "quote", "> Trích dẫn", json!({}))]),
            "> Trích dẫn"
        );
    }

    #[test]
    fn every_block_type_has_its_markdown() {
        let rows = [
            row(1, None, "paragraph", "Đoạn văn.", json!({})),
            row(2, None, "heading", "Tiêu đề", json!({"level": 2})),
            row(3, None, "bulleted_list", "Gạch một", json!({})),
            row(4, None, "bulleted_list", "Gạch hai", json!({})),
            row(5, None, "numbered_list", "- Số một", json!({"index": 1})),
            row(6, None, "numbered_list", "- Số hai", json!({"index": 1})),
            row(7, None, "todo", "Xong", json!({"checked": true})),
            row(8, None, "todo", "Chưa", json!({"checked": false})),
            row(9, None, "quote", "Trích", json!({})),
            row(10, None, "callout", "Cẩn thận", json!({"level": "warning"})),
            row(
                11,
                None,
                "code",
                "fn main() {}",
                json!({"language": "rust"}),
            ),
            row(12, None, "math", "E = mc^2", json!({})),
            row(13, None, "divider", "", json!({})),
            row(
                14,
                None,
                "image",
                "",
                json!({"attachment": "a1", "alt": "Sơ đồ", "caption": "Hình 1"}),
            ),
            row(
                15,
                None,
                "embed",
                "Video",
                json!({"url": "https://example.org/v"}),
            ),
            row(
                16,
                None,
                "attachment",
                "",
                json!({"attachment": "f1", "name": "bao-cao.pdf"}),
            ),
            row(17, None, "table", "| A | B |", json!({"row": 0})),
            row(
                18,
                None,
                "table",
                "| --- | --- |",
                json!({"separator": true}),
            ),
            row(19, None, "table", "| 1 | 2 |", json!({"row": 1})),
        ];
        assert_eq!(
            md(&rows),
            "Đoạn văn.\n\n\
             ## Tiêu đề\n\n\
             - Gạch một\n- Gạch hai\n\n\
             1. Số một\n2. Số hai\n\n\
             - [x] Xong\n- [ ] Chưa\n\n\
             > Trích\n\n\
             > [!WARNING]\n> Cẩn thận\n\n\
             ```rust\nfn main() {}\n```\n\n\
             $$\nE = mc^2\n$$\n\n\
             ---\n\n\
             ![Sơ đồ](/api/attachments/a1 \"Hình 1\")\n\n\
             [Video](https://example.org/v)\n\n\
             [bao-cao.pdf](/api/attachments/f1)\n\n\
             | A | B |\n| --- | --- |\n| 1 | 2 |"
        );
    }

    #[test]
    fn toggle_children_sit_inside_details_and_list_children_are_indented() {
        let rows = [
            row(1, None, "toggle", "Bấm để mở", json!({"collapsed": true})),
            row(2, Some(1), "paragraph", "Bên trong", json!({})),
            row(3, None, "bulleted_list", "Cha", json!({})),
            row(4, Some(3), "bulleted_list", "Con", json!({})),
        ];
        assert_eq!(
            md(&rows),
            "<details><summary>Bấm để mở</summary>\n\nBên trong\n\n</details>\n\n- Cha\n  - Con"
        );
        assert_eq!(
            md(&[row(1, None, "toggle", "Trống <b>", json!({}))]),
            "<details open><summary>Trống &lt;b&gt;</summary></details>"
        );
    }

    #[test]
    fn media_text_hook_flows_into_the_markdown() {
        let image = Block::Image {
            alt: "Bảng trắng".into(),
            source: "/api/attachments/x".into(),
            caption: String::new(),
            extracted: Some("chữ OCR đọc được".into()),
        };
        let nodes = [Node {
            block: image,
            children: Vec::new(),
        }];
        assert_eq!(
            markdown(&nodes, &plain),
            "![Bảng trắng](/api/attachments/x)\n\nchữ OCR đọc được"
        );
        assert!(searchable_text(&nodes).contains("chữ OCR đọc được"));
    }

    #[test]
    fn searchable_text_keeps_words_and_drops_syntax() {
        let rows = [
            row(1, None, "heading", "Kế hoạch", json!({"level": 2})),
            row(
                2,
                None,
                "todo",
                "Gửi **biên bản** họp",
                json!({"checked": true}),
            ),
            row(
                3,
                None,
                "code",
                "let x = 1; # giữ",
                json!({"language": "rust"}),
            ),
            row(
                4,
                None,
                "image",
                "",
                json!({"attachment": "a1", "alt": "Sơ đồ kiến trúc", "caption": "Hình một"}),
            ),
            row(5, None, "table", "| Tên | Tuổi |", json!({})),
            row(6, None, "table", "| --- | --- |", json!({})),
            row(7, None, "divider", "", json!({})),
            row(8, None, "callout", "Chú ý", json!({"level": "warning"})),
            row(9, None, "toggle", "Mở ra", json!({})),
            row(
                10,
                None,
                "embed",
                "Trang nhúng",
                json!({"url": "https://example.org"}),
            ),
        ];
        assert_eq!(
            searchable_text(&tree(&rows)),
            "Kế hoạch\nGửi biên bản họp\nrust\nlet x = 1; # giữ\n\
             Sơ đồ kiến trúc . Hình một\nTên; Tuổi\nChú ý\nMở ra\nTrang nhúng"
        );
    }

    #[test]
    fn pdf_text_tells_headings_lists_and_todos_apart() {
        assert_eq!(
            block("bulleted_list", "Mục", json!({})).plain_text(0, &plain),
            "• Mục"
        );
        assert_eq!(
            block("todo", "Xong", json!({"checked": true})).plain_text(0, &plain),
            "☑ Xong"
        );
        assert_eq!(
            block("todo", "Chưa", json!({})).plain_text(0, &plain),
            "☐ Chưa"
        );
        assert_eq!(
            block("image", "![Sơ đồ](/tep/so-do.png)", json!({})).plain_text(0, &plain),
            "[ảnh: Sơ đồ — /tep/so-do.png]"
        );
    }

    #[test]
    fn a_block_whose_parent_is_gone_is_kept_at_the_top() {
        let rows = [row(5, Some(99), "paragraph", "Mồ côi", json!({}))];
        assert_eq!(md(&rows), "Mồ côi");
    }

    #[test]
    fn html_escaping_leaves_vietnamese_alone_but_neutralises_markup() {
        assert_eq!(
            escape_html("<b>Nguyễn</b> & \"Hoà\""),
            "&lt;b&gt;Nguyễn&lt;/b&gt; &amp; &quot;Hoà&quot;"
        );
    }

    #[test]
    fn only_in_app_and_web_links_reach_the_html() {
        assert_eq!(safe_url("/api/attachments/abc"), "/api/attachments/abc");
        assert_eq!(safe_url("https://example.org"), "https://example.org");
        assert_eq!(safe_url("javascript:alert(1)"), "");
        assert_eq!(safe_url("//evil.example"), "");
    }
}
