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

async fn publish_url(api: &Harness) -> String {
    publish(api, OWNER, json!({})).await.1["url"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn publish__mat_khau_luu_dang_bam_va_trang_hoi_mat_khau() {
    support::with_database(|pool| async move {
        let api = Harness::new(pool).await;
        page_with(&api, "Nội dung mật").await;
        let url = publish_url(&api).await;
        let (code, body) = api.patch("/api/pages/1/publication", OWNER, json!({"password": "bi-mat-123"})).await;
        assert_eq!(code, StatusCode::OK, "{body}");
        assert_eq!(body["has_password"], true);
        assert!(!body.to_string().contains("bi-mat-123"));

        // Cột lưu chuỗi băm argon2id, không có mật khẩu nguyên văn.
        let stored: String = sqlx::query_scalar("SELECT password_hash FROM page_publications WHERE page_id = 1")
            .fetch_one(&api.pool)
            .await
            .unwrap();
        assert!(stored.starts_with("$argon2id$") && !stored.contains("bi-mat-123"), "{stored}");

        // Chưa nhập mật khẩu: chỉ thấy biểu mẫu, không lộ nội dung.
        let (code, headers, html) = api.get_anon(&url).await;
        assert_eq!(code, StatusCode::OK);
        assert!(html.contains("type=\"password\"") && !html.contains("Nội dung mật"));
        assert!(headers["content-security-policy"].to_str().unwrap().contains("form-action 'self'"));
        assert_eq!(headers["cache-control"], "no-store");

        // Sai thì 401, đúng thì thấy nội dung.
        let (code, _, html) = api.post_form_anon(&url, "password=sai-roi").await;
        assert_eq!(code, StatusCode::UNAUTHORIZED);
        assert!(!html.contains("Nội dung mật"));
        let (code, headers, html) = api.post_form_anon(&url, "password=bi-mat-123").await;
        assert_eq!(code, StatusCode::OK);
        assert!(html.contains("Nội dung mật"));
        assert!(headers["content-security-policy"].to_str().unwrap().contains("form-action 'none'"));

        // Bỏ mật khẩu thì mở thẳng.
        let (_, body) = api.patch("/api/pages/1/publication", OWNER, json!({"password": null})).await;
        assert_eq!(body["has_password"], false);
        assert!(api.get_anon(&url).await.2.contains("Nội dung mật"));
    })
    .await;
}

#[tokio::test]
async fn publish__dat_mat_khau_ngay_khi_xuat_ban_va_xuat_ban_lai_giu_nguyen_mat_khau() {
    support::with_database(|pool| async move {
        let api = Harness::new(pool).await;
        page_with(&api, "Bản đầu").await;
        let (code, body) = publish(&api, OWNER, json!({"password": "mat-khau-1", "expires_on": "2999-12-31"})).await;
        assert_eq!(code, StatusCode::OK, "{body}");
        assert_eq!(body["has_password"], true);
        assert_eq!(body["expires_on"], "2999-12-31");
        let url = body["url"].as_str().unwrap().to_string();
        // Cập nhật bản xuất bản mà không nhắc tới mật khẩu / hạn: giữ nguyên cả hai.
        let (_, again) = publish(&api, OWNER, json!({})).await;
        assert_eq!(again["has_password"], true);
        assert_eq!(again["expires_on"], "2999-12-31");
        assert_eq!(api.post_form_anon(&url, "password=mat-khau-1").await.0, StatusCode::OK);
        assert_eq!(api.get("/api/pages/1/publication", OWNER).await.1["has_password"], true);
    })
    .await;
}

#[tokio::test]
async fn publish__het_han_thi_bao_het_han_ke_ca_khi_co_mat_khau() {
    support::with_database(|pool| async move {
        let api = Harness::new(pool).await;
        page_with(&api, "Nội dung hạn dùng").await;
        let url = publish_url(&api).await;
        let (code, body) = api.patch("/api/pages/1/publication", OWNER, json!({"expires_on": "2999-01-01"})).await;
        assert_eq!(code, StatusCode::OK, "{body}");
        assert_eq!(body["expired"], false);
        assert_eq!(api.get_anon(&url).await.0, StatusCode::OK);

        api.patch("/api/pages/1/publication", OWNER, json!({"password": "mat-khau-1"})).await;
        sqlx::query("UPDATE page_publications SET expires_at = now() - interval '1 minute'")
            .execute(&api.pool)
            .await
            .unwrap();
        let (code, _, html) = api.get_anon(&url).await;
        assert_eq!(code, StatusCode::GONE);
        assert!(html.contains("hết hạn") && !html.contains("Nội dung hạn dùng"));
        assert_eq!(api.post_form_anon(&url, "password=mat-khau-1").await.0, StatusCode::GONE);
        assert_eq!(api.get("/api/pages/1/publication", OWNER).await.1["expired"], true);

        // Chủ trang gia hạn (hoặc bỏ hạn) thì mở lại được.
        api.patch("/api/pages/1/publication", OWNER, json!({"expires_on": null, "password": null})).await;
        assert_eq!(api.get_anon(&url).await.0, StatusCode::OK);
    })
    .await;
}

#[tokio::test]
async fn publish__ngay_het_han_sai_hoac_da_qua_bi_tu_choi() {
    support::with_database(|pool| async move {
        let api = Harness::new(pool).await;
        page_with(&api, "Nội dung").await;
        publish_url(&api).await;
        for bad in ["hôm qua", "2026-02-31", "2000-01-01", "2026-1-5"] {
            let (code, _) = api.patch("/api/pages/1/publication", OWNER, json!({"expires_on": bad})).await;
            assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "{bad}");
        }
        let (code, _) = api.patch("/api/pages/1/publication", OWNER, json!({"password": "ngan"})).await;
        assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY, "mật khẩu quá ngắn");
        assert_eq!(api.get("/api/pages/1/publication", OWNER).await.1["has_password"], false);
    })
    .await;
}

