//! Kịch bản kết hợp C (chuyển trang) và E (sao chép, tạo từ mẫu, khôi phục sao lưu) × quyền,
//! xuất bản, liên kết — xem `docs/plan_kiem_tra_ket_hop.md`.
//!
//! Trang sinh ra từ một trang khác không được **rộng quyền hơn** trang gốc: sao chép một trang
//! riêng tư thì bản sao cũng riêng tư; bản sao không mang theo liên kết công khai.

mod support;

mod ket_hop_support;

use axum::http::StatusCode;
use ket_hop_support::World;
use serde_json::{json, Value};

async fn visible(w: &World, page: i64, token: &str) -> bool {
    w.call("GET", &format!("/api/pages/{page}"), token, Value::Null).await.0 == StatusCode::OK
}

#[tokio::test]
async fn ban_sao_khong_rong_quyen_hon_trang_goc() {
    support::with_database(|db| async move {
        let w = World::new(db.clone()).await;
        let private = w
            .ok("POST", "/api/workspaces/1/pages", &w.an, json!({"title": "Lương thưởng", "private": true}))
            .await["id"]
            .as_i64()
            .unwrap();
        let inner = w.ok("POST", &format!("/api/pages/{private}/children"), &w.an, json!({"title": "Bảng lương"})).await["id"]
            .as_i64()
            .unwrap();
        assert!(!visible(&w, private, &w.binh).await && !visible(&w, inner, &w.binh).await);

        // Chép trang riêng tư (ra cấp ngoài cùng, mặc định của nút "Sao chép").
        let copy = w.ok("POST", &format!("/api/pages/{private}/copy"), &w.an, json!({})).await["page"].as_i64().unwrap();
        assert!(!visible(&w, copy, &w.binh).await, "bản sao của trang riêng tư mở cho cả không gian");
        // Chép một trang con của trang riêng tư ra cấp ngoài cùng.
        let copy = w
            .ok("POST", &format!("/api/pages/{inner}/copy"), &w.an, json!({"parent": null}))
            .await["page"]
            .as_i64()
            .unwrap();
        assert!(!visible(&w, copy, &w.binh).await, "bản sao trang con của trang riêng tư mở cho cả không gian");

        // Trang chung thì bản sao cũng chung.
        let shared = w.page("Sổ tay", "Nội dung").await;
        let copy = w.ok("POST", &format!("/api/pages/{shared}/copy"), &w.an, json!({})).await["page"].as_i64().unwrap();
        assert!(visible(&w, copy, &w.binh).await, "bản sao trang chung phải chung");
    })
    .await;
}

#[tokio::test]
async fn ban_sao_khong_mang_lien_ket_cong_khai() {
    support::with_database(|db| async move {
        let w = World::new(db.clone()).await;
        let page = w.page("Thông cáo", "Nội dung công khai").await;
        w.ok("POST", &format!("/api/pages/{page}/publication"), &w.an, json!({})).await;
        let copy = w.ok("POST", &format!("/api/pages/{page}/copy"), &w.an, json!({})).await["page"].as_i64().unwrap();
        let status = w.ok("GET", &format!("/api/pages/{copy}/publication"), &w.an, Value::Null).await;
        assert_eq!(status["published"], json!(false), "bản sao tự công khai: {status}");
    })
    .await;
}

/// Khôi phục sao lưu dựng một cây trang mới từ dữ liệu cũ — có thể chứa trang riêng của người khác
/// lúc sao lưu. Cây dựng lại chỉ người khôi phục thấy, cho tới khi họ xem và chia sẻ.
#[tokio::test]
async fn khoi_phuc_sao_luu_khong_tu_mo_cho_ca_khong_gian() {
    support::with_database(|db| async move {
        let w = World::new(db.clone()).await;
        w.ok("POST", "/api/workspaces/1/pages", &w.an, json!({"title": "Nháp riêng", "private": true})).await;
        let backup = w.ok("POST", "/api/workspaces/1/backups", &w.an, json!({})).await;
        let id = backup["id"].as_i64().or(backup["backup"]["id"].as_i64()).expect("mã bản sao lưu");
        let restored = w.ok("POST", &format!("/api/workspaces/1/backups/{id}/restore"), &w.an, json!({})).await;
        let root = restored["root_page"].as_i64().expect("trang gốc");
        assert!(visible(&w, root, &w.an).await);
        assert!(!visible(&w, root, &w.binh).await, "bản khôi phục (có trang riêng của người khác) mở cho cả không gian: {restored}");
    })
    .await;
}

/// Chuyển trang chung vào trong một trang riêng tư rồi tìm: người khác không còn tìm thấy.
#[tokio::test]
async fn chuyen_vao_trang_rieng_thi_tim_kiem_va_copilot_cung_dong() {
    support::with_database(|db| async move {
        let w = World::new(db.clone()).await;
        let note = w.page("Ghi chú họp", "Mã dự án kiwiquy").await;
        let private = w
            .ok("POST", "/api/workspaces/1/pages", &w.an, json!({"title": "Riêng", "private": true}))
            .await["id"]
            .as_i64()
            .unwrap();
        assert_eq!(w.search(&w.binh, "kiwiquy").await, vec!["Ghi chú họp"]);
        w.ok("POST", &format!("/api/pages/{note}/move"), &w.an, json!({"parent": private})).await;
        assert!(w.search(&w.binh, "kiwiquy").await.is_empty());
        assert!(w.copilot(&w.binh, "kiwiquy").await.is_empty());
        assert_eq!(w.search(&w.an, "kiwiquy").await, vec!["Ghi chú họp"]);
    })
    .await;
}

/// Hàng của bảng dữ liệu không chuyển ra ngoài bảng (quyền sẽ theo chỗ mới mà hàng vẫn ở trong
/// bảng), và trang thường không chuyển vào trong bảng.
#[tokio::test]
async fn hang_cua_bang_khong_chuyen_ra_ngoai_trang_khong_chui_vao_bang() {
    support::with_database(|db| async move {
        let w = World::new(db.clone()).await;
        let table = w
            .ok("POST", "/api/workspaces/1/pages", &w.an, json!({"title": "Hợp đồng", "private": true}))
            .await["id"]
            .as_i64()
            .unwrap();
        w.ok("POST", &format!("/api/pages/{table}/database"), &w.an, json!({"columns": [{"name": "Ghi chú", "kind": "text"}]}))
            .await;
        let row = w.ok("POST", &format!("/api/databases/{table}/rows"), &w.an, json!({"title": "Hợp đồng mật"})).await;
        let row = row["page_id"].as_i64().or(row["id"].as_i64()).or(row["row"]["page_id"].as_i64()).expect("mã hàng");
        let (status, body) = w.call("POST", &format!("/api/pages/{row}/move"), &w.an, json!({"parent": null})).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        assert!(!visible(&w, row, &w.binh).await, "hàng của bảng riêng tư lộ ra");
        let loose = w.page("Ghi chú lẻ", "…").await;
        let (status, _) = w.call("POST", &format!("/api/pages/{loose}/move"), &w.an, json!({"parent": table})).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    })
    .await;
}
