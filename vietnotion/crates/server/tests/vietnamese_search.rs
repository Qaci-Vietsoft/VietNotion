#![allow(non_snake_case)] // Tên bài kiểm trùng khóa tình huống trong đặc tả.

//! Tình huống của `search-data/vietnamese-search` cần tới cơ sở dữ liệu: phân quyền, thu hồi
//! quyền, làm mới chỉ mục và thùng rác. Phần xếp hạng thuần túy nằm ở
//! `crates/search/tests/spec_scenarios.rs`.

mod support;

use std::sync::Arc;
use std::time::Duration;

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
    /// Chủ trang gốc.
    owner: String,
    /// Chỉ được xem trang 1 và trang 2.
    reader: String,
}

impl Fixture {
    /// `Duration::ZERO` diễn lại cảnh "một phút sau": mỗi lần tìm đều dựng lại chỉ mục, thay
    /// cho việc bắt bài kiểm chờ thật.
    async fn open(db: PgPool) -> Self {
        let state = AppState::new(Some(db.clone()))
            .with_auth_provider(Arc::new(
                DevAuthProvider::from_config(db.clone(), true).unwrap(),
            ))
            .with_search_refresh(Duration::ZERO);
        let router = app(state);
        let owner = login(&router, "chủ").await;
        let reader = login(&router, "người đọc").await;
        sqlx::raw_sql(
            "INSERT INTO workspaces(name) VALUES ('Nhóm');
             INSERT INTO workspace_members VALUES (1,1,'member'),(1,2,'member');
             INSERT INTO pages(workspace_id,parent_id,title,inherit_permissions,created_by) VALUES
                 (1,NULL,'Trang gốc',true,1),
                 (1,1,'Kế hoạch quý',false,1),
                 (1,1,'Trang kín',false,1);
             INSERT INTO page_permissions VALUES (1,2,'viewer'),(2,2,'viewer');
             INSERT INTO page_blocks(page_id,content) VALUES
                 (1,'Ngân sách công khai của Hà Nội.'),
                 (2,'Ngân sách dự án Đà Nẵng năm nay.'),
                 (3,'Ngân sách bí mật không ai được xem.');",
        )
        .execute(&db)
        .await
        .unwrap();
        Self {
            router,
            owner,
            reader,
        }
    }

    async fn get(&self, uri: &str, token: &str) -> (StatusCode, Value) {
        self.send(
            Request::builder().method("GET").uri(uri),
            token,
            Body::empty(),
        )
        .await
    }

    async fn send(
        &self,
        builder: axum::http::request::Builder,
        token: &str,
        body: Body,
    ) -> (StatusCode, Value) {
        let request = builder
            .header("authorization", format!("Bearer {token}"))
            .header("content-type", "application/json")
            .body(body)
            .unwrap();
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    /// Mã các trang trả về cho một truy vấn, theo đúng thứ tự xếp hạng.
    async fn search(&self, token: &str, query: &str) -> Vec<i64> {
        let uri = format!("/api/workspaces/1/search?q={}", urlencode(query));
        let (status, body) = self.get(&uri, token).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(
            body["count"].as_u64().unwrap() as usize,
            body["results"].as_array().unwrap().len(),
            "số đếm phải khớp danh sách trả về"
        );
        body["results"]
            .as_array()
            .unwrap()
            .iter()
            .map(|hit| hit["page_id"].as_i64().unwrap())
            .collect()
    }
}

fn urlencode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (byte as char).to_string()
            }
            b' ' => "+".to_string(),
            other => format!("%{other:02X}"),
        })
        .collect()
}

