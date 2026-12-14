#![allow(non_snake_case)] // Tên bài kiểm trùng khóa tình huống trong đặc tả.

mod support;

use axum::http::StatusCode;
use serde_json::{json, Value};
use support::pages::Fixture;
use vietnotion_server::pages::MAX_ATTACHMENT_BYTES;

/// Không gian với chủ trang (id 1) và một người ngoài cuộc (id 2) không có quyền gì ở trang.
async fn setup(db: sqlx::PgPool) -> (Fixture, String, String, i64) {
    let f = Fixture::new(db).await;
    let owner = f.login("chủ").await;
    let outsider = f.login("người ngoài").await;
    let workspace = f.workspace("Nhóm", &[1, 2]).await;
    let page = f.root_page(workspace, "Trang", 1).await;
    (f, owner, outsider, page)
}

fn ids(blocks: &[Value]) -> Vec<i64> {
    blocks.iter().map(|b| b["id"].as_i64().unwrap()).collect()
}

#[tokio::test]
async fn pages_block_editor__dinh_danh_ben_khi_di_chuyen() {
    support::with_database(|db| async move {
        let (f, owner, _, page) = setup(db).await;
        let first = f
            .block(page, &owner, json!({"type": "paragraph", "content": "Một"}))
            .await;
        let toggle = f
            .block(page, &owner, json!({"type": "toggle", "content": "Hai"}))
            .await;
        let third = f
            .block(page, &owner, json!({"type": "paragraph", "content": "Ba"}))
            .await;
        // Một tham chiếu tới khối `toggle`: khối con trỏ về nó bằng định danh.
        let child = f
            .block(
                page,
                &owner,
                json!({"type": "paragraph", "content": "Con", "parent_block_id": toggle}),
            )
            .await;
        // Vị trí là số thực trong từng nhóm anh em, nên so thứ tự ở cấp ngoài cùng.
        let top = |blocks: &[Value]| -> Vec<i64> {
            blocks
                .iter()
                .filter(|b| b["parent_block_id"].is_null())
                .map(|b| b["id"].as_i64().unwrap())
                .collect()
        };
        assert_eq!(
            top(&f.blocks(page, &owner).await),
            vec![first, toggle, third]
        );

        // Chuyển khối "Ba" lên ngay sau khối đầu.
        let moved = f
            .ok(
                "POST",
                &format!("/api/pages/{page}/content/{third}/move"),
                &owner,
                json!({"after": first}),
            )
            .await;
        assert_eq!(moved["id"], third, "định danh của khối không đổi");

        let blocks = f.blocks(page, &owner).await;
        assert_eq!(top(&blocks), vec![first, third, toggle], "thứ tự đã đổi");
        let child_row = blocks.iter().find(|b| b["id"] == child).unwrap();
        assert_eq!(
            child_row["parent_block_id"], toggle,
            "tham chiếu tới khối vẫn trỏ đúng"
        );
    })
    .await;
}

#[tokio::test]
async fn pages_block_editor__thu_tu_on_dinh_khi_hai_nguoi_cung_chen() {
    support::with_database(|db| async move {
        let (f, owner, other, page) = setup(db).await;
        f.grant(page, 2, "editor").await;
        let first = f
            .block(page, &owner, json!({"type": "paragraph", "content": "Đầu"}))
            .await;
        let last = f
            .block(
                page,
                &owner,
                json!({"type": "paragraph", "content": "Cuối"}),
            )
            .await;

        // Hai người cùng chèn vào đúng một vị trí: ngay sau khối đầu.
        let uri = format!("/api/pages/{page}/content");
        let (one, two) = tokio::join!(
            f.post(
                &uri,
                &owner,
                json!({"type": "paragraph", "content": "A", "after": first})
            ),
            f.post(
                &uri,
                &other,
                json!({"type": "paragraph", "content": "B", "after": first})
            ),
        );
        assert_eq!(one.0, StatusCode::OK, "{:?}", one.1);
        assert_eq!(two.0, StatusCode::OK, "{:?}", two.1);

        let order = ids(&f.blocks(page, &owner).await);
        assert_eq!(
            order.len(),
            4,
            "cả hai khối đều tồn tại, không khối nào mất"
        );
        assert_eq!(order.first(), Some(&first));
        assert_eq!(order.last(), Some(&last));
        // Thứ tự giống nhau ở mọi máy: đọc lại nhiều lần, kể cả bởi người khác, vẫn thế.
        assert_eq!(order, ids(&f.blocks(page, &other).await));
        assert_eq!(order, ids(&f.blocks(page, &owner).await));
    })
    .await;
}

