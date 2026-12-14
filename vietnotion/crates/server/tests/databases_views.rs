#![allow(non_snake_case)]
//! Các tình huống MVP (bảng, kanban, danh sách) của
//! `openspec/specs/databases/views/spec.md`. Lịch, thư viện và dòng thời gian thuộc đợt Beta.

#[path = "support/databases.rs"]
mod harness;
mod support;

use axum::http::{Method, StatusCode};
use harness::{cell, ids, Harness, OWNER};
use serde_json::{json, Value};

fn columns() -> Value {
    json!([
        {"name": "Trạng thái", "kind": "select"},
        {"name": "Người làm", "kind": "text"},
        {"name": "Điểm", "kind": "number"},
    ])
}

/// Một bảng với ba chế độ xem trên cùng nguồn dữ liệu.
struct Fixture {
    api: Harness,
    status: i64,
    assignee: i64,
    score: i64,
    table_view: i64,
    kanban: i64,
    list: i64,
}

impl Fixture {
    async fn new(pool: sqlx::PgPool) -> Self {
        let api = Harness::new(pool).await;
        let table = api.create_table(columns()).await;
        let status = api.column(&table, "Trạng thái").await;
        let assignee = api.column(&table, "Người làm").await;
        let score = api.column(&table, "Điểm").await;
        let table_view = table["views"].as_array().unwrap()[0]["id"]
            .as_i64()
            .unwrap();
        let kanban = api
            .create_view(json!({"name": "Kanban", "kind": "kanban", "group_by": status}))
            .await["id"]
            .as_i64()
            .unwrap();
        let list = api
            .create_view(json!({"name": "Danh sách", "kind": "list"}))
            .await["id"]
            .as_i64()
            .unwrap();
        Self {
            api,
            status,
            assignee,
            score,
            table_view,
            kanban,
            list,
        }
    }
}

#[tokio::test]
async fn databases_views__sua_o_che_do_nay_thay_o_che_do_kia() {
    support::with_database(|pool| async move {
        let fixture = Fixture::new(pool).await;
        let api = &fixture.api;
        let row = api
            .add_row(json!({fixture.status.to_string(): "Đang làm"}))
            .await;

        // Sửa một ô (chế độ bảng chỉ là một cách hiện, dữ liệu nằm ở hàng).
        api.ok(
            Method::PATCH,
            &format!("/api/databases/1/rows/{row}"),
            OWNER,
            Some(json!({"cells": {fixture.status.to_string(): "Xong"}})),
        )
        .await;

        let kanban = api.view_rows(fixture.kanban, OWNER, "").await;
        assert_eq!(
            cell(&kanban, row, fixture.status),
            Some(&json!("Xong")),
            "giá trị mới phải hiện ngay ở chế độ kanban"
        );
    })
    .await;
}

#[tokio::test]
async fn databases_views__them_hang_o_mot_che_do() {
    support::with_database(|pool| async move {
        let fixture = Fixture::new(pool).await;
        let api = &fixture.api;
        // Thêm hàng khi đang ở chế độ kanban, vào cột "Đang làm".
        let created = api
            .ok(
                Method::POST,
                "/api/databases/1/rows",
                OWNER,
                Some(json!({"view": fixture.kanban, "group": "Đang làm"})),
            )
            .await;
        let row = created["id"].as_i64().unwrap();
        assert_eq!(
            created["cells"][fixture.status.to_string()],
            json!("Đang làm")
        );

        for view in [fixture.table_view, fixture.kanban, fixture.list] {
            let rows = api.view_rows(view, OWNER, "").await;
            assert!(
                ids(&rows).contains(&row),
                "hàng phải có ở chế độ xem {view}"
            );
        }
    })
    .await;
}

#[tokio::test]
async fn databases_views__an_cot_o_mot_che_do() {
    support::with_database(|pool| async move {
        let fixture = Fixture::new(pool).await;
        let api = &fixture.api;
        let row = api.add_row(json!({fixture.score.to_string(): 7.0})).await;

        api.ok(
            Method::PATCH,
            &format!("/api/databases/1/views/{}", fixture.table_view),
            OWNER,
            Some(json!({"hidden_columns": [fixture.score]})),
        )
        .await;

        let hidden_in = api.view_rows(fixture.table_view, OWNER, "").await;
        assert_eq!(cell(&hidden_in, row, fixture.score), None);
        assert!(!hidden_in["visible_columns"]
            .as_array()
            .unwrap()
            .iter()
            .any(|column| column["id"].as_i64() == Some(fixture.score)));

        // Các chế độ xem khác vẫn hiện cột đó.
        for view in [fixture.kanban, fixture.list] {
            let rows = api.view_rows(view, OWNER, "").await;
            assert_eq!(cell(&rows, row, fixture.score), Some(&json!(7.0)));
        }
    })
    .await;
}