async fn login(router: &Router, subject: &str) -> String {
    let request = Request::builder()
        .method("POST")
        .uri("/api/auth/login")
        .header("content-type", "application/json")
        .body(Body::from(json!({"subject": subject}).to_string()))
        .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    body["token"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn search_data_vietnamese_search__tai_lieu_ngoai_quyen_khop_truy_van() {
    support::with_database(|db| async move {
        let fixture = Fixture::open(db).await;

        // Chủ thấy cả ba trang, nên truy vấn này đúng là khớp trang kín.
        assert_eq!(fixture.search(&fixture.owner, "ngan sach").await.len(), 3);

        let visible = fixture.search(&fixture.reader, "ngan sach").await;
        assert_eq!(
            visible,
            vec![1, 2],
            "trang ngoài quyền không được xuất hiện, kể cả trong số đếm"
        );
    })
    .await;
}

#[tokio::test]
async fn search_data_vietnamese_search__thu_hoi_quyen_roi_tim_lai() {
    support::with_database(|db| async move {
        let fixture = Fixture::open(db).await;
        assert!(fixture
            .search(&fixture.reader, "ngan sach")
            .await
            .contains(&2));

        let (status, _) = fixture
            .send(
                Request::builder()
                    .method("DELETE")
                    .uri("/api/pages/2/permissions/2"),
                &fixture.owner,
                Body::empty(),
            )
            .await;
        assert_eq!(status, StatusCode::OK);

        assert_eq!(
            fixture.search(&fixture.reader, "ngan sach").await,
            vec![1],
            "trang vừa bị thu hồi quyền không còn trong kết quả"
        );
    })
    .await;
}

#[tokio::test]
async fn search_data_vietnamese_search__vua_go_xong_da_tim_duoc() {
    support::with_database(|db| async move {
        let fixture = Fixture::open(db).await;
        // Chỉ mục đã dựng trước khi sửa, nên bài kiểm thật sự kiểm việc làm mới chỉ mục.
        assert!(fixture.search(&fixture.owner, "ZLQ9937").await.is_empty());

        let (status, _) = fixture
            .send(
                Request::builder()
                    .method("PATCH")
                    .uri("/api/pages/1/blocks/1"),
                &fixture.owner,
                Body::from(json!({"content": "Mã sự cố ZLQ9937 đã ghi nhận."}).to_string()),
            )
            .await;
        assert_eq!(status, StatusCode::OK);

        assert_eq!(
            fixture.search(&fixture.owner, "ZLQ9937").await,
            vec![1],
            "từ hiếm vừa gõ phải tìm được sau một vòng làm mới chỉ mục"
        );
    })
    .await;
}

#[tokio::test]
async fn search_data_vietnamese_search__trang_bi_xoa() {
    support::with_database(|db| async move {
        let fixture = Fixture::open(db.clone()).await;
        assert!(fixture
            .search(&fixture.owner, "ngan sach")
            .await
            .contains(&2));

        // Đúng cột mà nút "Bỏ vào thùng rác" của cây trang ghi (`deleted_at`). Trước đây bài này
        // ghi vào bảng `page_trash` mà ứng dụng không bao giờ ghi, nên xanh mà ứng dụng thật vẫn
        // tìm ra trang trong thùng rác.
        sqlx::query("UPDATE pages SET deleted_at = now(), trash_root_id = 2 WHERE id = 2")
            .execute(&db)
            .await
            .unwrap();

        assert!(
            !fixture
                .search(&fixture.owner, "ngan sach")
                .await
                .contains(&2),
            "trang trong thùng rác không còn trong kết quả tìm kiếm thông thường"
        );
    })
    .await;
}

#[tokio::test]
async fn search_data_vietnamese_search__cung_truy_van_cung_tap_tai_lieu() {
    support::with_database(|db| async move {
        let fixture = Fixture::open(db).await;

        let mut searched = fixture.search(&fixture.reader, "Ngân sách").await;
        let (status, asked) = fixture
            .get("/api/ask?q=Ng%C3%A2n%20s%C3%A1ch", &fixture.reader)
            .await;
        assert_eq!(status, StatusCode::OK, "{asked}");
        let mut sourced: Vec<i64> = asked["sources"]
            .as_array()
            .unwrap()
            .iter()
            .map(|source| source["id"].as_i64().unwrap())
            .collect();

        searched.sort_unstable();
        sourced.sort_unstable();
        assert_eq!(
            searched, sourced,
            "tìm kiếm và hỏi đáp phải được dùng đúng một tập tài liệu"
        );
        assert!(
            !sourced.contains(&3),
            "trang kín không được lọt vào hỏi đáp"
        );
    })
    .await;
}

/// Chỉ mục đọc trang qua đúng bộ chuyển khối → Markdown của bản xuất, nên chữ chỉ nằm trong
/// thuộc tính khối (alt của ảnh, ngôn ngữ của khối mã) cũng tìm được, còn dấu cú pháp Markdown
/// thì không thành từ khóa.
#[tokio::test]
async fn search_indexes_the_same_markdown_as_export() {
    support::with_database(|db| async move {
        let f = support::pages::Fixture::new(db).await;
        let owner = f.login("chủ").await;
        let workspace = f.workspace("Nhóm", &[1]).await;
        let page = f.root_page(workspace, "Ghi chép", 1).await;
        let other = f.root_page(workspace, "Trang khác", 1).await;

        let (status, uploaded) = f
            .send_bytes(
                &format!("/api/pages/{page}/attachments"),
                &owner,
                &[("content-type", "image/png"), ("x-filename", "anh.png")],
                vec![7u8; 64],
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{uploaded}");
        let attachment = uploaded["id"].as_str().unwrap();
        // Ảnh không có chữ nào trong `content`: alt chỉ nằm trong `props`.
        f.block(
            page,
            &owner,
            json!({"type": "image", "content": "", "props": {"attachment": attachment, "alt": "Sơ đồ kiến trúc hệ thống"}}),
        )
        .await;
        f.block(
            page,
            &owner,
            json!({"type": "code", "content": "main = print 1", "props": {"language": "haskell"}}),
        )
        .await;
        f.block(
            page,
            &owner,
            json!({"type": "todo", "content": "Nộp báo cáo thuế", "props": {"checked": true}}),
        )
        .await;
        f.block(other, &owner, json!({"type": "divider", "content": "---"}))
            .await;
        f.block(
            other,
            &owner,
            json!({"type": "heading", "content": "## Tổng quan", "props": {"level": 2}}),
        )
        .await;

        let search = |query: &'static str| {
            let token = owner.clone();
            let f = &f;
            async move {
                let uri = format!("/api/workspaces/{workspace}/search?q={}", urlencode(query));
                let (status, body) = f.get(&uri, &token).await;
                assert_eq!(status, StatusCode::OK, "{body}");
                body["results"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|hit| hit["page_id"].as_i64().unwrap())
                    .collect::<Vec<i64>>()
            }
        };

        assert_eq!(search("so do kien truc").await, vec![page], "alt của ảnh");
        assert_eq!(search("haskell").await, vec![page], "ngôn ngữ của khối mã");
        assert_eq!(search("nop bao cao thue").await, vec![page], "chữ trong việc cần làm");
        assert_eq!(search("tổng quan").await, vec![other]);
        // Dấu cú pháp và đường dẫn tệp không thành từ khóa.
        assert!(search("api attachments").await.is_empty());
        assert!(search("x").await.is_empty(), "dấu [x] của việc đã xong không phải chữ");
    })
    .await;
}
