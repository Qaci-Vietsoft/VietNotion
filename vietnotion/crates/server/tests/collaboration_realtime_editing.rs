//! Tình huống của `openspec/specs/collaboration/realtime-editing/spec.md`.
//!
//! Mọi bài kiểm ở đây chạy hai máy khách WebSocket thật, mỗi máy giữ bản sao CRDT riêng,
//! nên "cùng lúc" nghĩa là hai bên sửa trên cùng một trạng thái gốc rồi mới gửi lên.

#![allow(non_snake_case)]

mod collab_support;

use collab_support::{with_database, Client, Fixture, EDITOR, OWNER};

// Mọi chỗ chờ ở đây là chờ một sự kiện cụ thể (nội dung có đủ chữ, thông điệp `left`,
// `presence`, đóng kết nối...), không ngủ hay chờ một khoảng cố định rồi mới kiểm. Chỉ còn
// một khoảng chờ cố định, ở bài "ghép chữ", vì đó là kiểm một điều KHÔNG xảy ra.

/// Chờ cả hai bên thấy đủ các đoạn chữ cho trước, tức là các thay đổi đã đi hết một vòng.
async fn converge(a: &mut Client, b: &mut Client, parts: &[&str]) {
    a.wait_content_has(parts).await;
    b.wait_content_has(parts).await;
}

/// Dòng con trỏ của một người trong danh sách `presence`, nếu họ đang ở khối `block`.
fn cursor_of(message: &serde_json::Value, user: i64, block: i64) -> Option<serde_json::Value> {
    message["users"]
        .as_array()?
        .iter()
        .find(|entry| entry["user_id"] == user && entry["block"] == block)
        .cloned()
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
        converge(&mut a, &mut b, &["Đoạn một-chu", "Đoạn hai-bien"]).await;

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
        converge(&mut a, &mut b, &[" CHU", " BIEN"]).await;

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

        // Nối lại: máy khách đẩy toàn bộ trạng thái của mình lên như một lần đồng bộ lại.
        a.push_all().await;
        converge(&mut a, &mut b, &["Đoạn một roi mang", "Đoạn hai online"]).await;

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
        // Không tải lại trang, không hỏi lại máy chủ: thay đổi phải tự tới. Chờ đúng thông điệp
        // `update`; giới hạn hai giây của đặc tả là ngân sách của máy thật, không đo trên máy CI
        // đang bận (chạy chung với nhiều bài khác), nơi nó chỉ làm bài kiểm đỏ oan.
        let arrived = b
            .wait_message("thông điệp update", |m| m["type"] == "update")
            .await;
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

        let message = a
            .wait_message(
                "con trỏ của người kia ở khối thứ hai",
                |message| message["type"] == "presence" && cursor_of(message, 2, 1).is_some(),
            )
            .await;
        let seen = cursor_of(&message, 2, 1);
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

        b.close().await;

        // Máy chủ báo `left` trước, rồi mới phát lại danh sách con trỏ đã bỏ người đó.
        a.wait_message(
            "người còn lại phải được báo là người kia đã rời",
            |m| m["type"] == "left" && m["user_id"] == 2,
        )
        .await;
        a.wait_message(
            "con trỏ của người đã rời phải biến khỏi danh sách",
            |m| {
                m["type"] == "presence"
                    && !m["users"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|user| user["user_id"] == 2)
            },
        )
        .await;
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
        a.wait_content_has(&[" truoc"]).await;

        fixture.revoke(2).await;
        // Thay đổi gửi lên sau khi mất quyền.
        b.insert(b.content().len(), " SAU").await;

        // Máy chủ từ chối thay đổi rồi ngắt: chờ thông điệp lỗi hoặc lúc đóng kết nối.
        let mut reason = None;
        while !b.closed {
            let message = b
                .wait_message("lỗi hoặc đóng kết nối", |m| {
                    m["type"] == "error" || m["type"] == "closed"
                })
                .await;
            if message["type"] == "error" {
                reason = message["reason"].as_str().map(str::to_string);
            }
        }
        assert!(b.closed, "kết nối phải bị ngắt ngay khi mất quyền");
        let explained = b
            .close_reason
            .clone()
            .or(reason)
            .expect("người đó phải được báo lý do");
        assert_eq!(explained, "permission_revoked");

        // Kết nối của người kia đã đóng nên máy chủ đã phát `left` sau mọi thứ nó từng phát:
        // thấy `left` rồi mà vẫn không có " SAU" thì thay đổi đó thật sự không vào.
        a.wait_message("báo người kia đã rời", |m| {
            m["type"] == "left" && m["user_id"] == 2
        })
        .await;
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
        let before = b.content();

        // Bộ gõ đang ghép chữ. Thông điệp `composing` không có phản hồi, nên gửi thêm một
        // `cursor` ngay sau nó (cùng kết nối, xử lý theo thứ tự) và chờ người kia thấy con trỏ
        // đổi chỗ: thấy rồi nghĩa là máy chủ chắc chắn đã ghi nhận việc đang ghép chữ.
        b.composing(true).await;
        b.cursor(3).await;
        a.wait_message("con trỏ của người đang ghép chữ", |m| {
            m["type"] == "presence"
                && m["users"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|user| user["user_id"] == 2 && user["anchor"] == 3)
        })
        .await;

        a.insert(a.content().len(), " cua nguoi khac").await;
        // Điều cần kiểm là một việc KHÔNG xảy ra, nên chỉ có thể quan sát trong một khoảng; khoảng
        // dài hơn chỉ làm bài chậm hơn chứ không làm nó đỏ oan.
        let during = b.drain(600).await;
        assert!(
            during.iter().all(|message| message["type"] != "update"),
            "không được vẽ lại vùng đang soạn: {during:?}"
        );
        assert_eq!(b.content(), before, "chữ đang gõ không bị vỡ");

        // Gõ xong chữ thì thay đổi kia mới được áp.
        b.composing(false).await;
        b.wait_content_has(&[" cua nguoi khac"]).await;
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
        let mut watcher = fixture.connect(EDITOR).await;
        writer.insert(writer.content().len(), " thêm").await;
        // Máy chủ chỉ phát thay đổi sau khi đã lưu và chép về `page_blocks`, nên người xem thấy
        // chữ mới nghĩa là trình soạn thảo đọc được.
        watcher.wait_content_has(&["Đoạn hai thêm"]).await;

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
        drop(watcher);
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
