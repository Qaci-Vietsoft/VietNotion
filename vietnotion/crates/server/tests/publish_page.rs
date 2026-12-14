#![allow(non_snake_case)]
//! Xuất bản trang ra web công khai, kiểm tra PII trước (NOT-11.3).

#[path = "support/databases.rs"]
mod harness;
mod support;

use axum::http::StatusCode;
use harness::{Harness, OWNER, VIEWER};
use serde_json::{json, Value};

async fn page_with(api: &Harness, text: &str) {
    sqlx::query("INSERT INTO page_blocks (page_id, content) VALUES (1, $1)")
        .bind(text)
        .execute(&api.pool)
        .await
        .unwrap();
}

async fn publish(api: &Harness, user: i64, body: Value) -> (StatusCode, Value) {
    api.post("/api/pages/1/publication", user, body).await
}

#[tokio::test]
async fn publish__trang_sach_duoc_phuc_vu_cho_nguoi_ngoai_khong_can_dang_nhap() {
    support::with_database(|pool| async move {
        let api = Harness::new(pool).await;
        page_with(&api, "Quy trình nghỉ phép công khai").await;
        let (code, body) = publish(&api, OWNER, json!({})).await;
        assert_eq!(code, StatusCode::OK, "{body}");
        let url = body["url"].as_str().unwrap().to_string();
        assert_eq!(body["token"].as_str().unwrap().len(), 64);

        let (code, headers, html) = api.get_anon(&url).await;
        assert_eq!(code, StatusCode::OK);
        assert!(html.contains("Quy trình nghỉ phép công khai"));
        assert!(headers["content-type"].to_str().unwrap().starts_with("text/html"));
        // Không chạy script, không cho máy tìm kiếm lập chỉ mục.
        assert!(headers["content-security-policy"].to_str().unwrap().contains("default-src 'none'"));
        assert!(headers["x-robots-tag"].to_str().unwrap().contains("noindex"));
        assert!(html.contains("noindex"));
    })
    .await;
}

#[tokio::test]
async fn publish__chi_chu_trang_xuat_ban_hoac_xem_trang_thai() {
    support::with_database(|pool| async move {
        let api = Harness::new(pool).await;
        page_with(&api, "Nội dung").await;
        // Người dùng 2 sửa được trang nhưng không phải chủ.
        assert_eq!(publish(&api, VIEWER, json!({})).await.0, StatusCode::FORBIDDEN);
        assert_eq!(api.get("/api/pages/1/publication", VIEWER).await.0, StatusCode::FORBIDDEN);
        assert_eq!(api.delete("/api/pages/1/publication", VIEWER).await.0, StatusCode::FORBIDDEN);
        assert_eq!(api.get("/api/pages/1/publication", OWNER).await.1["published"], false);
    })
    .await;
}

#[tokio::test]
async fn publish__phuc_vu_ban_chup_sua_trang_sau_do_khong_tu_lo_ra_ngoai() {
    support::with_database(|pool| async move {
        let api = Harness::new(pool).await;
        page_with(&api, "Bản đã duyệt").await;
        let (_, body) = publish(&api, OWNER, json!({})).await;
        let url = body["url"].as_str().unwrap().to_string();
        sqlx::query("UPDATE page_blocks SET content = 'Bản nháp chưa duyệt' WHERE page_id = 1")
            .execute(&api.pool)
            .await
            .unwrap();
        let (_, _, html) = api.get_anon(&url).await;
        assert!(html.contains("Bản đã duyệt") && !html.contains("chưa duyệt"), "{html}");
        // Xuất bản lại thì cập nhật, và địa chỉ giữ nguyên.
        let (_, again) = publish(&api, OWNER, json!({})).await;
        assert_eq!(again["url"], url);
        assert!(api.get_anon(&url).await.2.contains("Bản nháp chưa duyệt"));
    })
    .await;
}

#[tokio::test]
async fn publish__co_dinh_danh_ca_nhan_thi_tu_choi_cho_toi_khi_chu_trang_xac_nhan() {
    support::with_database(|pool| async move {
        let api = Harness::new(pool).await;
        page_with(&api, "Liên hệ chị Lan: 0912345678").await;
        let (code, body) = publish(&api, OWNER, json!({})).await;
        assert_eq!(code, StatusCode::CONFLICT);
        assert_eq!(body["error"], "pii_found");
        let findings = body["findings"].as_array().unwrap();
        assert!(findings.iter().any(|f| f["kind"] == "Số điện thoại"), "{body}");
        // Phản hồi không phơi lại số điện thoại nguyên vẹn, và chưa có gì được xuất bản.
        assert!(!body.to_string().contains("0912345678"));
        assert_eq!(api.get("/api/pages/1/publication", OWNER).await.1["published"], false);

        let (code, ok) = publish(&api, OWNER, json!({"allow_pii": true})).await;
        assert_eq!(code, StatusCode::OK, "{ok}");
        assert_eq!(ok["pii_acknowledged"], true);
    })
    .await;
}

#[tokio::test]
async fn publish__go_xuat_ban_thung_rac_va_ten_trang_doc_hai() {
    support::with_database(|pool| async move {
        let api = Harness::new(pool).await;
        page_with(&api, "Nội dung").await;
        let (_, body) = publish(&api, OWNER, json!({})).await;
        let url = body["url"].as_str().unwrap().to_string();
        assert_eq!(api.get_anon("/api/public/khong-co-token").await.0, StatusCode::NOT_FOUND);

        // Tên trang chứa thẻ script phải bị thoát ký tự ở cả <title> lẫn nội dung.
        assert!(api.patch("/api/pages/1/title", OWNER, json!({"title": "<script>alert(1)</script>"})).await.0.is_success());
        publish(&api, OWNER, json!({})).await;
        let html = api.get_anon(&url).await.2;
        assert!(!html.contains("<script>"), "{html}");
        assert!(html.contains("&lt;script&gt;"));

        // Trang bỏ vào thùng rác thì địa chỉ công khai ngừng phục vụ.
        assert!(api.delete("/api/pages/1/trash", OWNER).await.0.is_success());
        assert_eq!(api.get_anon(&url).await.0, StatusCode::NOT_FOUND);
        assert!(api.post("/api/pages/1/restore", OWNER, json!({})).await.0.is_success());
        assert_eq!(api.get_anon(&url).await.0, StatusCode::OK);

        // Gỡ xuất bản.
        assert_eq!(api.delete("/api/pages/1/publication", OWNER).await.0, StatusCode::OK);
        assert_eq!(api.get_anon(&url).await.0, StatusCode::NOT_FOUND);
    })
    .await;
}
