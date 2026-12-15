//! Kịch bản kết hợp A (vào/rời không gian, khách) và B (đổi quyền trang) × các chỗ đọc dữ liệu —
//! xem `docs/plan_kiem_tra_ket_hop.md`.
//!
//! Một người mất quyền (bị mời ra, trang thành riêng tư) thì **mọi** đường đọc phải đóng cùng lúc:
//! mở trang, tìm kiếm, Copilot (cả phạm vi "mọi không gian"), liên kết, thông báo, nhắc tên.

mod support;

mod ket_hop_support;

use axum::http::StatusCode;
use ket_hop_support::World;
use serde_json::{json, Value};

const SECRET: &str = "kiwiquy";

impl World {
    async fn copilot_all(&self, token: &str, question: &str) -> Vec<String> {
        let reply = self.ok("POST", "/api/ai/chat", token, json!({"question": question, "scope": "all"})).await;
        reply["sources"].as_array().unwrap().iter().map(|s| s["title"].as_str().unwrap().to_string()).collect()
    }
}

/// Bị mời ra khỏi không gian: không còn đường nào đọc được nội dung không gian đó.
#[tokio::test]
async fn bi_moi_ra_khoi_khong_gian_thi_moi_duong_doc_deu_dong() {
    support::with_database(|db| async move {
        let w = World::new(db.clone()).await;
        let plan = w.page("Kế hoạch quý", &format!("Mã dự án {SECRET}")).await;
        let other = w.page("Ngân sách", "Chi phí").await;
        w.ok("POST", &format!("/api/pages/{plan}/links"), &w.an, json!({"target": other})).await;
        w.ok("POST", &format!("/api/pages/{plan}/collab/mentions"), &w.an, json!({"user": 2})).await;
        vietnotion_server::collab::deliver_pending(&w.db).await.unwrap();
        assert_eq!(w.search(&w.binh, SECRET).await, vec!["Kế hoạch quý"]);
        assert_eq!(w.copilot_all(&w.binh, SECRET).await, vec!["Kế hoạch quý"]);
        assert_eq!(w.notification_pages(&w.binh).await, vec![plan]);

        w.ok("DELETE", "/api/workspaces/1/members/2", &w.an, Value::Null).await;

        let spaces = w.ok("GET", "/api/workspaces", &w.binh, Value::Null).await;
        assert_eq!(spaces["count"], json!(0), "{spaces}");
        for uri in [
            format!("/api/pages/{plan}"),
            format!("/api/pages/{plan}/content"),
            format!("/api/pages/{other}/backlinks"),
            "/api/workspaces/1/pages".to_string(),
            "/api/workspaces/1/members".to_string(),
        ] {
            let (status, body) = w.call("GET", &uri, &w.binh, Value::Null).await;
            assert_eq!(status, StatusCode::NOT_FOUND, "Bình đã bị mời ra vẫn đọc được {uri}: {body}");
        }
        // Tìm kiếm cố ý trả danh sách rỗng (không báo "không có không gian") để không lộ cả việc
        // không gian tồn tại.
        assert!(w.search(&w.binh, SECRET).await.is_empty(), "tìm kiếm còn ra trang của không gian cũ");
        assert!(w.copilot_all(&w.binh, SECRET).await.is_empty(), "Copilot 'mọi không gian' còn đọc không gian cũ");
        assert!(w.notification_pages(&w.binh).await.is_empty(), "thông báo của không gian cũ còn hiện");
        let (status, _) = w.call("POST", &format!("/api/pages/{plan}/collab/mentions"), &w.an, json!({"user": 2})).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "vẫn nhắc tên được người đã rời không gian");
    })
    .await;
}

