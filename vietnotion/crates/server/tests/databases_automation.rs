#![allow(non_snake_case)]
//! Tự động hóa bảng dữ liệu (NOT-07.3).

#[path = "support/databases.rs"]
mod harness;
mod support;

use axum::http::{Method, StatusCode};
use harness::{Harness, OWNER, VIEWER};
use serde_json::{json, Value};

struct W {
    api: Harness,
    status: i64,
    worker: i64,
    due: i64,
}

async fn world(pool: sqlx::PgPool) -> W {
    let api = Harness::new(pool).await;
    let table = api
        .create_table(json!([{"name": "Trạng thái", "kind": "select"}, {"name": "Người làm", "kind": "text"}, {"name": "Hạn", "kind": "date"}]))
        .await;
    let status = api.column(&table, "Trạng thái").await;
    let worker = api.column(&table, "Người làm").await;
    let due = api.column(&table, "Hạn").await;
    W { api, status, worker, due }
}

async fn rule(w: &W, body: Value) -> (StatusCode, Value) {
    w.api.post("/api/databases/1/automations", OWNER, body).await
}

async fn row(w: &W, title: &str, cells: Value) -> i64 {
    w.api.ok(Method::POST, "/api/databases/1/rows", OWNER, Some(json!({"title": title, "cells": cells}))).await["id"].as_i64().unwrap()
}

async fn set_status(w: &W, row: i64, value: &str, user: i64) -> Value {
    w.api.ok(Method::PATCH, &format!("/api/databases/1/rows/{row}"), user, Some(json!({"cells": {w.status.to_string(): value}}))).await
}

async fn inbox(w: &W, user: i64) -> Vec<Value> {
    vietnotion_server::collab::deliver_pending(&w.api.pool).await.unwrap();
    w.api.get("/api/notifications", user).await.1["notifications"].as_array().unwrap().clone()
}

fn done_rule(w: &W) -> Value {
    json!({
        "name": "Xong thì giao và báo",
        "trigger": {"type": "cell_changed", "column": w.status, "to": "Xong"},
        "actions": [
            {"type": "set_cell", "column": w.worker, "value": "Bình"},
            {"type": "set_cell", "column": w.due, "value": "{today}"},
            {"type": "notify", "user": VIEWER, "message": "Việc “{tiêu đề}” đã {Trạng thái}"}
        ]
    })
}

#[tokio::test]
async fn automation__doi_trang_thai_thi_giao_viec_va_gui_thong_bao() {
    support::with_database(|pool| async move {
        let w = world(pool).await;
        let (code, made) = rule(&w, done_rule(&w)).await;
        assert_eq!(code, StatusCode::OK, "{made}");
        let id = made["id"].as_i64().unwrap();

        let task = row(&w, "Soạn đề cương", json!({w.status.to_string(): "Mới"})).await;
        // Chưa đổi sang "Xong": luật không chạy.
        assert!(set_status(&w, task, "Đang làm", OWNER).await["cells"].get(w.worker.to_string()).is_none());
        assert!(inbox(&w, VIEWER).await.is_empty());

        let after = set_status(&w, task, "Xong", OWNER).await;
        assert_eq!(after["cells"][w.worker.to_string()], "Bình", "việc phải được giao: {after}");
        let today: String = sqlx::query_scalar("SELECT current_date::text").fetch_one(&w.api.pool).await.unwrap();
        assert_eq!(after["cells"][w.due.to_string()], today);
        let notes = inbox(&w, VIEWER).await;
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0]["message"], "Việc “Soạn đề cương” đã Xong");
        assert_eq!(notes[0]["page_id"], task);
        assert_eq!(notes[0]["author"], "chu", "thông báo nói ai đã đổi trạng thái");

        // Ghi lại đúng "Xong" không phải thay đổi: không chạy lần hai.
        set_status(&w, task, "Xong", OWNER).await;
        assert_eq!(inbox(&w, VIEWER).await.len(), 1);
        let (_, list) = w.api.get("/api/databases/1/automations", OWNER).await;
        assert_eq!(list["automations"][0]["id"], id);
        assert_eq!(list["automations"][0]["run_count"], 1);
    })
    .await;
}

#[tokio::test]
async fn automation__nguoi_lam_thay_doi_khong_tu_nhan_thong_bao_cua_chinh_minh() {
    support::with_database(|pool| async move {
        let w = world(pool).await;
        rule(&w, done_rule(&w)).await;
        let task = row(&w, "Việc A", json!({})).await;
        // Chính người 2 (người nhận) đổi trạng thái: không tự báo cho mình.
        set_status(&w, task, "Xong", VIEWER).await;
        assert!(inbox(&w, VIEWER).await.is_empty());
    })
    .await;
}

#[tokio::test]
async fn automation__bao_cho_nguoi_co_ten_trong_cot_va_chay_khi_tao_hang() {
    support::with_database(|pool| async move {
        let w = world(pool).await;
        // Người 2 tên "chu"/"khach" theo harness; cột "Người làm" chứa tên thành viên. Dùng tên không dấu, khác hoa thường.
        let (code, made) = rule(&w, json!({
            "name": "Có người được giao",
            "trigger": {"type": "row_created"},
            "actions": [{"type": "notify", "person_column": w.worker, "message": "Bạn được giao: {tiêu đề}"}]
        })).await;
        assert_eq!(code, StatusCode::OK, "{made}");
        row(&w, "Việc B", json!({w.worker.to_string(): "KHACH"})).await;
        let notes = inbox(&w, VIEWER).await;
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert_eq!(notes[0]["message"], "Bạn được giao: Việc B");
        // Tên không khớp thành viên nào: bỏ qua, ghi lý do, không làm hỏng việc tạo hàng.
        row(&w, "Việc C", json!({w.worker.to_string(): "Không ai tên này"})).await;
        let (_, list) = w.api.get("/api/databases/1/automations", OWNER).await;
        assert!(list["automations"][0]["last_error"].as_str().unwrap().contains("không tìm thấy người nhận"));
    })
    .await;
}

