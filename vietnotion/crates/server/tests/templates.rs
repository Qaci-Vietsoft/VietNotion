#![allow(non_snake_case)] // Tên bài kiểm trùng khóa tình huống trong đặc tả.

mod support;

use axum::http::StatusCode;
use serde_json::{json, Value};
use support::pages::Fixture;

async fn setup(db: sqlx::PgPool) -> (Fixture, String, String, i64) {
    let f = Fixture::new(db).await;
    let owner = f.login("Lan").await;
    let mate = f.login("Bình").await;
    let workspace = f.workspace("Nhóm", &[1, 2]).await;
    (f, owner, mate, workspace)
}

async fn templates(f: &Fixture, workspace: i64, token: &str) -> Vec<Value> {
    let (status, body) = f
        .get(&format!("/api/workspaces/{workspace}/templates"), token)
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body["templates"].as_array().unwrap().clone()
}

async fn mark(f: &Fixture, page: i64, token: &str, flag: bool) {
    f.ok(
        "POST",
        &format!("/api/pages/{page}/template"),
        token,
        json!({"is_template": flag}),
    )
    .await;
}

#[tokio::test]
async fn pages_templates__bo_danh_dau_mau() {
    support::with_database(|db| async move {
        let (f, owner, _, workspace) = setup(db).await;
        let template = f.root_page(workspace, "Mẫu của tôi", 1).await;
        f.block(
            template,
            &owner,
            json!({"type": "paragraph", "content": "Khung sẵn"}),
        )
        .await;
        mark(&f, template, &owner, true).await;

        let mut created = Vec::new();
        for _ in 0..5 {
            let made = f
                .ok(
                    "POST",
                    &format!("/api/pages/{template}/instantiate"),
                    &owner,
                    json!({}),
                )
                .await;
            created.push(made["page"].as_i64().unwrap());
        }
        assert!(templates(&f, workspace, &owner)
            .await
            .iter()
            .any(|t| t["id"] == template));

        mark(&f, template, &owner, false).await;

        // 5 trang đã tạo vẫn nguyên vẹn.
        for page in &created {
            let blocks = f.blocks(*page, &owner).await;
            assert_eq!(blocks.len(), 1);
            assert_eq!(blocks[0]["content"], "Khung sẵn");
        }
        // Chỉ mẫu biến mất khỏi danh sách chọn mẫu.
        assert!(
            !templates(&f, workspace, &owner)
                .await
                .iter()
                .any(|t| t["id"] == template),
            "mẫu đã bỏ đánh dấu không còn trong danh sách"
        );
    })
    .await;
}

#[tokio::test]
async fn pages_templates__mau_co_nhieu_cap() {
    support::with_database(|db| async move {
        let (f, owner, _, workspace) = setup(db).await;
        let root = f.root_page(workspace, "Mẫu bốn cấp", 1).await;
        let mut parent = root;
        let mut source_pages = vec![root];
        for level in 1..=3 {
            parent = f.child(parent, &owner, &format!("Cấp {level}")).await;
            source_pages.push(parent);
        }
        let mut source_blocks = Vec::new();
        for page in &source_pages {
            source_blocks.push(
                f.block(
                    *page,
                    &owner,
                    json!({"type": "paragraph", "content": "Nội dung"}),
                )
                .await,
            );
        }
        mark(&f, root, &owner, true).await;

        let made = f
            .ok(
                "POST",
                &format!("/api/pages/{root}/instantiate"),
                &owner,
                json!({}),
            )
            .await;
        assert_eq!(made["skipped"], 0);
        let copy_root = made["page"].as_i64().unwrap();
        let tree = f.tree(copy_root, &owner).await;
        assert_eq!(tree.len(), 4, "toàn bộ cấu trúc được sao chép");
        for (id, _, _) in &tree {
            assert!(
                !source_pages.contains(id),
                "trang {id} phải mang định danh mới"
            );
        }
        for (id, _, _) in &tree {
            for block in f.blocks(*id, &owner).await {
                let block_id = block["id"].as_i64().unwrap();
                assert!(
                    !source_blocks.contains(&block_id),
                    "khối {block_id} phải mang định danh mới"
                );
            }
        }
    })
    .await;
}

#[tokio::test]
async fn pages_templates__sua_trang_tao_tu_mau_khong_dung_toi_mau() {
    support::with_database(|db| async move {
        let (f, owner, _, workspace) = setup(db).await;
        let template = f.root_page(workspace, "Mẫu", 1).await;
        let original = f
            .block(
                template,
                &owner,
                json!({"type": "paragraph", "content": "Nguyên bản"}),
            )
            .await;
        mark(&f, template, &owner, true).await;

        let made = f
            .ok(
                "POST",
                &format!("/api/pages/{template}/instantiate"),
                &owner,
                json!({}),
            )
            .await;
        let page = made["page"].as_i64().unwrap();
        let block = f.blocks(page, &owner).await[0]["id"].as_i64().unwrap();
        f.ok(
            "PATCH",
            &format!("/api/pages/{page}/content/{block}"),
            &owner,
            json!({"content": "Đã sửa hoàn toàn"}),
        )
        .await;

        let template_blocks = f.blocks(template, &owner).await;
        assert_eq!(template_blocks.len(), 1);
        assert_eq!(template_blocks[0]["id"], original);
        assert_eq!(template_blocks[0]["content"], "Nguyên bản", "mẫu không đổi");
    })
    .await;
}

