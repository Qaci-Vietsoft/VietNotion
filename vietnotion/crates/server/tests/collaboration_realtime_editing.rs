//! Tình huống của `openspec/specs/collaboration/realtime-editing/spec.md`.
//!
//! Mọi bài kiểm ở đây chạy hai máy khách WebSocket thật, mỗi máy giữ bản sao CRDT riêng,
//! nên "cùng lúc" nghĩa là hai bên sửa trên cùng một trạng thái gốc rồi mới gửi lên.

#![allow(non_snake_case)]

mod collab_support;

use std::time::Duration;

use collab_support::{with_database, Client, Fixture, EDITOR, OWNER};

/// Đưa thay đổi của hai bên đi hết một vòng. Không dừng sớm khi hai bên tạm bằng nhau:
/// bằng nhau giữa đường vẫn có thể là "chưa ai nhận được gì".
async fn settle(a: &mut Client, b: &mut Client) {
    for _ in 0..8 {
        a.drain(80).await;
        b.drain(80).await;
    }
}

#[tokio::test]
async fn collaboration_realtime_editing__hai_nguoi_go_o_hai_doan_khac_nhau() {
    with_database(|db| async move {
        let fixture = Fixture::new(db).await;
        let mut a = fixture.connect(OWNER).await;
        let mut b = fixture.connect(EDITOR).await;
        let start = a.content();
        assert_eq!(start, "Đoạn một\nĐoạn hai");
        let first_end = start.find('\n').unwrap();

        // Cùng một trạng thái gốc, hai bên gõ vào hai khối khác nhau rồi mới gửi.
        a.insert(first_end, "-chu").await;
        b.insert(start.len(), "-bien").await;
        settle(&mut a, &mut b).await;

        assert_eq!(a.content(), b.content(), "hai máy phải hội tụ");
        for content in [a.content(), b.content()] {
            assert!(content.contains("Đoạn một-chu"), "{content}");
            assert!(content.contains("Đoạn hai-bien"), "{content}");
        }
    })
    .await;
}

#[tokio::test]
async fn collaboration_realtime_editing__hai_nguoi_go_trong_cung_mot_doan() {
    with_database(|db| async move {
        let fixture = Fixture::new(db).await;
        let mut a = fixture.connect(OWNER).await;
        let mut b = fixture.connect(EDITOR).await;
        let start = a.content();
        let same_spot = start.find('\n').unwrap();

        // Hai người chèn vào đúng một vị trí trong cùng một đoạn.
        a.insert(same_spot, " CHU").await;
        b.insert(same_spot, " BIEN").await;
        settle(&mut a, &mut b).await;

        let merged = a.content();
        assert_eq!(merged, b.content(), "mọi máy phải hội tụ về cùng kết quả");
        assert!(merged.contains(" CHU"), "chữ của người thứ nhất: {merged}");
        assert!(merged.contains(" BIEN"), "chữ của người thứ hai: {merged}");
        assert!(
            merged.contains("Đoạn một"),
            "không ai bị xóa trắng: {merged}"
        );
        assert!(merged.contains("Đoạn hai"), "{merged}");
        assert_eq!(
            merged.len(),
            start.len() + " CHU".len() + " BIEN".len(),
            "không mất và không nhân đôi chữ: {merged}"
        );
    })
    .await;
}

#[tokio::test]
async fn collaboration_realtime_editing__mat_mang_roi_noi_lai() {
    with_database(|db| async move {
        let fixture = Fixture::new(db).await;
        let mut a = fixture.connect(OWNER).await;
        let mut b = fixture.connect(EDITOR).await;
        let start = a.content();
        let first_end = start.find('\n').unwrap();

        // Người thứ nhất mất mạng: vẫn gõ, nhưng không gửi được gì lên.
        a.insert_offline(first_end, " roi");
        a.insert_offline(first_end + " roi".len(), " mang");
        // Người thứ hai vẫn nối mạng và vẫn gõ.
        b.insert(start.len(), " online").await;
        b.drain(200).await;

        // Nối lại: máy khách đẩy toàn bộ trạng thái của mình lên như một lần đồng bộ lại.
        a.push_all().await;
        settle(&mut a, &mut b).await;

        let merged = a.content();
        assert_eq!(merged, b.content(), "mọi máy hội tụ về cùng nội dung");
        assert!(merged.contains("Đoạn một roi mang"), "{merged}");
        assert!(merged.contains("Đoạn hai online"), "{merged}");
    })
    .await;
}

