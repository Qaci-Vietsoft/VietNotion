//! Xuất toàn bộ không gian (NOT-14.1, WBS X-1): tệp nén Markdown theo cây trang, kèm tệp đính
//! kèm, **chỉ phần người xuất được xem** — trang ngoài quyền không có, kể cả tên.

mod support;

use std::io::{Cursor, Read};
use std::sync::Arc;

use axum::{
    body::Body,
    http::{Request, StatusCode},
    Router,
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;
use vietnotion_server::{app, auth::DevAuthProvider, AppState};

struct Fixture {
    router: Router,
    owner: String,
    reader: String,
    outsider: String,
}

async fn login(router: &Router, subject: &str) -> String {
    let request = Request::builder()
        .method("POST")
        .uri("/api/auth/login")
        .header("content-type", "application/json")
        .body(Body::from(json!({"subject": subject}).to_string()))
        .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice::<Value>(&bytes).unwrap()["token"]
        .as_str()
        .unwrap()
        .to_string()
}

impl Fixture {
    async fn open(db: PgPool) -> Self {
        let state = AppState::new(Some(db.clone())).with_auth_provider(Arc::new(
            DevAuthProvider::from_config(db.clone(), true).unwrap(),
        ));
        let router = app(state);
        let owner = login(&router, "chủ").await;
        let reader = login(&router, "người đọc").await;
        let outsider = login(&router, "khách").await;
        sqlx::raw_sql(
            "INSERT INTO workspaces(name) VALUES ('Nhóm sản phẩm');
             INSERT INTO workspace_members VALUES (1,1,'admin'),(1,2,'member');
             INSERT INTO pages(workspace_id,parent_id,title,inherit_permissions,created_by) VALUES
                 (1,NULL,'Sổ tay',true,1),
                 (1,1,'Trang con',true,1),
                 (1,1,'Lương thưởng mật',false,1),
                 (1,2,'Trang cháu',true,1),
                 (1,3,'Phụ lục được chia sẻ',true,1),
                 (1,1,'Đã xoá',true,1);
             UPDATE pages SET deleted_at = now(), trash_root_id = 6 WHERE id = 6;
             INSERT INTO page_permissions VALUES (1,2,'viewer'),(5,2,'viewer');
             INSERT INTO page_blocks(page_id,content,position) VALUES
                 (1,'Đoạn thứ hai',2),
                 (1,'Xem [Trang cháu](/pages/4) và [mật](/pages/3).',3),
                 (1,'Đoạn chèn lên đầu',1),
                 (3,'Bảng lương chi tiết',1),
                 (4,'Nội dung trang cháu.',1);
             INSERT INTO attachments(id,page_id,filename,content_type,byte_size,bytes,uploaded_by) VALUES
                 ('11111111-2222-3333-4444-555555555555',2,'sơ đồ.png','image/png',3,'\\x010203',1),
                 ('99999999-2222-3333-4444-555555555555',3,'bí mật.png','image/png',3,'\\x040506',1);
             INSERT INTO page_blocks(page_id,content,position) VALUES
                 (2,'![Sơ đồ](/api/attachments/11111111-2222-3333-4444-555555555555)',1);",
        )
        .execute(&db)
        .await
        .unwrap();
        Self {
            router,
            owner,
            reader,
            outsider,
        }
    }

    async fn export(&self, token: &str) -> (StatusCode, Vec<u8>, Option<String>) {
        let request = Request::builder()
            .uri("/api/workspaces/1/export")
            .header("authorization", format!("Bearer {token}"))
            .body(Body::empty())
            .unwrap();
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let excluded = response
            .headers()
            .get("x-excluded-pages")
            .map(|v| v.to_str().unwrap().to_string());
        let bytes = response
            .into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec();
        (status, bytes, excluded)
    }
}

fn unzip(bytes: Vec<u8>) -> Vec<(String, Vec<u8>)> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    (0..archive.len())
        .map(|i| {
            let mut file = archive.by_index(i).unwrap();
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            (file.name().unwrap().to_string(), data)
        })
        .collect()
}

