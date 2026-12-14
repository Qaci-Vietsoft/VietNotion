//! Tạo trang từ mẫu (hay sao chép trang) có bảng dữ liệu: bản sao cũng là bảng, đủ cột, chế độ
//! xem, hàng và giá trị ô — trước đây chỉ chép trang, bảng mất cấu trúc. Cần cho mẫu nhập từ Notion.

#[path = "support/databases.rs"]
mod harness;
mod support;

use axum::http::Method;
use harness::{Harness, OWNER};
use serde_json::{json, Value};

#[tokio::test]
async fn tao_trang_tu_mau_chep_ca_bang_du_lieu() {
    support::with_database(|pool| async move {
        let h = Harness::new(pool).await;
        let table = h
            .create_table(json!([{"name": "Trạng thái", "kind": "select"}, {"name": "Điểm", "kind": "number"}, {"name": "Hạn", "kind": "date"}]))
            .await;
        let status = h.column(&table, "Trạng thái").await;
        let score = h.column(&table, "Điểm").await;
        let due = h.column(&table, "Hạn").await;
        h.add_titled_row("Việc A", json!({status.to_string(): "Đang làm", score.to_string(): 7, due.to_string(): "2026-12-20"})).await;
        h.add_titled_row("Việc B", json!({status.to_string(): "Xong"})).await;
        h.ok(Method::POST, "/api/pages/1/template", OWNER, Some(json!({"is_template": true}))).await;

        let created = h.ok(Method::POST, "/api/pages/1/instantiate", OWNER, Some(json!({}))).await;
        let copy = created["page"].as_i64().unwrap();
        assert_ne!(copy, 1);

        let described = h.ok(Method::GET, &format!("/api/databases/{copy}"), OWNER, None).await;
        let mut names: Vec<String> = described["columns"].as_array().unwrap().iter().map(|c| c["name"].as_str().unwrap().to_string()).collect();
        names.sort();
        assert_eq!(names, vec!["Hạn", "Trạng thái", "Điểm"]);
        let new_status = described["columns"].as_array().unwrap().iter().find(|c| c["name"] == "Trạng thái").unwrap()["id"].as_i64().unwrap();
        assert_ne!(new_status, status, "cột của bản sao có mã mới");
        let view = described["views"][0]["id"].as_i64().unwrap();
        let rows = h.ok(Method::GET, &format!("/api/databases/{copy}/views/{view}/rows"), OWNER, None).await;
        let rows = rows["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        let titles: Vec<&str> = rows.iter().map(|r| r["title"].as_str().unwrap_or_default()).collect();
        assert!(titles.contains(&"Việc A") && titles.contains(&"Việc B"), "{titles:?}");
        let a = rows.iter().find(|r| r["title"] == "Việc A").unwrap();
        assert_eq!(a["cells"][new_status.to_string()], json!("Đang làm"));
        // Bảng gốc vẫn nguyên.
        let original = h.ok(Method::GET, "/api/databases/1", OWNER, None).await;
        assert_eq!(original["columns"].as_array().unwrap().len(), 3);
        let _: Value = original;
    })
    .await;
}