#[tokio::test]
async fn collaboration_realtime_editing__nguoi_kia_dang_mo_cung_trang() {
    with_database(|db| async move {
        let fixture = Fixture::new(db).await;
        let mut a = fixture.connect(OWNER).await;
        let mut b = fixture.connect(EDITOR).await;
        let start = a.content();

        a.insert(start.len(), "\nMột câu mới.").await;
        // Không tải lại trang, không hỏi lại máy chủ: thay đổi phải tự tới trong hai giây.
        let arrived = tokio::time::timeout(Duration::from_secs(2), b.wait_for("update"))
            .await
            .expect("thay đổi phải tới trong vòng 2 giây");
        assert_eq!(arrived["author"], 1);
        assert!(b.content().contains("Một câu mới."), "{}", b.content());
    })
    .await;
}

#[tokio::test]
async fn collaboration_realtime_editing__nguoi_khac_di_chuyen_con_tro() {
    with_database(|db| async move {
        let fixture = Fixture::new(db).await;
        let mut a = fixture.connect(OWNER).await;
        let mut b = fixture.connect(EDITOR).await;
        let content = a.content();
        let second_block = content.find('\n').unwrap() + 1;

        // Người thứ hai chuyển con trỏ sang khối thứ hai.
        b.cursor(second_block + 2).await;

        let mut seen = None;
        for _ in 0..12 {
            for message in a.drain(150).await {
                if message["type"] != "presence" {
                    continue;
                }
                let entry = message["users"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|user| user["user_id"] == 2 && user["block"] == 1)
                    .cloned();
                if entry.is_some() {
                    seen = entry;
                }
            }
            if seen.is_some() {
                break;
            }
        }
        let entry = seen.expect("phải thấy con trỏ của người kia đổi chỗ");
        assert_eq!(entry["block"], 1, "con trỏ sang khối thứ hai: {entry}");
        assert!(
            entry["name"].as_str().unwrap().contains("bien"),
            "kèm tên người đó: {entry}"
        );
    })
    .await;
}

#[tokio::test]
async fn collaboration_realtime_editing__nguoi_khac_roi_trang() {
    with_database(|db| async move {
        let fixture = Fixture::new(db).await;
        let mut a = fixture.connect(OWNER).await;
        let b = fixture.connect(EDITOR).await;
        a.drain(200).await;

        b.close().await;

        let mut left = false;
        let mut roster_without_b = false;
        for _ in 0..12 {
            for message in a.drain(150).await {
                if message["type"] == "left" && message["user_id"] == 2 {
                    left = true;
                }
                if message["type"] == "presence" {
                    let gone = !message["users"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|user| user["user_id"] == 2);
                    if gone {
                        roster_without_b = true;
                    }
                }
            }
            if left && roster_without_b {
                break;
            }
        }
        assert!(left, "người còn lại phải được báo là người kia đã rời");
        assert!(
            roster_without_b,
            "con trỏ của người đã rời phải biến khỏi danh sách"
        );
    })
    .await;
}