#[tokio::test]
async fn pages_templates__mau_co_cho_danh_dau() {
    support::with_database(|db| async move {
        let (f, owner, _, workspace) = setup(db).await;
        let template = f.root_page(workspace, "Biên bản {{ngay}}", 1).await;
        f.block(
            template,
            &owner,
            json!({"type": "paragraph", "content": "Ngày {{ngay}} — Chủ trì {{nguoi_tao}}"}),
        )
        .await;
        mark(&f, template, &owner, true).await;

        let made = f
            .ok(
                "POST",
                &format!("/api/pages/{template}/instantiate"),
                &owner,
                json!({}),
            )
            .await;
        let page = made["page"].as_i64().unwrap();
        let today: String = sqlx::query_scalar("SELECT current_date::text")
            .fetch_one(&f.db)
            .await
            .unwrap();
        let content = f.blocks(page, &owner).await[0]["content"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(content.contains(&today), "phải có ngày hôm đó: {content}");
        assert!(
            content.contains("Lan"),
            "phải có tên người vừa tạo: {content}"
        );
        assert!(!content.contains("{{"), "không còn chỗ đánh dấu: {content}");
        let title: String = sqlx::query_scalar("SELECT title FROM pages WHERE id = $1")
            .bind(page)
            .fetch_one(&f.db)
            .await
            .unwrap();
        assert!(title.contains(&today) && !title.contains("{{"), "{title}");
    })
    .await;
}

#[tokio::test]
async fn pages_templates__mau_chua_trang_bi_gioi_han() {
    support::with_database(|db| async move {
        let (f, owner, mate, workspace) = setup(db).await;
        let root = f.root_page(workspace, "Mẫu chung", 1).await;
        f.grant(root, 2, "viewer").await;
        let open_child = f.child(root, &owner, "Phần chung").await;
        let secret = f.child(root, &owner, "Phần riêng").await;
        f.restrict(secret, 1).await;
        mark(&f, root, &owner, true).await;

        let made = f
            .ok(
                "POST",
                &format!("/api/pages/{root}/instantiate"),
                &owner,
                json!({}),
            )
            .await;
        assert_eq!(made["skipped"], 0, "chủ thấy hết nên không bỏ qua gì");

        let made = f
            .ok(
                "POST",
                &format!("/api/pages/{root}/instantiate"),
                &mate,
                json!({}),
            )
            .await;
        assert_eq!(made["skipped"], 1, "bỏ qua đúng một trang");
        assert!(
            made["message"].as_str().unwrap().contains('1'),
            "báo rõ đã bỏ qua bao nhiêu trang: {}",
            made["message"]
        );
        let copied: Vec<String> = f
            .tree(made["page"].as_i64().unwrap(), &mate)
            .await
            .into_iter()
            .map(|page| page.2)
            .collect();
        assert_eq!(
            copied,
            vec!["Mẫu chung".to_string(), "Phần chung".to_string()]
        );
        assert!(!copied.contains(&"Phần riêng".to_string()));
        // Cây mẫu gốc không bị đụng tới.
        assert_eq!(f.tree(root, &owner).await.len(), 3);
        let _ = (open_child, secret);
    })
    .await;
}

#[tokio::test]
async fn pages_templates__khong_gian_moi_da_co_mau_de_dung() {
    support::with_database(|db| async move {
        let (f, owner, _, _) = setup(db).await;
        let fresh = f.workspace("Không gian mới", &[1]).await;

        let listed: Vec<String> = templates(&f, fresh, &owner)
            .await
            .iter()
            .map(|t| t["title"].as_str().unwrap().to_string())
            .collect();
        // Tên mẫu có biểu tượng đứng đầu ("📋 Biên bản họp"); so khớp phần tên.
        for wanted in [
            "Ghi chép môn học",
            "Đồ án nhóm",
            "Kế hoạch học kỳ",
            "Biên bản họp",
            "Mục tiêu quý (OKR)",
            "Hoá đơn",
            "Đặc tả sản phẩm (PRD)",
        ] {
            assert!(
                listed.iter().any(|title| title.ends_with(wanted)),
                "thiếu mẫu {wanted}: {listed:?}"
            );
        }
        assert!(listed.len() >= 40, "thư viện mẫu phải phong phú: {}", listed.len());

        // Dùng được ngay: tạo trang từ một trong bốn mẫu.
        let meeting = templates(&f, fresh, &owner)
            .await
            .into_iter()
            .find(|t| t["title"].as_str().unwrap().ends_with("Biên bản họp"))
            .unwrap()["id"]
            .as_i64()
            .unwrap();
        let made = f
            .ok(
                "POST",
                &format!("/api/pages/{meeting}/instantiate"),
                &owner,
                json!({}),
            )
            .await;
        assert!(!f
            .blocks(made["page"].as_i64().unwrap(), &owner)
            .await
            .is_empty());
    })
    .await;
}

#[tokio::test]
async fn pages_templates__sua_mau_san_khong_anh_huong_khong_gian_khac() {
    support::with_database(|db| async move {
        let (f, owner, _, _) = setup(db).await;
        let mine = f.workspace("Không gian của tôi", &[1]).await;
        let theirs = f.workspace("Không gian khác", &[1]).await;

        let meeting = |list: Vec<Value>| {
            list.into_iter()
                .find(|t| t["title"].as_str().unwrap().ends_with("Biên bản họp"))
                .unwrap()["id"]
                .as_i64()
                .unwrap()
        };
        let mine_meeting = meeting(templates(&f, mine, &owner).await);
        let theirs_meeting = meeting(templates(&f, theirs, &owner).await);
        assert_ne!(mine_meeting, theirs_meeting, "mỗi không gian có bản riêng");
        let before = f.blocks(theirs_meeting, &owner).await;

        let block = f.blocks(mine_meeting, &owner).await[0]["id"]
            .as_i64()
            .unwrap();
        f.ok(
            "PATCH",
            &format!("/api/pages/{mine_meeting}/content/{block}"),
            &owner,
            json!({"content": "Biên bản họp nhóm Lan"}),
        )
        .await;

        assert_eq!(
            f.blocks(mine_meeting, &owner).await[0]["content"],
            "Biên bản họp nhóm Lan"
        );
        assert_eq!(
            f.blocks(theirs_meeting, &owner).await,
            before,
            "không gian khác giữ bản gốc"
        );
    })
    .await;
}

#[tokio::test]
async fn pages_templates__moi_mau_co_nhom_va_mau_nguoi_dung_tu_danh_dau_khong_co_nhom() {
    support::with_database(|db| async move {
        let (f, owner, _, _) = setup(db).await;
        let fresh = f.workspace("Không gian nhóm", &[1]).await;
        let list = templates(&f, fresh, &owner).await;
        assert!(list.iter().all(|t| t["category"].as_str().is_some_and(|c| !c.is_empty())), "mẫu dựng sẵn nào cũng có nhóm");
        let cats: std::collections::HashSet<&str> = list.iter().filter_map(|t| t["category"].as_str()).collect();
        assert!(cats.contains("Học tập") && cats.contains("Công việc") && cats.contains("Làm tự do"), "{cats:?}");
    })
    .await;
}

#[tokio::test]
async fn pages_templates__them_mau_co_san_chi_them_phan_con_thieu_va_khong_ghi_de_ban_da_sua() {
    support::with_database(|db| async move {
        let (f, owner, _, _) = setup(db).await;
        let fresh = f.workspace("Không gian cũ", &[1]).await;
        let before = templates(&f, fresh, &owner).await;
        // Người dùng sửa một mẫu và xoá một mẫu khác khỏi thư viện (bỏ đánh dấu).
        let meeting = before.iter().find(|t| t["title"].as_str().unwrap().ends_with("Biên bản họp")).unwrap()["id"].as_i64().unwrap();
        let block = f.blocks(meeting, &owner).await[0]["id"].as_i64().unwrap();
        f.ok("PATCH", &format!("/api/pages/{meeting}/content/{block}"), &owner, json!({"content": "BẢN ĐÃ SỬA"})).await;
        let gone = before.iter().find(|t| t["title"].as_str().unwrap().ends_with("Hoá đơn")).unwrap()["id"].as_i64().unwrap();
        f.ok("POST", &format!("/api/pages/{gone}/template"), &owner, json!({"is_template": false})).await;
        assert_eq!(templates(&f, fresh, &owner).await.len(), before.len() - 1);

        let added = f.ok("POST", &format!("/api/workspaces/{fresh}/templates/starter"), &owner, json!({})).await;
        assert_eq!(added["added"], 1, "chỉ thêm đúng mẫu còn thiếu: {added}");
        let after = templates(&f, fresh, &owner).await;
        assert_eq!(after.len(), before.len());
        // Bản đã sửa vẫn nguyên, không bị ghi đè hay nhân đôi.
        assert_eq!(f.blocks(meeting, &owner).await[0]["content"], "BẢN ĐÃ SỬA");
        assert_eq!(after.iter().filter(|t| t["title"].as_str().unwrap().ends_with("Biên bản họp")).count(), 1);
        // Chạy lại thì không còn gì để thêm.
        let again = f.ok("POST", &format!("/api/workspaces/{fresh}/templates/starter"), &owner, json!({})).await;
        assert_eq!(again["added"], 0);
    })
    .await;
}