#[tokio::test]
async fn publish__chi_chu_trang_doi_mat_khau_va_chua_xuat_ban_thi_khong_doi_duoc() {
    support::with_database(|pool| async move {
        let api = Harness::new(pool).await;
        page_with(&api, "Nội dung").await;
        assert_eq!(
            api.patch("/api/pages/1/publication", OWNER, json!({"password": "mat-khau-1"})).await.0,
            StatusCode::NOT_FOUND
        );
        publish_url(&api).await;
        assert_eq!(
            api.patch("/api/pages/1/publication", VIEWER, json!({"password": "mat-khau-1"})).await.0,
            StatusCode::FORBIDDEN
        );
    })
    .await;
}

#[tokio::test]
async fn publish__thu_mat_khau_lien_tuc_bi_khoa_ke_ca_khi_sau_do_nhap_dung() {
    support::with_database(|pool| async move {
        let api = Harness::new(pool).await;
        page_with(&api, "Nội dung kín").await;
        let url = publish_url(&api).await;
        api.patch("/api/pages/1/publication", OWNER, json!({"password": "mat-khau-1"})).await;
        for _ in 0..5 {
            assert_eq!(api.post_form_anon(&url, "password=doan-bay").await.0, StatusCode::UNAUTHORIZED);
        }
        // Lần thứ sáu: bị khoá, mật khẩu đúng cũng không vào được.
        let (code, headers, html) = api.post_form_anon(&url, "password=mat-khau-1").await;
        assert_eq!(code, StatusCode::TOO_MANY_REQUESTS);
        assert!(headers.contains_key("retry-after"));
        assert!(!html.contains("Nội dung kín"));

        // Hết khoá thì thử lại được; nhập đúng xoá bộ đếm.
        sqlx::query("UPDATE page_publications SET locked_until = now() - interval '1 second'")
            .execute(&api.pool)
            .await
            .unwrap();
        assert_eq!(api.post_form_anon(&url, "password=doan-bay").await.0, StatusCode::UNAUTHORIZED);
        assert_eq!(api.post_form_anon(&url, "password=mat-khau-1").await.0, StatusCode::OK);
        let (count, locked): (i32, bool) =
            sqlx::query_as("SELECT failed_attempts, locked_until IS NOT NULL FROM page_publications")
                .fetch_one(&api.pool)
                .await
                .unwrap();
        assert_eq!((count, locked), (0, false));
    })
    .await;
}

#[tokio::test]
async fn publish__gui_dong_thoi_nhieu_lan_doan_van_khong_vuot_han_muc() {
    support::with_database(|pool| async move {
        let api = std::sync::Arc::new(Harness::new(pool).await);
        page_with(&api, "Nội dung").await;
        let url = publish_url(&api).await;
        api.patch("/api/pages/1/publication", OWNER, json!({"password": "mat-khau-1"})).await;
        let mut jobs = Vec::new();
        for _ in 0..12 {
            let (api, url) = (api.clone(), url.clone());
            jobs.push(tokio::spawn(async move { api.post_form_anon(&url, "password=sai-het").await.0 }));
        }
        let mut codes = Vec::new();
        for job in jobs {
            codes.push(job.await.unwrap());
        }
        let tried = codes.iter().filter(|c| **c == StatusCode::UNAUTHORIZED).count();
        assert_eq!(tried, 5, "{codes:?}");
        assert!(codes.iter().filter(|c| **c == StatusCode::TOO_MANY_REQUESTS).count() >= 1, "{codes:?}");
    })
    .await;
}
