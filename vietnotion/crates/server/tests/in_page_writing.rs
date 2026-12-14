#![allow(non_snake_case)] // Tên bài kiểm trùng khóa tình huống trong đặc tả.

mod support;

use std::sync::Arc;
use std::time::Duration;

use axum::{
    async_trait,
    body::Body,
    http::{Request, StatusCode},
    Router,
};
use http_body_util::BodyExt;
use llm_gateway::{
    DeterministicFakeProvider, Gateway, ModelProvider, ModelReply, ProviderError, SealedPrompt,
};
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;
use vietnotion_server::{app, auth::DevAuthProvider, AppState};

/// Nhà cung cấp cố tình trả lời chậm, để kiểm nhánh quá thời gian chờ.
struct SlowProvider;

#[async_trait]
impl ModelProvider for SlowProvider {
    async fn complete(&self, _prompt: SealedPrompt) -> Result<ModelReply, ProviderError> {
        tokio::time::sleep(Duration::from_secs(30)).await;
        Ok(ModelReply::new("không bao giờ tới đây"))
    }
}

struct Fixture {
    router: Router,
    /// Chủ trang, có quyền chủ ở trang 1 và trang 2.
    owner: String,
    /// Người soạn, có quyền sửa ở trang 1.
    editor: String,
    /// Người chỉ được xem trang 1, không có quyền gì ở trang 2.
    reader: String,
}

impl Fixture {
    async fn with_provider(
        db: PgPool,
        provider: Arc<dyn ModelProvider>,
        timeout: Duration,
    ) -> Self {
        let state = AppState::new(Some(db.clone()))
            .with_auth_provider(Arc::new(
                DevAuthProvider::from_config(db.clone(), true).unwrap(),
            ))
            .with_model_gateway(Arc::new(Gateway::new(provider, timeout)));
        let router = app(state);
        let owner = login(&router, "chủ", 1).await;
        let editor = login(&router, "người soạn", 2).await;
        let reader = login(&router, "người đọc", 3).await;
        sqlx::raw_sql(
            "INSERT INTO workspaces(name) VALUES ('Nhóm');
             INSERT INTO workspace_members VALUES (1,1,'member'),(1,2,'member'),(1,3,'member');
             INSERT INTO pages(workspace_id,parent_id,title,inherit_permissions,created_by) VALUES
                 (1,NULL,'Trang chung',true,1),(1,1,'Trang kín',false,1);
             INSERT INTO page_permissions VALUES (1,2,'editor'),(1,3,'viewer');
             INSERT INTO page_blocks(page_id,content) VALUES
                 (1,'# Báo cáo tuần'),
                 (1,'- Mục một. Chi tiết thêm.'),
                 (1,'- Mục hai. Chi tiết thêm.'),
                 (1,'Đoạn thứ ba. Phần phụ.'),
                 (1,'Đoạn không được chọn. Riêng.'),
                 (2,'secret-content của Trần Thị Bình');",
        )
        .execute(&db)
        .await
        .unwrap();
        Self {
            router,
            owner,
            editor,
            reader,
        }
    }

    async fn fake(db: PgPool) -> Self {
        Self::with_provider(
            db,
            Arc::new(DeterministicFakeProvider),
            Duration::from_secs(5),
        )
        .await
    }

    async fn call(&self, uri: &str, token: &str, payload: Value) -> (StatusCode, Value) {
        let request = Request::builder()
            .method("POST")
            .uri(uri)
            .header("content-type", "application/json")
            .header("authorization", format!("Bearer {token}"))
            .body(Body::from(payload.to_string()))
            .unwrap();
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        (status, body)
    }

    async fn suggest(&self, token: &str, payload: Value) -> Value {
        let (status, body) = self
            .call("/api/pages/1/ai/suggestions", token, payload)
            .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        body
    }

    /// Toàn bộ khối của trang 1, đúng thứ tự — dùng để so từng byte trước và sau.
    async fn blocks(&self, token: &str) -> Value {
        let request = Request::builder()
            .method("GET")
            .uri("/api/pages/1/blocks")
            .header("authorization", format!("Bearer {token}"))
            .body(Body::empty())
            .unwrap();
        let response = self.router.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        serde_json::from_slice(&bytes).unwrap()
    }
}

