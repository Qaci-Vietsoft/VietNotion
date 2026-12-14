#![allow(non_snake_case)]
//! Khối bảng vẽ tự do: lưu, đọc lại, và những gì bị từ chối ở đường ghi.

#[path = "support/databases.rs"]
mod harness;
mod support;

use axum::http::StatusCode;
use harness::{Harness, OWNER};
use serde_json::{json, Value};

async fn add(api: &Harness, props: Value) -> (StatusCode, Value) {
    api.post("/api/pages/1/content", OWNER, json!({"type": "canvas", "content": "Bảng vẽ tự do (3 đối tượng)", "props": props})).await
}

#[tokio::test]
async fn canvas__luu_va_doc_lai_phan_tu_ban_xem_truoc_va_chu_thich() {
    support::with_database(|pool| async move {
        let api = Harness::new(pool).await;
        let scene = json!([{"type": "freedraw", "id": "n1", "points": [[0, 0], [5, 5]]}, {"type": "text", "id": "t1", "text": "Ghi chú"}, {"type": "rectangle", "id": "r1"}]);
        let (code, made) = add(&api, json!({"scene": scene.to_string(), "preview": "<svg xmlns='http://www.w3.org/2000/svg'></svg>", "caption": "Sơ đồ luồng duyệt", "height": 400})).await;
        assert_eq!(code, StatusCode::OK, "{made}");
        let (_, content) = api.get("/api/pages/1/content", OWNER).await;
        let block = content["blocks"].as_array().unwrap().iter().find(|b| b["type"] == "canvas").unwrap();
        assert_eq!(block["props"]["scene"].as_array().unwrap().len(), 3);
        assert_eq!(block["props"]["caption"], "Sơ đồ luồng duyệt");
        assert_eq!(block["props"]["height"], 400);
        assert!(block["props"]["preview"].as_str().unwrap().starts_with("<svg"));
    })
    .await;
}

#[tokio::test]
async fn canvas__anh_khung_nhung_bi_bo_va_du_lieu_rac_bi_tu_choi() {
    support::with_database(|pool| async move {
        let api = Harness::new(pool).await;
        let scene = json!([{"type": "rectangle"}, {"type": "embeddable", "link": "https://x.example"}, {"type": "image"}, {"type": "text", "link": "javascript:alert(1)"}]);
        let (code, made) = add(&api, json!({"scene": scene})).await;
        assert_eq!(code, StatusCode::OK, "{made}");
        let (_, content) = api.get("/api/pages/1/content", OWNER).await;
        let block = content["blocks"].as_array().unwrap().iter().find(|b| b["type"] == "canvas").unwrap();
        let kinds: Vec<&str> = block["props"]["scene"].as_array().unwrap().iter().map(|e| e["type"].as_str().unwrap()).collect();
        assert_eq!(kinds, ["rectangle", "text"]);
        assert!(block["props"]["scene"][1]["link"].is_null(), "liên kết javascript: không được lưu");
        assert_eq!(add(&api, json!({"scene": "không phải json"})).await.0, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(add(&api, json!({"scene": [1, 2, 3]})).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    })
    .await;
}

#[tokio::test]
async fn canvas__chu_thich_la_chu_tim_kiem_duoc_va_xuat_ra_markdown() {
    support::with_database(|pool| async move {
        let api = Harness::new(pool).await;
        let (code, _) = api.post("/api/pages/1/content", OWNER, json!({"type": "canvas", "content": "Sơ đồ luồng duyệt nghỉ phép", "props": {"scene": [{"type": "rectangle"}], "caption": "Sơ đồ luồng duyệt nghỉ phép"}})).await;
        assert_eq!(code, StatusCode::OK);
        let (code, _, md) = api.get_raw("/api/pages/1/markdown", OWNER).await;
        assert_eq!(code, StatusCode::OK);
        assert!(md.contains("Sơ đồ luồng duyệt nghỉ phép"), "{md}");
        assert!(!md.contains("rectangle"), "dữ liệu phần tử không lọt vào Markdown: {md}");
    })
    .await;
}
