#![allow(non_snake_case)]
//! Cột Người phụ trách của bảng dữ liệu (T05): chọn thành viên, lọc "là tôi", nhóm kanban theo
//! người, thông báo khi được giao.

#[path = "support/databases.rs"]
mod harness;
mod support;

use axum::http::{Method, StatusCode};
use harness::{Harness, OWNER, VIEWER};
use serde_json::{json, Value};

struct W {
    api: Harness,
    person: i64,
    status: i64,
}

async fn world(pool: sqlx::PgPool) -> W {
    let api = Harness::new(pool).await;
    // Người thứ ba không thuộc không gian.
    sqlx::query("INSERT INTO users(subject) VALUES ('nguoi-la')").execute(&api.pool).await.unwrap();
    let table = api
        .create_table(json!([{"name": "Phụ trách", "kind": "person"}, {"name": "Trạng thái", "kind": "select"}]))
        .await;
    let person = api.column(&table, "Phụ trách").await;
    let status = api.column(&table, "Trạng thái").await;
    W { api, person, status }
}

async fn row(w: &W, title: &str, cells: Value) -> (StatusCode, Value) {
    w.api.post("/api/databases/1/rows", OWNER, json!({"title": title, "cells": cells})).await
}

async fn rows_of(w: &W, view: i64, user: i64) -> Value {
    w.api.get(&format!("/api/databases/1/views/{view}/rows"), user).await.1
}

async fn inbox(w: &W, user: i64) -> Vec<Value> {
    vietnotion_server::collab::deliver_pending(&w.api.pool).await.unwrap();
    w.api.get("/api/notifications", user).await.1["notifications"].as_array().unwrap().clone()
}

async fn view_with(w: &W, body: Value) -> i64 {
    let (code, made) = w.api.post("/api/databases/1/views", OWNER, body).await;
    assert_eq!(code, StatusCode::OK, "{made}");
    made["id"].as_i64().unwrap()
}

#[tokio::test]
async fn person__chi_nhan_mang_ma_thanh_vien_khong_trung() {
    support::with_database(|pool| async move {
        let w = world(pool).await;
        let p = w.person.to_string();
        assert_eq!(row(&w, "Một người", json!({&p: [OWNER]})).await.0, StatusCode::OK);
        assert_eq!(row(&w, "Hai người", json!({&p: [OWNER, VIEWER]})).await.0, StatusCode::OK);
        for bad in [json!("An"), json!([OWNER, OWNER]), json!([0]), json!(["x"])] {
            let (code, body) = row(&w, "Sai", json!({&p: bad})).await;
            assert_eq!(code, StatusCode::BAD_REQUEST, "{bad}: {body}");
            assert_eq!(body["error"], "wrong_type");
        }
        // Mã 3 có thật nhưng không thuộc không gian.
        let (code, body) = row(&w, "Người ngoài", json!({&p: [3]})).await;
        assert!(code.is_client_error(), "{code} {body}");
        assert_eq!(body["error"], "person_not_member");
        // Cột Người không đổi kiểu qua lại và không sắp xếp được.
        let (code, _) = w.api.patch(&format!("/api/databases/1/columns/{}", w.person), OWNER, json!({"kind": "text"})).await;
        assert!(code.is_client_error());
        let (code, body) = w.api.post("/api/databases/1/views", OWNER, json!({"kind": "table", "sorts": [{"column": w.person}]})).await;
        assert!(code.is_client_error(), "{body}");
    })
    .await;
}

#[tokio::test]
async fn person__loc_la_toi_theo_nguoi_dang_xem_o_moi_kieu_xem() {
    support::with_database(|pool| async move {
        let w = world(pool).await;
        let p = w.person.to_string();
        row(&w, "Của chủ", json!({&p: [OWNER]})).await;
        row(&w, "Của khách", json!({&p: [VIEWER]})).await;
        row(&w, "Của cả hai", json!({&p: [OWNER, VIEWER]})).await;
        row(&w, "Chưa giao", json!({})).await;
        let filter = json!({"all": [{"column": w.person, "op": "eq", "value": "me"}]});
        let titles = |v: &Value| -> Vec<String> {
            let mut t: Vec<String> = v["rows"].as_array().unwrap().iter().map(|r| r["title"].as_str().unwrap().to_string()).collect();
            t.sort();
            t
        };
        // Cùng một chế độ xem (bộ lọc lưu chung), mỗi người thấy việc của chính mình.
        for (kind, extra) in [("table", json!({})), ("kanban", json!({"group_by": w.status})), ("list", json!({})), ("gallery", json!({}))] {
            let mut body = json!({"kind": kind, "filter": filter});
            body.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
            let view = view_with(&w, body).await;
            assert_eq!(titles(&rows_of(&w, view, OWNER).await), ["Của chủ", "Của cả hai"], "{kind}");
            assert_eq!(titles(&rows_of(&w, view, VIEWER).await), ["Của cả hai", "Của khách"], "{kind}");
        }
        // "Không là tôi" gồm cả việc chưa giao.
        let not_me = view_with(&w, json!({"kind": "table", "filter": {"column": w.person, "op": "ne", "value": "me"}})).await;
        assert_eq!(titles(&rows_of(&w, not_me, OWNER).await), ["Chưa giao", "Của khách"]);
        // Lọc theo mã người cụ thể và "trống".
        let by_id = view_with(&w, json!({"kind": "table", "filter": {"column": w.person, "op": "eq", "value": VIEWER}})).await;
        assert_eq!(titles(&rows_of(&w, by_id, OWNER).await), ["Của cả hai", "Của khách"]);
        let empty = view_with(&w, json!({"kind": "table", "filter": {"column": w.person, "op": "is_empty"}})).await;
        assert_eq!(titles(&rows_of(&w, empty, OWNER).await), ["Chưa giao"]);
        // Giá trị lạ bị từ chối khi đọc.
        let bad = view_with(&w, json!({"kind": "table", "filter": {"column": w.person, "op": "eq", "value": "ai-do"}})).await;
        assert!(rows_of(&w, bad, OWNER).await.get("rows").is_none());
    })
    .await;
}

