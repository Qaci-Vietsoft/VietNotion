#![allow(non_snake_case)] // Tên bài kiểm trùng khóa tình huống trong đặc tả.

mod support;

use serde_json::{json, Value};
use support::pages::Fixture;

/// Ba nét: hai nét bút và một nét dạ quang, mỗi nét một màu và một độ dày khác nhau.
fn three_strokes() -> Value {
    json!([
        {"tool": "pen", "color": "#1f2937", "width": 2.0,
         "points": [[10.0, 20.0], [12.5, 22.5], [15.0, 21.0]]},
        {"tool": "highlighter", "color": "#fde047", "width": 18.0,
         "points": [[8.0, 40.0], [120.0, 40.5]]},
        {"tool": "pen", "color": "#b4332a", "width": 3.5,
         "points": [[30.0, 60.0], [31.0, 70.0]]}
    ])
}

#[tokio::test]
async fn pages_handwriting__mo_lai_trang_tren_may_khac() {
    support::with_database(|db| async move {
        let f = Fixture::new(db).await;
        let laptop = f.login("người viết").await;
        let workspace = f.workspace("Nhóm", &[1]).await;
        let page = f.root_page(workspace, "Trang", 1).await;

        let strokes = three_strokes();
        let block = f
            .block(
                page,
                &laptop,
                json!({"type": "handwriting",
                       "content": "Ghi chép viết tay (3 nét)",
                       "props": {"strokes": strokes}}),
            )
            .await;

        // Máy khác = phiên khác của cùng người dùng, không dùng lại gì của phiên đầu.
        let tablet = f.login("người viết").await;
        assert_ne!(laptop, tablet, "hai phiên khác nhau");
        let blocks = f.blocks(page, &tablet).await;
        let saved = blocks.iter().find(|b| b["id"] == block).unwrap();

        // Mọi nét hiện đúng vị trí, màu và độ dày như lúc vẽ.
        assert_eq!(saved["props"]["strokes"], strokes);

        // Và đó là nét chứ không phải ảnh: trong hàng của khối không có dữ liệu ảnh nào.
        let stored: Value = sqlx::query_scalar("SELECT props FROM page_blocks WHERE id = $1")
            .bind(block)
            .fetch_one(&f.db)
            .await
            .unwrap();
        let text = stored.to_string();
        assert!(!text.contains("data:"), "không được lưu ảnh đã dựng");
        assert!(!text.contains("base64"));
        assert_eq!(stored["strokes"].as_array().unwrap().len(), 3);
    })
    .await;
}

/// Việc tẩy là thao tác trên màn hình, nên tình huống "Xóa một nét đã vẽ" được kiểm ở giao
/// diện (`web/src/editor/handwriting.test.tsx`), nơi có công cụ tẩy thật để chạm vào. Ở đây
/// kiểm phần máy chủ: danh sách nét còn lại được lưu đúng, không nét nào bị méo theo.
#[tokio::test]
async fn erasing_a_stroke_leaves_the_others_untouched() {
    support::with_database(|db| async move {
        let f = Fixture::new(db).await;
        let owner = f.login("người viết").await;
        let workspace = f.workspace("Nhóm", &[1]).await;
        let page = f.root_page(workspace, "Trang", 1).await;

        let strokes = three_strokes();
        let block = f
            .block(
                page,
                &owner,
                json!({"type": "handwriting", "content": "", "props": {"strokes": strokes}}),
            )
            .await;

        // Tẩy nét giữa: máy khách gửi lên danh sách nét còn lại.
        let remaining = json!([strokes[0].clone(), strokes[2].clone()]);
        f.ok(
            "PATCH",
            &format!("/api/pages/{page}/content/{block}"),
            &owner,
            json!({"props": {"strokes": remaining}}),
        )
        .await;

        let blocks = f.blocks(page, &owner).await;
        let saved = &blocks.iter().find(|b| b["id"] == block).unwrap()["props"]["strokes"];
        // Đúng nét đó bị xóa, hai nét kia giữ nguyên từng điểm một.
        assert_eq!(saved, &remaining);
        assert_eq!(saved[0], strokes[0]);
        assert_eq!(saved[1], strokes[2]);
    })
    .await;
}

#[tokio::test]
async fn pages_handwriting__net_khong_ve_lai_duoc_thi_bi_tu_choi() {
    support::with_database(|db| async move {
        let f = Fixture::new(db).await;
        let owner = f.login("người viết").await;
        let workspace = f.workspace("Nhóm", &[1]).await;
        let page = f.root_page(workspace, "Trang", 1).await;

        for broken in [
            json!({"strokes": [{"tool": "spray", "points": [[0, 0]]}]}),
            json!({"strokes": [{"tool": "pen", "color": "xanh", "points": [[0, 0]]}]}),
            json!({"strokes": [{"tool": "pen", "points": [["x", 1]]}]}),
        ] {
            let (status, _) = f
                .send(
                    "POST",
                    &format!("/api/pages/{page}/content"),
                    Some(&owner),
                    Some(json!({"type": "handwriting", "content": "", "props": broken})),
                )
                .await;
            assert_eq!(status, axum::http::StatusCode::UNPROCESSABLE_ENTITY);
        }

        // Ảnh đã dựng cũng không được nhận: khối viết tay lưu nét, không lưu ảnh.
        let (status, _) = f
            .send(
                "POST",
                &format!("/api/pages/{page}/content"),
                Some(&owner),
                Some(json!({"type": "handwriting",
                            "content": "data:image/png;base64,iVBORw0KGgo=",
                            "props": {"strokes": []}})),
            )
            .await;
        assert_eq!(status, axum::http::StatusCode::UNPROCESSABLE_ENTITY);
    })
    .await;
}