#[tokio::test]
async fn pages_block_editor__doi_kieu_khoi_giu_noi_dung_chu() {
    support::with_database(|db| async move {
        let (f, owner, _, page) = setup(db).await;
        let text = "Chữ tiếng Việt có dấu đầy đủ.";
        let block = f
            .block(page, &owner, json!({"type": "paragraph", "content": text}))
            .await;
        let updated = f
            .ok(
                "PATCH",
                &format!("/api/pages/{page}/content/{block}"),
                &owner,
                json!({"type": "quote"}),
            )
            .await;
        assert_eq!(updated["id"], block);
        assert_eq!(updated["type"], "quote");
        assert_eq!(updated["content"], text);
    })
    .await;
}

#[tokio::test]
async fn pages_block_editor__gap_va_mo_khoi_toggle() {
    support::with_database(|db| async move {
        let (f, owner, _, page) = setup(db).await;
        let toggle = f
            .block(
                page,
                &owner,
                json!({"type": "toggle", "content": "Mục lớn"}),
            )
            .await;
        let mut children = Vec::new();
        for name in ["Con 1", "Con 2", "Con 3"] {
            children.push(
                f.block(
                    page,
                    &owner,
                    json!({"type": "paragraph", "content": name, "parent_block_id": toggle}),
                )
                .await,
            );
        }
        let collapsed = f
            .ok(
                "PATCH",
                &format!("/api/pages/{page}/content/{toggle}"),
                &owner,
                json!({"props": {"collapsed": true}}),
            )
            .await;
        assert_eq!(collapsed["props"]["collapsed"], true);

        // Lần mở trang sau: trạng thái gấp còn đó và ba khối con không bị xóa.
        let blocks = f.blocks(page, &owner).await;
        let saved = blocks.iter().find(|b| b["id"] == toggle).unwrap();
        assert_eq!(saved["props"]["collapsed"], true);
        let kept: Vec<i64> = blocks
            .iter()
            .filter(|b| b["parent_block_id"] == toggle)
            .map(|b| b["id"].as_i64().unwrap())
            .collect();
        assert_eq!(kept, children, "nội dung không bị xóa, chỉ bị ẩn");
    })
    .await;
}

#[tokio::test]
async fn pages_block_editor__doi_muc_nhan_manh_cua_callout() {
    support::with_database(|db| async move {
        let (f, owner, _, page) = setup(db).await;
        let text = "Nhớ nộp bài trước thứ sáu.";
        let block = f
            .block(
                page,
                &owner,
                json!({"type": "callout", "content": text, "props": {"level": "note"}}),
            )
            .await;
        let before = f.blocks(page, &owner).await[0]["props"].clone();
        assert_eq!(before["level"], "note");

        let after = f
            .ok(
                "PATCH",
                &format!("/api/pages/{page}/content/{block}"),
                &owner,
                json!({"props": {"level": "warning"}}),
            )
            .await;
        assert_eq!(after["props"]["level"], "warning");
        assert_ne!(
            after["props"]["background"], before["background"],
            "đổi màu nền"
        );
        assert_ne!(after["props"]["icon"], before["icon"], "đổi biểu tượng");
        assert_eq!(after["content"], text, "chữ bên trong giữ nguyên");
    })
    .await;
}

#[tokio::test]
async fn pages_block_editor__danh_dau_viec_can_lam() {
    support::with_database(|db| async move {
        let (f, owner, _, page) = setup(db).await;
        let block = f
            .block(
                page,
                &owner,
                json!({"type": "todo", "content": "Nộp báo cáo"}),
            )
            .await;
        assert_eq!(f.blocks(page, &owner).await[0]["props"]["checked"], false);
        f.ok(
            "PATCH",
            &format!("/api/pages/{page}/content/{block}"),
            &owner,
            json!({"props": {"checked": true}}),
        )
        .await;
        // Thấy được ở lần mở trang sau.
        assert_eq!(f.blocks(page, &owner).await[0]["props"]["checked"], true);
    })
    .await;
}

