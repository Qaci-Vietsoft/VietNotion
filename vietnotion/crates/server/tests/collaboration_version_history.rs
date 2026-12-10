//! Tình huống của `openspec/specs/collaboration/version-history/spec.md`.

#![allow(non_snake_case)]

mod collab_support;

use axum::http::StatusCode;
use collab_support::{with_database, Fixture, EDITOR, OWNER, VIEWER};
use serde_json::Value;
use sqlx::PgPool;
use vietnotion_server::collab::versions::{close_idle_sessions, record_edit, IDLE_SECS};

const PAGE: i64 = 1;

fn blocks(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| item.to_string()).collect()
}

/// Một lần gõ của `user`, lệch `offset` giây so với hiện tại.
async fn edit_at(db: &PgPool, user: usize, offset: i64, content: &[&str]) -> i64 {
    record_edit(db, PAGE, user as i64, &blocks(content), offset, IDLE_SECS)
        .await
        .unwrap()
}

async fn versions_of(fixture: &Fixture, user: usize) -> Vec<Value> {
    fixture.get("/api/pages/1/collab/versions", user).await["versions"]
        .as_array()
        .cloned()
        .unwrap()
}

async fn changes_between(fixture: &Fixture, from: i64, to: i64) -> Vec<Value> {
    let uri = format!("/api/pages/1/collab/versions/diff?from={from}&to={to}");
    fixture.get(&uri, OWNER).await["changes"]
        .as_array()
        .cloned()
        .unwrap()
}

fn kinds(changes: &[Value]) -> Vec<&str> {
    let mut found: Vec<&str> = changes
        .iter()
        .map(|change| change["kind"].as_str().unwrap())
        .collect();
    found.sort_unstable();
    found
}

#[tokio::test]
async fn collaboration_version_history__mot_nguoi_sua_lien_tuc() {
    with_database(|db| async move {
        let fixture = Fixture::new(db).await;
        // Gõ liên tục trong mười phút: một lần mỗi phút, không lần nào nghỉ quá lâu.
        for minute in 0..=10 {
            edit_at(
                &fixture.db,
                OWNER,
                minute * 60,
                &["Đoạn một", &format!("Đoạn hai, lần {minute}")],
            )
            .await;
        }

        let versions = versions_of(&fixture, OWNER).await;
        assert_eq!(
            versions.len(),
            1,
            "một phiên bản cho cả đợt, không phải một cho mỗi lần gõ: {versions:?}"
        );
        assert_eq!(versions[0]["blocks"][1], "Đoạn hai, lần 10");

        // Nghỉ: đợt được chốt, vẫn đúng một phiên bản.
        assert_eq!(
            close_idle_sessions(&fixture.db, PAGE, 11 * 60 + IDLE_SECS + 1, IDLE_SECS)
                .await
                .unwrap(),
            1
        );
        assert_eq!(versions_of(&fixture, OWNER).await.len(), 1);
    })
    .await;
}

#[tokio::test]
async fn collaboration_version_history__nhieu_nguoi_cung_sua_trong_mot_dot() {
    with_database(|db| async move {
        let fixture = Fixture::new(db).await;
        // Thật sự cùng lúc: hai lần ghi chạy song song, cùng thấy "chưa có đợt nào mở".
        let mine = blocks(&["Chủ viết"]);
        let theirs = blocks(&["Chủ viết", "Biên tập thêm"]);
        let (first, second) = tokio::join!(
            record_edit(
                &fixture.db,
                PAGE,
                OWNER as i64,
                &mine,
                0,
                IDLE_SECS
            ),
            record_edit(
                &fixture.db,
                PAGE,
                EDITOR as i64,
                &theirs,
                0,
                IDLE_SECS
            ),
        );
        assert_eq!(
            first.unwrap(),
            second.unwrap(),
            "hai người sửa cùng lúc phải rơi vào cùng một đợt, không ai bị bác"
        );

        let versions = versions_of(&fixture, OWNER).await;
        assert_eq!(versions.len(), 1, "cùng một đợt: {versions:?}");
        assert_eq!(
            versions[0]["authors"],
            serde_json::json!([1, 2]),
            "phiên bản ghi tên cả hai người: {}",
            versions[0]
        );
    })
    .await;
}

#[tokio::test]
async fn collaboration_version_history__so_hai_phien_ban() {
    with_database(|db| async move {
        let fixture = Fixture::new(db).await;
        // Phiên bản "hôm qua".
        let yesterday = edit_at(&fixture.db, OWNER, -86_400, &["A", "B", "C"]).await;
        close_idle_sessions(&fixture.db, PAGE, 0, IDLE_SECS).await.unwrap();
        // Phiên bản hiện tại: đổi chỗ A/B, sửa C, thêm E.
        let current = edit_at(&fixture.db, OWNER, 0, &["B", "A", "C sửa", "E"]).await;
        assert_ne!(yesterday, current);

        let forward = changes_between(&fixture, yesterday, current).await;
        assert_eq!(
            kinds(&forward),
            vec!["added", "modified", "moved", "moved"],
            "{forward:?}"
        );
        assert!(forward.iter().any(|change| change["kind"] == "added"
            && change["content"] == "E"));
        assert!(forward.iter().any(|change| change["kind"] == "modified"
            && change["before"] == "C"
            && change["after"] == "C sửa"));

        // So theo chiều ngược lại cho ra khối bị xóa.
        let backward = changes_between(&fixture, current, yesterday).await;
        assert_eq!(
            kinds(&backward),
            vec!["modified", "moved", "moved", "removed"],
            "{backward:?}"
        );
        assert!(backward.iter().any(|change| change["kind"] == "removed"
            && change["content"] == "E"));
    })
    .await;
}

