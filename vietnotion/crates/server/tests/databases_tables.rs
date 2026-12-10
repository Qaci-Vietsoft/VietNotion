#![allow(non_snake_case)]
//! Mỗi tình huống `#### Scenario:` của `openspec/specs/databases/tables/spec.md`.

#[path = "support/databases.rs"]
mod harness;
mod support;

use axum::http::{Method, StatusCode};
use harness::{ids, Harness, OWNER};
use serde_json::json;

fn columns() -> serde_json::Value {
    json!([
        {"name": "Tên", "kind": "text"},
        {"name": "Điểm", "kind": "number"},
        {"name": "Xong", "kind": "checkbox"},
    ])
}

#[tokio::test]
async fn databases_tables__mo_mot_hang() {
    support::with_database(|pool| async move {
        let api = Harness::new(pool).await;
        let table = api.create_table(columns()).await;
        let name = api.column(&table, "Tên").await;
        let row = api
            .add_titled_row("Việc một", json!({name.to_string(): "Việc một"}))
            .await;

        // Hàng mở ra như một trang bình thường, qua đúng tuyến đường của trang.
        let page = api
            .ok(Method::GET, &format!("/api/pages/{row}"), OWNER, None)
            .await;
        assert_eq!(page["id"].as_i64(), Some(row));
        assert_eq!(page["title"], "Việc một");

        let blocks = api
            .ok(
                Method::GET,
                &format!("/api/pages/{row}/blocks"),
                OWNER,
                None,
            )
            .await;
        let block = blocks.as_array().unwrap()[0]["id"].as_i64().unwrap();
        api.ok(
            Method::PATCH,
            &format!("/api/pages/{row}/blocks/{block}"),
            OWNER,
            Some(json!({"content": "Nội dung soạn thảo được"})),
        )
        .await;
        let blocks = api
            .ok(
                Method::GET,
                &format!("/api/pages/{row}/blocks"),
                OWNER,
                None,
            )
            .await;
        assert_eq!(
            blocks.as_array().unwrap()[0]["content"],
            "Nội dung soạn thảo được"
        );
    })
    .await;
}

#[tokio::test]
async fn databases_tables__xoa_hang() {
    support::with_database(|pool| async move {
        let api = Harness::new(pool).await;
        let table = api.create_table(columns()).await;
        let name = api.column(&table, "Tên").await;
        let score = api.column(&table, "Điểm").await;
        let row = api
            .add_row(json!({name.to_string(): "Việc một", score.to_string(): 7.0}))
            .await;
        let before = api
            .ok(
                Method::GET,
                &format!("/api/databases/1/rows/{row}"),
                OWNER,
                None,
            )
            .await;

        // Hàng là một trang, nên xóa hàng đi qua đúng thùng rác của cây trang.
        api.ok(
            Method::DELETE,
            &format!("/api/pages/{row}/trash"),
            OWNER,
            None,
        )
        .await;
        let trashed = api
            .ok(
                Method::GET,
                &format!("/api/databases/1/rows/{row}"),
                OWNER,
                None,
            )
            .await;
        assert_eq!(trashed["trashed"], json!(true));

        // Hàng trong thùng rác không còn trong chế độ xem nào.
        let view = api
            .create_view(json!({"name": "Bảng hai", "kind": "table"}))
            .await;
        let view = view["id"].as_i64().unwrap();
        let rows = api.view_rows(view, OWNER, "").await;
        assert_eq!(rows["count"], json!(0));
        assert!(ids(&rows).is_empty());

        api.ok(
            Method::POST,
            &format!("/api/pages/{row}/restore"),
            OWNER,
            None,
        )
        .await;
        let after = api
            .ok(
                Method::GET,
                &format!("/api/databases/1/rows/{row}"),
                OWNER,
                None,
            )
            .await;
        assert_eq!(after["trashed"], json!(false));
        assert_eq!(
            after["cells"], before["cells"],
            "khôi phục lại cùng giá trị các cột"
        );
        assert_eq!(ids(&api.view_rows(view, OWNER, "").await), vec![row]);
    })
    .await;
}

#[tokio::test]
async fn databases_tables__ghi_sai_kieu_qua_api() {
    support::with_database(|pool| async move {
        let api = Harness::new(pool).await;
        let table = api.create_table(columns()).await;
        let score = api.column(&table, "Điểm").await;
        let row = api.add_row(json!({score.to_string(): 7.0})).await;

        let (status, detail) = api
            .patch(
                &format!("/api/databases/1/rows/{row}"),
                OWNER,
                json!({"cells": {score.to_string(): "bảy"}}),
            )
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(detail["error"], "wrong_type");
        assert_eq!(detail["column"], "Điểm");
        assert_eq!(detail["column_id"].as_i64(), Some(score));
        assert_eq!(detail["expected"], "number");

        // Không ghi gì: giá trị cũ còn nguyên.
        let after = api
            .ok(
                Method::GET,
                &format!("/api/databases/1/rows/{row}"),
                OWNER,
                None,
            )
            .await;
        assert_eq!(after["cells"][score.to_string()], json!(7.0));
    })
    .await;
}

