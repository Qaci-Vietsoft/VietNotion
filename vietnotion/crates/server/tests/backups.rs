#![allow(non_snake_case)]
//! Sao lưu và phục hồi cả không gian (NOT-20.3).

#[path = "support/databases.rs"]
mod harness;
mod support;

use axum::http::{Method, StatusCode};
use harness::{Harness, OWNER, VIEWER};
use serde_json::{json, Value};

async fn world(pool: sqlx::PgPool) -> Harness {
    let api = Harness::new(pool).await;
    sqlx::raw_sql(
        "INSERT INTO users(subject) VALUES ('nguoi-ngoai');
         INSERT INTO pages(workspace_id, title, created_by) VALUES (1, 'Khách', 1), (1, 'Quy chế', 1), (1, 'Đã xoá', 1);
         UPDATE pages SET deleted_at = now(), trash_root_id = 4 WHERE id = 4;
         INSERT INTO page_blocks (page_id, content, block_type, position) VALUES (3, 'Mục 1', 'heading', 1);
         INSERT INTO page_blocks (page_id, content, block_type, position, parent_block_id)
              VALUES (3, 'Con của mục 1', 'paragraph', 2, (SELECT max(id) FROM page_blocks));
         INSERT INTO page_blocks (page_id, content) VALUES (4, 'nội dung trang đã xoá');",
    )
    .execute(&api.pool)
    .await
    .unwrap();
    api
}

async fn backups(api: &Harness, user: i64) -> Vec<Value> {
    let (code, body) = api.get("/api/workspaces/1/backups", user).await;
    assert_eq!(code, StatusCode::OK, "{body}");
    body["backups"].as_array().unwrap().clone()
}

async fn titles(api: &Harness) -> Vec<String> {
    let rows: Vec<(String,)> = sqlx::query_as("SELECT title FROM pages WHERE workspace_id = 1 AND deleted_at IS NULL ORDER BY id")
        .fetch_all(&api.pool)
        .await
        .unwrap();
    rows.into_iter().map(|r| r.0).collect()
}

#[tokio::test]
async fn backups__chi_quan_tri_vien_tao_xem_xoa_va_phuc_hoi() {
    support::with_database(|pool| async move {
        let api = world(pool).await;
        assert_eq!(api.get("/api/workspaces/1/backups", VIEWER).await.0, StatusCode::FORBIDDEN);
        assert_eq!(api.get("/api/workspaces/1/backups", 3).await.0, StatusCode::NOT_FOUND);
        assert_eq!(api.post("/api/workspaces/1/backups", VIEWER, json!({})).await.0, StatusCode::FORBIDDEN);
        assert_eq!(api.post("/api/workspaces/1/backups/1/restore", VIEWER, json!({})).await.0, StatusCode::FORBIDDEN);
        assert!(backups(&api, OWNER).await.is_empty());

        let (code, made) = api.post("/api/workspaces/1/backups", OWNER, json!({"label": "Trước khi dọn dẹp"})).await;
        assert_eq!(code, StatusCode::OK, "{made}");
        assert_eq!(made["page_count"], 3, "trang đã xoá không vào bản sao lưu: {made}");
        let list = backups(&api, OWNER).await;
        assert_eq!(list.len(), 1);
        assert_eq!(list[0]["label"], "Trước khi dọn dẹp");
        // Tải về được dưới dạng JSON để cất ngoài hệ thống.
        let (code, kind, body) = api.get_raw("/api/workspaces/1/backups/1/download", OWNER).await;
        assert_eq!(code, StatusCode::OK);
        assert!(kind.starts_with("application/json"));
        assert!(body.contains("Quy chế") && !body.contains("nội dung trang đã xoá"));

        assert_eq!(api.delete("/api/workspaces/1/backups/1", VIEWER).await.0, StatusCode::FORBIDDEN);
        assert_eq!(api.delete("/api/workspaces/1/backups/1", OWNER).await.0, StatusCode::OK);
        assert!(backups(&api, OWNER).await.is_empty());
    })
    .await;
}

