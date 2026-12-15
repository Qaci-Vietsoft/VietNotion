#![allow(non_snake_case)] // Tên bài kiểm trùng khóa tình huống trong đặc tả.

mod support;

use std::sync::Arc;

use axum::{
    body::Body,
    http::{Request, StatusCode},
    Router,
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;
use vietnotion_server::{app, auth::DevAuthProvider, AppState};

struct Fixture {
    db: PgPool,
    router: Router,
    owner: String,
    admin: String,
    member: String,
    outsider: String,
}

impl Fixture {
    async fn new(db: PgPool) -> Self {
        let state = AppState::new(Some(db.clone())).with_auth_provider(Arc::new(
            DevAuthProvider::from_config(db.clone(), true).unwrap(),
        ));
        let router = app(state);
        let owner = login(&router, "chủ", 1).await;
        let admin = login(&router, "quản trị", 2).await;
        let member = login(&router, "thành viên", 3).await;
        let outsider = login(&router, "khách", 4).await;
        sqlx::raw_sql(
            "INSERT INTO workspaces(name) VALUES ('Nhóm');
             INSERT INTO workspace_members VALUES (1,1,'member'), (1,2,'admin'), (1,3,'member');
             INSERT INTO pages(workspace_id,parent_id,title,inherit_permissions,created_by) VALUES
                 (1,NULL,'Trang chung',true,1),(1,1,'Trang con',true,1),
                 (1,1,'secret-title',false,1),(1,2,'Trang cháu',true,1);
             INSERT INTO page_blocks(page_id,content) VALUES
                 (1,'Nội dung cũ'),(2,'Nội dung con'),(3,'secret-content'),(4,'Nội dung cháu');
             INSERT INTO page_links VALUES (2,1),(3,1);
             UPDATE pages SET member_role = NULL;",
        )
        .execute(&db)
        .await
        .unwrap();
        Self {
            db,
            router,
            owner,
            admin,
            member,
            outsider,
        }
    }

    async fn call(
        &self,
        method: &str,
        uri: &str,
        token: &str,
        payload: Value,
    ) -> (StatusCode, String) {
        call(&self.router, method, uri, Some(token), payload).await
    }

    async fn grant(&self, page: i64, role: &str) {
        let uri = format!("/api/pages/{page}/permissions/3");
        let (status, body) = self.call("PUT", &uri, &self.owner, json!(role)).await;
        assert_eq!(status, StatusCode::OK, "{body}");
    }

    async fn read(&self, uri: &str, token: &str) -> Value {
        read(&self.router, uri, token).await
    }
}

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

async fn read(router: &Router, uri: &str, token: &str) -> Value {
    let (status, body) = call(router, "GET", uri, Some(token), Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{uri}: {body}");
    serde_json::from_str(&body).unwrap()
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
    let token = session["token"].as_str().unwrap();
    assert_eq!(read(router, "/api/auth/me", token).await, json!({"id":id}));
    token.to_string()
}

#[tokio::test]
async fn collaboration_workspaces_permissions__vai_tro_nhan_xet_khong_sua_duoc_noi_dung() {
    support::with_database(|db| async move {
        let f = Fixture::new(db).await;
        f.grant(1, "commenter").await;
        let (status, _) = f
            .call(
                "PATCH",
                "/api/pages/1/blocks/1",
                &f.member,
                json!({"content":"Đã sửa"}),
            )
            .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(
            f.read("/api/pages/1/blocks", &f.member).await[0]["content"],
            "Nội dung cũ"
        );
        let (status, _) = f
            .call(
                "POST",
                "/api/pages/1/comments",
                &f.member,
                json!({"content":"Góp ý"}),
            )
            .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            f.read("/api/pages/1/comments", &f.member).await[0]["content"],
            "Góp ý"
        );
    })
    .await;
}

#[tokio::test]
async fn collaboration_workspaces_permissions__vai_tro_xem_khong_de_lai_duoc_nhan_xet() {
    support::with_database(|db| async move {
        let f = Fixture::new(db).await;
        f.grant(1, "viewer").await;
        let (status, _) = f
            .call(
                "POST",
                "/api/pages/1/comments",
                &f.member,
                json!({"content":"Góp ý"}),
            )
            .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(f.read("/api/pages/1/comments", &f.member).await, json!([]));
    })
    .await;
}

#[tokio::test]
async fn collaboration_workspaces_permissions__cap_quyen_o_trang_cha() {
    support::with_database(|db| async move {
        let f = Fixture::new(db).await;
        f.grant(1, "editor").await;
        for id in [2, 4] {
            assert_eq!(
                f.read(&format!("/api/pages/{id}"), &f.member).await["role"],
                "editor"
            );
            let uri = format!("/api/pages/{id}/blocks/{id}");
            let (status, body) = f
                .call("PATCH", &uri, &f.member, json!({"content":"Đã sửa"}))
                .await;
            assert_eq!(status, StatusCode::OK, "{body}");
            assert_eq!(
                f.read(&format!("/api/pages/{id}/blocks"), &f.owner).await[0]["content"],
                "Đã sửa"
            );
        }
    })
    .await;
}

#[tokio::test]
async fn collaboration_workspaces_permissions__trang_con_dat_quyen_rieng() {
    support::with_database(|db| async move {
        let f = Fixture::new(db).await;
        f.grant(3, "viewer").await;
        let before = f.read("/api/pages/3", &f.member).await;
        f.grant(1, "editor").await;
        assert_eq!(f.read("/api/pages/3", &f.member).await, before);
        assert_eq!(before["role"], "viewer");
    })
    .await;
}

#[tokio::test]
async fn collaboration_workspaces_permissions__trang_bi_gioi_han_khong_lot_qua_duong_nao() {
    support::with_database(|db| async move {
        let f = Fixture::new(db).await;
        f.grant(1, "viewer").await;
        // Kiểm chứng đối chứng: cùng truy vấn tìm thấy dữ liệu với tài khoản có quyền.
        for query in ["secret-title", "secret-content"] {
            let search = format!("/api/search?q={query}");
            assert_eq!(f.read(&search, &f.owner).await["count"], 1);
            assert_eq!(
                f.read(&search, &f.member).await,
                json!({"count":0,"results":[]})
            );
            let ask = format!("/api/ask?q={query}");
            assert_eq!(f.read(&ask, &f.owner).await["sources"][0]["id"], 3);
            assert_eq!(
                f.read(&ask, &f.member).await,
                json!({"answer":"Không tìm thấy","sources":[]})
            );
        }
        for suffix in ["", "/blocks", "/comments", "/export", "/backlinks"] {
            let hidden = f
                .call(
                    "GET",
                    &format!("/api/pages/3{suffix}"),
                    &f.member,
                    Value::Null,
                )
                .await;
            let missing = f
                .call(
                    "GET",
                    &format!("/api/pages/99{suffix}"),
                    &f.member,
                    Value::Null,
                )
                .await;
            assert_eq!(hidden, missing);
            assert_eq!(hidden.0, StatusCode::NOT_FOUND);
        }
        let export = f.read("/api/pages/1/export", &f.member).await;
        assert_eq!(
            export["pages"]
                .as_array()
                .unwrap()
                .iter()
                .map(|page| page["id"].as_i64().unwrap())
                .collect::<Vec<_>>(),
            [1, 2, 4]
        );
        assert!(!export.to_string().contains("secret-"));
        assert!(f
            .read("/api/pages/1/export", &f.owner)
            .await
            .to_string()
            .contains("secret-content"));
        assert_eq!(
            f.read("/api/pages/1/backlinks", &f.member).await,
            json!([{"id":2,"title":"Trang con"}])
        );
        assert_eq!(
            f.read("/api/pages/1/backlinks", &f.owner)
                .await
                .as_array()
                .unwrap()
                .len(),
            2
        );
    })
    .await;
}

#[tokio::test]
async fn collaboration_workspaces_permissions__thu_hoi_quyen_co_hieu_luc_ngay() {
    support::with_database(|db| async move {
        let f = Fixture::new(db).await;
        f.grant(1, "viewer").await;
        assert_eq!(f.read("/api/pages/2", &f.member).await["role"], "viewer");
        let (status, body) = f
            .call(
                "DELETE",
                "/api/pages/1/permissions/3",
                &f.owner,
                Value::Null,
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let (status, _) = f.call("GET", "/api/pages/2", &f.member, Value::Null).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(f.read("/api/search", &f.member).await["count"], 0);
    })
    .await;
}

#[tokio::test]
async fn collaboration_workspaces_permissions__nguoi_ngoai_khong_gian() {
    support::with_database(|db| async move {
        let f = Fixture::new(db).await;
        sqlx::query("INSERT INTO page_permissions VALUES (3,4,'owner')")
            .execute(&f.db)
            .await
            .unwrap();
        let (status, _) = f
            .call("GET", "/api/pages/3", &f.outsider, Value::Null)
            .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        let (status, _) = f
            .call(
                "PATCH",
                "/api/pages/3/blocks/3",
                &f.outsider,
                json!({"content":"Ghi sai quyền"}),
            )
            .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(
            f.read("/api/search?q=secret", &f.outsider).await["count"],
            0
        );
    })
    .await;
}

#[tokio::test]
async fn collaboration_workspaces_permissions__quan_tri_mo_trang_rieng_tu_cua_nguoi_khac() {
    support::with_database(|db| async move {
        let f = Fixture::new(db).await;
        assert_eq!(
            f.read("/api/pages/3", &f.owner).await["title"],
            "secret-title"
        );
        let (status, _) = f.call("GET", "/api/pages/3", &f.admin, Value::Null).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    })
    .await;
}

#[tokio::test]
async fn collaboration_workspaces_permissions__thanh_vien_roi_khong_gian() {
    support::with_database(|db| async move {
        let f = Fixture::new(db).await;
        sqlx::raw_sql("INSERT INTO pages(workspace_id,title,inherit_permissions,created_by) VALUES (1,'Trang rời',false,3);
             UPDATE pages SET member_role = NULL;")
            .execute(&f.db).await.unwrap();
        f.grant(1, "viewer").await;
        let time: String = sqlx::query_scalar("SELECT clock_timestamp()::text").fetch_one(&f.db).await.unwrap();
        let (status, _) = f.call("DELETE", "/api/workspaces/1/members/3", &f.owner, Value::Null).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        let (status, body) = f.call("DELETE", "/api/workspaces/1/members/3", &f.admin, Value::Null).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(f.read("/api/pages/5", &f.admin).await["role"], "owner");
        assert_eq!(f.call("GET", "/api/pages/5", &f.member, Value::Null).await.0, StatusCode::NOT_FOUND);
        assert_eq!(f.call("GET", "/api/pages/1", &f.member, Value::Null).await.0, StatusCode::NOT_FOUND);
        assert_eq!(f.call("GET", "/api/pages/3", &f.admin, Value::Null).await.0, StatusCode::NOT_FOUND);
        assert_eq!(f.call("DELETE", "/api/workspaces/1/members/3", &f.admin, Value::Null).await.0, StatusCode::NOT_FOUND);
        let audit: Vec<(i64,i64,i64,i64,i64,bool)> = sqlx::query_as(
            "SELECT workspace_id,page_id,previous_owner_id,actor_id,new_owner_id,
             occurred_at BETWEEN $1::text::timestamptz AND clock_timestamp()
             FROM permission_audit_logs",
        ).bind(time).fetch_all(&f.db).await.unwrap();
        assert_eq!(audit, [(1,5,3,2,2,true)]);
    }).await;
}