#[tokio::test]
async fn person__kanban_nhom_theo_nguoi_va_keo_the_doi_nguoi() {
    support::with_database(|pool| async move {
        let w = world(pool).await;
        let p = w.person.to_string();
        let both = row(&w, "Của cả hai", json!({&p: [OWNER, VIEWER]})).await.1["id"].as_i64().unwrap();
        row(&w, "Của chủ", json!({&p: [OWNER]})).await;
        row(&w, "Chưa giao", json!({})).await;
        let kanban = view_with(&w, json!({"kind": "kanban", "group_by": w.person})).await;
        let groups = rows_of(&w, kanban, OWNER).await["groups"].clone();
        // Hàng hai người đếm ở cả hai nhóm; hàng chưa giao ở nhóm trống, xếp cuối.
        assert_eq!(groups, json!([{"value": OWNER, "count": 2}, {"value": VIEWER, "count": 1}, {"value": null, "count": 1}]));
        // Kéo thẻ sang cột của người khác: ô thành mảng một người.
        let moved = w.api.patch(&format!("/api/databases/1/rows/{both}"), OWNER, json!({"view": kanban, "group": VIEWER})).await;
        assert_eq!(moved.0, StatusCode::OK, "{}", moved.1);
        assert_eq!(moved.1["cells"][&p], json!([VIEWER]));
        // Xoá ô thì hàng về nhóm "Trống".
        let cleared = w.api.patch(&format!("/api/databases/1/rows/{both}"), OWNER, json!({"cells": {&p: null}})).await;
        assert!(cleared.1["cells"].get(&p).is_none());
        // Thẻ mới tạo trong cột của một người được giao cho người đó.
        let added = w.api.post("/api/databases/1/rows", OWNER, json!({"title": "Mới", "view": kanban, "group": VIEWER})).await;
        assert_eq!(added.1["cells"][&p], json!([VIEWER]));
    })
    .await;
}

#[tokio::test]
async fn person__duoc_giao_thi_co_thong_bao_o_chuong() {
    support::with_database(|pool| async move {
        let w = world(pool).await;
        let p = w.person.to_string();
        // Tự giao cho mình: không báo.
        let own = row(&w, "Việc tự làm", json!({&p: [OWNER]})).await.1["id"].as_i64().unwrap();
        assert!(inbox(&w, OWNER).await.is_empty());
        // Giao cho người khác lúc tạo hàng.
        let task = row(&w, "Soạn đề cương", json!({&p: [VIEWER]})).await.1["id"].as_i64().unwrap();
        let notes = inbox(&w, VIEWER).await;
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0]["message"], "Bạn được giao việc “Soạn đề cương” (Phụ trách)");
        assert_eq!(notes[0]["page_id"], task);
        assert_eq!(notes[0]["author"], "chu");
        // Sửa ô nhưng giữ nguyên người: không báo thêm.
        w.api.patch(&format!("/api/databases/1/rows/{task}"), OWNER, json!({"title": "Soạn đề cương v2"})).await;
        w.api.patch(&format!("/api/databases/1/rows/{task}"), OWNER, json!({"cells": {&p: [VIEWER]}})).await;
        assert_eq!(inbox(&w, VIEWER).await.len(), 1);
        // Thêm người khác vào hàng đã có người: chỉ người mới được báo; người giao cho mình không bị báo.
        w.api.patch(&format!("/api/databases/1/rows/{own}"), OWNER, json!({"cells": {&p: [OWNER, VIEWER]}})).await;
        let notes = inbox(&w, VIEWER).await;
        assert_eq!(notes.len(), 2);
        assert!(inbox(&w, OWNER).await.is_empty());
        // Bỏ rồi giao lại thì báo lại.
        w.api.patch(&format!("/api/databases/1/rows/{task}"), OWNER, json!({"cells": {&p: []}})).await;
        w.api.patch(&format!("/api/databases/1/rows/{task}"), OWNER, json!({"cells": {&p: [VIEWER]}})).await;
        assert_eq!(inbox(&w, VIEWER).await.len(), 3);
        // Người khác (không phải người giao) sửa: người được giao thấy tên người giao thật.
        let (code, _) = w.api.patch(&format!("/api/databases/1/rows/{task}"), VIEWER, json!({"cells": {&p: [OWNER]}})).await;
        assert_eq!(code, StatusCode::OK);
        let notes = inbox(&w, OWNER).await;
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0]["author"], "khach");
        let _ = Method::GET;
    })
    .await;
}
