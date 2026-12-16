#![allow(non_snake_case)]
//! Cột quan hệ, tổng hợp và công thức (NOT-07.2) trên PostgreSQL thật.
//!
//! Điều quan trọng nhất là quyền: tổng hợp không được lộ số liệu của hàng mà người đọc không xem được.

#[path = "support/databases.rs"]
mod harness;
mod support;

use axum::http::{Method, StatusCode};
use harness::{Harness, OWNER, VIEWER};
use serde_json::{json, Value};

struct World {
    api: Harness,
    qty: i64,
    price: i64,
    link: i64,
    total_score: i64,
    amount: i64,
    orders: i64,
    clients: i64,
    score: i64,
    r1: i64,
    r2: i64,
}

async fn column(api: &Harness, table: i64, body: Value) -> (StatusCode, Value) {
    api.post(&format!("/api/databases/{table}/columns"), OWNER, body).await
}

async fn world(pool: sqlx::PgPool) -> World {
    let api = Harness::new(pool).await;
    // Trang 2 là bảng "Khách": người dùng 2 KHÔNG có quyền xem.
    sqlx::raw_sql("INSERT INTO pages(workspace_id, title, created_by) VALUES (1, 'Khách', 1);
             UPDATE pages SET member_role = NULL;")
        .execute(&api.pool)
        .await
        .unwrap();
    let orders = api
        .create_table(json!([{"name": "Số lượng", "kind": "number"}, {"name": "Đơn giá", "kind": "number"}]))
        .await;
    let qty = api.column(&orders, "Số lượng").await;
    let price = api.column(&orders, "Đơn giá").await;
    let clients = api
        .ok(Method::POST, "/api/pages/2/database", OWNER, Some(json!({"columns": [{"name": "Điểm", "kind": "number"}]})))
        .await;
    let score = api.column(&clients, "Điểm").await;
    let mut ids = Vec::new();
    for (title, points) in [("Công ty A", 10), ("Công ty B", 5)] {
        let row = api
            .ok(Method::POST, "/api/databases/2/rows", OWNER, Some(json!({"title": title, "cells": {score.to_string(): points}})))
            .await;
        ids.push(row["id"].as_i64().unwrap());
    }
    let (code, link) = column(&api, 1, json!({"name": "Khách", "kind": "relation", "config": {"target_table": 2}})).await;
    assert_eq!(code, StatusCode::OK, "{link}");
    let link = link["id"].as_i64().unwrap();
    let (code, total) = column(
        &api, 1,
        json!({"name": "Tổng điểm", "kind": "rollup", "config": {"relation": link, "target": score, "fn": "sum"}}),
    ).await;
    assert_eq!(code, StatusCode::OK, "{total}");
    let (code, amount) = column(
        &api, 1,
        json!({"name": "Thành tiền", "kind": "formula", "config": {"expr": "prop(\"Số lượng\") * prop(\"Đơn giá\")"}}),
    ).await;
    assert_eq!(code, StatusCode::OK, "{amount}");
    World {
        api, qty, price, link,
        total_score: total["id"].as_i64().unwrap(),
        amount: amount["id"].as_i64().unwrap(),
        orders: 1, clients: 2, score, r1: ids[0], r2: ids[1],
    }
}

async fn first_row(w: &World, user: i64) -> Value {
    let table = w.api.get(&format!("/api/databases/{}", w.orders), user).await.1;
    let view = table["views"][0]["id"].as_i64().unwrap();
    let rows = w.api.get(&format!("/api/databases/{}/views/{view}/rows", w.orders), user).await;
    assert_eq!(rows.0, StatusCode::OK, "{}", rows.1);
    rows.1["rows"][0].clone()
}

#[tokio::test]
async fn databases_computed__quan_he_tong_hop_va_cong_thuc() {
    support::with_database(|pool| async move {
        let w = world(pool).await;
        let order = w.api.ok(
            Method::POST, "/api/databases/1/rows", OWNER,
            Some(json!({"title": "Đơn 1", "cells": {
                w.qty.to_string(): 3, w.price.to_string(): 1000, w.link.to_string(): [w.r1, w.r2],
            }})),
        ).await;
        let cells = &order["cells"];
        // Quan hệ trả về mã và tên hàng; tổng hợp cộng điểm; công thức nhân.
        let linked = cells[w.link.to_string()].as_array().unwrap();
        assert_eq!(linked.len(), 2);
        assert!(linked.iter().any(|item| item["title"] == "Công ty A" && item["id"] == w.r1));
        assert_eq!(cells[w.total_score.to_string()], json!(15.0));
        assert_eq!(cells[w.amount.to_string()], json!(3000.0));

        // Sửa số lượng thì công thức đổi theo ngay (không lưu, tính lúc đọc).
        let row_id = order["id"].as_i64().unwrap();
        let updated = w.api.ok(
            Method::PATCH, &format!("/api/databases/1/rows/{row_id}"), OWNER,
            Some(json!({"cells": {w.qty.to_string(): 5}})),
        ).await;
        assert_eq!(updated["cells"][w.amount.to_string()], json!(5000.0));
        // Điểm của hàng liên kết đổi thì tổng hợp đổi theo.
        w.api.ok(
            Method::PATCH, &format!("/api/databases/{}/rows/{}", w.clients, w.r2), OWNER,
            Some(json!({"cells": {w.score.to_string(): 7}})),
        ).await;
        assert_eq!(first_row(&w, OWNER).await["cells"][w.total_score.to_string()], json!(17.0));
    }).await;
}

#[tokio::test]
async fn databases_computed__tong_hop_khong_lo_hang_ngoai_quyen() {
    support::with_database(|pool| async move {
        let w = world(pool).await;
        w.api.ok(
            Method::POST, "/api/databases/1/rows", OWNER,
            Some(json!({"title": "Đơn 1", "cells": {w.link.to_string(): [w.r1, w.r2]}})),
        ).await;
        // Người dùng 2 sửa được bảng Đơn hàng nhưng không xem được bảng Khách.
        let row = first_row(&w, VIEWER).await;
        assert_eq!(row["cells"][w.link.to_string()], json!([]), "không thấy hàng liên kết ngoài quyền");
        assert_eq!(row["cells"][w.total_score.to_string()], json!(0.0), "tổng hợp không tính hàng ngoài quyền");
        // Tổng rỗng là +0, không phải -0 (JSON "-0.0" hiện ra trong giao diện).
        assert!(!row["cells"][w.total_score.to_string()].to_string().starts_with('-'));
        // Và không liên kết được tới hàng mình không xem được.
        let (code, detail) = w.api.post(
            "/api/databases/1/rows", VIEWER,
            json!({"title": "Đơn 2", "cells": {w.link.to_string(): [w.r1]}}),
        ).await;
        assert_eq!(code, StatusCode::BAD_REQUEST);
        assert_eq!(detail["error"], "relation_row_unavailable");
    }).await;
}

#[tokio::test]
async fn databases_computed__tu_choi_dung_cho() {
    support::with_database(|pool| async move {
        let w = world(pool).await;
        // Hàng của chính bảng này không phải hàng của bảng đích.
        let own = w.api.ok(Method::POST, "/api/databases/1/rows", OWNER, Some(json!({"title": "x"}))).await;
        let (code, detail) = w.api.post(
            "/api/databases/1/rows", OWNER,
            json!({"cells": {w.link.to_string(): [own["id"]]}}),
        ).await;
        assert_eq!((code, detail["error"].as_str()), (StatusCode::BAD_REQUEST, Some("relation_row_unavailable")));
        // Cột tính không ghi được.
        let (code, detail) = w.api.post(
            "/api/databases/1/rows", OWNER,
            json!({"cells": {w.amount.to_string(): 1}}),
        ).await;
        assert_eq!((code, detail["error"].as_str()), (StatusCode::BAD_REQUEST, Some("wrong_type")));
        // Không lọc / sắp theo cột tính.
        let (code, detail) = w.api.patch(
            "/api/databases/1/views/1", OWNER,
            json!({"sorts": [{"column": w.amount}]}),
        ).await;
        assert_eq!((code, detail["error"].as_str()), (StatusCode::BAD_REQUEST, Some("column_not_sortable")));
        let (code, detail) = w.api.patch(
            "/api/databases/1/views/1", OWNER,
            json!({"filter": {"column": w.total_score, "op": "eq", "value": 1}}),
        ).await;
        assert_eq!(code, StatusCode::BAD_REQUEST);
        let view = w.api.get("/api/databases/1/views/1/rows", OWNER).await;
        assert_eq!(view.0, StatusCode::OK, "{detail} {}", view.1);
        // Công thức sai cú pháp, trỏ cột không có, đọc công thức khác.
        for (expr, error) in [
            ("1 +", "bad_formula"),
            ("prop(\"Không có\")", "formula_unknown_column"),
            ("prop(\"Thành tiền\") + 1", "formula_cannot_read_formula"),
        ] {
            let (code, detail) = column(&w.api, 1, json!({"name": "F", "kind": "formula", "config": {"expr": expr}})).await;
            assert_eq!((code, detail["error"].as_str()), (StatusCode::BAD_REQUEST, Some(error)), "{expr}");
        }
        // Tổng hợp trên cột chữ không hợp lệ.
        let (code, detail) = column(
            &w.api, 1,
            json!({"name": "R", "kind": "rollup", "config": {"relation": w.link, "target": w.score, "fn": "sum"}}),
        ).await;
        assert_eq!(code, StatusCode::OK, "{detail}");
        let (code, detail) = w.api.patch(
            &format!("/api/databases/1/columns/{}", w.link), OWNER, json!({"kind": "text"}),
        ).await;
        assert_eq!((code, detail["error"].as_str()), (StatusCode::BAD_REQUEST, Some("kind_change_unsupported")));
        let _ = w.clients;
    }).await;
}

#[tokio::test]
async fn databases_computed__loi_cong_thuc_hien_tai_o_khong_lam_hong_bang() {
    support::with_database(|pool| async move {
        let w = world(pool).await;
        w.api.ok(Method::POST, "/api/databases/1/rows", OWNER, Some(json!({"cells": {w.qty.to_string(): 1, w.price.to_string(): 0}}))).await;
        w.api.ok(
            Method::PATCH, &format!("/api/databases/1/columns/{}", w.amount), OWNER,
            Some(json!({"config": {"expr": "prop(\"Số lượng\") / prop(\"Đơn giá\")"}})),
        ).await;
        let row = first_row(&w, OWNER).await;
        assert!(row["cells"][w.amount.to_string()]["error"].as_str().unwrap().contains("chia cho 0"));
        // Các ô khác của hàng vẫn đọc được.
        assert_eq!(row["cells"][w.qty.to_string()], json!(1));
        let _ = w.orders;
    }).await;
}

#[tokio::test]
async fn databases_computed__viec_con_va_phu_thuoc_bang_quan_he_ve_chinh_bang() {
    support::with_database(|pool| async move {
        let api = Harness::new(pool).await;
        let table = api.create_table(json!([{"name": "Trạng thái", "kind": "select"}])).await;
        let _ = table;
        // Quan hệ trỏ về chính bảng này: "Việc con" và "Phụ thuộc vào" không cần cơ chế riêng.
        let (code, sub) = column(&api, 1, json!({"name": "Việc con", "kind": "relation", "config": {"target_table": 1}})).await;
        assert_eq!(code, StatusCode::OK, "{sub}");
        let sub = sub["id"].as_i64().unwrap();
        let (code, count) = column(&api, 1, json!({"name": "Số việc con", "kind": "rollup", "config": {"relation": sub, "fn": "count"}})).await;
        assert_eq!(code, StatusCode::OK, "{count}");
        let count = count["id"].as_i64().unwrap();
        let child1 = api.add_titled_row("Soạn đề cương", json!({})).await;
        let child2 = api.add_titled_row("Viết bản nháp", json!({})).await;
        let parent = api.add_titled_row("Làm bài báo", json!({sub.to_string(): [child1, child2]})).await;
        let row = api.ok(Method::GET, &format!("/api/databases/1/rows/{parent}"), OWNER, None).await;
        assert_eq!(row["cells"][count.to_string()], json!(2));
        assert_eq!(row["cells"][sub.to_string()].as_array().unwrap().len(), 2);
        // Một hàng không tự liên kết được tới chính nó như việc con vô hạn: cho phép ghi nhưng không lặp vô hạn khi đọc.
        let looped = api
            .ok(Method::PATCH, &format!("/api/databases/1/rows/{parent}"), OWNER, Some(json!({"cells": {sub.to_string(): [parent]}})))
            .await;
        assert_eq!(looped["cells"][count.to_string()], json!(1));
    }).await;
}
