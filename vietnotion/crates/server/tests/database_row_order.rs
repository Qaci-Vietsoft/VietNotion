//! Thứ tự hàng và cột do người dùng đặt: chèn phía trên / phía dưới, dời hàng, dời cột, chèn
//! cột bên trái / bên phải, xoá hàng (vào thùng rác như mọi trang).

#[path = "support/databases.rs"]
mod harness;
mod support;

use axum::http::{Method, StatusCode};
use harness::{titles, Harness, OWNER};
use serde_json::{json, Value};

fn view(table: &Value) -> i64 {
    table["views"][0]["id"].as_i64().unwrap()
}

async fn row(api: &Harness, title: &str, place: Value) -> i64 {
    let mut body = json!({"title": title});
    for (key, value) in place.as_object().unwrap() {
        body[key] = value.clone();
    }
    api.ok(
        Method::POST,
        &format!("/api/databases/{}/rows", api.table),
        OWNER,
        Some(body),
    )
    .await["id"]
        .as_i64()
        .unwrap()
}

async fn order(api: &Harness, view: i64) -> Vec<String> {
    titles(&api.view_rows(view, OWNER, "").await)
}

#[tokio::test]
async fn chen_hang_phia_tren_phia_duoi_va_doi_cho() {
    support::with_database(|pool| async move {
        let api = Harness::new(pool).await;
        let table = api
            .create_table(json!([{"name": "Ghi chú", "kind": "text"}]))
            .await;
        let view = view(&table);
        let a = row(&api, "A", json!({})).await;
        let c = row(&api, "C", json!({})).await;
        row(&api, "B", json!({"after": a})).await;
        row(&api, "Đầu", json!({"before": a})).await;
        assert_eq!(order(&api, view).await, ["Đầu", "A", "B", "C"]);

        // Dời C lên ngay sau Đầu; dời Đầu xuống cuối.
        let rows = api.view_rows(view, OWNER, "").await;
        let first = rows["rows"][0]["id"].as_i64().unwrap();
        api.ok(
            Method::PATCH,
            &format!("/api/databases/{}/rows/{c}", api.table),
            OWNER,
            Some(json!({"after": first})),
        )
        .await;
        assert_eq!(order(&api, view).await, ["Đầu", "C", "A", "B"]);
        let b = rows["rows"][2]["id"].as_i64().unwrap();
        api.ok(
            Method::PATCH,
            &format!("/api/databases/{}/rows/{first}", api.table),
            OWNER,
            Some(json!({"after": b})),
        )
        .await;
        assert_eq!(order(&api, view).await, ["C", "A", "B", "Đầu"]);

        // Trước hàng không thuộc bảng, hoặc trước chính nó: từ chối, không đổi gì.
        let (status, _) = api
            .patch(
                &format!("/api/databases/{}/rows/{c}", api.table),
                OWNER,
                json!({"before": c}),
            )
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let (status, _) = api
            .post(
                &format!("/api/databases/{}/rows", api.table),
                OWNER,
                json!({"before": 999}),
            )
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(order(&api, view).await, ["C", "A", "B", "Đầu"]);
    })
    .await;
}

#[tokio::test]
async fn chen_lien_tiep_vao_mot_cho_van_dung_thu_tu() {
    support::with_database(|pool| async move {
        let api = Harness::new(pool).await;
        let table = api.create_table(json!([])).await;
        let view = view(&table);
        let top = row(&api, "đầu", json!({})).await;
        row(&api, "cuối", json!({})).await;
        // Chèn 80 lần ngay sau hàng đầu: chia đôi khoảng trống tới lúc phải đánh số lại.
        let mut expected = vec!["đầu".to_string()];
        for n in 0..80 {
            row(&api, &format!("{n}"), json!({"after": top})).await;
            expected.insert(1, format!("{n}"));
        }
        expected.push("cuối".into());
        let rows = api.view_rows(view, OWNER, "?limit=200").await;
        assert_eq!(titles(&rows), expected);
    })
    .await;
}

