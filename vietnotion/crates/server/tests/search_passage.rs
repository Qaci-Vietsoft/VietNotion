#![allow(non_snake_case)]
//! Tìm kiếm trả kèm đoạn khớp nhất, để bấm kết quả là tới đúng chỗ trong trang.

#[path = "support/databases.rs"]
mod harness;
mod support;

use harness::{Harness, OWNER};

#[tokio::test]
async fn search__kem_doan_khop_nhat_de_mo_thang_toi_do() {
    support::with_database(|pool| async move {
        let api = Harness::new(pool).await;
        sqlx::raw_sql(
            "INSERT INTO page_blocks (page_id, content, position) VALUES
                (1, 'Giới thiệu chung về công ty', 1),
                (1, 'Quy trình nghỉ phép năm được duyệt bởi quản lý trực tiếp', 2),
                (1, 'Liên hệ phòng nhân sự khi cần', 3);
             INSERT INTO pages(workspace_id, title, created_by) VALUES (1, 'Quy trình nghỉ phép', 1);
             INSERT INTO page_blocks (page_id, content) VALUES (2, 'Nội dung không liên quan');",
        )
        .execute(&api.pool)
        .await
        .unwrap();
        let wanted: i64 = sqlx::query_scalar("SELECT id FROM page_blocks WHERE content LIKE 'Quy trình nghỉ phép năm%'").fetch_one(&api.pool).await.unwrap();

        let (_, found) = api.get("/api/workspaces/1/search?q=nghi%20phep%20nam", OWNER).await;
        let hit = found["results"].as_array().unwrap().iter().find(|r| r["page_id"] == 1).expect("trang 1 phải có trong kết quả");
        assert_eq!(hit["passage"]["block_id"], wanted, "{found}");
        assert!(hit["passage"]["text"].as_str().unwrap().contains("nghỉ phép năm"));
        // Có vị trí các từ khớp để giao diện tô đậm.
        assert!(!hit["passage"]["marks"].as_array().unwrap().is_empty());

        // Trang chỉ khớp nhờ tên (nội dung không liên quan): vẫn có trong kết quả, nhưng không có đoạn để cuộn tới.
        let by_title = found["results"].as_array().unwrap().iter().find(|r| r["page_id"] == 2);
        if let Some(hit) = by_title {
            assert!(hit["passage"].is_null(), "không được chỉ bừa một đoạn không khớp: {hit}");
        }
    })
    .await;
}
