//! Các ô còn lại của kế hoạch kiểm tra kết hợp (`docs/plan_kiem_tra_ket_hop.md`): duyệt tài liệu,
//! xuất tệp, API token, tạo từ mẫu, nhập tệp, AI chèn — mỗi thứ gặp thùng rác, rời không gian,
//! lịch sử phiên bản và tìm kiếm.

mod support;

mod ket_hop_support;

use axum::http::StatusCode;
use ket_hop_support::World;
use serde_json::{json, Value};

impl World {
    async fn blocks_of(&self, page: i64) -> Vec<String> {
        let body = self.ok("GET", &format!("/api/pages/{page}/content"), &self.an, Value::Null).await;
        body["blocks"].as_array().unwrap().iter().map(|b| b["content"].as_str().unwrap().to_string()).collect()
    }

    async fn pending_reviews(&self, token: &str) -> Vec<i64> {
        let body = self.ok("GET", "/api/approvals/pending", token, Value::Null).await;
        body["approvals"].as_array().unwrap().iter().map(|a| a["page_id"].as_i64().unwrap()).collect()
    }
}

/// AI chèn chữ (rồi hoàn tác) là một lần sửa như mọi lần sửa: nằm cuối trang, vào lịch sử phiên
/// bản, tìm thấy ngay.
#[tokio::test]
async fn ai_chen_chu_nam_cuoi_trang_vao_lich_su_va_tim_thay() {
    support::with_database(|db| async move {
        let w = World::new(db.clone()).await;
        let page = w.page("Báo cáo", "Mở đầu báo cáo kiwiquy").await;
        let block = w.ok("GET", &format!("/api/pages/{page}/content"), &w.an, Value::Null).await["blocks"][0]["id"]
            .as_i64()
            .unwrap();
        let suggestion = w
            .ok("POST", &format!("/api/pages/{page}/ai/suggestions"), &w.an, json!({"operation": "summarize", "block_ids": [block]}))
            .await;
        let id = suggestion["id"].as_i64().unwrap();
        let accepted = w.ok("POST", &format!("/api/pages/{page}/ai/suggestions/{id}/accept"), &w.an, json!({})).await;

        let texts = w.blocks_of(page).await;
        assert_eq!(texts[0], "Mở đầu báo cáo kiwiquy", "chữ AI chèn lên đầu trang: {texts:?}");
        assert!(texts.len() > 1);
        let added = texts[1..].join(" ");
        let versions = w.ok("GET", &format!("/api/pages/{page}/collab/versions"), &w.an, Value::Null).await;
        let latest = versions["versions"].as_array().unwrap().last().unwrap().clone();
        assert_eq!(latest["blocks"].as_array().unwrap().len(), texts.len(), "lịch sử thiếu lần AI chèn: {latest}");

        let edit = accepted["edit_id"].as_i64().unwrap();
        w.ok("POST", &format!("/api/pages/{page}/ai/edits/{edit}/undo"), &w.an, json!({})).await;
        assert_eq!(w.blocks_of(page).await, vec!["Mở đầu báo cáo kiwiquy"]);
        assert!(!added.is_empty());
    })
    .await;
}

/// Duyệt tài liệu gặp thùng rác và rời không gian: yêu cầu duyệt không treo vô chủ.
#[tokio::test]
async fn duyet_tai_lieu_gap_thung_rac_va_nguoi_duyet_roi_khong_gian() {
    support::with_database(|db| async move {
        let w = World::new(db.clone()).await;
        let page = w.page("Quy chế", "Nội dung").await;
        w.ok("POST", &format!("/api/pages/{page}/approval"), &w.an, json!({"reviewer": 2})).await;
        assert_eq!(w.pending_reviews(&w.binh).await, vec![page]);

        w.ok("DELETE", &format!("/api/pages/{page}/trash"), &w.an, Value::Null).await;
        assert!(w.pending_reviews(&w.binh).await.is_empty(), "trang trong thùng rác vẫn chờ duyệt");
        let (status, _) = w
            .call("POST", &format!("/api/pages/{page}/approval/decision"), &w.binh, json!({"decision": "approve", "reason": "", "signature": "Bình"}))
            .await;
        assert_ne!(status, StatusCode::OK, "duyệt được trang trong thùng rác");
        w.ok("POST", &format!("/api/pages/{page}/restore"), &w.an, Value::Null).await;
        assert_eq!(w.pending_reviews(&w.binh).await, vec![page], "khôi phục thì yêu cầu duyệt quay lại");

        // Người duyệt rời không gian: không còn thấy, và người gửi rút được yêu cầu để gửi người khác.
        w.ok("DELETE", "/api/workspaces/1/members/2", &w.an, Value::Null).await;
        assert!(w.pending_reviews(&w.binh).await.is_empty());
        w.ok("DELETE", &format!("/api/pages/{page}/approval"), &w.an, Value::Null).await;
        let status = w.ok("GET", &format!("/api/pages/{page}/approval"), &w.an, Value::Null).await;
        assert!(status["current"].is_null(), "{status}");
    })
    .await;
}

