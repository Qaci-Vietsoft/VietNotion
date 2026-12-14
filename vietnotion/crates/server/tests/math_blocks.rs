#![allow(non_snake_case)] // Tên bài kiểm trùng khóa tình huống trong đặc tả.

mod support;

use serde_json::json;
use support::pages::Fixture;
use vietnotion_server::pages::math;

async fn setup(db: sqlx::PgPool) -> (Fixture, String, i64) {
    let f = Fixture::new(db).await;
    let owner = f.login("chủ").await;
    let workspace = f.workspace("Nhóm", &[1]).await;
    let page = f.root_page(workspace, "Trang", 1).await;
    (f, owner, page)
}

#[tokio::test]
async fn pages_math_blocks__dung_hinh_cong_thuc_hop_le() {
    support::with_database(|db| async move {
        let (f, owner, page) = setup(db).await;
        let latex = r"\frac{a}{b}";
        let block = f
            .block(page, &owner, json!({"type": "math", "content": latex}))
            .await;

        // Máy chủ nói công thức dựng hình được (phần dựng hình nằm ở máy khách)…
        assert!(math::validate(latex).is_ok());
        let saved = f.blocks(page, &owner).await;
        assert_eq!(saved[0]["id"], block);
        assert_eq!(saved[0]["props"]["error"], json!(null));
        // …và nguyên văn LaTeX vẫn nằm trong dữ liệu trang, không phải ảnh đã dựng.
        assert_eq!(saved[0]["content"], latex);
        assert_eq!(saved[0]["props"]["latex"], latex);
        let stored: String = sqlx::query_scalar("SELECT content FROM page_blocks WHERE id = $1")
            .bind(block)
            .fetch_one(&f.db)
            .await
            .unwrap();
        assert_eq!(stored, latex);
    })
    .await;
}

#[tokio::test]
async fn pages_math_blocks__cong_thuc_sai_cu_phap_khong_lam_vo_trang() {
    support::with_database(|db| async move {
        let (f, owner, page) = setup(db).await;
        let before = f
            .block(
                page,
                &owner,
                json!({"type": "paragraph", "content": "Đoạn trước"}),
            )
            .await;
        let broken = r"\frac{a}{b";
        let block = f
            .block(page, &owner, json!({"type": "math", "content": broken}))
            .await;
        let after = f
            .block(
                page,
                &owner,
                json!({"type": "paragraph", "content": "Đoạn sau"}),
            )
            .await;

        let blocks = f.blocks(page, &owner).await;
        let math_block = blocks.iter().find(|b| b["id"] == block).unwrap();
        // Khối hiện nguyên văn kèm báo lỗi ngay tại khối.
        assert_eq!(math_block["content"], broken);
        assert!(math_block["props"]["error"]
            .as_str()
            .unwrap()
            .contains("ngoặc"));
        // Các khối khác của trang vẫn hiện bình thường.
        let ids: Vec<i64> = blocks.iter().map(|b| b["id"].as_i64().unwrap()).collect();
        assert_eq!(ids, vec![before, block, after]);
        assert!(blocks
            .iter()
            .filter(|b| b["id"] != block)
            .all(|b| b["props"]["error"].is_null()));
    })
    .await;
}

#[tokio::test]
async fn pages_math_blocks__go_tieng_viet_ngay_sau_cong_thuc_trong_dong() {
    support::with_database(|db| async move {
        let (f, owner, page) = setup(db).await;
        // Telex gõ "phuwowng trinhf" ra "phương trình"; máy chủ nhận chữ đã có dấu và phải giữ
        // nguyên từng ký tự, kể cả khi đứng ngay sau một công thức trong dòng.
        let text = r"Xét $E = mc^2$ phương trình trên, ta thấy $\alpha$ không đổi.";
        let block = f
            .block(page, &owner, json!({"type": "paragraph", "content": text}))
            .await;
        let saved = f.blocks(page, &owner).await[0]["content"]
            .as_str()
            .unwrap()
            .to_string();
        assert_eq!(
            saved, text,
            "chữ tiếng Việt hiện đúng dấu, công thức giữ nguyên"
        );
        assert!(saved.contains("phương trình"));
        assert!(saved.contains(r"$\alpha$"));
        // Phần công thức trong dòng vẫn là LaTeX hợp lệ.
        assert!(math::validate(r"E = mc^2").is_ok());
        assert!(math::validate(r"\alpha").is_ok());
        let _ = block;
    })
    .await;
}

#[tokio::test]
async fn pages_math_blocks__xuat_trang_co_cong_thuc_ra_markdown() {
    support::with_database(|db| async move {
        let (f, owner, page) = setup(db).await;
        let latex = r"\int_0^1 \frac{x^2}{\sqrt{1-x}} \, dx";
        f.block(page, &owner, json!({"type": "math", "content": latex}))
            .await;

        let exported = f
            .ok(
                "GET",
                &format!("/api/pages/{page}/markdown"),
                &owner,
                json!({}),
            )
            .await;
        let markdown = exported["markdown"].as_str().unwrap();
        assert!(
            markdown.contains(latex),
            "bản Markdown phải chứa đúng nguyên văn LaTeX: {markdown}"
        );
    })
    .await;
}
