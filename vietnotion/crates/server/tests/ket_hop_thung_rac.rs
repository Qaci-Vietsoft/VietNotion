//! Kịch bản kết hợp D (thùng rác) × mọi chỗ đọc dữ liệu — xem `docs/plan_kiem_tra_ket_hop.md`.
//!
//! Bỏ một trang vào thùng rác thì ở **mọi** chỗ khác nó phải biến mất như nhau: cây trang, tìm
//! kiếm, Copilot, liên kết giữa trang, thông báo, xuất bản ra web, xuất tệp. Khôi phục thì quay
//! lại đủ ở mọi chỗ. Từng chức năng đã có bài kiểm riêng; ở đây kiểm chúng **cùng một lúc**.

mod support;

mod ket_hop_support;

use axum::http::StatusCode;
use ket_hop_support::World;
use serde_json::{json, Value};

const SECRET: &str = "kiwiquy";

#[tokio::test]
async fn bo_thung_rac_thi_bien_mat_o_moi_cho_khoi_phuc_thi_quay_lai_du() {
    support::with_database(|db| async move {
        let w = World::new(db.clone()).await;
        let plan = w.page("Kế hoạch quý", &format!("Mã dự án {SECRET} ra mắt tháng ba")).await;
        let index = w.page("Mục lục", "Danh sách các kế hoạch").await;
        let other = w.page("Ngân sách", "Chi phí năm").await;
        w.ok("POST", &format!("/api/pages/{index}/links"), &w.an, json!({"target": plan})).await;
        w.ok("POST", &format!("/api/pages/{plan}/links"), &w.an, json!({"target": other})).await;
        w.ok("POST", &format!("/api/pages/{plan}/collab/mentions"), &w.an, json!({"user": 2})).await;
        vietnotion_server::collab::deliver_pending(&w.db).await.unwrap();
        let published = w.ok("POST", &format!("/api/pages/{plan}/publication"), &w.an, json!({})).await;
        let public = published["url"].as_str().unwrap().to_string();

        // Trước khi xoá: mọi chỗ đều thấy (để chắc bài kiểm kiểm đúng thứ).
        for token in [&w.an, &w.binh] {
            assert_eq!(w.search(token, SECRET).await, vec!["Kế hoạch quý"]);
            assert!(w.copilot(token, SECRET).await.contains(&"Kế hoạch quý".to_string()));
        }
        assert_eq!(w.backlink_titles(other, &w.binh).await, vec!["Kế hoạch quý"]);
        assert_eq!(w.outgoing_titles(index, &w.binh).await, vec!["Kế hoạch quý"]);
        assert_eq!(w.notification_pages(&w.binh).await, vec![plan]);

        w.ok("DELETE", &format!("/api/pages/{plan}/trash"), &w.an, Value::Null).await;

        for (who, token) in [("An", &w.an), ("Bình", &w.binh)] {
            assert!(!w.root_titles(token).await.contains(&"Kế hoạch quý".to_string()), "{who}: cây trang");
            assert!(w.search(token, SECRET).await.is_empty(), "{who}: tìm kiếm còn thấy trang trong thùng rác");
            assert!(
                !w.copilot(token, SECRET).await.contains(&"Kế hoạch quý".to_string()),
                "{who}: Copilot còn đọc trang trong thùng rác"
            );
            assert!(w.backlink_titles(other, token).await.is_empty(), "{who}: 'trang trỏ tới đây' còn trang trong thùng rác");
            // "Trang này trỏ tới" cố ý giữ liên kết tới trang đã xoá, nhưng đánh dấu không mở được.
            let links = w.ok("GET", &format!("/api/pages/{index}/links"), token, Value::Null).await;
            assert_eq!(links["links"][0]["openable"], json!(false), "{who}: {links}");
        }
        let (status, _) = w.call("GET", &format!("/api/pages/{plan}"), &w.binh, Value::Null).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "Bình mở thẳng trang trong thùng rác");
        assert!(w.notification_pages(&w.binh).await.is_empty(), "thông báo còn trỏ vào trang trong thùng rác");
        let (status, _) = w.call("GET", &public, &w.binh, Value::Null).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "trang xuất bản vẫn công khai khi đã bỏ thùng rác");

        w.ok("POST", &format!("/api/pages/{plan}/restore"), &w.an, Value::Null).await;

        for (who, token) in [("An", &w.an), ("Bình", &w.binh)] {
            assert!(w.root_titles(token).await.contains(&"Kế hoạch quý".to_string()), "{who}: khôi phục cây");
            assert_eq!(w.search(token, SECRET).await, vec!["Kế hoạch quý"], "{who}: khôi phục tìm kiếm");
            assert_eq!(w.backlink_titles(other, token).await, vec!["Kế hoạch quý"], "{who}: khôi phục liên kết");
        }
        assert_eq!(w.notification_pages(&w.binh).await, vec![plan], "khôi phục thông báo");
    })
    .await;
}

/// Bỏ một bảng dữ liệu vào thùng rác thì các hàng của nó (mỗi hàng là một trang) cũng biến mất
/// khỏi tìm kiếm và Copilot.
#[tokio::test]
async fn bo_bang_du_lieu_vao_thung_rac_thi_hang_cung_bien_mat() {
    support::with_database(|db| async move {
        let w = World::new(db.clone()).await;
        let holder = w.ok("POST", "/api/workspaces/1/pages", &w.an, json!({"title": "Khách hàng"})).await["id"]
            .as_i64()
            .unwrap();
        w.ok("POST", &format!("/api/pages/{holder}/database"), &w.an, json!({"columns": [{"name": "Ghi chú", "kind": "text"}]}))
            .await;
        let row = w
            .ok("POST", &format!("/api/databases/{holder}/rows"), &w.an, json!({"title": format!("Công ty {SECRET}")}))
            .await;
        assert!(row.is_object(), "{row}");
        assert_eq!(w.search(&w.binh, SECRET).await, vec![format!("Công ty {SECRET}")]);

        w.ok("DELETE", &format!("/api/pages/{holder}/trash"), &w.an, Value::Null).await;
        assert!(w.search(&w.binh, SECRET).await.is_empty(), "hàng của bảng trong thùng rác vẫn tìm thấy");
        assert!(w.copilot(&w.binh, SECRET).await.is_empty(), "Copilot đọc hàng của bảng trong thùng rác");
    })
    .await;
}
