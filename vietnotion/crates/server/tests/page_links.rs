#![allow(non_snake_case)] // Tên bài kiểm trùng khóa tình huống trong đặc tả.

mod support;

use axum::http::StatusCode;
use serde_json::{json, Value};
use support::pages::Fixture;

/// Chủ trang (id 1) và một người chỉ xem (id 2) trong cùng không gian.
async fn setup(db: sqlx::PgPool) -> (Fixture, String, String, i64) {
    let f = Fixture::new(db).await;
    let owner = f.login("chủ").await;
    let reader = f.login("người đọc").await;
    let workspace = f.workspace("Nhóm", &[1, 2]).await;
    let root = f.root_page(workspace, "Trang gốc", 1).await;
    f.grant(root, 2, "viewer").await;
    (f, owner, reader, root)
}

async fn link(f: &Fixture, source: i64, target: i64, token: &str) {
    f.ok(
        "POST",
        &format!("/api/pages/{source}/links"),
        token,
        json!({"target": target}),
    )
    .await;
}

async fn outgoing(f: &Fixture, page: i64, token: &str) -> Vec<Value> {
    let (status, body) = f.get(&format!("/api/pages/{page}/links"), token).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body["links"].as_array().unwrap().clone()
}

async fn backlinks(f: &Fixture, page: i64, token: &str) -> Vec<Value> {
    let (status, body) = f.get(&format!("/api/pages/{page}/backlinks"), token).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body.as_array().unwrap().clone()
}

#[tokio::test]
async fn pages_page_links__doi_ten_trang_dich() {
    support::with_database(|db| async move {
        let (f, owner, _, root) = setup(db).await;
        let source = f.child(root, &owner, "Trang nguồn").await;
        let target = f.child(root, &owner, "Tên cũ").await;
        link(&f, source, target, &owner).await;

        sqlx::query("UPDATE pages SET title = 'Tên mới hoàn toàn' WHERE id = $1")
            .bind(target)
            .execute(&f.db)
            .await
            .unwrap();

        let links = outgoing(&f, source, &owner).await;
        assert_eq!(links.len(), 1);
        assert_eq!(links[0]["target_id"], target, "liên kết lưu theo định danh");
        assert_eq!(links[0]["title"], "Tên mới hoàn toàn");
        assert_eq!(links[0]["openable"], true, "vẫn mở đúng trang");
    })
    .await;
}

#[tokio::test]
async fn pages_page_links__trang_dich_vao_thung_rac() {
    support::with_database(|db| async move {
        let (f, owner, _, root) = setup(db).await;
        let source = f.child(root, &owner, "Trang nguồn").await;
        let target = f.child(root, &owner, "Trang đích").await;
        link(&f, source, target, &owner).await;

        f.ok(
            "DELETE",
            &format!("/api/pages/{target}/trash"),
            &owner,
            json!({}),
        )
        .await;
        let links = outgoing(&f, source, &owner).await;
        assert_eq!(links[0]["deleted"], true, "hiện rõ là trang đã xóa");
        assert_eq!(links[0]["openable"], false);
        let (status, _) = f.get(&format!("/api/pages/{target}/content"), &owner).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "không mở được");

        f.ok(
            "POST",
            &format!("/api/pages/{target}/restore"),
            &owner,
            json!({}),
        )
        .await;
        let links = outgoing(&f, source, &owner).await;
        assert_eq!(links[0]["deleted"], false);
        assert_eq!(links[0]["openable"], true, "mở được sau khi khôi phục");
    })
    .await;
}

#[tokio::test]
async fn pages_page_links__lien_ket_nguoc_tu_trang_bi_gioi_han() {
    support::with_database(|db| async move {
        let (f, owner, reader, root) = setup(db).await;
        let a = f.child(root, &owner, "Trang A bí mật").await;
        let b = f.child(root, &owner, "Trang B").await;
        link(&f, a, b, &owner).await;
        f.restrict(a, 1).await;

        let seen = backlinks(&f, b, &reader).await;
        assert!(
            seen.is_empty(),
            "không thấy trang A, kể cả tiêu đề: {seen:?}"
        );
        assert!(
            !format!("{seen:?}").contains("bí mật"),
            "tiêu đề cũng không được lộ"
        );
        // Chủ trang vẫn thấy.
        assert_eq!(backlinks(&f, b, &owner).await.len(), 1);
    })
    .await;
}

#[tokio::test]
async fn pages_page_links__mat_quyen_sau_khi_da_mo_trang() {
    support::with_database(|db| async move {
        let (f, owner, reader, root) = setup(db).await;
        let a = f.child(root, &owner, "Trang A").await;
        let b = f.child(root, &owner, "Trang B").await;
        link(&f, a, b, &owner).await;

        let before = backlinks(&f, b, &reader).await;
        assert_eq!(before.len(), 1, "ban đầu thấy liên kết ngược từ A");

        f.restrict(a, 1).await; // quyền xem trang A bị thu hồi

        assert!(
            backlinks(&f, b, &reader).await.is_empty(),
            "lần đọc tiếp theo không còn trang A"
        );
    })
    .await;
}

#[tokio::test]
async fn pages_page_links__sao_chep_cay_co_lien_ket_noi_bo() {
    support::with_database(|db| async move {
        let (f, owner, _, root) = setup(db).await;
        let a = f.child(root, &owner, "A").await;
        let b = f.child(a, &owner, "B").await;
        link(&f, a, b, &owner).await;

        let copied = f
            .ok("POST", &format!("/api/pages/{a}/copy"), &owner, json!({}))
            .await;
        let copy_root = copied["page"].as_i64().unwrap();
        assert_ne!(copy_root, a);
        let copy_child = f
            .tree(copy_root, &owner)
            .await
            .into_iter()
            .find(|page| page.0 != copy_root)
            .unwrap()
            .0;

        let from_copy = outgoing(&f, copy_root, &owner).await;
        assert_eq!(from_copy.len(), 1);
        assert_eq!(
            from_copy[0]["target_id"], copy_child,
            "bản sao của A trỏ tới bản sao của B"
        );
        let from_original = outgoing(&f, a, &owner).await;
        assert_eq!(from_original[0]["target_id"], b, "A gốc vẫn trỏ tới B gốc");
    })
    .await;
}

#[tokio::test]
async fn pages_page_links__lien_ket_ra_ngoai_cay_duoc_sao_chep() {
    support::with_database(|db| async move {
        let (f, owner, _, root) = setup(db).await;
        let a = f.child(root, &owner, "A").await;
        let outside = f.child(root, &owner, "C ngoài cây").await;
        link(&f, a, outside, &owner).await;

        let copied = f
            .ok("POST", &format!("/api/pages/{a}/copy"), &owner, json!({}))
            .await;
        let copy_root = copied["page"].as_i64().unwrap();
        let from_copy = outgoing(&f, copy_root, &owner).await;
        assert_eq!(from_copy.len(), 1);
        assert_eq!(
            from_copy[0]["target_id"], outside,
            "bản sao của A vẫn trỏ tới chính trang C"
        );
    })
    .await;
}