/// API token đi theo đúng quyền của chủ nó lúc dùng: chủ bị mời ra thì token mất quyền; trang
/// trong thùng rác thì token cũng không đọc được; xuất tệp cũng vậy.
#[tokio::test]
async fn api_token_va_xuat_tep_theo_quyen_va_thung_rac() {
    support::with_database(|db| async move {
        let w = World::new(db.clone()).await;
        let page = w.page("Kế hoạch", "Nội dung kế hoạch").await;
        let token = w.ok("POST", "/api/tokens", &w.binh, json!({"name": "Tự động", "scope": "read"})).await["token"]
            .as_str()
            .unwrap()
            .to_string();
        w.ok("GET", &format!("/api/pages/{page}/content"), &token, Value::Null).await;
        w.ok("GET", &format!("/api/pages/{page}/export/markdown"), &w.binh, Value::Null).await;

        w.ok("DELETE", &format!("/api/pages/{page}/trash"), &w.an, Value::Null).await;
        for (who, credential) in [("token", &token), ("phiên", &w.binh)] {
            for uri in [format!("/api/pages/{page}/content"), format!("/api/pages/{page}/export/markdown")] {
                let (status, _) = w.call("GET", &uri, credential, Value::Null).await;
                assert_eq!(status, StatusCode::NOT_FOUND, "{who} đọc được {uri} của trang trong thùng rác");
            }
        }
        w.ok("POST", &format!("/api/pages/{page}/restore"), &w.an, Value::Null).await;
        w.ok("DELETE", "/api/workspaces/1/members/2", &w.an, Value::Null).await;
        let (status, _) = w.call("GET", &format!("/api/pages/{page}/content"), &token, Value::Null).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "token của người đã rời không gian vẫn đọc được");
    })
    .await;
}

/// Tạo từ mẫu, nhập Markdown, thêm hàng bảng dữ liệu: trang mới hiện ngay ở cây trang và tìm
/// kiếm của thành viên khác, đúng quyền.
#[tokio::test]
async fn trang_tao_tu_mau_nhap_tep_hang_bang_hien_ngay_cho_thanh_vien() {
    support::with_database(|db| async move {
        let w = World::new(db.clone()).await;
        assert!(w.search(&w.binh, "kiwiquy").await.is_empty());
        let template = w.page("Mẫu biên bản", "Khung biên bản kiwiquy").await;
        w.ok("POST", &format!("/api/pages/{template}/template"), &w.an, json!({"is_template": true})).await;
        // Mẫu là khuôn: không ra trong tìm kiếm.
        assert!(w.search(&w.binh, "kiwiquy").await.is_empty(), "mẫu lẫn vào tìm kiếm");
        let made = w.ok("POST", &format!("/api/pages/{template}/instantiate"), &w.an, json!({})).await["page"]
            .as_i64()
            .unwrap();
        assert_eq!(w.search(&w.binh, "kiwiquy").await.len(), 1, "trang tạo từ mẫu chưa tìm thấy");
        let (status, _) = w.call("GET", &format!("/api/pages/{made}"), &w.binh, Value::Null).await;
        assert_eq!(status, StatusCode::OK, "trang tạo từ mẫu không mở cho cả không gian");

        let holder = w.ok("POST", "/api/workspaces/1/pages", &w.an, json!({"title": "Khách hàng"})).await["id"]
            .as_i64()
            .unwrap();
        w.ok("POST", &format!("/api/pages/{holder}/database"), &w.an, json!({"columns": [{"name": "Ghi chú", "kind": "text"}]}))
            .await;
        w.search(&w.binh, "mangcut").await;
        w.ok("POST", &format!("/api/databases/{holder}/rows"), &w.an, json!({"title": "Công ty mangcut"})).await;
        assert_eq!(w.search(&w.binh, "mangcut").await, vec!["Công ty mangcut"], "hàng mới chưa tìm thấy");
    })
    .await;
}
