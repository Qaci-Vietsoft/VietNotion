//! Lời mời: thêm người vào không gian hay chia sẻ trang cho người ngoài chỉ có hiệu lực khi người
//! nhận chấp nhận; người được mời không cần đăng nhập trước.

mod support;

use std::sync::Arc;

use axum::{
    body::Body,
    http::{Request, StatusCode},
    Router,
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;
use vietnotion_server::{app, auth::DevAuthProvider, AppState};

async fn call(
    router: &Router,
    method: &str,
    uri: &str,
    token: Option<&str>,
    payload: Value,
) -> (StatusCode, String) {
    let mut request = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json");
    if let Some(token) = token {
        request = request.header("authorization", format!("Bearer {token}"));
    }
    let response = router
        .clone()
        .oneshot(request.body(Body::from(payload.to_string())).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8(bytes.to_vec()).unwrap())
}

async fn login(router: &Router, name: &str, id: i64) -> String {
    let (status, body) = call(
        router,
        "POST",
        "/api/auth/login",
        None,
        json!({"subject":name}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let session: Value = serde_json::from_str(&body).unwrap();
    let token = session["token"].as_str().unwrap().to_string();
    let (status, body) = call(router, "GET", "/api/auth/me", Some(&token), Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap(),
        json!({ "id": id })
    );
    token
}


async fn ok(router: &Router, method: &str, uri: &str, token: &str, payload: Value) -> Value {
    let (status, body) = call(router, method, uri, Some(token), payload).await;
    assert_eq!(status, StatusCode::OK, "{method} {uri}: {body}");
    serde_json::from_str(&body).unwrap_or(Value::Null)
}

async fn setup(db: sqlx::PgPool) -> (Router, String) {
    let state = AppState::new(Some(db.clone()))
        .with_auth_provider(Arc::new(DevAuthProvider::from_config(db.clone(), true).unwrap()));
    let router = app(state);
    let an = login(&router, "An", 1).await;
    ok(&router, "POST", "/api/workspaces", &an, json!({"name": "Nhóm An"})).await;
    ok(&router, "POST", "/api/workspaces/1/pages", &an, json!({"title": "Kế hoạch"})).await;
    (router, an)
}

#[tokio::test]
async fn moi_vao_khong_gian_chi_co_hieu_luc_khi_chap_nhan() {
    support::with_database(|db| async move {
        let (router, an) = setup(db).await;
        // Bình chưa đăng nhập lần nào vẫn mời được.
        let sent = ok(&router, "POST", "/api/workspaces/1/invitations", &an, json!({"subject": "Bình", "role": "member"})).await;
        assert_eq!(sent["status"], "invited");
        let binh = login(&router, "Bình", 2).await;
        // Chưa chấp nhận: chưa ở trong không gian.
        let spaces = ok(&router, "GET", "/api/workspaces", &binh, Value::Null).await;
        assert_eq!(spaces["count"], 0);
        let mine = ok(&router, "GET", "/api/invitations", &binh, Value::Null).await;
        assert_eq!(mine["count"], 1);
        assert_eq!(mine["invitations"][0]["workspace_name"], "Nhóm An");
        assert_eq!(mine["invitations"][0]["invited_by"], "dev:An");
        let id = mine["invitations"][0]["id"].as_i64().unwrap();
        // Người khác không chấp nhận hộ được.
        let chi = login(&router, "Chi", 3).await;
        let (status, _) = call(&router, "POST", &format!("/api/invitations/{id}/accept"), Some(&chi), Value::Null).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        let joined = ok(&router, "POST", &format!("/api/invitations/{id}/accept"), &binh, Value::Null).await;
        assert_eq!(joined["workspace"], 1);
        let spaces = ok(&router, "GET", "/api/workspaces", &binh, Value::Null).await;
        assert_eq!(spaces["workspaces"], json!([{"id": 1, "name": "Nhóm An", "role": "member"}]));
        // Lời mời đã dùng thì hết.
        let (status, _) = call(&router, "POST", &format!("/api/invitations/{id}/accept"), Some(&binh), Value::Null).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        // Đã ở trong không gian thì không mời lại được.
        let (status, body) = call(&router, "POST", "/api/workspaces/1/invitations", Some(&an), json!({"subject": "Bình", "role": "member"})).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        // Thành viên thường không mời được.
        let (status, _) = call(&router, "POST", "/api/workspaces/1/invitations", Some(&binh), json!({"subject": "Chi", "role": "member"})).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    })
    .await;
}

#[tokio::test]
async fn tu_choi_va_thu_hoi_loi_moi() {
    support::with_database(|db| async move {
        let (router, an) = setup(db).await;
        let binh = login(&router, "Bình", 2).await;
        let sent = ok(&router, "POST", "/api/workspaces/1/invitations", &an, json!({"subject": "dev:Bình", "role": "admin"})).await;
        let id = sent["invitation"]["id"].as_i64().unwrap();
        ok(&router, "POST", &format!("/api/invitations/{id}/decline"), &binh, Value::Null).await;
        assert_eq!(ok(&router, "GET", "/api/workspaces", &binh, Value::Null).await["count"], 0);
        // Mời lại rồi quản trị thu hồi.
        let sent = ok(&router, "POST", "/api/workspaces/1/invitations", &an, json!({"subject": "Bình", "role": "member"})).await;
        let id = sent["invitation"]["id"].as_i64().unwrap();
        let pending = ok(&router, "GET", "/api/workspaces/1/invitations", &an, Value::Null).await;
        assert_eq!(pending.as_array().unwrap().len(), 1);
        ok(&router, "DELETE", &format!("/api/invitations/{id}"), &an, Value::Null).await;
        assert_eq!(ok(&router, "GET", "/api/invitations", &binh, Value::Null).await["count"], 0);
    })
    .await;
}

#[tokio::test]
async fn chia_se_trang_cho_nguoi_ngoai_qua_loi_moi_voi_quyen_chi_xem() {
    support::with_database(|db| async move {
        let (router, an) = setup(db).await;
        ok(&router, "POST", "/api/workspaces/1/pages", &an, json!({"title": "Riêng tư"})).await;
        let sent = ok(&router, "POST", "/api/pages/1/invitations", &an, json!({"subject": "Bình", "role": "viewer"})).await;
        assert_eq!(sent["status"], "invited");
        assert_eq!(sent["invitation"]["page_role"], "viewer");
        let binh = login(&router, "Bình", 2).await;
        let (status, _) = call(&router, "GET", "/api/pages/1", Some(&binh), Value::Null).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "chưa chấp nhận thì chưa thấy trang");
        let mine = ok(&router, "GET", "/api/invitations", &binh, Value::Null).await;
        assert_eq!(mine["invitations"][0]["page_title"], "Kế hoạch");
        let id = mine["invitations"][0]["id"].as_i64().unwrap();
        let joined = ok(&router, "POST", &format!("/api/invitations/{id}/accept"), &binh, Value::Null).await;
        assert_eq!(joined["page"], 1);
        let page = ok(&router, "GET", "/api/pages/1", &binh, Value::Null).await;
        assert_eq!(page["role"], "viewer");
        // Chỉ xem: không sửa được, không thấy trang khác, không phải quản trị.
        let (status, _) = call(&router, "PATCH", "/api/pages/1/title", Some(&binh), json!({"title": "Đổi"})).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        let (status, _) = call(&router, "GET", "/api/pages/2", Some(&binh), Value::Null).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        // Vào nhờ lời mời xem trang thì là khách, không phải thành viên: quyền chung của các trang
        // khác không mở cho khách.
        let spaces = ok(&router, "GET", "/api/workspaces", &binh, Value::Null).await;
        assert_eq!(spaces["workspaces"][0]["role"], "guest");
        // Người đã ở trong không gian thì được cấp quyền ngay, không qua lời mời.
        let granted = ok(&router, "POST", "/api/pages/2/invitations", &an, json!({"subject": "Bình", "role": "commenter"})).await;
        assert_eq!(granted["status"], "granted");
        assert_eq!(ok(&router, "GET", "/api/pages/2", &binh, Value::Null).await["role"], "commenter");
        // Chỉ chủ trang mới mời được.
        let (status, _) = call(&router, "POST", "/api/pages/1/invitations", Some(&binh), json!({"subject": "Chi", "role": "viewer"})).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    })
    .await;
}

#[tokio::test]
async fn vao_qua_loi_moi_trang_van_giu_loi_moi_thanh_vien_va_loi_moi_quan_tri_nang_quyen() {
    support::with_database(|db| async move {
        let (router, an) = setup(db).await;
        ok(&router, "POST", "/api/workspaces/1/invitations", &an, json!({"subject": "Bình", "role": "member"})).await;
        ok(&router, "POST", "/api/pages/1/invitations", &an, json!({"subject": "Bình", "role": "editor"})).await;
        let binh = login(&router, "Bình", 2).await;
        let mine = ok(&router, "GET", "/api/invitations", &binh, Value::Null).await;
        assert_eq!(mine["count"], 2);
        let page_invite = mine["invitations"].as_array().unwrap().iter().find(|i| !i["page_id"].is_null()).unwrap()["id"].as_i64().unwrap();
        ok(&router, "POST", &format!("/api/invitations/{page_invite}/accept"), &binh, Value::Null).await;
        // Nhận lời mời xem trang chỉ làm khách, nên lời mời vào hẳn không gian vẫn còn chờ.
        let left = ok(&router, "GET", "/api/invitations", &binh, Value::Null).await;
        assert_eq!(left["count"], 1);
        let member_invite = left["invitations"][0]["id"].as_i64().unwrap();
        ok(&router, "POST", &format!("/api/invitations/{member_invite}/accept"), &binh, Value::Null).await;
        assert_eq!(ok(&router, "GET", "/api/workspaces", &binh, Value::Null).await["workspaces"][0]["role"], "member");
        assert_eq!(ok(&router, "GET", "/api/invitations", &binh, Value::Null).await["count"], 0);
        assert_eq!(ok(&router, "GET", "/api/workspaces/1/invitations", &an, Value::Null).await, json!([]));
        // Lời mời làm quản trị vẫn có ý nghĩa với thành viên: chấp nhận thì được nâng.
        let sent = ok(&router, "POST", "/api/workspaces/1/invitations", &an, json!({"subject": "Bình", "role": "admin"})).await;
        assert_eq!(sent["status"], "invited");
        let id = sent["invitation"]["id"].as_i64().unwrap();
        ok(&router, "POST", &format!("/api/invitations/{id}/accept"), &binh, Value::Null).await;
        assert_eq!(ok(&router, "GET", "/api/workspaces", &binh, Value::Null).await["workspaces"][0]["role"], "admin");
    })
    .await;
}
