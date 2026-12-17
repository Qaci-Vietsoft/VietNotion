#![allow(non_snake_case)] // Tên bài kiểm trùng khóa tình huống trong đặc tả.

//! Tình huống của `search-data/export`.
//!
//! Bài kiểm PDF không đọc lại chữ trong tệp — PDF ghi chữ bằng mã hình (glyph id), không phải
//! bằng ký tự. Thay vào đó nó kiểm đúng hai điều quyết định việc máy khác hiện đủ dấu hay
//! không: phông có đủ hình cho mọi chữ tiếng Việt, và cả phông đó được nhúng vào tệp, với dãy
//! mã hình trong tệp đúng bằng dãy mã hình của chuỗi gốc.

mod support;

use std::sync::Arc;

use axum::{
    body::Body,
    http::{Request, StatusCode},
    Router,
};
use base64::Engine;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;
use vietnotion_server::{app, auth::DevAuthProvider, AppState};

/// Phông nhúng vào PDF, đọc lại từ đúng tệp mà mã nguồn nhúng.
const FONT: &[u8] = include_bytes!("../assets/fonts/DejaVuSans.ttf");

struct Fixture {
    router: Router,
    owner: String,
    /// Chỉ được xem cây trang trừ "Trang kín".
    reader: String,
}

impl Fixture {
    async fn open(db: PgPool) -> Self {
        let state = AppState::new(Some(db.clone())).with_auth_provider(Arc::new(
            DevAuthProvider::from_config(db.clone(), true).unwrap(),
        ));
        let router = app(state);
        let owner = login(&router, "chủ").await;
        let reader = login(&router, "người đọc").await;
        sqlx::raw_sql(
            "INSERT INTO workspaces(name) VALUES ('Nhóm');
             INSERT INTO workspace_members VALUES (1,1,'member'),(1,2,'member');
             INSERT INTO pages(workspace_id,parent_id,title,inherit_permissions,created_by) VALUES
                 (1,NULL,'Sổ tay',true,1),
                 (1,1,'Trang con',true,1),
                 (1,1,'Trang kín',false,1),
                 (1,2,'Trang cháu',true,1);
             INSERT INTO page_permissions VALUES (1,2,'viewer');
             -- Khối lưu đúng như trình soạn thảo web ghi: có kiểu, có thuộc tính.
             INSERT INTO page_blocks(page_id,block_type,content,props) VALUES
                 (1,'heading','# Giới thiệu','{\"level\":1}'),
                 (1,'paragraph','Xem [Trang con](/pages/2) và [tài liệu khác](/pages/3).','{}'),
                 (1,'table','| Tên | Tuổi |','{\"row\":0}'),
                 (1,'table','| --- | --- |','{\"separator\":true}'),
                 (1,'table','| Nguyễn Thị Hoà | 30 |','{\"row\":1}'),
                 (1,'image','![Sơ đồ](/tep/so-do.png)','{}'),
                 (2,'bulleted_list','- Việc một','{}'),
                 (4,'paragraph','Nội dung trang cháu.','{}');",
        )
        .execute(&db)
        .await
        .unwrap();
        Self {
            router,
            owner,
            reader,
        }
    }

    async fn export(&self, token: &str, format: &str) -> Value {
        let request = Request::builder()
            .method("GET")
            .uri(format!("/api/pages/1/export/{format}"))
            .header("authorization", format!("Bearer {token}"))
            .body(Body::empty())
            .unwrap();
        let response = self.router.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK, "{format}");
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        serde_json::from_slice(&bytes).unwrap()
    }
}

async fn login(router: &Router, subject: &str) -> String {
    let request = Request::builder()
        .method("POST")
        .uri("/api/auth/login")
        .header("content-type", "application/json")
        .body(Body::from(json!({"subject": subject}).to_string()))
        .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    body["token"].as_str().unwrap().to_string()
}