/// Trang chuyển thành riêng tư sau khi Bình đã đọc, đã được nhắc tên: Bình mất hết đường đọc,
/// gồm cả "trang trỏ tới đây" ở một trang Bình vẫn xem được.
#[tokio::test]
async fn trang_thanh_rieng_tu_thi_nguoi_khac_mat_moi_duong_doc() {
    support::with_database(|db| async move {
        let w = World::new(db.clone()).await;
        let plan = w.page("Kế hoạch quý", &format!("Mã dự án {SECRET}")).await;
        let other = w.page("Ngân sách", "Chi phí").await;
        w.ok("POST", &format!("/api/pages/{plan}/links"), &w.an, json!({"target": other})).await;
        w.ok("POST", &format!("/api/pages/{plan}/collab/mentions"), &w.an, json!({"user": 2})).await;
        vietnotion_server::collab::deliver_pending(&w.db).await.unwrap();

        w.ok("PUT", &format!("/api/pages/{plan}/general-access"), &w.an, json!({"role": null})).await;

        let (status, _) = w.call("GET", &format!("/api/pages/{plan}"), &w.binh, Value::Null).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert!(w.search(&w.binh, SECRET).await.is_empty());
        assert!(w.copilot(&w.binh, SECRET).await.is_empty());
        assert!(w.backlink_titles(other, &w.binh).await.is_empty(), "lộ tên trang riêng tư qua 'trang trỏ tới đây'");
        assert!(w.notification_pages(&w.binh).await.is_empty());
        assert!(!w.root_titles(&w.binh).await.contains(&"Kế hoạch quý".to_string()));
        // Người tạo vẫn đủ.
        assert_eq!(w.search(&w.an, SECRET).await, vec!["Kế hoạch quý"]);
    })
    .await;
}

/// Khách (người ngoài, chỉ được mời xem một trang): chỉ thấy đúng trang đó ở mọi chỗ — kể cả
/// danh sách thành viên không gian không được lộ email của cả công ty.
#[tokio::test]
async fn khach_chi_thay_dung_trang_duoc_moi_o_moi_cho() {
    support::with_database(|db| async move {
        let w = World::new(db.clone()).await;
        let guest = ket_hop_support::login(&w.router, "Khách").await;
        let open = w.page("Kế hoạch chung", &format!("Mã dự án {SECRET} chung")).await;
        let shared = w.page("Đề xuất cho đối tác", &format!("Báo giá {SECRET} cho đối tác")).await;
        let invited = w
            .ok("POST", &format!("/api/pages/{shared}/invitations"), &w.an, json!({"subject": "Khách", "role": "commenter"}))
            .await;
        let id = invited["invitation"]["id"].as_i64().unwrap();
        w.ok("POST", &format!("/api/invitations/{id}/accept"), &guest, Value::Null).await;

        assert_eq!(w.search(&guest, SECRET).await, vec!["Đề xuất cho đối tác"]);
        assert_eq!(w.copilot(&guest, SECRET).await, vec!["Đề xuất cho đối tác"]);
        let (status, _) = w.call("GET", &format!("/api/pages/{open}"), &guest, Value::Null).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        let shared_list = w.ok("GET", "/api/workspaces/1/shared", &guest, Value::Null).await;
        assert_eq!(shared_list["count"], json!(1), "{shared_list}");
        assert_eq!(w.root_titles(&guest).await, vec!["Đề xuất cho đối tác"]);

        // Danh sách thành viên: khách không thấy email/định danh của người khác trong công ty.
        let members = w.ok("GET", "/api/workspaces/1/members", &guest, Value::Null).await;
        let subjects: Vec<&str> = members.as_array().unwrap().iter().map(|m| m["subject"].as_str().unwrap()).collect();
        assert!(!subjects.contains(&"dev:Bình"), "khách thấy cả danh sách thành viên: {members}");
        // Thành viên vẫn thấy khách trong danh sách (để biết ai đang ở trong không gian).
        let members = w.ok("GET", "/api/workspaces/1/members", &w.binh, Value::Null).await;
        assert!(members.as_array().unwrap().iter().any(|m| m["role"] == json!("guest")), "{members}");
    })
    .await;
}
