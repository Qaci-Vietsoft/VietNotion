#![allow(non_snake_case)]
//! Nhật ký kiểm toán (NOT-20.1): ai xem, sửa, chia sẻ, xuất trang nào và lúc nào.

#[path = "support/databases.rs"]
mod harness;
mod support;

use axum::http::StatusCode;
use harness::{Harness, OWNER, VIEWER};
use serde_json::{json, Value};

const OUTSIDER: i64 = 3;

async fn setup(pool: sqlx::PgPool) -> Harness {
    let api = Harness::new(pool).await;
    sqlx::query("INSERT INTO users(subject) VALUES ('nguoi-ngoai')").execute(&api.pool).await.unwrap();
    api
}

async fn events(api: &Harness, query: &str) -> Vec<Value> {
    let (code, body) = api.get(&format!("/api/workspaces/1/audit{query}"), OWNER).await;
    assert_eq!(code, StatusCode::OK, "{body}");
    body["events"].as_array().unwrap().clone()
}

fn count(events: &[Value], action: &str) -> usize {
    events.iter().filter(|e| e["action"] == action).count()
}

#[tokio::test]
async fn audit__ghi_xem_sua_chia_se_xuat_va_gop_cac_lan_lien_tiep() {
    support::with_database(|pool| async move {
        let api = setup(pool).await;
        // Người dùng 2 mở trang hai lần liên tiếp: chỉ một dòng "xem".
        for _ in 0..2 {
            assert!(api.get("/api/pages/1/content", VIEWER).await.0.is_success());
        }
        // Sửa tiêu đề, chia sẻ cho người dùng 3 (phải là thành viên không gian), xuất Markdown.
        sqlx::query("INSERT INTO workspace_members VALUES (1, 3, 'member')").execute(&api.pool).await.unwrap();
        assert!(api.patch("/api/pages/1/title", OWNER, json!({"title": "Kế hoạch Q1"})).await.0.is_success());
        let (code, body) = api
            .send_put("/api/pages/1/permissions/3", OWNER, json!("viewer"))
            .await;
        assert!(code.is_success(), "{code} {body}");
        assert!(api.get_raw("/api/pages/1/markdown", OWNER).await.0.is_success());

        let all = events(&api, "").await;
        assert_eq!(count(&all, "view"), 1, "hai lần xem liên tiếp gộp thành một: {all:?}");
        let view = all.iter().find(|e| e["action"] == "view").unwrap();
        assert_eq!(view["actor_id"], VIEWER);
        assert_eq!(view["page_id"], 1);
        assert_eq!(count(&all, "rename"), 1);
        let share = all.iter().find(|e| e["action"] == "share").unwrap();
        assert_eq!(share["detail"]["user"], 3);
        assert_eq!(share["detail"]["change"], "grant");
        assert_eq!(count(&all, "export"), 1);
        // Tên trang lúc đó được giữ, và sự kiện mới nhất đứng đầu.
        assert_eq!(all[0]["action"], "export");
        assert_eq!(all[0]["page_title"], "Kế hoạch Q1");
    })
    .await;
}

#[tokio::test]
async fn audit__chi_quan_tri_vien_xem_duoc_nguoi_ngoai_khong_biet_khong_gian() {
    support::with_database(|pool| async move {
        let api = setup(pool).await;
        let (member, _) = api.get("/api/workspaces/1/audit", VIEWER).await;
        assert_eq!(member, StatusCode::FORBIDDEN);
        let (outsider, _) = api.get("/api/workspaces/1/audit", OUTSIDER).await;
        assert_eq!(outsider, StatusCode::NOT_FOUND);
        let (csv_member, ..) = api.get_raw("/api/workspaces/1/audit/export", VIEWER).await;
        assert_eq!(csv_member, StatusCode::FORBIDDEN);
        // Việc đọc nhật ký không tự ghi vào nhật ký.
        assert!(events(&api, "").await.is_empty());
    })
    .await;
}

#[tokio::test]
async fn audit__chi_ghi_them_khong_sua_khong_xoa() {
    support::with_database(|pool| async move {
        let api = setup(pool).await;
        assert!(api.get("/api/pages/1/content", OWNER).await.0.is_success());
        let update = sqlx::query("UPDATE audit_events SET action = 'x'").execute(&api.pool).await;
        let delete = sqlx::query("DELETE FROM audit_events").execute(&api.pool).await;
        assert!(update.unwrap_err().to_string().contains("chỉ được ghi thêm"));
        assert!(delete.unwrap_err().to_string().contains("chỉ được ghi thêm"));
        assert_eq!(events(&api, "").await.len(), 1);
    })
    .await;
}

#[tokio::test]
async fn audit__loc_phan_trang_va_giu_ten_trang_sau_khi_xoa_han() {
    support::with_database(|pool| async move {
        let api = setup(pool).await;
        let created = api
            .post("/api/workspaces/1/pages", OWNER, json!({"title": "Nháp cần xoá"}))
            .await
            .1;
        let page = created["id"].as_i64().unwrap();
        assert!(api.patch(&format!("/api/pages/{page}/title"), OWNER, json!({"title": "Nháp 2"})).await.0.is_success());
        assert!(api.delete(&format!("/api/pages/{page}/trash"), OWNER).await.0.is_success());
        assert!(api.delete(&format!("/api/pages/{page}/purge"), OWNER).await.0.is_success());

        // Sự kiện tạo mang mã trang mới; trang đã xoá hẳn mà nhật ký vẫn đọc được tên.
        let all = events(&api, &format!("?page={page}")).await;
        let actions: Vec<&str> = all.iter().map(|e| e["action"].as_str().unwrap()).collect();
        assert_eq!(actions, ["purge", "trash", "rename", "create"], "{all:?}");
        assert!(all.iter().all(|e| e["page_id"] == page));
        assert_eq!(all[0]["page_title"], "Nháp 2");
        // Lọc theo hành động và người; phân trang bằng `before`.
        assert_eq!(events(&api, "?action=trash").await.len(), 1);
        assert_eq!(events(&api, &format!("?actor={VIEWER}")).await.len(), 0);
        let (_, first) = api.get("/api/workspaces/1/audit?limit=2", OWNER).await;
        assert_eq!(first["events"].as_array().unwrap().len(), 2);
        let next = first["next_before"].as_i64().unwrap();
        let rest = events(&api, &format!("?before={next}")).await;
        assert_eq!(rest.len(), 2);
        assert!(rest.iter().all(|e| e["id"].as_i64().unwrap() < next));
    })
    .await;
}

#[tokio::test]
async fn audit__xuat_csv_khong_cho_ten_trang_thanh_cong_thuc_bang_tinh() {
    support::with_database(|pool| async move {
        let api = setup(pool).await;
        assert!(api.patch("/api/pages/1/title", OWNER, json!({"title": "=HYPERLINK(\"http://x\")"})).await.0.is_success());
        let (code, kind, body) = api.get_raw("/api/workspaces/1/audit/export", OWNER).await;
        assert_eq!(code, StatusCode::OK);
        assert!(kind.starts_with("text/csv"));
        assert!(body.contains("Thời điểm (UTC)"));
        assert!(body.contains("\"'=HYPERLINK("), "{body}");
        assert!(!body.contains(",\"=HYPERLINK"), "ô bắt đầu bằng = sẽ chạy trong Excel");
    })
    .await;
}