async fn login(router: &Router, name: &str, id: i64) -> String {
    let request = Request::builder()
        .method("POST")
        .uri("/api/auth/login")
        .header("content-type", "application/json")
        .body(Body::from(json!({"subject": name}).to_string()))
        .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    let token = body["token"].as_str().unwrap().to_string();

    let request = Request::builder()
        .uri("/api/auth/me")
        .header("authorization", format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(
        serde_json::from_slice::<Value>(&bytes).unwrap(),
        json!({"id": id})
    );
    token
}

#[tokio::test]
async fn ai_in_page_writing__tom_tat_mot_vung_chon() {
    support::with_database(|db| async move {
        let f = Fixture::fake(db).await;

        let body = f
            .suggest(
                &f.editor,
                json!({"operation": "summarize", "block_ids": [2, 3, 4]}),
            )
            .await;

        assert_eq!(body["blocks_sent"], json!([2, 3, 4]));
        assert_eq!(body["blocks_skipped"], json!([]));
        // Bản tóm tắt phủ đúng ba đoạn được chọn, không lấn sang đoạn khác của trang.
        assert_eq!(
            body["preview"],
            "Tóm tắt 3 đoạn: Mục một Mục hai Đoạn thứ ba"
        );
        let preview = body["preview"].as_str().unwrap();
        assert!(!preview.contains("Báo cáo tuần"));
        assert!(!preview.contains("Đoạn không được chọn"));
    })
    .await;
}

#[tokio::test]
async fn ai_in_page_writing__dich_giu_dinh_dang_khoi() {
    support::with_database(|db| async move {
        let f = Fixture::fake(db).await;

        let body = f
            .suggest(
                &f.editor,
                json!({
                    "operation": "translate",
                    "block_ids": [1, 2, 3],
                    "target_language": "en"
                }),
            )
            .await;

        let lines: Vec<&str> = body["preview"].as_str().unwrap().lines().collect();
        assert_eq!(lines.len(), 3);
        // Tiêu đề vẫn là tiêu đề, danh sách vẫn là danh sách.
        assert_eq!(lines[0], "# en: Báo cáo tuần");
        assert_eq!(lines[1], "- en: Mục một. Chi tiết thêm.");
        assert_eq!(lines[2], "- en: Mục hai. Chi tiết thêm.");
    })
    .await;
}

#[tokio::test]
async fn ai_in_page_writing__nguoi_dung_tu_choi_ket_qua() {
    support::with_database(|db| async move {
        let f = Fixture::fake(db).await;
        let before = f.blocks(&f.editor).await;

        let body = f
            .suggest(
                &f.editor,
                json!({"operation": "summarize", "block_ids": [2, 3]}),
            )
            .await;
        // Bước xem trước chưa ghi gì vào trang.
        assert_eq!(f.blocks(&f.editor).await, before);

        let id = body["id"].as_i64().unwrap();
        let (status, rejected) = f
            .call(
                &format!("/api/pages/1/ai/suggestions/{id}/reject"),
                &f.editor,
                Value::Null,
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{rejected}");
        assert_eq!(rejected["status"], "rejected");

        // Từ chối xong, trang giống hệt từng byte.
        assert_eq!(f.blocks(&f.editor).await, before);
    })
    .await;
}

#[tokio::test]
async fn ai_in_page_writing__chen_ket_qua() {
    support::with_database(|db| async move {
        let f = Fixture::fake(db).await;
        let before = f.blocks(&f.editor).await;

        let suggestion = f
            .suggest(
                &f.editor,
                json!({
                    "operation": "translate",
                    "block_ids": [1, 2],
                    "target_language": "en"
                }),
            )
            .await;
        let id = suggestion["id"].as_i64().unwrap();
        let preview_lines: Vec<&str> = suggestion["preview"].as_str().unwrap().lines().collect();

        let (status, accepted) = f
            .call(
                &format!("/api/pages/1/ai/suggestions/{id}/accept"),
                &f.editor,
                Value::Null,
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{accepted}");
        let inserted = accepted["inserted_block_ids"].as_array().unwrap().clone();
        assert_eq!(inserted.len(), preview_lines.len());

        // Kết quả thành khối thật trong trang, giữ nguyên cấu trúc từng dòng.
        let after = f.blocks(&f.editor).await;
        let after_rows = after.as_array().unwrap();
        assert_eq!(
            after_rows.len(),
            before.as_array().unwrap().len() + preview_lines.len()
        );
        for (row, line) in after_rows[before.as_array().unwrap().len()..]
            .iter()
            .zip(&preview_lines)
        {
            assert_eq!(row["content"], *line);
        }

        // Và lần chèn đó hoàn tác được như mọi sửa đổi khác.
        let edit = accepted["edit_id"].as_i64().unwrap();
        let (status, undone) = f
            .call(
                &format!("/api/pages/1/ai/edits/{edit}/undo"),
                &f.editor,
                Value::Null,
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{undone}");
        assert_eq!(f.blocks(&f.editor).await, before);
    })
    .await;
}

#[tokio::test]
async fn ai_in_page_writing__vung_chon_chua_dinh_danh() {
    support::with_database(|db| async move {
        let f = Fixture::fake(db.clone()).await;
        let block: i64 = sqlx::query_scalar(
            "INSERT INTO page_blocks(page_id,content) VALUES (1,$1) RETURNING id",
        )
        .bind("Liên hệ Nguyễn Văn An qua số 0912345678. Gấp.")
        .fetch_one(&db)
        .await
        .unwrap();

        let body = f
            .suggest(
                &f.editor,
                json!({"operation": "summarize", "block_ids": [block]}),
            )
            .await;

        // Văn bản rời hệ thống không còn tên người lẫn số điện thoại.
        let sent = body["prompt_sent"].as_str().unwrap();
        assert!(!sent.contains("Nguyễn Văn An"), "{sent}");
        assert!(!sent.contains("0912345678"), "{sent}");
        assert!(sent.contains("[TEN_1]"), "{sent}");
        assert!(sent.contains("[SDT_1]"), "{sent}");

        // Còn kết quả hiện cho người có quyền xem nguồn vẫn đúng tên và số gốc.
        let preview = body["preview"].as_str().unwrap();
        assert!(preview.contains("Nguyễn Văn An"), "{preview}");
        assert!(preview.contains("0912345678"), "{preview}");
    })
    .await;
}

#[tokio::test]
async fn ai_in_page_writing__trang_co_phan_bi_gioi_han() {
    support::with_database(|db| async move {
        let f = Fixture::fake(db).await;

        // Người đọc chỉ được xem trang 1; khối 6 nằm ở trang con đặt quyền riêng.
        let body = f
            .suggest(
                &f.reader,
                json!({"operation": "summarize", "block_ids": [2, 6]}),
            )
            .await;

        assert_eq!(body["blocks_sent"], json!([2]));
        assert_eq!(body["blocks_skipped"], json!([6]));
        let sent = body["prompt_sent"].as_str().unwrap();
        assert!(!sent.contains("secret-content"), "{sent}");
        assert!(!sent.contains("Trần Thị Bình"), "{sent}");

        // Chủ trang thì thấy cả hai phần, nên ngữ cảnh không bị cắt vì lý do khác.
        let full = f
            .suggest(
                &f.owner,
                json!({"operation": "summarize", "block_ids": [2, 6]}),
            )
            .await;
        assert_eq!(full["blocks_sent"], json!([2, 6]));
    })
    .await;
}

#[tokio::test]
async fn ai_in_page_writing__mo_hinh_qua_thoi_gian_cho() {
    support::with_database(|db| async move {
        let f = Fixture::with_provider(db, Arc::new(SlowProvider), Duration::from_millis(50)).await;
        let before = f.blocks(&f.editor).await;

        let (status, body) = f
            .call(
                "/api/pages/1/ai/suggestions",
                &f.editor,
                json!({"operation": "summarize", "block_ids": [2, 3]}),
            )
            .await;

        assert_eq!(status, StatusCode::GATEWAY_TIMEOUT, "{body}");
        let message = body["error"].as_str().unwrap();
        assert!(message.contains("không trả lời"), "{message}");
        assert!(
            message.contains("nội dung trang không thay đổi"),
            "{message}"
        );
        // Nội dung trang không đổi.
        assert_eq!(f.blocks(&f.editor).await, before);
    })
    .await;
}

/// Bất biến của đợt này, không phải một tình huống trong đặc tả: bảng ánh xạ chỗ giữ
/// sống trong bộ nhớ của phiên và chết cùng phiên. Bài kiểm quét **mọi cột văn bản của
/// mọi bảng** trong schema sau một lần gọi có định danh, và fail nếu tìm thấy thứ chỉ một
/// bảng ánh xạ bị ghi xuống đĩa mới tạo ra: một chỗ giữ nằm cùng ô với giá trị gốc của nó.
#[tokio::test]
async fn the_placeholder_vault_never_reaches_postgres() {
    support::with_database(|db| async move {
        let f = Fixture::fake(db.clone()).await;
        let block: i64 = sqlx::query_scalar(
            "INSERT INTO page_blocks(page_id,content) VALUES (1,$1) RETURNING id",
        )
        .bind("Liên hệ Nguyễn Văn An qua số 0912345678. Gấp.")
        .fetch_one(&db)
        .await
        .unwrap();
        let body = f
            .suggest(
                &f.editor,
                json!({"operation": "summarize", "block_ids": [block]}),
            )
            .await;
        let id = body["id"].as_i64().unwrap();
        f.call(
            &format!("/api/pages/1/ai/suggestions/{id}/accept"),
            &f.editor,
            Value::Null,
        )
        .await;

        let columns: Vec<(String, String)> = sqlx::query_as(
            "SELECT table_name::text, column_name::text FROM information_schema.columns
             WHERE table_schema = current_schema() AND data_type IN ('text','character varying')",
        )
        .fetch_all(&db)
        .await
        .unwrap();
        assert!(
            !columns.is_empty(),
            "không tìm thấy cột văn bản nào để quét"
        );

        for (table, column) in columns {
            let values: Vec<String> = sqlx::query_scalar(&format!(
                "SELECT {column}::text FROM {table} WHERE {column} IS NOT NULL"
            ))
            .fetch_all(&db)
            .await
            .unwrap();
            for value in values {
                // Một bảng ánh xạ bị ghi xuống đĩa nhìn như "[SDT_1] -> 0912345678": chỗ
                // giữ và giá trị gốc nằm cạnh nhau trong cùng một ô.
                let has_placeholder = value.contains("[SDT_") || value.contains("[TEN_");
                let has_secret = value.contains("0912345678") || value.contains("Nguyễn Văn An");
                assert!(
                    !(has_placeholder && has_secret),
                    "bảng ánh xạ chỗ giữ đã bị ghi vào {table}.{column}: {value}"
                );
            }
        }
    })
    .await;
}
