//! Cách đọc một khối: `page_blocks.content` giữ văn bản kiểu Markdown nhẹ, đúng như các khối
//! đã có sẵn trong hệ thống (`# Báo cáo tuần`, `- Mục một`).
//!
//! Nhập thì dựng ra những dòng này, xuất thì đọc lại chúng. Nhờ vậy khu vực `search-data`
//! không phải thêm cột kiểu khối vào lược đồ của nhóm trang.

/// Một khối đã nhận dạng được loại.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    Heading {
        level: usize,
        text: String,
    },
    ListItem(String),
    /// Một hàng bảng; các hàng liền nhau được gom lại khi kết xuất.
    TableRow(Vec<String>),
    /// Hàng gạch ngang phân cách tiêu đề bảng với phần thân, kèm số cột để dựng lại đúng.
    TableSeparator(usize),
    Image {
        alt: String,
        source: String,
    },
    Paragraph(String),
}

impl Block {
    /// Kiểu khối tương ứng trong `page_blocks.block_type`.
    ///
    /// Nhập tệp phải ghi đúng kiểu này chứ không để mặc định `paragraph`: trình soạn thảo
    /// dựng khối theo kiểu, nên một hàng bảng ghi nhầm thành đoạn văn sẽ hiện ra nguyên dấu
    /// gạch đứng thay vì thành bảng.
    pub fn block_type(&self) -> &'static str {
        match self {
            Self::Heading { .. } => "heading",
            Self::ListItem(_) => "bulleted_list",
            Self::TableRow(_) | Self::TableSeparator(_) => "table",
            // Cố ý **không** trả "image": kiểu khối ảnh của hệ thống đòi một tệp trong kho
            // tệp (`props.attachment`), mà ảnh trong tệp nhập vào mới chỉ là một đường dẫn
            // chưa được tải lên. Giữ nguyên dòng Markdown thì bản xuất vẫn ra đúng ảnh, còn
            // khối ảnh rỗng thì không.
            Self::Image { .. } | Self::Paragraph(_) => "paragraph",
        }
    }

    /// Nhận dạng một khối từ nội dung văn bản của nó.
    pub fn parse(content: &str) -> Self {
        let trimmed = content.trim();
        if let Some(rest) = trimmed.strip_prefix('#') {
            let level = 1 + rest.chars().take_while(|c| *c == '#').count();
            let text = rest.trim_start_matches('#').trim().to_string();
            return Block::Heading {
                level: level.min(6),
                text,
            };
        }
        if let Some(rest) = trimmed.strip_prefix("- ") {
            return Block::ListItem(rest.trim().to_string());
        }
        if let Some(image) = parse_image(trimmed) {
            return image;
        }
        if trimmed.starts_with('|') && trimmed.ends_with('|') && trimmed.len() > 1 {
            let cells: Vec<String> = trimmed
                .trim_matches('|')
                .split('|')
                .map(|cell| cell.trim().to_string())
                .collect();
            if cells
                .iter()
                .all(|cell| !cell.is_empty() && cell.chars().all(|c| c == '-' || c == ':'))
            {
                return Block::TableSeparator(cells.len());
            }
            return Block::TableRow(cells);
        }
        Block::Paragraph(trimmed.to_string())
    }

    /// Dựng lại dòng Markdown của khối, sau khi đã viết lại các liên kết.
    pub fn to_markdown(&self) -> String {
        match self {
            Block::Heading { level, text } => format!("{} {text}", "#".repeat(*level)),
            Block::ListItem(text) => format!("- {text}"),
            Block::TableRow(cells) => format!("| {} |", cells.join(" | ")),
            Block::TableSeparator(columns) => {
                format!("| {} |", vec!["---"; (*columns).max(1)].join(" | "))
            }
            Block::Image { alt, source } => format!("![{alt}]({source})"),
            Block::Paragraph(text) => text.clone(),
        }
    }

    /// Văn bản thuần của khối, dùng cho PDF.
    pub fn plain_text(&self) -> String {
        match self {
            Block::Heading { text, .. } => text.clone(),
            Block::ListItem(text) => format!("• {text}"),
            Block::TableRow(cells) => cells.join(" | "),
            Block::TableSeparator(columns) => "-".repeat(columns * 4),
            Block::Image { alt, source } => format!("[ảnh: {alt} — {source}]"),
            Block::Paragraph(text) => text.clone(),
        }
    }
}

fn parse_image(trimmed: &str) -> Option<Block> {
    let rest = trimmed.strip_prefix("![")?;
    let (alt, rest) = rest.split_once("](")?;
    let source = rest.strip_suffix(')')?;
    Some(Block::Image {
        alt: alt.to_string(),
        source: source.to_string(),
    })
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_every_block_kind() {
        assert_eq!(
            Block::parse("## Mục tiêu"),
            Block::Heading {
                level: 2,
                text: "Mục tiêu".into()
            }
        );
        assert_eq!(
            Block::parse("- Việc một"),
            Block::ListItem("Việc một".into())
        );
        assert_eq!(
            Block::parse("| Tên | Tuổi |"),
            Block::TableRow(vec!["Tên".into(), "Tuổi".into()])
        );
        assert_eq!(Block::parse("| --- | --- |"), Block::TableSeparator(2));
        assert_eq!(
            Block::parse("![Sơ đồ](/tep/so-do.png)"),
            Block::Image {
                alt: "Sơ đồ".into(),
                source: "/tep/so-do.png".into()
            }
        );
        assert_eq!(
            Block::parse("Một đoạn bình thường."),
            Block::Paragraph("Một đoạn bình thường.".into())
        );
    }

    #[test]
    fn markdown_round_trips_each_block_kind() {
        for line in [
            "## Mục tiêu",
            "- Việc một",
            "| Tên | Tuổi |",
            "| --- | --- |",
            "![Sơ đồ](/tep/so-do.png)",
            "Một đoạn bình thường.",
        ] {
            assert_eq!(Block::parse(line).to_markdown(), line);
        }
    }

    #[test]
    fn html_escaping_leaves_vietnamese_alone_but_neutralises_markup() {
        assert_eq!(
            escape_html("<b>Nguyễn</b> & \"Hoà\""),
            "&lt;b&gt;Nguyễn&lt;/b&gt; &amp; &quot;Hoà&quot;"
        );
    }
}
