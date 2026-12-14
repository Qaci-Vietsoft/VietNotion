//! Tình huống của `openspec/specs/collaboration/comments-mentions/spec.md`.

#![allow(non_snake_case)]

mod collab_support;

use axum::http::StatusCode;
use collab_support::{with_database, Client, Fixture, EDITOR, OUTSIDER, OWNER, STRANGER, VIEWER};
use serde_json::{json, Value};
use vietnotion_server::collab::{deliver_pending, Delivery};

const COMMENTS: &str = "/api/pages/1/collab/comments";

/// Nhận xét neo vào khối thứ `block`.
async fn comment_on_block(fixture: &Fixture, user: usize, block: usize, text: &str) -> i64 {
    let (status, body) = fixture
        .call(
            "POST",
            COMMENTS,
            user,
            Some(json!({"content": text, "block": block})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body["id"].as_i64().unwrap()
}

async fn comments_of(fixture: &Fixture, user: usize, include_resolved: bool) -> Vec<Value> {
    let uri = format!("{COMMENTS}?include_resolved={include_resolved}");
    fixture.get(&uri, user).await["comments"]
        .as_array()
        .cloned()
        .unwrap()
}

/// Chờ máy chủ gộp xong thay đổi vừa gửi qua kênh thời gian thực.
async fn flush(client: &mut Client) {
    client.drain(400).await;
}

#[tokio::test]
async fn collaboration_comments_mentions__chen_chu_phia_tren_doan_duoc_nhan_xet() {
    with_database(|db| async move {
        let fixture = Fixture::new(db).await;
        let id = comment_on_block(&fixture, EDITOR, 1, "Đoạn này cần sửa").await;
        let before = &comments_of(&fixture, EDITOR, false).await[0];
        assert_eq!(before["anchor"]["block"], 1);
        assert_eq!(before["anchor"]["text"], "Đoạn hai");

        // Chèn hai đoạn văn mới phía trên đoạn đang có nhận xét.
        let mut writer = fixture.connect(OWNER).await;
        writer.insert(0, "Mới một\nMới hai\n").await;
        flush(&mut writer).await;

        let after = comments_of(&fixture, EDITOR, false).await;
        assert_eq!(after.len(), 1);
        assert_eq!(after[0]["id"].as_i64(), Some(id));
        assert_eq!(
            after[0]["anchor"]["block"], 3,
            "nhận xét phải trôi theo đoạn cũ, không ở lại số thứ tự cũ: {}",
            after[0]
        );
        assert_eq!(
            after[0]["anchor"]["text"], "Đoạn hai",
            "vẫn neo đúng đoạn cũ: {}",
            after[0]
        );
        assert_eq!(after[0]["anchor_lost"], false);
    })
    .await;
}

#[tokio::test]
async fn collaboration_comments_mentions__doan_duoc_nhan_xet_bi_xoa() {
    with_database(|db| async move {
        let fixture = Fixture::new(db).await;
        comment_on_block(&fixture, EDITOR, 1, "Nhận xét về đoạn hai").await;

        // Xóa hẳn đoạn được neo nhận xét (kèm dấu ngắt dòng phía trước nó).
        let mut writer = fixture.connect(OWNER).await;
        let content = writer.content();
        let cut = content.find('\n').unwrap();
        writer.remove(cut, content.len() - cut).await;
        flush(&mut writer).await;
        assert_eq!(writer.content(), "Đoạn một");

        let comments = comments_of(&fixture, EDITOR, false).await;
        assert_eq!(comments.len(), 1, "nhận xét vẫn đọc được");
        assert_eq!(comments[0]["anchor_lost"], true, "{}", comments[0]);
        assert!(comments[0]["anchor"].is_null(), "{}", comments[0]);
        assert_eq!(comments[0]["content"], "Nhận xét về đoạn hai");
        // Không gắn nhầm sang đoạn còn lại.
        assert_eq!(comments[0]["anchor_text"], "Đoạn hai");
    })
    .await;
}

#[tokio::test]
async fn collaboration_comments_mentions__danh_dau_da_giai_quyet() {
    with_database(|db| async move {
        let fixture = Fixture::new(db).await;
        let id = comment_on_block(&fixture, EDITOR, 0, "Xem lại câu này").await;

        let (status, body) = fixture
            .call(
                "POST",
                &format!("{COMMENTS}/{id}/resolution"),
                EDITOR,
                Some(json!({"resolved": true})),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{body}");

        assert!(
            comments_of(&fixture, EDITOR, false).await.is_empty(),
            "ẩn khỏi danh sách đang mở"
        );
        let archived = comments_of(&fixture, EDITOR, true).await;
        assert_eq!(archived.len(), 1, "vẫn xem lại được");
        assert_eq!(archived[0]["resolved"], true);
        assert_eq!(
            archived[0]["content"], "Xem lại câu này",
            "nội dung nhận xét không bị xóa"
        );

        // Mở lại được.
        let (status, _) = fixture
            .call(
                "POST",
                &format!("{COMMENTS}/{id}/resolution"),
                EDITOR,
                Some(json!({"resolved": false})),
            )
            .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(comments_of(&fixture, EDITOR, false).await.len(), 1);
    })
    .await;
}

#[tokio::test]
async fn collaboration_comments_mentions__go_ten_nguoi_khong_co_quyen() {
    with_database(|db| async move {
        let fixture = Fixture::new(db).await;
        async fn suggest(fixture: &Fixture, q: &str) -> Value {
            let uri = format!("/api/pages/1/collab/mention-candidates?q={q}");
            fixture.get(&uri, EDITOR).await["candidates"].clone()
        }

        let all = suggest(&fixture, "").await;
        let ids: Vec<i64> = all
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["id"].as_i64().unwrap())
            .collect();
        // Người gợi ý (số 2) không tự gợi ý chính mình.
        assert_eq!(ids, vec![1, 3], "chỉ người có quyền xem trang: {all}");

        // So khớp theo tên hiển thị: tiền tố "dev:" không tính, gõ có dấu hay hoa vẫn ra.
        let names = |value: Value| -> Vec<i64> {
            value
                .as_array()
                .unwrap()
                .iter()
                .map(|e| e["id"].as_i64().unwrap())
                .collect()
        };
        assert_eq!(names(suggest(&fixture, "dev").await), Vec::<i64>::new());
        assert_eq!(
            names(suggest(&fixture, "Ch%C3%BA").await),
            vec![1],
            "\"Chú\" khớp \"chu\""
        );

        // Người số 5 là thành viên không gian nhưng không có quyền trên trang này.
        let stranger = suggest(&fixture, "la").await;
        assert_eq!(
            stranger.as_array().map(Vec::len),
            Some(0),
            "người không có quyền xem không được gợi ý: {stranger}"
        );
        // Người số 4 ở ngoài không gian.
        let outsider = suggest(&fixture, "ngoai").await;
        assert_eq!(outsider.as_array().map(Vec::len), Some(0), "{outsider}");
    })
    .await;
}

#[tokio::test]
async fn collaboration_comments_mentions__nhac_ten_gui_thang_qua_api() {
    with_database(|db| async move {
        let fixture = Fixture::new(db).await;
        for outsider in [STRANGER as i64, OUTSIDER as i64] {
            let (status, body) = fixture
                .call(
                    "POST",
                    COMMENTS,
                    EDITOR,
                    Some(json!({"content": "Nhờ xem", "block": 0, "mentions": [outsider]})),
                )
                .await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "nhắc tên người {outsider} phải bị từ chối: {body}"
            );
        }
        assert!(
            comments_of(&fixture, EDITOR, true).await.is_empty(),
            "yêu cầu bị từ chối thì không được tạo nhận xét nào"
        );
    })
    .await;
}

#[tokio::test]
async fn collaboration_comments_mentions__nguoi_duoc_nhac_mo_thong_bao() {
    with_database(|db| async move {
        let fixture = Fixture::new(db).await;
        let (status, body) = fixture
            .call(
                "POST",
                COMMENTS,
                OWNER,
                Some(json!({"content": "Nhờ @xem đọc", "block": 1, "mentions": [VIEWER]})),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let comment = body["id"].as_i64().unwrap();

        assert_eq!(
            deliver_pending(&fixture.db).await.unwrap(),
            Delivery {
                sent: 1,
                skipped: 0
            }
        );

        let inbox = fixture.get("/api/notifications", VIEWER).await;
        assert_eq!(inbox["count"], 1, "{inbox}");
        let notification = inbox["notifications"][0]["id"].as_i64().unwrap();

        let opened = fixture
            .get(&format!("/api/notifications/{notification}"), VIEWER)
            .await;
        assert_eq!(opened["page_id"], 1, "mở đúng trang: {opened}");
        assert_eq!(
            opened["comment_id"].as_i64(),
            Some(comment),
            "đúng nhận xét: {opened}"
        );
        assert_eq!(
            opened["scroll_to_comment"], true,
            "cuộn tới nhận xét: {opened}"
        );
        assert_eq!(opened["link"], format!("/pages/1#comment-{comment}"));
    })
    .await;
}

#[tokio::test]
async fn collaboration_comments_mentions__mat_quyen_truoc_khi_thong_bao_duoc_gui() {
    with_database(|db| async move {
        let fixture = Fixture::new(db).await;
        let (status, body) = fixture
            .call(
                "POST",
                COMMENTS,
                OWNER,
                Some(json!({"content": "Nhờ @xem đọc", "block": 1, "mentions": [VIEWER]})),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{body}");

        // Mất quyền xem sau khi nhận xét đã được tạo, trước khi tiến trình gửi chạy.
        fixture.revoke(VIEWER as i64).await;

        assert_eq!(
            deliver_pending(&fixture.db).await.unwrap(),
            Delivery {
                sent: 0,
                skipped: 1
            },
            "quyền phải được kiểm lại đúng lúc gửi"
        );
        let delivered: i64 = sqlx::query_scalar("SELECT count(*) FROM notifications")
            .fetch_one(&fixture.db)
            .await
            .unwrap();
        assert_eq!(delivered, 0, "thông báo không được gửi");
    })
    .await;
}

#[tokio::test]
async fn collaboration_comments_mentions__tien_trinh_gui_chay_lai() {
    with_database(|db| async move {
        let fixture = Fixture::new(db).await;
        let (status, body) = fixture
            .call(
                "POST",
                COMMENTS,
                OWNER,
                Some(json!({"content": "Nhờ @xem đọc", "block": 1, "mentions": [VIEWER]})),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{body}");

        assert_eq!(deliver_pending(&fixture.db).await.unwrap().sent, 1);
        // Vòng kế tiếp không còn việc nào: hộp thư đi đã đánh dấu đã gửi.
        assert_eq!(
            deliver_pending(&fixture.db).await.unwrap(),
            Delivery::default()
        );

        // Tiến trình chết sau khi gửi nhưng trước khi kịp đánh dấu: việc quay lại 'pending'.
        sqlx::query("UPDATE notification_outbox SET state = 'pending', processed_at = NULL")
            .execute(&fixture.db)
            .await
            .unwrap();
        let replay = deliver_pending(&fixture.db).await.unwrap();
        assert_eq!(
            replay.sent, 0,
            "xử lý lại một sự kiện đã gửi không tạo thông báo mới"
        );

        let inbox = fixture.get("/api/notifications", VIEWER).await;
        assert_eq!(
            inbox["count"], 1,
            "không nhận thêm thông báo thứ hai: {inbox}"
        );
    })
    .await;
}
