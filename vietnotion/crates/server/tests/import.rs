#![allow(non_snake_case)] // Tên bài kiểm trùng khóa tình huống trong đặc tả.

//! Tình huống của `search-data/import`.

mod support;

use std::io::Write;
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
use zip::write::SimpleFileOptions;

struct Fixture {
    router: Router,
    db: PgPool,
    owner: String,
}

impl Fixture {
    async fn open(db: PgPool) -> Self {
        let router = router_for(&db);
        let owner = login(&router, "chủ").await;
        sqlx::raw_sql(
            "INSERT INTO workspaces(name) VALUES ('Nhóm');
             INSERT INTO workspace_members VALUES (1,1,'member');
             INSERT INTO pages(workspace_id,parent_id,title,inherit_permissions,created_by)
             VALUES (1,NULL,'Nơi nhận',true,1);",
        )
        .execute(&db)
        .await
        .unwrap();
        Self { router, db, owner }
    }

    async fn start(&self, format: &str, name: &str, body: Vec<u8>) -> (StatusCode, Value) {
        let request = Request::builder()
            .method("POST")
            .uri(format!("/api/pages/1/imports?format={format}&name={name}"))
            .header("authorization", format!("Bearer {}", self.owner))
            .body(Body::from(body))
            .unwrap();
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    async fn call(&self, method: &str, uri: &str, body: Value) -> (StatusCode, Value) {
        call_on(&self.router, &self.owner, method, uri, body).await
    }

    /// Chờ việc nhập chạy xong, nhưng không chờ mãi.
    async fn wait(&self, job: i64) -> Value {
        for _ in 0..200 {
            let (status, body) = self
                .call("GET", &format!("/api/imports/{job}"), Value::Null)
                .await;
            assert_eq!(status, StatusCode::OK, "{body}");
            if body["status"] == json!("done") || body["status"] == json!("failed") {
                return body;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("việc nhập không kết thúc");
    }

    async fn page_count(&self) -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM pages")
            .fetch_one(&self.db)
            .await
            .unwrap()
    }
}

fn router_for(db: &PgPool) -> Router {
    app(AppState::new(Some(db.clone())).with_auth_provider(Arc::new(
        DevAuthProvider::from_config(db.clone(), true).unwrap(),
    )))
}

async fn call_on(
    router: &Router,
    token: &str,
    method: &str,
    uri: &str,
    body: Value,
) -> (StatusCode, Value) {
    let body = if body.is_null() {
        Body::empty()
    } else {
        Body::from(body.to_string())
    };
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header("authorization", format!("Bearer {token}"))
        .header("content-type", "application/json")
        .body(body)
        .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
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

/// Dựng một tệp nén trong bộ nhớ từ danh sách (tên mục, nội dung).
fn zip_of(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, content) in entries {
        writer.start_file(*name, options).unwrap();
        writer.write_all(content).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

/// Một tệp `.docx` tối giản: chỉ có `word/document.xml`, đủ để kiểm việc chuyển đổi.
fn docx_of(body: &str) -> Vec<u8> {
    let document = format!(
        "<?xml version=\"1.0\"?><w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:body>{body}</w:body></w:document>"
    );
    zip_of(&[("word/document.xml", document.as_bytes())])
}

#[tokio::test]
async fn search_data_import__nhap_tep_lon() {
    support::with_database(|db| async move {
        let fixture = Fixture::open(db).await;
        let files: Vec<(String, Vec<u8>)> = (1..=500)
            .map(|index| {
                (
                    format!("Trang {index:03}.md"),
                    format!("# Trang {index:03}\n\nNội dung trang {index}.\n").into_bytes(),
                )
            })
            .collect();
        let entries: Vec<(&str, &[u8])> = files
            .iter()
            .map(|(name, content)| (name.as_str(), content.as_slice()))
            .collect();

        let (status, started) = fixture.start("notion", "lon.zip", zip_of(&entries)).await;
        assert_eq!(
            status,
            StatusCode::ACCEPTED,
            "yêu cầu phải trả về ngay, không chờ nhập xong: {started}"
        );
        assert_eq!(started["total_items"], json!(500));
        let job = started["id"].as_i64().unwrap();

        // Ứng dụng vẫn dùng được trong lúc nhập.
        let (status, _) = fixture.call("GET", "/api/pages/1", Value::Null).await;
        assert_eq!(status, StatusCode::OK);
        // Và tiến độ xem được.
        let (status, progress) = fixture
            .call("GET", &format!("/api/imports/{job}"), Value::Null)
            .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(progress["total_items"], json!(500));

        let done = fixture.wait(job).await;
        assert_eq!(done["status"], json!("done"), "{done}");
        assert_eq!(done["done_items"], json!(500));
        assert_eq!(fixture.page_count().await, 501);
    })
    .await;
}

#[tokio::test]
async fn search_data_import__dong_trinh_duyet_giua_chung() {
    support::with_database(|db| async move {
        let fixture = Fixture::open(db.clone()).await;
        let entries: Vec<(&str, &[u8])> = vec![
            ("Ghi chép.md", "# Ghi chép\n\nMột dòng.\n".as_bytes()),
            ("Ghi chép/Phụ lục.md", "# Phụ lục\n\nHai dòng.\n".as_bytes()),
        ];
        let (status, started) = fixture.start("notion", "ghi.zip", zip_of(&entries)).await;
        assert_eq!(status, StatusCode::ACCEPTED);
        let job = started["id"].as_i64().unwrap();

        // Trình duyệt đóng lại: phiên cũ biến mất, người dùng quay lại bằng một phiên mới.
        drop(fixture.router);
        let router = router_for(&db);
        let token = login(&router, "chủ").await;
        for _ in 0..200 {
            let (status, body) = call_on(
                &router,
                &token,
                "GET",
                &format!("/api/imports/{job}"),
                Value::Null,
            )
            .await;
            assert_eq!(status, StatusCode::OK, "{body}");
            if body["status"] == json!("done") {
                assert_eq!(body["done_items"], json!(2));
                let titles: Vec<String> = sqlx::query_scalar("SELECT title FROM pages ORDER BY id")
                    .fetch_all(&db)
                    .await
                    .unwrap();
                assert_eq!(titles, ["Nơi nhận", "Ghi chép", "Phụ lục"]);
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("việc nhập phải chạy tiếp khi trình duyệt đóng");
    })
    .await;
}

#[tokio::test]
async fn search_data_import__nhap_notion_co_trang_long_nhau() {
    support::with_database(|db| async move {
        let fixture = Fixture::open(db.clone()).await;
        let entries: Vec<(&str, &[u8])> = vec![
            (
                "Cấp một 0123456789abcdef0123456789abcdef.md",
                b"Noi dung mot",
            ),
            (
                "Cấp một 0123456789abcdef0123456789abcdef/Cấp hai.md",
                b"Noi dung hai",
            ),
            (
                "Cấp một 0123456789abcdef0123456789abcdef/Cấp hai/Cấp ba.md",
                b"Noi dung ba",
            ),
        ];
        let (status, started) = fixture
            .start("notion", "notion.zip", zip_of(&entries))
            .await;
        assert_eq!(status, StatusCode::ACCEPTED, "{started}");
        fixture.wait(started["id"].as_i64().unwrap()).await;

        let tree: Vec<(i64, Option<i64>, String)> =
            sqlx::query_as("SELECT id, parent_id, title FROM pages ORDER BY id")
                .fetch_all(&db)
                .await
                .unwrap();
        assert_eq!(tree.len(), 4, "{tree:?}");
        assert_eq!(tree[1], (2, Some(1), "Cấp một".to_string()));
        assert_eq!(tree[2], (3, Some(2), "Cấp hai".to_string()));
        assert_eq!(
            tree[3],
            (4, Some(3), "Cấp ba".to_string()),
            "cấu trúc ba cấp phải giữ nguyên: {tree:?}"
        );
    })
    .await;
}

#[tokio::test]
async fn search_data_import__nhap_word_co_tieu_de_va_bang() {
    support::with_database(|db| async move {
        let fixture = Fixture::open(db.clone()).await;
        let document = concat!(
            "<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr><w:r><w:t>Báo cáo quý</w:t></w:r></w:p>",
            "<w:p><w:pPr><w:numPr><w:ilvl w:val=\"0\"/></w:numPr></w:pPr><w:r><w:t>Việc một</w:t></w:r></w:p>",
            "<w:tbl><w:tr><w:tc><w:p><w:r><w:t>Tên</w:t></w:r></w:p></w:tc>",
            "<w:tc><w:p><w:r><w:t>Số</w:t></w:r></w:p></w:tc></w:tr>",
            "<w:tr><w:tc><w:p><w:r><w:t>Nguyễn Thị Hoà</w:t></w:r></w:p></w:tc>",
            "<w:tc><w:p><w:r><w:t>30</w:t></w:r></w:p></w:tc></w:tr></w:tbl>",
        );
        let (status, started) = fixture
            .start("word", "bao-cao.docx", docx_of(document))
            .await;
        assert_eq!(status, StatusCode::ACCEPTED, "{started}");
        fixture.wait(started["id"].as_i64().unwrap()).await;

        let blocks: Vec<String> = sqlx::query_scalar(
            "SELECT content FROM page_blocks WHERE page_id = 2 ORDER BY id",
        )
        .fetch_all(&db)
        .await
        .unwrap();
        assert_eq!(
            blocks,
            [
                "# Báo cáo quý",
                "- Việc một",
                "| Tên | Số |",
                "| --- | --- |",
                "| Nguyễn Thị Hoà | 30 |",
            ]
        );
    })
    .await;
}

#[tokio::test]
async fn search_data_import__nhap_word_giu_nguyen_thuc_the_xml() {
    support::with_database(|db| async move {
        let fixture = Fixture::open(db.clone()).await;
        // `&amp;`, `&lt;` và ký tự số (&#233; = é) phải thành đúng chữ, không rơi mất.
        let document = "<w:p><w:r><w:t>Thu &amp; chi &lt;Q4&gt; caf&#233; &#x1EA1;</w:t></w:r></w:p>";
        let (status, started) = fixture
            .start("word", "thuc-the.docx", docx_of(document))
            .await;
        assert_eq!(status, StatusCode::ACCEPTED, "{started}");
        fixture.wait(started["id"].as_i64().unwrap()).await;

        let blocks: Vec<String> = sqlx::query_scalar(
            "SELECT content FROM page_blocks WHERE page_id = 2 ORDER BY id",
        )
        .fetch_all(&db)
        .await
        .unwrap();
        assert_eq!(blocks, ["Thu & chi <Q4> café ạ"]);
    })
    .await;
}

#[tokio::test]
async fn search_data_import__cot_bi_doan_sai_kieu() {
    support::with_database(|db| async move {
        let fixture = Fixture::open(db.clone()).await;
        let csv = "Tên,Số điện thoại\nLan,0912345678\n";
        let (status, preview) = fixture.start("csv", "danh-ba.csv", csv.into()).await;
        assert_eq!(status, StatusCode::ACCEPTED, "{preview}");
        assert_eq!(
            preview["preview"]["columns"][1]["kind"],
            json!("number"),
            "cột số điện thoại bị đoán là cột số"
        );
        let job = preview["id"].as_i64().unwrap();
        assert_eq!(fixture.page_count().await, 1, "xem trước chưa ghi gì");

        // Người dùng sửa kiểu cột sang chữ trước khi nhập.
        let (status, done) = fixture
            .call(
                "POST",
                &format!("/api/imports/{job}/confirm"),
                json!({"columns": ["text", "text"]}),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{done}");

        let blocks: Vec<String> =
            sqlx::query_scalar("SELECT content FROM page_blocks WHERE page_id = 2 ORDER BY id")
                .fetch_all(&db)
                .await
                .unwrap();
        assert_eq!(
            blocks.last().unwrap(),
            "| Lan | 0912345678 |",
            "số 0 ở đầu không được mất"
        );
    })
    .await;
}

#[tokio::test]
async fn search_data_import__xac_nhan_roi_moi_ghi() {
    support::with_database(|db| async move {
        let fixture = Fixture::open(db).await;
        let (status, preview) = fixture
            .start("csv", "danh-ba.csv", "Tên,Tuổi\nLan,30\n".into())
            .await;
        assert_eq!(status, StatusCode::ACCEPTED, "{preview}");
        let job = preview["id"].as_i64().unwrap();

        let (status, cancelled) = fixture
            .call("POST", &format!("/api/imports/{job}/cancel"), Value::Null)
            .await;
        assert_eq!(status, StatusCode::OK, "{cancelled}");
        assert_eq!(cancelled["status"], json!("cancelled"));
        assert_eq!(
            fixture.page_count().await,
            1,
            "hủy ở bước xem trước thì không hàng nào được tạo"
        );

        // Và sau khi hủy thì không xác nhận lại được nữa.
        let (status, _) = fixture
            .call("POST", &format!("/api/imports/{job}/confirm"), Value::Null)
            .await;
        assert_eq!(status, StatusCode::CONFLICT);
    })
    .await;
}

#[tokio::test]
async fn search_data_import__duong_dan_thoat_thu_muc() {
    support::with_database(|db| async move {
        let fixture = Fixture::open(db.clone()).await;
        let entries: Vec<(&str, &[u8])> = vec![
            ("Trang.md", b"# Trang\n"),
            ("../../etc/thoat.md", b"# Thoat\n"),
        ];

        let (status, body) = fixture
            .start("notion", "doc-hai.zip", zip_of(&entries))
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
        assert!(
            body["error"]
                .as_str()
                .unwrap()
                .contains("ngoài thư mục đích"),
            "{body}"
        );
        assert_eq!(fixture.page_count().await, 1, "cả tệp bị từ chối");
        let jobs: i64 = sqlx::query_scalar("SELECT count(*) FROM import_jobs")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(jobs, 0, "không việc nhập nào được tạo");
    })
    .await;
}

#[tokio::test]
async fn search_data_import__tep_nen_gian_no_qua_lon() {
    support::with_database(|db| async move {
        let fixture = Fixture::open(db).await;
        // Nén rất tốt, giải nén ra vượt hẳn giới hạn 64 MiB.
        let bomb = vec![0u8; 80 * 1024 * 1024];
        let archive = zip_of(&[("Trang.md", bomb.as_slice())]);
        assert!(archive.len() < 1024 * 1024, "tệp nén phải nhỏ");

        let (status, body) = fixture.start("notion", "bom.zip", archive).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
        assert!(
            body["error"].as_str().unwrap().contains("vượt giới hạn"),
            "{body}"
        );
        assert_eq!(fixture.page_count().await, 1);
    })
    .await;
}

#[tokio::test]
async fn search_data_import__tep_co_phan_khong_ho_tro() {
    support::with_database(|db| async move {
        let fixture = Fixture::open(db.clone()).await;
        let entries: Vec<(&str, &[u8])> = vec![
            ("Ghi chép.md", b"# Ghi chep\n\nNoi dung.\n"),
            ("Ghi chép/so-do.png", b"\x89PNG"),
        ];
        let (status, started) = fixture
            .start("notion", "hon-hop.zip", zip_of(&entries))
            .await;
        assert_eq!(status, StatusCode::ACCEPTED, "{started}");
        let done = fixture.wait(started["id"].as_i64().unwrap()).await;

        let skipped = done["report"]["skipped"].as_array().unwrap();
        assert_eq!(skipped.len(), 1, "{done}");
        assert_eq!(skipped[0]["location"], json!("Ghi chép/so-do.png"));
        assert!(
            skipped[0]["reason"]
                .as_str()
                .unwrap()
                .contains("chưa hỗ trợ"),
            "{done}"
        );
        assert_eq!(fixture.page_count().await, 2, "phần còn lại vẫn được nhập");
    })
    .await;
}