#[tokio::test]
async fn backups__phuc_hoi_dung_lai_cay_trang_va_khoi_long_nhau_khong_ghi_de_gi() {
    support::with_database(|pool| async move {
        let api = world(pool).await;
        api.post("/api/workspaces/1/backups", OWNER, json!({})).await;
        // Sau sao lưu: sửa và xoá dữ liệu "nhầm".
        sqlx::raw_sql("UPDATE pages SET title = 'Quy chế (đã bị sửa nhầm)' WHERE id = 3; DELETE FROM page_blocks WHERE page_id = 3;")
            .execute(&api.pool)
            .await
            .unwrap();
        let before = titles(&api).await;

        let (code, restored) = api.post("/api/workspaces/1/backups/1/restore", OWNER, json!({})).await;
        assert_eq!(code, StatusCode::OK, "{restored}");
        assert_eq!(restored["pages_restored"], 3);
        let root = restored["root_page"].as_i64().unwrap();

        // Không ghi đè: mọi trang cũ còn nguyên (kể cả chỗ sửa nhầm), cộng thêm trang gốc + 3 trang phục hồi.
        let after = titles(&api).await;
        assert_eq!(&after[..before.len()], &before[..]);
        assert_eq!(after.len(), before.len() + 4);
        assert!(after.iter().any(|t| t.starts_with("Phục hồi: bản sao lưu")));

        // Trang "Quy chế" phục hồi mang tên và khối cũ, khối con vẫn nằm dưới khối cha mới.
        let (page,): (i64,) = sqlx::query_as("SELECT id FROM pages WHERE parent_id = $1 AND title = 'Quy chế'")
            .bind(root)
            .fetch_one(&api.pool)
            .await
            .unwrap();
        let blocks: Vec<(i64, String, Option<i64>)> =
            sqlx::query_as("SELECT id, content, parent_block_id FROM page_blocks WHERE page_id = $1 ORDER BY position")
                .bind(page)
                .fetch_all(&api.pool)
                .await
                .unwrap();
        assert_eq!(blocks.iter().map(|b| b.1.as_str()).collect::<Vec<_>>(), ["Mục 1", "Con của mục 1"]);
        assert_eq!(blocks[1].2, Some(blocks[0].0));
        // Đọc được bằng chính API trang với mã mới.
        assert_eq!(api.get(&format!("/api/pages/{page}/content"), OWNER).await.0, StatusCode::OK);
    })
    .await;
}