#[tokio::test]
async fn automation__khong_de_quy_va_luat_tat_khong_chay() {
    support::with_database(|pool| async move {
        let w = world(pool).await;
        // Luật A: tạo hàng thì đặt trạng thái "Xong". Luật B: sang "Xong" thì đặt người làm.
        rule(&w, json!({"name": "A", "trigger": {"type": "row_created"}, "actions": [{"type": "set_cell", "column": w.status, "value": "Xong"}]})).await;
        let (_, b) = rule(&w, json!({"name": "B", "trigger": {"type": "cell_changed", "column": w.status, "to": "Xong"}, "actions": [{"type": "set_cell", "column": w.worker, "value": "Bình"}]})).await;
        let task = row(&w, "Việc D", json!({})).await;
        let read = w.api.ok(Method::GET, &format!("/api/databases/1/rows/{task}"), OWNER, None).await;
        assert_eq!(read["cells"][w.status.to_string()], "Xong", "luật A phải chạy");
        // Việc luật A tự đặt không kích hoạt luật B (không đệ quy).
        assert!(read["cells"].get(w.worker.to_string()).is_none(), "{read}");

        // Tắt luật B: đổi thật sang "Xong" cũng không chạy.
        let b = b["id"].as_i64().unwrap();
        assert_eq!(w.api.patch(&format!("/api/databases/1/automations/{b}"), OWNER, json!({"enabled": false})).await.0, StatusCode::OK);
        let t2 = row(&w, "Việc E", json!({w.status.to_string(): "Mới"})).await;
        // (luật A đã đặt "Xong" cho Việc E khi tạo; đổi về Mới rồi sang Xong để B có cơ hội chạy)
        set_status(&w, t2, "Mới", OWNER).await;
        let after = set_status(&w, t2, "Xong", OWNER).await;
        assert!(after["cells"].get(w.worker.to_string()).is_none(), "luật đã tắt: {after}");
    })
    .await;
}

#[tokio::test]
async fn automation__chi_chu_bang_lap_luat_va_luat_sai_bi_tu_choi() {
    support::with_database(|pool| async move {
        let w = world(pool).await;
        // Người 2 sửa được bảng nhưng không phải chủ: xem được danh sách, không lập được luật.
        assert_eq!(w.api.get("/api/databases/1/automations", VIEWER).await.0, StatusCode::OK);
        assert_eq!(w.api.post("/api/databases/1/automations", VIEWER, done_rule(&w)).await.0, StatusCode::FORBIDDEN);
        assert_eq!(w.api.delete("/api/databases/1/automations/1", VIEWER).await.0, StatusCode::FORBIDDEN);
        // Cột không có, giá trị sai kiểu, thiếu hành động.
        let mut bad = done_rule(&w);
        bad["trigger"]["column"] = json!(9999);
        assert_eq!(rule(&w, bad).await.1["error"], "unknown_column");
        let mut bad = done_rule(&w);
        bad["actions"] = json!([{"type": "set_cell", "column": w.due, "value": "hôm qua"}]);
        assert_eq!(rule(&w, bad).await.1["error"], "action_value_wrong_type");
        let mut bad = done_rule(&w);
        bad["actions"] = json!([]);
        assert_eq!(rule(&w, bad).await.1["error"], "bad_action_count");
        // Tối đa 20 luật mỗi bảng.
        for n in 0..20 {
            let mut r = done_rule(&w);
            r["name"] = json!(format!("Luật {n}"));
            assert_eq!(rule(&w, r).await.0, StatusCode::OK, "luật {n}");
        }
        assert_eq!(rule(&w, done_rule(&w)).await.1["error"], "too_many_automations");
    })
    .await;
}

#[tokio::test]
async fn automation__hanh_dong_hong_khong_lam_hong_viec_ghi_cua_nguoi_dung() {
    support::with_database(|pool| async move {
        let w = world(pool).await;
        rule(&w, done_rule(&w)).await;
        // Xoá cột "Người làm" mà luật đang đặt.
        let (code, _) = w.api.delete(&format!("/api/databases/1/columns/{}?confirm=true", w.worker), OWNER).await;
        assert!(code.is_success());
        let task = row(&w, "Việc F", json!({})).await;
        let after = set_status(&w, task, "Xong", OWNER).await;
        assert_eq!(after["cells"][w.status.to_string()], "Xong", "việc ghi của người dùng vẫn thành công");
        let (_, list) = w.api.get("/api/databases/1/automations", OWNER).await;
        assert!(list["automations"][0]["last_error"].as_str().is_some_and(|e| e.contains("không còn")), "{list}");
        // Phần còn lại của luật (đặt Hạn, báo) vẫn chạy.
        assert!(after["cells"].get(w.due.to_string()).is_some());
    })
    .await;
}