#[tokio::test]
async fn collaboration_version_history__chi_chuyen_cho_khoi() {
    with_database(|db| async move {
        let fixture = Fixture::new(db).await;
        let before = edit_at(&fixture.db, OWNER, -86_400, &["một", "hai", "ba"]).await;
        close_idle_sessions(&fixture.db, PAGE, 0, IDLE_SECS).await.unwrap();
        // Chỉ đổi chỗ hai khối đầu, nội dung không đổi.
        let after = edit_at(&fixture.db, OWNER, 0, &["hai", "một", "ba"]).await;

        let changes = changes_between(&fixture, before, after).await;
        assert_eq!(kinds(&changes), vec!["moved", "moved"], "{changes:?}");
        let moved: Vec<(&str, i64, i64)> = changes
            .iter()
            .map(|change| {
                (
                    change["content"].as_str().unwrap(),
                    change["from"].as_i64().unwrap(),
                    change["to"].as_i64().unwrap(),
                )
            })
            .collect();
        assert!(moved.contains(&("hai", 1, 0)), "{moved:?}");
        assert!(moved.contains(&("một", 0, 1)), "{moved:?}");
    })
    .await;
}

#[tokio::test]
async fn collaboration_version_history__khoi_phuc_roi_doi_y() {
    with_database(|db| async move {
        let fixture = Fixture::new(db).await;
        let mut writer = fixture.connect(OWNER).await;

        // Đợt thứ nhất.
        writer.insert(writer.content().len(), " cũ").await;
        writer.drain(400).await;
        close_idle_sessions(&fixture.db, PAGE, IDLE_SECS + 1, IDLE_SECS)
            .await
            .unwrap();
        // Đợt thứ hai: nội dung ngay trước khi khôi phục.
        writer.insert(writer.content().len(), " mới").await;
        writer.drain(400).await;

        let history = versions_of(&fixture, OWNER).await;
        assert_eq!(history.len(), 2, "{history:?}");
        let old = history[0]["id"].as_i64().unwrap();
        let before_restore = history[1]["id"].as_i64().unwrap();
        assert_eq!(history[0]["blocks"][1], "Đoạn hai cũ");
        assert_eq!(history[1]["blocks"][1], "Đoạn hai cũ mới");

        // Khôi phục về bản cũ.
        let (status, restored) = fixture
            .call(
                "POST",
                &format!("/api/pages/1/collab/versions/{old}/restore"),
                OWNER,
                None,
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{restored}");
        assert_eq!(restored["restored_from"].as_i64(), Some(old));
        assert_eq!(restored["blocks"][1], "Đoạn hai cũ");

        // Đổi ý: bản trước khi khôi phục vẫn còn trong lịch sử và khôi phục lại được.
        let after_restore = versions_of(&fixture, OWNER).await;
        assert!(
            after_restore.len() > history.len(),
            "khôi phục tạo phiên bản mới: {after_restore:?}"
        );
        let kept = after_restore
            .iter()
            .find(|version| version["id"].as_i64() == Some(before_restore))
            .expect("phiên bản trước khi khôi phục vẫn còn");
        assert_eq!(kept["blocks"][1], "Đoạn hai cũ mới");

        let (status, again) = fixture
            .call(
                "POST",
                &format!("/api/pages/1/collab/versions/{before_restore}/restore"),
                OWNER,
                None,
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{again}");
        assert_eq!(again["blocks"][1], "Đoạn hai cũ mới");

        // Trang thật sự quay lại nội dung trước khi khôi phục.
        let reader = fixture.connect(VIEWER).await;
        assert_eq!(reader.content(), "Đoạn một\nĐoạn hai cũ mới");

        // Không phiên bản nào bị xóa.
        let final_history = versions_of(&fixture, OWNER).await;
        for id in [old, before_restore] {
            assert!(
                final_history
                    .iter()
                    .any(|version| version["id"].as_i64() == Some(id)),
                "phiên bản {id} phải còn: {final_history:?}"
            );
        }
    })
    .await;
}

#[tokio::test]
async fn collaboration_version_history__nguoi_chi_co_quyen_xem() {
    with_database(|db| async move {
        let fixture = Fixture::new(db).await;
        let version = edit_at(&fixture.db, OWNER, 0, &["Đoạn một", "Đoạn hai"]).await;

        // Người chỉ có quyền xem đọc được lịch sử nhưng không khôi phục được.
        assert_eq!(versions_of(&fixture, VIEWER).await.len(), 1);
        let (status, body) = fixture
            .call(
                "POST",
                &format!("/api/pages/1/collab/versions/{version}/restore"),
                VIEWER,
                None,
            )
            .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{body}");

        assert_eq!(
            versions_of(&fixture, OWNER).await.len(),
            1,
            "không có phiên bản nào được tạo"
        );
        let reader = fixture.connect(VIEWER).await;
        assert_eq!(
            reader.content(),
            "Đoạn một\nĐoạn hai",
            "nội dung trang không đổi"
        );
    })
    .await;
}
