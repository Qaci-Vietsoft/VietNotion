#![allow(non_snake_case)] // Tên bài kiểm trùng khóa tình huống trong đặc tả.

//! Tình huống của `search-data/offline-sync`, phần server.
//!
//! Việc mở trang khi mất mạng và giữ hàng đợi qua các lần đóng mở ứng dụng chạy trên máy người
//! dùng. Bài kiểm ở đây kiểm phần server làm nên những việc đó được: bản lưu phát về máy, danh
//! sách trang đã có sẵn ngoại tuyến, hàng đợi gửi lại không ghi hai lần, và quyền được kiểm
//! lại với từng thay đổi.

mod support;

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
    db: PgPool,
    owner: String,
    /// Có quyền sửa trang 2, và quyền xem trang 3.
    editor: String,
}

impl Fixture {
    async fn open(db: PgPool) -> Self {
        let state = AppState::new(Some(db.clone())).with_auth_provider(Arc::new(
            DevAuthProvider::from_config(db.clone(), true).unwrap(),
        ));
        let router = app(state);
        let owner = login(&router, "chủ").await;
        let editor = login(&router, "người soạn").await;
        sqlx::raw_sql(
            "INSERT INTO workspaces(name) VALUES ('Nhóm');
             INSERT INTO workspace_members VALUES (1,1,'member'),(1,2,'member');
             INSERT INTO pages(workspace_id,parent_id,title,inherit_permissions,created_by) VALUES
                 (1,NULL,'Trang gốc',true,1),
                 (1,1,'Kế hoạch',false,1),
                 (1,1,'Chỉ đọc',false,1);
             INSERT INTO page_permissions VALUES (2,2,'editor'),(3,2,'viewer');
             INSERT INTO page_blocks(page_id,content) VALUES
                 (1,'Nội dung trang gốc.'),
                 (2,'Bản nháp cũ.'),
                 (3,'Chỉ để đọc.');",
        )
        .execute(&db)
        .await
        .unwrap();
        Self {
            router,
            db,
            owner,
            editor,
        }
    }