#[tokio::test]
async fn databases_tables__o_de_trong() {
    support::with_database(|pool| async move {
        let api = Harness::new(pool).await;
        let table = api.create_table(columns()).await;
        let name = api.column(&table, "Tên").await;
        let done = api.column(&table, "Xong").await;
        let row = api
            .add_row(json!({name.to_string(): "Việc một", done.to_string(): false}))
            .await;

        api.ok(
            Method::PATCH,
            &format!("/api/databases/1/rows/{row}"),
            OWNER,
            Some(json!({"cells": {name.to_string(): null}})),
        )
        .await;

        let after = api
            .ok(
                Method::GET,
                &format!("/api/databases/1/rows/{row}"),
                OWNER,
                None,
            )
            .await;
        let cells = after["cells"].as_object().unwrap();
        // Ô trống không có khóa; giá trị "không" của cột đánh dấu vẫn là `false`.
        assert!(!cells.contains_key(&name.to_string()));
        assert_eq!(cells[&done.to_string()], json!(false));
    })
    .await;
}

#[tokio::test]
async fn databases_tables__doi_cot_chu_sang_so() {
    support::with_database(|pool| async move {
        let api = Harness::new(pool).await;
        let table = api.create_table(columns()).await;
        let name = api.column(&table, "Tên").await;
        for value in ["1", "2", "ba", "bốn", "năm"] {
            api.add_row(json!({name.to_string(): value})).await;
        }

        let (status, detail) = api
            .patch(
                &format!("/api/databases/1/columns/{name}"),
                OWNER,
                json!({"kind": "number"}),
            )
            .await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(detail["needs_confirmation"], json!(true));
        assert_eq!(detail["lossy_count"], json!(3));
        assert_eq!(detail["lossy"].as_array().unwrap().len(), 3);
        assert_eq!(detail["to"], "number");

        // Chưa xác nhận thì chưa đổi.
        let table = api.ok(Method::GET, "/api/databases/1", OWNER, None).await;
        let column = table["columns"]
            .as_array()
            .unwrap()
            .iter()
            .find(|column| column["id"].as_i64() == Some(name))
            .unwrap();
        assert_eq!(column["kind"], "text");

        let changed = api
            .ok(
                Method::PATCH,
                &format!("/api/databases/1/columns/{name}"),
                OWNER,
                Some(json!({"kind": "number", "confirm": true})),
            )
            .await;
        assert_eq!(changed["kind"], "number");
    })
    .await;
}

#[tokio::test]
async fn databases_tables__huy_viec_doi_kieu() {
    support::with_database(|pool| async move {
        let api = Harness::new(pool).await;
        let table = api.create_table(columns()).await;
        let name = api.column(&table, "Tên").await;
        let rows: Vec<i64> = {
            let mut rows = Vec::new();
            for value in ["1", "ba", "bốn"] {
                rows.push(api.add_row(json!({name.to_string(): value})).await);
            }
            rows
        };

        let (status, _) = api
            .patch(
                &format!("/api/databases/1/columns/{name}"),
                OWNER,
                json!({"kind": "number"}),
            )
            .await;
        assert_eq!(status, StatusCode::CONFLICT);
        // Người dùng hủy: không gửi lần xác nhận nào nữa.

        let table = api.ok(Method::GET, "/api/databases/1", OWNER, None).await;
        let column = table["columns"]
            .as_array()
            .unwrap()
            .iter()
            .find(|column| column["id"].as_i64() == Some(name))
            .unwrap();
        assert_eq!(column["kind"], "text");
        for (row, value) in rows.iter().zip(["1", "ba", "bốn"]) {
            let stored = api
                .ok(
                    Method::GET,
                    &format!("/api/databases/1/rows/{row}"),
                    OWNER,
                    None,
                )
                .await;
            assert_eq!(stored["cells"][name.to_string()], json!(value));
        }
    })
    .await;
}

#[tokio::test]
async fn databases_tables__xoa_cot_dang_co_du_lieu() {
    support::with_database(|pool| async move {
        let api = Harness::new(pool).await;
        let table = api.create_table(columns()).await;
        let name = api.column(&table, "Tên").await;
        for index in 0..12 {
            api.add_row(json!({name.to_string(): format!("Việc {index}")}))
                .await;
        }

        let (status, detail) = api
            .delete(&format!("/api/databases/1/columns/{name}"), OWNER)
            .await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(detail["needs_confirmation"], json!(true));
        assert_eq!(detail["filled_count"], json!(12));

        let table = api.ok(Method::GET, "/api/databases/1", OWNER, None).await;
        assert!(table["columns"]
            .as_array()
            .unwrap()
            .iter()
            .any(|column| column["id"].as_i64() == Some(name)));

        let deleted = api
            .ok(
                Method::DELETE,
                &format!("/api/databases/1/columns/{name}?confirm=true"),
                OWNER,
                None,
            )
            .await;
        assert_eq!(deleted["lost_values"], json!(12));
        let table = api.ok(Method::GET, "/api/databases/1", OWNER, None).await;
        assert!(!table["columns"]
            .as_array()
            .unwrap()
            .iter()
            .any(|column| column["id"].as_i64() == Some(name)));
    })
    .await;
}