/// Toàn bộ chữ cái tiếng Việt có dấu, cả thường lẫn hoa, dựng từ từng nguyên âm và từng thanh.
fn vietnamese_alphabet() -> Vec<char> {
    const ROWS: [&str; 12] = [
        "aàáạảã",
        "ăằắặẳẵ",
        "âầấậẩẫ",
        "eèéẹẻẽ",
        "êềếệểễ",
        "iìíịỉĩ",
        "oòóọỏõ",
        "ôồốộổỗ",
        "ơờớợởỡ",
        "uùúụủũ",
        "ưừứựửữ",
        "yỳýỵỷỹ",
    ];
    let mut letters: Vec<char> = "bcdghklmnpqrstvxđ".chars().collect();
    for row in ROWS {
        letters.extend(row.chars());
    }
    letters
        .iter()
        .flat_map(|letter| {
            std::iter::once(*letter).chain(letter.to_uppercase().collect::<Vec<_>>())
        })
        .collect()
}

#[tokio::test]
async fn search_data_export__xuat_cay_trang_ra_markdown() {
    support::with_database(|db| async move {
        let fixture = Fixture::open(db).await;
        let body = fixture.export(&fixture.owner, "markdown").await;
        let content = body["content"].as_str().unwrap();

        // Đúng thứ tự và đúng cấp: trang gốc, rồi trang con, rồi trang cháu, rồi trang kín.
        let order: Vec<&str> = ["# Sổ tay", "## Trang con", "### Trang cháu", "## Trang kín"]
            .into_iter()
            .collect();
        let mut cursor = 0;
        for heading in order {
            let at = content[cursor..]
                .find(heading)
                .unwrap_or_else(|| panic!("thiếu {heading} trong:\n{content}"));
            cursor += at + heading.len();
        }
        assert!(content.contains("- Việc một"), "{content}");
        assert!(content.contains("Nội dung trang cháu."), "{content}");
        assert_eq!(body["pages_exported"], json!(4));
    })
    .await;
}

#[tokio::test]
async fn search_data_export__xuat_khoi_bang_va_anh() {
    support::with_database(|db| async move {
        let fixture = Fixture::open(db).await;

        let markdown = fixture.export(&fixture.owner, "markdown").await;
        let markdown = markdown["content"].as_str().unwrap();
        assert!(markdown.contains("| Nguyễn Thị Hoà | 30 |"), "{markdown}");
        assert!(markdown.contains("![Sơ đồ](/tep/so-do.png)"), "{markdown}");

        let html = fixture.export(&fixture.owner, "html").await;
        let html = html["content"].as_str().unwrap();
        assert!(html.contains("<table>"), "{html}");
        assert!(html.contains("<td>Nguyễn Thị Hoà</td>"), "{html}");
        assert!(
            html.contains("<img src=\"/tep/so-do.png\" alt=\"Sơ đồ\">"),
            "{html}"
        );

        // PDF: nội dung bảng và ảnh đi vào tệp dưới dạng chữ (xem bài kiểm đơn vị
        // `pdf_lines_keep_tables_and_images_as_readable_text`), nên ở đây chỉ kiểm tệp dựng
        // được và có hình vẽ chữ.
        let pdf = fixture.export(&fixture.owner, "pdf").await;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(pdf["content_base64"].as_str().unwrap())
            .unwrap();
        assert!(bytes.starts_with(b"%PDF"));
        assert!(bytes.len() > 1000);
    })
    .await;
}

#[tokio::test]
async fn search_data_export__cay_co_trang_bi_gioi_han() {
    support::with_database(|db| async move {
        let fixture = Fixture::open(db).await;
        let body = fixture.export(&fixture.reader, "markdown").await;
        let content = body["content"].as_str().unwrap();

        assert!(
            !content.contains("Trang kín"),
            "tiêu đề trang ngoài quyền cũng không được lọt vào bản xuất:\n{content}"
        );
        assert_eq!(
            body["excluded_pages"],
            json!(1),
            "báo cáo phải nêu đã loại bao nhiêu trang"
        );
        assert_eq!(body["pages_exported"], json!(3));
    })
    .await;
}

