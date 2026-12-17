//! T08 — sửa chung thời gian thực: các điều máy khách web (Yjs) dựa vào ở máy chủ.

#![allow(non_snake_case)]

mod collab_support;

use collab_support::{with_database, Fixture, EDITOR, OWNER, VIEWER};

#[tokio::test]
async fn t08__nguoi_chi_xem_khong_gui_duoc_thay_doi() {
    with_database(|db| async move {
        let fixture = Fixture::new(db).await;
        let mut owner = fixture.connect(OWNER).await;
        let mut viewer = fixture.connect(VIEWER).await;
        assert_eq!(viewer.content(), owner.content(), "người xem vẫn thấy nội dung");

        // Người xem vẫn thấy chữ của chủ trang ngay khi chủ gõ.
        let end = owner.content().len();
        owner.insert(end, " chu-go").await;
        viewer.wait_content_has(&[" chu-go"]).await;

        // Nhưng thay đổi người xem gửi lên bị từ chối và kết nối bị ngắt.
        let end = viewer.content().len();
        viewer.insert(end, " XEM-LEN").await;
        while !viewer.closed {
            viewer
                .wait_message("lỗi hoặc đóng kết nối", |m| m["type"] == "error" || m["type"] == "closed")
                .await;
        }
        owner
            .wait_message("báo người xem rời", |m| m["type"] == "left" && m["user_id"] == 3)
            .await;
        assert!(!owner.content().contains("XEM-LEN"), "{}", owner.content());
        let (_, page) = fixture.call("GET", "/api/pages/1/blocks", OWNER, None).await;
        assert!(!page.to_string().contains("XEM-LEN"), "không được vào page_blocks: {page}");
    })
    .await;
}

#[tokio::test]
async fn t08__moi_ket_noi_thay_cung_mot_doi_tai_lieu() {
    with_database(|db| async move {
        let fixture = Fixture::new(db).await;
        let a = fixture.connect(OWNER).await;
        let b = fixture.connect(EDITOR).await;
        let (first, second) = (a.epoch.clone(), b.epoch.clone());
        assert!(!first.is_empty(), "máy chủ phải gửi dấu đời của tài liệu");
        assert_eq!(first, second, "cùng một trang thì cùng một đời");
    })
    .await;
}

#[tokio::test]
async fn t08__vi_tri_con_tro_giua_ky_tu_duoc_lui_ve_dau_ky_tu() {
    with_database(|db| async move {
        let fixture = Fixture::new(db).await;
        let mut a = fixture.connect(OWNER).await;
        let mut b = fixture.connect(EDITOR).await;
        // "Đoạn một": `Đ` chiếm 2 byte, nên byte 1 nằm giữa ký tự.
        a.cursor(1).await;
        let message = b
            .wait_message("con trỏ của chủ trang", |m| {
                m["type"] == "presence"
                    && m["users"]
                        .as_array()
                        .is_some_and(|users| users.iter().any(|u| u["user_id"] == 1 && u["anchor"] == 0))
            })
            .await;
        let entry = message["users"].as_array().unwrap().iter().find(|u| u["user_id"] == 1).unwrap().clone();
        assert_eq!(entry["anchor"], 0);
        assert_eq!(entry["head"], 0);
    })
    .await;
}
