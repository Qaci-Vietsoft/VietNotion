//! Kịch bản kết hợp F (các đường ghi nội dung) — xem `docs/plan_kiem_tra_ket_hop.md`.
//!
//! Trình soạn thảo ghi vào `page_blocks` (tự lưu). Lịch sử phiên bản, khôi phục phiên bản, tìm
//! kiếm, Copilot, xuất tệp phải cùng nhìn một nội dung đó: khôi phục một phiên bản thì trình soạn
//! thảo mở lại phải thấy đúng bản đã khôi phục.

mod support;

mod ket_hop_support;

use ket_hop_support::World;
use serde_json::{json, Value};

impl World {
    async fn texts(&self, page: i64) -> Vec<String> {
        let body = self.ok("GET", &format!("/api/pages/{page}/content"), &self.an, Value::Null).await;
        body["blocks"].as_array().unwrap().iter().map(|b| b["content"].as_str().unwrap().to_string()).collect()
    }

    async fn versions(&self, page: i64) -> Vec<Value> {
        let body = self.ok("GET", &format!("/api/pages/{page}/collab/versions"), &self.an, Value::Null).await;
        body["versions"].as_array().unwrap().clone()
    }

    /// Đóng đợt sửa đang mở, như thể người dùng đã ngừng gõ lâu: lần sửa sau thành phiên bản mới.
    async fn close_session(&self) {
        sqlx::query("UPDATE page_edit_sessions SET last_edit_at = now() - interval '1 hour'")
            .execute(&self.db)
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn khoi_phuc_phien_ban_thi_trinh_soan_thao_tim_kiem_deu_thay_ban_cu() {
    support::with_database(|db| async move {
        let w = World::new(db.clone()).await;
        let page = w.ok("POST", "/api/workspaces/1/pages", &w.an, json!({"title": "Quy chế"})).await["id"].as_i64().unwrap();
        let block = w
            .ok("POST", &format!("/api/pages/{page}/content"), &w.an, json!({"type": "heading", "content": "Bản một kiwiquy"}))
            .await["id"]
            .as_i64()
            .unwrap();
        w.close_session().await;
        w.ok("PATCH", &format!("/api/pages/{page}/content/{block}"), &w.an, json!({"content": "Bản hai mangcut"})).await;
        assert_eq!(w.texts(page).await, vec!["Bản hai mangcut"]);

        let versions = w.versions(page).await;
        let old = versions
            .iter()
            .find(|v| v["blocks"].as_array().unwrap().iter().any(|b| b.as_str().unwrap().contains("Bản một")))
            .unwrap_or_else(|| panic!("lịch sử không có bản một: {versions:?}"))["id"]
            .as_i64()
            .unwrap();
        w.ok("POST", &format!("/api/pages/{page}/collab/versions/{old}/restore"), &w.an, json!({})).await;

        // Trình soạn thảo đọc lại trang (đúng như nút Khôi phục làm) phải thấy bản một.
        assert_eq!(w.texts(page).await, vec!["Bản một kiwiquy"], "khôi phục xong mà trình soạn thảo vẫn thấy bản mới");
        let body = w.ok("GET", &format!("/api/pages/{page}/content"), &w.an, Value::Null).await;
        assert_eq!(body["blocks"][0]["type"], json!("heading"), "khôi phục làm mất kiểu khối: {body}");
        assert_eq!(w.search(&w.binh, "kiwiquy").await, vec!["Quy chế"]);
        assert!(w.search(&w.binh, "mangcut").await.is_empty());
        // Khôi phục cũng là một phiên bản mới, không xoá lịch sử.
        assert!(w.versions(page).await.len() > versions.len());
    })
    .await;
}

/// Vừa sửa xong là tìm thấy chữ mới và không còn thấy chữ cũ — không phải chờ chỉ mục hết hạn.
#[tokio::test]
async fn vua_sua_xong_la_tim_thay_chu_moi() {
    support::with_database(|db| async move {
        let w = World::new(db.clone()).await;
        let page = w.page("Biên bản", "Chủ đề kiwiquy").await;
        assert_eq!(w.search(&w.binh, "kiwiquy").await, vec!["Biên bản"]);
        let block = w.texts(page).await;
        assert_eq!(block, vec!["Chủ đề kiwiquy"]);
        let id = w.ok("GET", &format!("/api/pages/{page}/content"), &w.an, Value::Null).await["blocks"][0]["id"]
            .as_i64()
            .unwrap();
        w.ok("PATCH", &format!("/api/pages/{page}/content/{id}"), &w.an, json!({"content": "Chủ đề mangcut"})).await;
        assert_eq!(w.search(&w.binh, "mangcut").await, vec!["Biên bản"], "chữ mới chưa tìm thấy");
        assert!(w.search(&w.binh, "kiwiquy").await.is_empty(), "chữ cũ vẫn tìm thấy");
        w.ok("PATCH", &format!("/api/pages/{page}/title"), &w.an, json!({"title": "Biên bản họp"})).await;
        assert_eq!(w.search(&w.binh, "mangcut").await, vec!["Biên bản họp"], "tên mới chưa cập nhật");
        assert!(w.copilot(&w.binh, "mangcut").await.contains(&"Biên bản họp".to_string()));
    })
    .await;
}
