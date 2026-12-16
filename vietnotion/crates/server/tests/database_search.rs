//! Nội dung hàng của bảng dữ liệu vào chỉ mục tìm kiếm (WBS D-5).
//!
//! Trước đây chỉ mục chỉ đọc `page_blocks`, nên một quy trình hay danh sách khách hàng nằm trong
//! bảng thì tìm không ra, và khung chat AI cũng không thấy. Mỗi hàng là một trang con của trang
//! bảng, nên quyền đi theo đúng trang đó — bài kiểm canh rằng hàng của bảng nằm trong trang bị
//! giới hạn không lọt ra.

mod support;

use std::{sync::Arc, time::Duration};

use axum::{body::Body, http::Request, Router};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;
use vietnotion_server::{app, auth::DevAuthProvider, AppState};

async fn call(router: &Router, method: &str, uri: &str, token: &str, body: Option<Value>) -> Value {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {token}"))
        .body(Body::from(body.map(|b| b.to_string()).unwrap_or_default()))
        .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    assert!(status.is_success(), "{method} {uri} -> {status}: {value}");
    value
}

async fn login(router: &Router, name: &str) -> String {
    let request = Request::builder()
        .method("POST")
        .uri("/api/auth/login")
        .header("content-type", "application/json")
        .body(Body::from(json!({ "subject": name }).to_string()))
        .unwrap();
    let bytes = router
        .clone()
        .oneshot(request)
        .await
        .unwrap()
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes();
    serde_json::from_slice::<Value>(&bytes).unwrap()["token"]
        .as_str()
        .unwrap()
        .to_string()
}

fn titles(results: &Value) -> Vec<String> {
    results["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["title"].as_str().unwrap().to_string())
        .collect()
}

#[tokio::test]
async fn noi_dung_hang_du_lieu_tim_duoc_va_khong_lot_ra_ngoai_quyen() {
    support::with_database(|db| async move {
        let state = AppState::new(Some(db.clone()))
            .with_auth_provider(Arc::new(DevAuthProvider::from_config(db.clone(), true).unwrap()))
            .with_search_refresh(Duration::ZERO);
        let router = app(state);
        let owner = login(&router, "An").await;
        let reader = login(&router, "Chi").await;
        // Trang 1 công khai cho Chi; trang 2 đặt quyền riêng, Chi không có quyền.
        sqlx::raw_sql(
            "INSERT INTO workspaces(name) VALUES ('Công ty');
             INSERT INTO workspace_members VALUES (1,1,'admin'), (1,2,'member');
             INSERT INTO pages(workspace_id,parent_id,title,inherit_permissions,created_by) VALUES
                 (1,NULL,'Khách hàng',true,1), (1,NULL,'Hợp đồng mật',false,1);
             INSERT INTO page_permissions VALUES (1,2,'viewer');
             UPDATE pages SET member_role = NULL;",
        )
        .execute(&db)
        .await
        .unwrap();

        for (page, client) in [(1, "Công ty Hoa Sen"), (2, "Tập đoàn Bạch Mã")] {
            let table = call(&router, "POST", &format!("/api/pages/{page}/database"), &owner,
                Some(json!({"columns": [{"name": "Đối tác", "kind": "text"}, {"name": "Hạn", "kind": "date"}]}))).await;
            let column = table["columns"][0]["id"].as_i64().unwrap();
            call(&router, "POST", &format!("/api/databases/{page}/rows"), &owner,
                Some(json!({"title": "Gia hạn", "cells": {column.to_string(): client}}))).await;
        }

        // Gõ không dấu vẫn ra, và kết quả là chính trang của hàng.
        let found = call(&router, "GET", "/api/workspaces/1/search?q=hoa%20sen", &owner, None).await;
        assert_eq!(titles(&found), vec!["Gia hạn"], "{found}");

        // Chi xem được bảng Khách hàng nhưng không xem được Hợp đồng mật.
        let visible = call(&router, "GET", "/api/workspaces/1/search?q=hoa%20sen", &reader, None).await;
        assert_eq!(titles(&visible), vec!["Gia hạn"]);
        let hidden = call(&router, "GET", "/api/workspaces/1/search?q=bach%20ma", &reader, None).await;
        assert!(titles(&hidden).is_empty(), "hàng trong trang bị giới hạn lọt ra: {hidden}");
    })
    .await;
}