#[tokio::test]
async fn phan_trang_theo_thu_tu_tu_dat_khong_lap_khong_sot() {
    support::with_database(|pool| async move {
        let api = Harness::new(pool).await;
        let table = api.create_table(json!([])).await;
        let view = view(&table);
        let first = row(&api, "1", json!({})).await;
        for n in 2..=6 {
            row(&api, &n.to_string(), json!({})).await;
        }
        row(&api, "0", json!({"before": first})).await;
        let mut seen = Vec::new();
        let mut extra = "?limit=2".to_string();
        loop {
            let page = api.view_rows(view, OWNER, &extra).await;
            seen.extend(titles(&page));
            match page["next_cursor"].as_str() {
                Some(next) => extra = format!("?limit=2&cursor={next}"),
                None => break,
            }
        }
        assert_eq!(seen, ["0", "1", "2", "3", "4", "5", "6"]);
    })
    .await;
}

#[tokio::test]
async fn them_cot_trai_phai_va_doi_cho_cot() {
    support::with_database(|pool| async move {
        let api = Harness::new(pool).await;
        let table = api
            .create_table(json!([{"name": "A", "kind": "text"}, {"name": "C", "kind": "text"}]))
            .await;
        let a = api.column(&table, "A").await;
        let c = api.column(&table, "C").await;
        let names = |table: Value| -> Vec<String> {
            table["columns"]
                .as_array()
                .unwrap()
                .iter()
                .map(|c| c["name"].as_str().unwrap().to_string())
                .collect()
        };
        let base = format!("/api/databases/{}", api.table);
        api.ok(
            Method::POST,
            &format!("{base}/columns"),
            OWNER,
            Some(json!({"name": "B", "kind": "number", "after": a})),
        )
        .await;
        api.ok(
            Method::POST,
            &format!("{base}/columns"),
            OWNER,
            Some(json!({"name": "Trước A", "kind": "date", "before": a})),
        )
        .await;
        assert_eq!(
            names(api.ok(Method::GET, &base, OWNER, None).await),
            ["Trước A", "A", "B", "C"]
        );

        api.ok(
            Method::PATCH,
            &format!("{base}/columns/{c}"),
            OWNER,
            Some(json!({"before": a})),
        )
        .await;
        assert_eq!(
            names(api.ok(Method::GET, &base, OWNER, None).await),
            ["Trước A", "C", "A", "B"]
        );
        api.ok(
            Method::PATCH,
            &format!("{base}/columns/{a}"),
            OWNER,
            Some(json!({"after": c})),
        )
        .await;
        assert_eq!(
            names(api.ok(Method::GET, &base, OWNER, None).await),
            ["Trước A", "C", "A", "B"],
            "đã đứng sau C"
        );
        let (status, _) = api
            .patch(&format!("{base}/columns/{a}"), OWNER, json!({"after": a}))
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    })
    .await;
}

#[tokio::test]
async fn xoa_hang_la_bo_vao_thung_rac_va_khoi_phuc_duoc() {
    support::with_database(|pool| async move {
        let api = Harness::new(pool).await;
        let table = api.create_table(json!([])).await;
        let view = view(&table);
        let keep = row(&api, "Giữ", json!({})).await;
        let gone = row(&api, "Bỏ", json!({"after": keep})).await;
        api.ok(
            Method::DELETE,
            &format!("/api/pages/{gone}/trash"),
            OWNER,
            None,
        )
        .await;
        assert_eq!(order(&api, view).await, ["Giữ"]);
        api.ok(
            Method::POST,
            &format!("/api/pages/{gone}/restore"),
            OWNER,
            None,
        )
        .await;
        assert_eq!(
            order(&api, view).await,
            ["Giữ", "Bỏ"],
            "khôi phục về đúng chỗ cũ"
        );
    })
    .await;
}
