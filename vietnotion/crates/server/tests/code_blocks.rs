#![allow(non_snake_case)] // Tên bài kiểm trùng khóa tình huống trong đặc tả.

mod support;

use std::collections::HashSet;

use serde_json::json;
use support::pages::Fixture;
use vietnotion_server::pages::code;

async fn setup(db: sqlx::PgPool) -> (Fixture, String, i64) {
    let f = Fixture::new(db).await;
    let owner = f.login("chủ").await;
    let workspace = f.workspace("Nhóm", &[1]).await;
    let page = f.root_page(workspace, "Trang", 1).await;
    (f, owner, page)
}

#[tokio::test]
async fn pages_code_blocks__to_mau_theo_ngon_ngu_da_chon() {
    support::with_database(|db| async move {
        let (f, owner, page) = setup(db).await;
        let source = "// chú thích\nlet ten = \"Lan\";";
        f.block(
            page,
            &owner,
            json!({"type": "code", "content": source, "props": {"language": "Rust"}}),
        )
        .await;
        let saved = f.blocks(page, &owner).await;
        assert_eq!(saved[0]["props"]["language"], "Rust");
        assert_eq!(saved[0]["props"]["highlight"], "rust", "nhận ra ngôn ngữ");

        // Từ khóa, chuỗi và chú thích thuộc ba hạng khác nhau, nên máy khách tô khác màu.
        let tokens = code::tokens("Rust", source);
        let classes: HashSet<&str> = tokens.iter().map(|token| token.class).collect();
        for wanted in ["comment", "keyword", "string"] {
            assert!(classes.contains(wanted), "thiếu hạng {wanted}: {tokens:?}");
        }
        assert_eq!(
            code::joined(&tokens),
            source,
            "chia từ tố không sửa nội dung"
        );
    })
    .await;
}

#[tokio::test]
async fn pages_code_blocks__ngon_ngu_la_van_hien_duoc_ma() {
    support::with_database(|db| async move {
        let (f, owner, page) = setup(db).await;
        let source = "  dòng thụt đầu\n\n\tdòng tab\n";
        let block = f
            .block(
                page,
                &owner,
                json!({"type": "code", "content": source, "props": {"language": "ngôn-ngữ-lạ"}}),
            )
            .await;
        let saved = f.blocks(page, &owner).await;
        assert_eq!(
            saved[0]["props"]["language"], "ngôn-ngữ-lạ",
            "giữ lựa chọn của người dùng"
        );
        assert_eq!(
            saved[0]["props"]["highlight"], "plain",
            "hiện dạng chữ thuần"
        );
        assert_eq!(saved[0]["props"]["error"], json!(null), "không báo lỗi");
        assert_eq!(
            saved[0]["content"], source,
            "giữ nguyên xuống dòng và khoảng trắng"
        );

        let tokens = code::tokens("ngôn-ngữ-lạ", source);
        assert_eq!(tokens.len(), 1);
        assert_eq!(tokens[0].class, "text");
        assert_eq!(tokens[0].text, source);
        let _ = block;
    })
    .await;
}

#[tokio::test]
async fn pages_code_blocks__go_dau_sao_trong_khoi_ma() {
    support::with_database(|db| async move {
        let (f, owner, page) = setup(db).await;
        let source = "**text** và _gạch dưới_ và # không phải tiêu đề";
        let block = f
            .block(
                page,
                &owner,
                json!({"type": "code", "content": source, "props": {"language": "python"}}),
            )
            .await;
        // Không tự sửa: nguyên văn nằm trong cơ sở dữ liệu, không thành chữ in đậm.
        let stored: String = sqlx::query_scalar("SELECT content FROM page_blocks WHERE id = $1")
            .bind(block)
            .fetch_one(&f.db)
            .await
            .unwrap();
        assert_eq!(stored, source);
        let raw = f
            .ok(
                "GET",
                &format!("/api/pages/{page}/content/{block}/raw"),
                &owner,
                json!({}),
            )
            .await;
        assert_eq!(raw["text"], source);
        assert!(!raw["text"].as_str().unwrap().contains("<strong>"));
    })
    .await;
}

#[tokio::test]
async fn pages_code_blocks__sao_chep_ca_khoi() {
    support::with_database(|db| async move {
        let (f, owner, page) = setup(db).await;
        let source: String = (1..=40)
            .map(|line| format!("    dòng thứ {line} có thụt đầu dòng\n"))
            .collect::<Vec<_>>()
            .join("");
        let source = source.trim_end_matches('\n').to_string();
        let block = f
            .block(
                page,
                &owner,
                json!({"type": "code", "content": source, "props": {"language": "python"}}),
            )
            .await;

        // Một thao tác duy nhất lấy về cả khối.
        let raw = f
            .ok(
                "GET",
                &format!("/api/pages/{page}/content/{block}/raw"),
                &owner,
                json!({}),
            )
            .await;
        assert_eq!(raw["lines"], 40, "cả 40 dòng");
        assert_eq!(raw["text"], source);
        assert!(
            raw["text"]
                .as_str()
                .unwrap()
                .lines()
                .all(|line| line.starts_with("    ")),
            "giữ nguyên thụt đầu dòng"
        );
    })
    .await;
}