#[tokio::test]
async fn collaboration_realtime_editing__thu_hoi_quyen_khi_dang_sua() {
    with_database(|db| async move {
        let fixture = Fixture::new(db).await;
        let mut a = fixture.connect(OWNER).await;
        let mut b = fixture.connect(EDITOR).await;
        let start = b.content();

        // Đang sửa bình thường.
        b.insert(start.len(), " truoc").await;
        a.drain(300).await;
        assert!(a.content().contains(" truoc"), "{}", a.content());

        fixture.revoke(2).await;
        // Thay đổi gửi lên sau khi mất quyền.
        b.insert(b.content().len(), " SAU").await;

        let mut reason = None;
        for _ in 0..16 {
            for message in b.drain(150).await {
                if message["type"] == "error" {
                    reason = message["reason"].as_str().map(str::to_string);
                }
            }
            if b.closed {
                break;
            }
        }
        assert!(b.closed, "kết nối phải bị ngắt ngay khi mất quyền");
        let explained = b
            .close_reason
            .clone()
            .or(reason)
            .expect("người đó phải được báo lý do");
        assert_eq!(explained, "permission_revoked");

        a.drain(400).await;
        assert!(
            !a.content().contains(" SAU"),
            "thay đổi gửi sau khi mất quyền phải bị từ chối: {}",
            a.content()
        );
        assert!(
            fixture.try_connect(EDITOR).await.is_err(),
            "nối lại cũng không được"
        );
    })
    .await;
}

#[tokio::test]
async fn collaboration_realtime_editing__thay_doi_cua_nguoi_khac_toi_giua_luc_ghep_chu() {
    with_database(|db| async move {
        let fixture = Fixture::new(db).await;
        let mut a = fixture.connect(OWNER).await;
        let mut b = fixture.connect(EDITOR).await;
        a.drain(150).await;
        b.drain(150).await;
        let before = b.content();

        // Bộ gõ đang ghép chữ.
        b.composing(true).await;
        tokio::time::sleep(Duration::from_millis(200)).await;

        a.insert(a.content().len(), " cua nguoi khac").await;
        let during = b.drain(600).await;
        assert!(
            during.iter().all(|message| message["type"] != "update"),
            "không được vẽ lại vùng đang soạn: {during:?}"
        );
        assert_eq!(b.content(), before, "chữ đang gõ không bị vỡ");

        // Gõ xong chữ thì thay đổi kia mới được áp.
        b.composing(false).await;
        for _ in 0..8 {
            b.drain(150).await;
            if b.content() != before {
                break;
            }
        }
        assert!(
            b.content().contains(" cua nguoi khac"),
            "thay đổi kia phải được áp sau khi gõ xong: {}",
            b.content()
        );
    })
    .await;
}

/// Hai kho nội dung luôn khớp: sửa qua kênh thời gian thực thì trình soạn thảo (đọc
/// `page_blocks`) thấy ngay, kiểu khối giữ nguyên; trình soạn thảo lưu thì người mở qua kênh thời
/// gian thực thấy bản mới.
#[tokio::test]
async fn ket_hop__sua_thoi_gian_thuc_va_trinh_soan_thao_thay_cung_mot_noi_dung() {
    with_database(|db| async move {
        let fixture = Fixture::new(db.clone()).await;
        sqlx::query("UPDATE page_blocks SET block_type = 'heading' WHERE page_id = 1 AND content = 'Đoạn một'")
            .execute(&db)
            .await
            .unwrap();
        let mut writer = fixture.connect(OWNER).await;
        writer.insert(writer.content().len(), " thêm").await;
        writer.drain(400).await;

        let (status, body) = fixture.call("GET", "/api/pages/1/content", OWNER, None).await;
        assert_eq!(status, axum::http::StatusCode::OK, "{body}");
        let blocks: Vec<(String, String)> = body["blocks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|b| (b["type"].as_str().unwrap().to_string(), b["content"].as_str().unwrap().to_string()))
            .collect();
        assert_eq!(
            blocks,
            vec![("heading".to_string(), "Đoạn một".to_string()), ("paragraph".to_string(), "Đoạn hai thêm".to_string())],
            "trình soạn thảo không thấy lần sửa qua kênh thời gian thực"
        );

        drop(writer);
        let id = body["blocks"][1]["id"].as_i64().unwrap();
        let (status, body) = fixture
            .call("PATCH", &format!("/api/pages/1/content/{id}"), OWNER, Some(serde_json::json!({"content": "Đoạn hai sửa trong trình soạn thảo"})))
            .await;
        assert_eq!(status, axum::http::StatusCode::OK, "{body}");
        let reader = fixture.connect(EDITOR).await;
        assert_eq!(reader.content(), "Đoạn một\nĐoạn hai sửa trong trình soạn thảo");
    })
    .await;
}