    async fn call(&self, method: &str, uri: &str, token: &str, body: Value) -> (StatusCode, Value) {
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
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    async fn block_content(&self, block: i64) -> String {
        sqlx::query_scalar("SELECT content FROM page_blocks WHERE id = $1")
            .bind(block)
            .fetch_one(&self.db)
            .await
            .unwrap()
    }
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
async fn search_data_offline_sync__mo_trang_da_xem_khi_mat_mang() {
    support::with_database(|db| async move {
        let fixture = Fixture::open(db).await;
        let (status, snapshot) = fixture
            .call("GET", "/api/offline/pages/2", &fixture.editor, Value::Null)
            .await;
        assert_eq!(status, StatusCode::OK, "{snapshot}");

        // Bản lưu đủ để mở lại trang khi mất mạng: tiêu đề, khối, và kết luận sửa được hay không.
        assert_eq!(snapshot["title"], json!("Kế hoạch"));
        assert_eq!(snapshot["blocks"][0]["content"], json!("Bản nháp cũ."));
        assert_eq!(snapshot["editable"], json!(true));
        assert_eq!(snapshot["available_offline"], json!(true));

        let (_, manifest) = fixture
            .call("GET", "/api/offline/manifest", &fixture.editor, Value::Null)
            .await;
        assert_eq!(manifest["available_offline"], json!([2]));
    })
    .await;
}

#[tokio::test]
async fn search_data_offline_sync__mo_trang_chua_tai_ve() {
    support::with_database(|db| async move {
        let fixture = Fixture::open(db).await;
        fixture
            .call("GET", "/api/offline/pages/2", &fixture.editor, Value::Null)
            .await;

        let (status, manifest) = fixture
            .call("GET", "/api/offline/manifest", &fixture.editor, Value::Null)
            .await;
        assert_eq!(status, StatusCode::OK);
        let available = manifest["available_offline"].as_array().unwrap();
        assert!(
            !available.contains(&json!(3)),
            "trang chưa tải về không được coi là có sẵn ngoại tuyến: {manifest}"
        );
        assert_eq!(available, &[json!(2)]);
    })
    .await;
}

#[tokio::test]
async fn search_data_offline_sync__co_mang_tro_lai() {
    support::with_database(|db| async move {
        let fixture = Fixture::open(db).await;
        let (status, result) = fixture
            .call(
                "POST",
                "/api/offline/sync",
                &fixture.editor,
                json!({"changes": [{
                    "client_change_id": "c-1",
                    "page_id": 2,
                    "block_id": 2,
                    "content": "Bản nháp sửa khi mất mạng.",
                }]}),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{result}");
        assert_eq!(result["applied"], json!(["c-1"]));
        assert_eq!(result["rejected"], json!([]));
        assert_eq!(
            fixture.block_content(2).await,
            "Bản nháp sửa khi mất mạng.",
            "trang trên server phải có nội dung mới"
        );
    })
    .await;
}

#[tokio::test]
async fn search_data_offline_sync__dong_ung_dung_khi_con_thay_doi_chua_gui() {
    support::with_database(|db| async move {
        let fixture = Fixture::open(db.clone()).await;
        let queue = json!({"changes": [{
            "client_change_id": "c-1",
            "page_id": 2,
            "block_id": 2,
            "content": "Sửa lần một.",
        }]});

        // Lần gửi đầu đi tới server, rồi ứng dụng đóng trước khi xóa hàng đợi.
        let (status, _) = fixture
            .call("POST", "/api/offline/sync", &fixture.editor, queue.clone())
            .await;
        assert_eq!(status, StatusCode::OK);

        // Mở lại ứng dụng: hàng đợi cũ vẫn còn và được gửi lại, kèm thay đổi mới.
        let mut resent = queue;
        resent["changes"].as_array_mut().unwrap().push(json!({
            "client_change_id": "c-2",
            "page_id": 2,
            "block_id": 2,
            "content": "Sửa lần hai.",
        }));
        let (status, result) = fixture
            .call("POST", "/api/offline/sync", &fixture.editor, resent)
            .await;
        assert_eq!(status, StatusCode::OK, "{result}");
        assert_eq!(result["applied"], json!(["c-1", "c-2"]));
        assert_eq!(fixture.block_content(2).await, "Sửa lần hai.");

        let recorded: i64 = sqlx::query_scalar("SELECT count(*) FROM offline_changes")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(
            recorded, 2,
            "gửi lại cùng một mã thay đổi không ghi hai lần"
        );
    })
    .await;
}

#[tokio::test]
async fn search_data_offline_sync__mat_quyen_trong_luc_ngoai_tuyen() {
    support::with_database(|db| async move {
        let fixture = Fixture::open(db).await;

        // Quyền sửa bị thu hồi trong lúc người dùng còn ngoại tuyến.
        let (status, _) = fixture
            .call("DELETE", "/api/pages/2/permissions/2", &fixture.owner, Value::Null)
            .await;
        assert_eq!(status, StatusCode::OK);

        let (status, result) = fixture
            .call(
                "POST",
                "/api/offline/sync",
                &fixture.editor,
                json!({"changes": [
                    {"client_change_id": "c-1", "page_id": 2, "block_id": 2, "content": "Sửa trộm."},
                    {"client_change_id": "c-2", "page_id": 3, "block_id": 3, "content": "Sửa nữa."}
                ]}),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{result}");
        assert_eq!(result["applied"], json!([]));
        let rejected = result["rejected"].as_array().unwrap();
        assert_eq!(rejected.len(), 2, "{result}");
        assert_eq!(rejected[0]["client_change_id"], json!("c-1"));
        assert!(
            rejected[0]["reason"].as_str().unwrap().contains("quyền"),
            "server phải báo rõ phần nào không được chấp nhận: {result}"
        );
        // Trang chỉ có quyền xem cũng không sửa được.
        assert_eq!(rejected[1]["page_id"], json!(3));
        assert_eq!(fixture.block_content(2).await, "Bản nháp cũ.");
        assert_eq!(fixture.block_content(3).await, "Chỉ để đọc.");
    })
    .await;
}

#[tokio::test]
async fn search_data_offline_sync__xoa_ban_luu_tren_may_khi_mat_quyen() {
    support::with_database(|db| async move {
        let fixture = Fixture::open(db.clone()).await;
        let (status, _) = fixture
            .call("GET", "/api/offline/pages/3", &fixture.editor, Value::Null)
            .await;
        assert_eq!(status, StatusCode::OK);

        let (status, _) = fixture
            .call(
                "DELETE",
                "/api/pages/3/permissions/2",
                &fixture.owner,
                Value::Null,
            )
            .await;
        assert_eq!(status, StatusCode::OK);

        let (status, result) = fixture
            .call(
                "POST",
                "/api/offline/sync",
                &fixture.editor,
                json!({"changes": [], "cached_page_ids": [3]}),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{result}");
        assert_eq!(
            result["evict_page_ids"],
            json!([3]),
            "bản lưu của trang mất quyền xem phải bị xóa ở lần đồng bộ kế tiếp"
        );
        let remaining: i64 =
            sqlx::query_scalar("SELECT count(*) FROM offline_cached_pages WHERE page_id = 3")
                .fetch_one(&db)
                .await
                .unwrap();
        assert_eq!(remaining, 0);
    })
    .await;
}

#[tokio::test]
async fn search_data_offline_sync__mo_bang_du_lieu_khi_ngoai_tuyen_o_giai_doan_dau() {
    support::with_database(|db| async move {
        let fixture = Fixture::open(db).await;
        let (status, body) = fixture
            .call(
                "GET",
                "/api/offline/capabilities",
                &fixture.editor,
                Value::Null,
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{body}");

        let databases = body["unavailable_offline"]
            .as_array()
            .unwrap()
            .iter()
            .find(|gap| gap["feature"] == json!("databases"))
            .unwrap_or_else(|| panic!("phải nêu rõ bảng dữ liệu chưa dùng được: {body}"));
        assert!(
            databases["reason"]
                .as_str()
                .unwrap()
                .contains("chưa dùng được ngoại tuyến"),
            "{body}"
        );
    })
    .await;
}