#[tokio::test]
async fn backups__phuc_hoi_bang_du_lieu_voi_quan_he_tong_hop_cong_thuc_va_bo_loc() {
    support::with_database(|pool| async move {
        let api = Harness::new(pool).await;
        sqlx::query("INSERT INTO pages(workspace_id, title, created_by) VALUES (1, 'Khách', 1)").execute(&api.pool).await.unwrap();
        let orders = api.create_table(json!([{"name": "Số lượng", "kind": "number"}, {"name": "Đơn giá", "kind": "number"}])).await;
        let qty = api.column(&orders, "Số lượng").await;
        let price = api.column(&orders, "Đơn giá").await;
        let clients = api.ok(Method::POST, "/api/pages/2/database", OWNER, Some(json!({"columns": [{"name": "Điểm", "kind": "number"}]}))).await;
        let score = api.column(&clients, "Điểm").await;
        let a = api.ok(Method::POST, "/api/databases/2/rows", OWNER, Some(json!({"title": "Công ty A", "cells": {score.to_string(): 10}}))).await["id"].as_i64().unwrap();
        let b = api.ok(Method::POST, "/api/databases/2/rows", OWNER, Some(json!({"title": "Công ty B", "cells": {score.to_string(): 5}}))).await["id"].as_i64().unwrap();
        let link = api.post("/api/databases/1/columns", OWNER, json!({"name": "Khách", "kind": "relation", "config": {"target_table": 2}})).await.1["id"].as_i64().unwrap();
        api.post("/api/databases/1/columns", OWNER, json!({"name": "Tổng điểm", "kind": "rollup", "config": {"relation": link, "target": score, "fn": "sum"}})).await;
        api.post("/api/databases/1/columns", OWNER, json!({"name": "Thành tiền", "kind": "formula", "config": {"expr": "prop(\"Số lượng\") * prop(\"Đơn giá\")"}})).await;
        api.ok(Method::POST, "/api/databases/1/rows", OWNER, Some(json!({"title": "Đơn 1", "cells": {
            qty.to_string(): 3, price.to_string(): 1000, link.to_string(): [a, b]}}))).await;
        // Chế độ xem có bộ lọc theo cột Số lượng.
        api.ok(Method::PATCH, "/api/databases/1/views/1", OWNER, Some(json!({"filter": {"column": qty, "op": "gt", "value": 1}}))).await;

        api.post("/api/workspaces/1/backups", OWNER, json!({})).await;
        // Sửa dữ liệu gốc sau sao lưu: bản phục hồi phải giữ số liệu lúc sao lưu.
        api.ok(Method::PATCH, &format!("/api/databases/2/rows/{a}"), OWNER, Some(json!({"cells": {score.to_string(): 999}}))).await;
        let (code, restored) = api.post("/api/workspaces/1/backups/1/restore", OWNER, json!({})).await;
        assert_eq!(code, StatusCode::OK, "{restored}");
        let root = restored["root_page"].as_i64().unwrap();

        let (orders2,): (i64,) = sqlx::query_as("SELECT id FROM pages WHERE parent_id = $1 AND title = 'Công việc'").bind(root).fetch_one(&api.pool).await.unwrap();
        let table = api.get(&format!("/api/databases/{orders2}"), OWNER).await.1;
        let names: Vec<&str> = table["columns"].as_array().unwrap().iter().map(|c| c["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["Số lượng", "Đơn giá", "Khách", "Tổng điểm", "Thành tiền"]);
        let view = table["views"][0]["id"].as_i64().unwrap();
        // Bộ lọc trỏ đúng cột mới (không còn trỏ cột của bảng gốc).
        let new_qty = api.column(&table, "Số lượng").await;
        assert_eq!(table["views"][0]["filter"]["column"], new_qty);
        assert_ne!(new_qty, qty);

        let rows = api.get(&format!("/api/databases/{orders2}/views/{view}/rows"), OWNER).await;
        assert_eq!(rows.0, StatusCode::OK, "{}", rows.1);
        let row = &rows.1["rows"][0];
        let cell = |name: &str| row["cells"][api_col(&table, name).to_string()].clone();
        assert_eq!(cell("Thành tiền"), json!(3000.0));
        // Quan hệ trỏ tới các hàng khách PHỤC HỒI (mã mới) và tổng hợp ra số lúc sao lưu (10 + 5), không phải 999 + 5.
        assert_eq!(cell("Tổng điểm"), json!(15.0));
        let linked: Vec<i64> = cell("Khách").as_array().unwrap().iter().map(|i| i["id"].as_i64().unwrap()).collect();
        assert_eq!(linked.len(), 2);
        assert!(!linked.contains(&a) && !linked.contains(&b), "phải trỏ tới hàng đã phục hồi, không phải hàng gốc");
    })
    .await;
}

fn api_col(table: &Value, name: &str) -> i64 {
    table["columns"].as_array().unwrap().iter().find(|c| c["name"] == name).unwrap()["id"].as_i64().unwrap()
}

#[tokio::test]
async fn backups__gioi_han_so_ban_sao_luu() {
    support::with_database(|pool| async move {
        let api = Harness::new(pool).await;
        for n in 0..20 {
            let (code, body) = api.post("/api/workspaces/1/backups", OWNER, json!({})).await;
            assert_eq!(code, StatusCode::OK, "lần {n}: {body}");
        }
        let (code, _) = api.post("/api/workspaces/1/backups", OWNER, json!({})).await;
        assert_eq!(code, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(backups(&api, OWNER).await.len(), 20);
    })
    .await;
}