#[tokio::test]
async fn databases_views__che_do_kanban_can_truong_xep_nhom() {
    support::with_database(|pool| async move {
        let fixture = Fixture::new(pool).await;
        let api = &fixture.api;

        let (status, detail) = api
            .post(
                "/api/databases/1/views",
                OWNER,
                json!({"name": "Kanban hai", "kind": "kanban"}),
            )
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(detail["error"], "group_field_required");
        let suitable = detail["suitable_columns"].as_array().unwrap();
        assert!(suitable
            .iter()
            .any(|column| column["id"].as_i64() == Some(fixture.status)));
        // Cột số không dùng được làm trường xếp nhóm, nên không được gợi ý.
        assert!(!suitable
            .iter()
            .any(|column| column["id"].as_i64() == Some(fixture.score)));

        // Chuyển một chế độ xem sẵn có sang kanban cũng cần trường xếp nhóm.
        let (status, _) = api
            .patch(
                &format!("/api/databases/1/views/{}", fixture.list),
                OWNER,
                json!({"kind": "kanban"}),
            )
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);

        api.ok(
            Method::PATCH,
            &format!("/api/databases/1/views/{}", fixture.list),
            OWNER,
            Some(json!({"kind": "kanban", "group_by": fixture.status})),
        )
        .await;
    })
    .await;
}

#[tokio::test]
async fn databases_views__keo_the_sang_cot_kanban_khac() {
    support::with_database(|pool| async move {
        let fixture = Fixture::new(pool).await;
        let api = &fixture.api;
        let row = api
            .add_row(json!({fixture.status.to_string(): "Đang làm"}))
            .await;

        // Kéo thẻ: chỉ nói chế độ xem và cột đích, server tự biết trường nào phải đổi.
        api.ok(
            Method::PATCH,
            &format!("/api/databases/1/rows/{row}"),
            OWNER,
            Some(json!({"view": fixture.kanban, "group": "Xong"})),
        )
        .await;

        for view in [fixture.kanban, fixture.table_view, fixture.list] {
            let rows = api.view_rows(view, OWNER, "").await;
            assert_eq!(
                cell(&rows, row, fixture.status),
                Some(&json!("Xong")),
                "thay đổi phải thấy được ở chế độ xem {view}"
            );
        }
        let kanban = api.view_rows(fixture.kanban, OWNER, "").await;
        assert_eq!(
            kanban["groups"],
            json!([{"value": "Xong", "count": 1}]),
            "thẻ phải nằm trong nhóm mới"
        );
        let _ = fixture.assignee;
    })
    .await;
}

#[tokio::test]
async fn databases_views__lich_thu_vien_va_dong_thoi_gian() {
    support::with_database(|pool| async move {
        let api = Harness::new(pool).await;
        let table = api
            .create_table(json!([
                {"name": "Việc", "kind": "text"},
                {"name": "Bắt đầu", "kind": "date"},
                {"name": "Hạn", "kind": "date"},
            ]))
            .await;
        let title = api.column(&table, "Việc").await;
        let start = api.column(&table, "Bắt đầu").await;
        let due = api.column(&table, "Hạn").await;
        let row = api
            .add_row(json!({
                title.to_string(): "Soạn đề cương",
                start.to_string(): "2026-12-10",
                due.to_string(): "2026-12-14",
            }))
            .await;

        // Lịch và dòng thời gian không có cột ngày thì bị từ chối kèm gợi ý các cột ngày.
        for kind in ["calendar", "timeline"] {
            let (code, detail) = api
                .post(
                    "/api/databases/1/views",
                    OWNER,
                    json!({"name": kind, "kind": kind}),
                )
                .await;
            assert_eq!(code, StatusCode::BAD_REQUEST, "{kind}");
            assert_eq!(detail["error"], "date_field_required");
            assert_eq!(detail["suitable_columns"].as_array().unwrap().len(), 2);
        }
        // Cột chữ không làm cột ngày được.
        let (code, detail) = api
            .post(
                "/api/databases/1/views",
                OWNER,
                json!({"name": "x", "kind": "calendar", "date_column": title}),
            )
            .await;
        assert_eq!(code, StatusCode::BAD_REQUEST);
        assert_eq!(detail["error"], "date_field_unsuitable");

        let calendar = api
            .create_view(json!({"name": "Lịch", "kind": "calendar", "date_column": start}))
            .await;
        assert_eq!(calendar["date_column"], start);
        let timeline = api
            .create_view(json!({
                "name": "Tiến độ", "kind": "timeline", "date_column": start, "end_column": due,
            }))
            .await;
        assert_eq!(timeline["end_column"], due);
        let gallery = api
            .create_view(json!({"name": "Thẻ", "kind": "gallery"}))
            .await;

        // Cả ba cùng một dữ liệu: hàng hiện ở mọi dạng xem.
        for view in [&calendar, &timeline, &gallery] {
            let rows = api.view_rows(view["id"].as_i64().unwrap(), OWNER, "").await;
            assert_eq!(ids(&rows), vec![row]);
            assert_eq!(cell(&rows, row, start), Some(&json!("2026-12-10")));
        }

        // Xoá cột ngày thì cột trong dạng xem về rỗng, không để dạng xem trỏ vào cột đã mất.
        api.ok(
            Method::DELETE,
            &format!("/api/databases/1/columns/{start}?confirm=true"),
            OWNER,
            None,
        )
        .await;
        let rows = api.view_rows(calendar["id"].as_i64().unwrap(), OWNER, "").await;
        assert!(rows["view"]["date_column"].is_null());
    })
    .await;
}