fn text(files: &[(String, Vec<u8>)], name: &str) -> String {
    let found = files.iter().find(|(n, _)| n == name).unwrap_or_else(|| {
        panic!(
            "thiếu {name}; có: {:?}",
            files.iter().map(|f| &f.0).collect::<Vec<_>>()
        )
    });
    String::from_utf8(found.1.clone()).unwrap()
}

#[tokio::test]
async fn xuat_toan_bo_chi_gom_trang_duoc_xem_ke_ca_ten() {
    support::with_database(|db| async move {
        let f = Fixture::open(db).await;
        let (status, bytes, excluded) = f.export(&f.reader).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            excluded.as_deref(),
            Some("1"),
            "chỉ 'Lương thưởng mật' bị loại; trang đã xoá không tính"
        );
        let files = unzip(bytes);
        let names: Vec<&str> = files.iter().map(|f| f.0.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "Sổ tay.md",
                // Trang cha "Lương thưởng mật" bị loại: trang con được chia sẻ riêng đưa lên
                // dưới tổ tiên gần nhất xem được, không nằm trong thư mục mang tên trang kín.
                "Sổ tay/Phụ lục được chia sẻ.md",
                "Sổ tay/Trang con.md",
                "Sổ tay/Trang con/Trang cháu.md",
                "_tep_dinh_kem/11111111-sơ đồ.png",
                "README.md",
            ]
        );
        // Không lộ tên trang kín ở đâu cả: không làm tên thư mục, không trong mục lục, không
        // trong liên kết; tệp đính kèm của trang kín cũng không có.
        for (name, data) in &files {
            let body = String::from_utf8_lossy(data);
            assert!(
                !name.contains("mật") && !body.contains("Lương thưởng"),
                "{name}: {body}"
            );
        }
        assert!(text(&files, "README.md").contains("1 trang không có trong bản xuất"));
    })
    .await;
}

#[tokio::test]
async fn xuat_toan_bo_giu_thu_tu_khoi_lien_ket_va_tep_dinh_kem() {
    support::with_database(|db| async move {
        let f = Fixture::open(db).await;
        let files = unzip(f.export(&f.owner).await.1);
        let book = text(&files, "Sổ tay.md");
        assert_eq!(
            book,
            "# Sổ tay\n\nĐoạn chèn lên đầu\n\nĐoạn thứ hai\n\n\
             Xem [Trang cháu](Sổ%20tay/Trang%20con/Trang%20cháu.md) và [mật](Sổ%20tay/Lương%20thưởng%20mật.md).\n\n"
        );
        let child = text(&files, "Sổ tay/Trang con.md");
        assert!(child.contains("![Sơ đồ](../_tep_dinh_kem/11111111-sơ%20đồ.png)"), "{child}");
        let image = files.iter().find(|(n, _)| n == "_tep_dinh_kem/11111111-sơ đồ.png").unwrap();
        assert_eq!(image.1, vec![1, 2, 3]);
        assert!(!files.iter().any(|(n, _)| n.contains("Đã xoá")), "trang trong thùng rác không được xuất");
    })
    .await;
}

#[tokio::test]
async fn nguoi_ngoai_khong_gian_khong_xuat_duoc() {
    support::with_database(|db| async move {
        let f = Fixture::open(db).await;
        assert_eq!(f.export(&f.outsider).await.0, StatusCode::NOT_FOUND);
    })
    .await;
}

#[tokio::test]
async fn xuat_mot_trang_theo_vi_tri_khoi_va_bo_trang_trong_thung_rac() {
    support::with_database(|db| async move {
        let f = Fixture::open(db).await;
        let request = Request::builder()
            .uri("/api/pages/1/export/markdown")
            .header("authorization", format!("Bearer {}", f.owner))
            .body(Body::empty())
            .unwrap();
        let response = f.router.clone().oneshot(request).await.unwrap();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let content = serde_json::from_slice::<Value>(&bytes).unwrap()["content"]
            .as_str()
            .unwrap()
            .to_string();
        let first = content.find("Đoạn chèn lên đầu").unwrap();
        let second = content.find("Đoạn thứ hai").unwrap();
        assert!(
            first < second,
            "khối chèn lên đầu (id lớn hơn) phải đứng trước: {content}"
        );
        assert!(
            !content.contains("Đã xoá"),
            "trang trong thùng rác không được xuất: {content}"
        );
    })
    .await;
}