#[tokio::test]
async fn search_data_export__mo_pdf_tren_may_khac() {
    support::with_database(|db| async move {
        // 1. Phông có đủ hình cho mọi chữ tiếng Việt có dấu, kể cả ễ, ự, ọ và Đ.
        let face = ttf_parser::Face::parse(FONT, 0).expect("đọc được phông");
        let missing: Vec<char> = vietnamese_alphabet()
            .into_iter()
            .filter(|letter| face.glyph_index(*letter).is_none())
            .collect();
        assert!(missing.is_empty(), "phông thiếu hình cho {missing:?}");

        // 2. Cả phông đó được nhúng vào tệp PDF, nên máy không cài phông vẫn hiện đủ dấu.
        let fixture = Fixture::open(db).await;
        let pdf = fixture.export(&fixture.owner, "pdf").await;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(pdf["content_base64"].as_str().unwrap())
            .unwrap();
        assert!(bytes.starts_with(b"%PDF"));
        assert!(
            find(&bytes, b"FontFile2").is_some(),
            "tệp PDF phải nhúng chương trình phông"
        );
        assert!(
            bytes.len() > FONT.len(),
            "tệp PDF phải lớn hơn chính tệp phông, tức là đã chứa cả phông"
        );

        // 3. Dãy mã hình của "Nguyễn Thị Hoà" có mặt nguyên vẹn trong tệp: đúng từng chữ có
        // dấu, không chữ nào rơi về ô vuông.
        let expected: String = "Nguyễn Thị Hoà"
            .chars()
            .map(|letter| format!("{:04X}", face.glyph_index(letter).unwrap().0))
            .collect();
        let haystack = String::from_utf8_lossy(&bytes).to_uppercase();
        assert!(
            haystack.contains(&expected),
            "không thấy dãy mã hình {expected} trong tệp PDF"
        );
    })
    .await;
}

#[tokio::test]
async fn search_data_export__lien_ket_toi_trang_cung_ban_xuat() {
    support::with_database(|db| async move {
        let fixture = Fixture::open(db).await;

        let markdown = fixture.export(&fixture.owner, "markdown").await;
        let markdown = markdown["content"].as_str().unwrap();
        assert!(
            markdown.contains("[Trang con](#page-2)"),
            "liên kết tới trang cùng bản xuất phải thành liên kết nội bộ:\n{markdown}"
        );
        assert!(markdown.contains("{#page-2}"), "{markdown}");

        let html = fixture.export(&fixture.owner, "html").await;
        let html = html["content"].as_str().unwrap();
        assert!(html.contains("<a href=\"#page-2\">Trang con</a>"), "{html}");
        assert!(html.contains("id=\"page-2\""), "{html}");

        // Người đọc không xuất được "Trang kín", nên liên kết tới nó chỉ còn lại chữ.
        let limited = fixture.export(&fixture.reader, "markdown").await;
        let limited = limited["content"].as_str().unwrap();
        assert!(limited.contains("và tài liệu khác."), "{limited}");
        assert!(!limited.contains("/pages/3"), "{limited}");
    })
    .await;
}