#[tokio::test]
async fn pages_block_editor__chen_anh() {
    support::with_database(|db| async move {
        let (f, owner, _, page) = setup(db).await;
        let image = vec![7u8; 5 * 1024 * 1024];
        let uploaded = f
            .send_bytes(
                &format!("/api/pages/{page}/attachments"),
                &owner,
                &[("content-type", "image/png"), ("x-filename", "anh.png")],
                image.clone(),
            )
            .await;
        assert_eq!(uploaded.0, StatusCode::OK, "{:?}", uploaded.1);
        let attachment = uploaded.1["id"].as_str().unwrap().to_string();
        assert_eq!(uploaded.1["byte_size"], image.len());

        let block = f
            .block(
                page,
                &owner,
                json!({"type": "image", "content": "Sơ đồ", "props": {"attachment": attachment}}),
            )
            .await;

        // Nội dung trang chỉ chứa tham chiếu: không byte ảnh nào nằm trong bảng khối.
        let stored: (String, Value) =
            sqlx::query_as("SELECT content, props FROM page_blocks WHERE id = $1")
                .bind(block)
                .fetch_one(&f.db)
                .await
                .unwrap();
        assert_eq!(stored.1["attachment"], attachment.as_str());
        assert!(stored.0.len() < 100 && stored.1.to_string().len() < 200);

        // Ảnh nằm ở kho tệp và lấy lại được nguyên vẹn.
        let bytes: Vec<u8> =
            sqlx::query_scalar("SELECT bytes FROM attachments WHERE id = $1::uuid")
                .bind(&attachment)
                .fetch_one(&f.db)
                .await
                .unwrap();
        assert_eq!(bytes.len(), image.len());
    })
    .await;
}

#[tokio::test]
async fn pages_block_editor__xem_anh_khi_khong_co_quyen_xem_trang() {
    support::with_database(|db| async move {
        let (f, owner, outsider, page) = setup(db).await;
        let uploaded = f
            .send_bytes(
                &format!("/api/pages/{page}/attachments"),
                &owner,
                &[("content-type", "image/png")],
                vec![1, 2, 3, 4],
            )
            .await;
        let attachment = uploaded.1["id"].as_str().unwrap().to_string();
        f.restrict(page, 1).await;

        let (status, body) = f
            .get(&format!("/api/attachments/{attachment}"), &outsider)
            .await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
        assert!(
            !body.to_string().contains("\u{1}"),
            "không trả về dữ liệu ảnh: {body}"
        );
        // Chủ trang vẫn mở được.
        let (status, _) = f
            .get(&format!("/api/attachments/{attachment}"), &owner)
            .await;
        assert_eq!(status, StatusCode::OK);
    })
    .await;
}

#[tokio::test]
async fn pages_block_editor__tep_qua_lon() {
    support::with_database(|db| async move {
        let (f, owner, _, page) = setup(db).await;
        // Giới hạn được báo trước, trước khi tải lên.
        let limits = f
            .ok(
                "GET",
                &format!("/api/pages/{page}/attachments/limits"),
                &owner,
                json!({}),
            )
            .await;
        assert_eq!(limits["max_bytes"], MAX_ATTACHMENT_BYTES);
        assert!(limits["message"].as_str().unwrap().contains("25 MB"));

        let (status, body) = f
            .send_bytes(
                &format!("/api/pages/{page}/attachments"),
                &owner,
                &[("content-type", "application/pdf")],
                vec![0u8; MAX_ATTACHMENT_BYTES + 1],
            )
            .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        let reason = body.as_str().unwrap();
        assert!(
            reason.contains(&MAX_ATTACHMENT_BYTES.to_string()) && reason.contains("25 MB"),
            "phải nêu giới hạn: {reason}"
        );
        let stored: i64 = sqlx::query_scalar("SELECT count(*) FROM attachments")
            .fetch_one(&f.db)
            .await
            .unwrap();
        assert_eq!(stored, 0, "không tải tệp lên");
    })
    .await;
}