/// Khối ghi **qua API** bằng kiểu và thuộc tính, nội dung trần không có dấu Markdown nào — đúng
/// hình dạng mà bản xuất cũ biến hết thành đoạn văn. Bản xuất phải dựng lại đúng cấu trúc.
#[tokio::test]
async fn typed_blocks_written_through_the_api_export_with_real_structure() {
    support::with_database(|db| async move {
        let f = support::pages::Fixture::new(db).await;
        let owner = f.login("chủ").await;
        let workspace = f.workspace("Nhóm", &[1]).await;
        let page = f.root_page(workspace, "Khối và định dạng", 1).await;
        let blocks = [
            json!({"type": "paragraph", "content": "Đoạn <mở> & đóng."}),
            json!({"type": "heading", "content": "Tiêu đề cấp hai", "props": {"level": 2}}),
            json!({"type": "bulleted_list", "content": "Gạch một"}),
            json!({"type": "bulleted_list", "content": "Gạch hai"}),
            json!({"type": "numbered_list", "content": "Số một"}),
            json!({"type": "numbered_list", "content": "Số hai"}),
            json!({"type": "todo", "content": "Việc đã xong", "props": {"checked": true}}),
            json!({"type": "todo", "content": "Việc chưa làm", "props": {"checked": false}}),
            json!({"type": "quote", "content": "Trích dẫn"}),
            json!({"type": "callout", "content": "Cẩn thận", "props": {"level": "warning"}}),
            json!({"type": "code", "content": "fn main() {\n    let a = 1 < 2;\n}", "props": {"language": "rust"}}),
            json!({"type": "math", "content": "E = mc^2"}),
            json!({"type": "divider", "content": ""}),
            json!({"type": "table", "content": "| A | B |", "props": {"row": 0}}),
            json!({"type": "table", "content": "| --- | --- |", "props": {"separator": true}}),
            json!({"type": "table", "content": "| 1 | 2 |", "props": {"row": 1}}),
        ];
        for block in blocks {
            f.block(page, &owner, block).await;
        }
        let toggle = f
            .block(page, &owner, json!({"type": "toggle", "content": "Bấm để mở", "props": {"collapsed": true}}))
            .await;
        f.block(
            page,
            &owner,
            json!({"type": "paragraph", "content": "Bên trong khối gấp", "parent_block_id": toggle}),
        )
        .await;

        let get = |format: &'static str| {
            let uri = format!("/api/pages/{page}/export/{format}");
            let token = owner.clone();
            let f = &f;
            async move { f.ok("GET", &uri, &token, json!({})).await }
        };

        let markdown = get("markdown").await;
        let markdown = markdown["content"].as_str().unwrap();
        for expected in [
            "## Tiêu đề cấp hai\n\n",
            "- Gạch một\n- Gạch hai\n\n",
            "1. Số một\n2. Số hai\n\n",
            "- [x] Việc đã xong\n- [ ] Việc chưa làm\n\n",
            "> Trích dẫn\n\n",
            "> [!WARNING]\n> Cẩn thận\n\n",
            "```rust\nfn main() {\n    let a = 1 < 2;\n}\n```\n\n",
            "$$\nE = mc^2\n$$\n\n",
            "\n---\n",
            "| A | B |\n| --- | --- |\n| 1 | 2 |\n\n",
            "<details><summary>Bấm để mở</summary>\n\nBên trong khối gấp\n\n</details>",
        ] {
            assert!(markdown.contains(expected), "thiếu {expected:?} trong:\n{markdown}");
        }

        let html = get("html").await;
        let html = html["content"].as_str().unwrap();
        for expected in [
            "<p>Đoạn &lt;mở&gt; &amp; đóng.</p>",
            "<h2>Tiêu đề cấp hai</h2>",
            "<ul>\n<li>Gạch một</li>\n<li>Gạch hai</li>\n</ul>",
            "<ol>\n<li>Số một</li>\n<li>Số hai</li>\n</ol>",
            "<input type=\"checkbox\" disabled checked> Việc đã xong",
            "<input type=\"checkbox\" disabled> Việc chưa làm",
            "<blockquote><p>Trích dẫn</p></blockquote>",
            "<aside class=\"callout callout-warning\">",
            "<pre><code class=\"language-rust\">fn main() {\n    let a = 1 &lt; 2;\n}</code></pre>",
            "<hr>",
            // Công thức xuất thành MathML, không còn là `$$…$$` thô.
            "<div class=\"math\"><math",
            "<table>\n<tr><th>A</th><th>B</th></tr>\n<tr><td>1</td><td>2</td></tr>\n</table>",
            "<details><summary>Bấm để mở</summary>\n<p>Bên trong khối gấp</p>\n</details>",
        ] {
            assert!(html.contains(expected), "thiếu {expected:?} trong:\n{html}");
        }
        assert!(!html.contains("<p>Tiêu đề cấp hai</p>"), "{html}");

        let pdf = get("pdf").await;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(pdf["content_base64"].as_str().unwrap())
            .unwrap();
        assert!(bytes.starts_with(b"%PDF"));
    })
    .await;
}

/// Vị trí đầu tiên của `needle` trong `haystack`.
fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}
