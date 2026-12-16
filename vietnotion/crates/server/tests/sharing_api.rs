//! Bốn đường phục vụ màn hình chia sẻ: xem ai đang có quyền, bật tắt thừa hưởng từ trang
//! cha, xem và thêm thành viên không gian. Tên bài kiểm ở đây không theo khóa tình huống
//! đặc tả vì đây là kiểm mức API, không phải một tình huống trong `openspec`.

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
                 (1,NULL,'Trang chung',true,1),(1,1,'Trang con',true,1);
             INSERT INTO page_blocks(page_id,content) VALUES (1,'Nội dung'),(2,'Nội dung con');
             UPDATE pages SET member_role = NULL;",
        )
        .execute(&db)
        .await
        .unwrap();
        Self {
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

    async fn ok(&self, method: &str, uri: &str, token: &str, payload: Value) -> Value {
        let (status, body) = self.call(method, uri, token, payload).await;
        assert_eq!(status, StatusCode::OK, "{method} {uri}: {body}");
        serde_json::from_str(&body).unwrap_or(Value::Null)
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

#[tokio::test]
async fn danh_sach_quyen_hien_nguoi_duoc_cap_va_trang_thai_thua_huong() {
    support::with_database(|db| async move {
        let f = Fixture::new(db).await;
        let seen = f
            .ok("GET", "/api/pages/1/permissions", &f.owner, Value::Null)
            .await;
        assert_eq!(seen["inherit"], json!(true));
        assert_eq!(
            seen["grants"],
            json!([{"id":1,"subject":"dev:chủ","role":"owner"}])
        );
    })
    .await;
}

#[tokio::test]
async fn chi_chu_trang_moi_xem_duoc_danh_sach_quyen() {
    support::with_database(|db| async move {
        let f = Fixture::new(db).await;
        f.ok(
            "PUT",
            "/api/pages/1/permissions/3",
            &f.owner,
            json!("viewer"),
        )
        .await;
        // Người xem có quyền mở trang nhưng không được thấy ai khác đang có quyền gì.
        let (status, _) = f
            .call("GET", "/api/pages/1/permissions", &f.member, Value::Null)
            .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    })
    .await;
}

#[tokio::test]
async fn cat_thua_huong_khong_lam_mat_quyen_cua_nguoi_dang_co() {
    support::with_database(|db| async move {
        let f = Fixture::new(db).await;
        f.ok(
            "PUT",
            "/api/pages/1/permissions/3",
            &f.owner,
            json!("editor"),
        )
        .await;
        f.ok("GET", "/api/pages/2", &f.member, Value::Null).await;

        f.ok(
            "PUT",
            "/api/pages/2/inheritance",
            &f.owner,
            json!({"inherit": false}),
        )
        .await;

        // Quyền phải được chụp lại thành cấp quyền riêng của trang con, nếu không thì
        // người chỉ có quyền nhờ trang cha mất quyền ngay khi cắt.
        let after = f
            .ok("GET", "/api/pages/2/permissions", &f.owner, Value::Null)
            .await;
        assert_eq!(after["inherit"], json!(false));
        assert_eq!(
            after["grants"],
            json!([
                {"id":1,"subject":"dev:chủ","role":"owner"},
                {"id":3,"subject":"dev:thành viên","role":"editor"}
            ])
        );
        f.ok("GET", "/api/pages/2", &f.member, Value::Null).await;
    })
    .await;
}

#[tokio::test]
async fn trang_da_cat_thua_huong_khong_doi_khi_quyen_trang_cha_doi() {
    support::with_database(|db| async move {
        let f = Fixture::new(db).await;
        f.ok(
            "PUT",
            "/api/pages/1/permissions/3",
            &f.owner,
            json!("editor"),
        )
        .await;
        f.ok(
            "PUT",
            "/api/pages/2/inheritance",
            &f.owner,
            json!({"inherit": false}),
        )
        .await;

        f.ok(
            "DELETE",
            "/api/pages/1/permissions/3",
            &f.owner,
            Value::Null,
        )
        .await;

        let (status, _) = f.call("GET", "/api/pages/1", &f.member, Value::Null).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "mất quyền ở trang cha");
        f.ok("GET", "/api/pages/2", &f.member, Value::Null).await;
    })
    .await;
}

#[tokio::test]
async fn thanh_vien_xem_duoc_danh_sach_nguoi_trong_khong_gian() {
    support::with_database(|db| async move {
        let f = Fixture::new(db).await;
        let seen = f
            .ok("GET", "/api/workspaces/1/members", &f.member, Value::Null)
            .await;
        assert_eq!(
            seen,
            json!([
                {"id":1,"subject":"dev:chủ","role":"member"},
                {"id":2,"subject":"dev:quản trị","role":"admin"},
                {"id":3,"subject":"dev:thành viên","role":"member"}
            ])
        );
    })
    .await;
}

#[tokio::test]
async fn nguoi_ngoai_khong_gian_khong_thay_danh_sach_thanh_vien() {
    support::with_database(|db| async move {
        let f = Fixture::new(db).await;
        let (status, _) = f
            .call("GET", "/api/workspaces/1/members", &f.outsider, Value::Null)
            .await;
        assert_eq!(
            status,
            StatusCode::NOT_FOUND,
            "không lộ cả sự tồn tại của không gian"
        );
    })
    .await;
}

#[tokio::test]
async fn chi_quan_tri_moi_them_duoc_thanh_vien() {
    support::with_database(|db| async move {
        let f = Fixture::new(db).await;
        let body = json!({"subject":"dev:khách","role":"member"});

        let (status, _) = f
            .call("POST", "/api/workspaces/1/members", &f.member, body.clone())
            .await;
        assert_eq!(status, StatusCode::FORBIDDEN);

        f.ok("POST", "/api/workspaces/1/members", &f.admin, body.clone())
            .await;
        let seen = f
            .ok("GET", "/api/workspaces/1/members", &f.member, Value::Null)
            .await;
        assert_eq!(seen.as_array().unwrap().len(), 4);

        // Thêm lần hai phải bị từ chối chứ không âm thầm bỏ qua.
        let (status, _) = f
            .call("POST", "/api/workspaces/1/members", &f.admin, body)
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    })
    .await;
}

fn ids(list: &Value) -> Vec<i64> {
    list["pages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].as_i64().unwrap())
        .collect()
}

#[tokio::test]
async fn trang_con_duoc_chia_se_rieng_hien_o_muc_duoc_chia_se() {
    support::with_database(|db| async move {
        let f = Fixture::new(db).await;
        // Thành viên chỉ được cấp trang con: không thấy trang cha nên cây không có lối vào.
        f.ok(
            "PUT",
            "/api/pages/2/permissions/3",
            &f.owner,
            json!("viewer"),
        )
        .await;
        let roots = f
            .ok("GET", "/api/workspaces/1/pages", &f.member, Value::Null)
            .await;
        assert_eq!(ids(&roots), Vec::<i64>::new());
        let shared = f
            .ok("GET", "/api/workspaces/1/shared", &f.member, Value::Null)
            .await;
        assert_eq!(ids(&shared), vec![2], "{shared}");
        assert_eq!(shared["pages"][0]["role"], json!("viewer"));
        assert_eq!(shared["pages"][0]["orphan"], json!(true));

        // Được chia sẻ cả trang cha: trang cha (người khác tạo) vào mục chia sẻ, còn trang con
        // nằm trong cây con của nó — không bị liệt kê lần hai.
        f.ok(
            "PUT",
            "/api/pages/1/permissions/3",
            &f.owner,
            json!("viewer"),
        )
        .await;
        let shared = f
            .ok("GET", "/api/workspaces/1/shared", &f.member, Value::Null)
            .await;
        assert_eq!(ids(&shared), vec![1], "{shared}");

        // Chủ trang tự tạo mọi thứ: mục "được chia sẻ" của họ rỗng.
        let mine = f
            .ok("GET", "/api/workspaces/1/shared", &f.owner, Value::Null)
            .await;
        assert_eq!(ids(&mine), Vec::<i64>::new());
        // Người ngoài không gian không đọc được.
        let (status, _) = f
            .call("GET", "/api/workspaces/1/shared", &f.outsider, Value::Null)
            .await;
        assert!(
            status == StatusCode::FORBIDDEN || status == StatusCode::NOT_FOUND,
            "{status}"
        );
    })
    .await;
}

#[tokio::test]
async fn cay_trang_bao_vai_tro_de_an_nut_khong_duoc_dung() {
    support::with_database(|db| async move {
        let f = Fixture::new(db).await;
        f.ok(
            "PUT",
            "/api/pages/1/permissions/3",
            &f.owner,
            json!("viewer"),
        )
        .await;
        let roots = f
            .ok("GET", "/api/workspaces/1/pages", &f.member, Value::Null)
            .await;
        assert_eq!(roots["pages"][0]["role"], json!("viewer"));
        let tree = f
            .ok("GET", "/api/pages/1/tree", &f.member, Value::Null)
            .await;
        let roles: Vec<&str> = tree["pages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["role"].as_str().unwrap())
            .collect();
        assert_eq!(
            roles,
            vec!["viewer", "viewer"],
            "trang con thừa hưởng: {tree}"
        );
        let own = f
            .ok("GET", "/api/pages/1/tree", &f.owner, Value::Null)
            .await;
        assert_eq!(own["pages"][0]["role"], json!("owner"));
    })
    .await;
}

#[tokio::test]
async fn them_thanh_vien_bang_ten_go_o_man_dang_nhap() {
    support::with_database(|db| async move {
        let f = Fixture::new(db).await;
        // Quản trị gõ "khách" như người đó gõ khi đăng nhập, không phải "dev:khách".
        let added = f
            .ok(
                "POST",
                "/api/workspaces/1/members",
                &f.admin,
                json!({"subject":" khách ","role":"member"}),
            )
            .await;
        assert_eq!(
            added,
            json!({"id": 4, "subject": "dev:khách", "role": "member"})
        );
        // Tên chưa từng đăng nhập: không có tài khoản để thêm.
        let (status, _) = f
            .call(
                "POST",
                "/api/workspaces/1/members",
                &f.admin,
                json!({"subject":"ma","role":"member"}),
            )
            .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    })
    .await;
}

/// Quyền chung (như "General access" của Notion): bật "mọi người trong không gian" thì thành viên
/// chưa được cấp riêng mở được trang và trang con thừa hưởng; tắt thì mất ngay. Vai trò chung
/// "Chỉ xem" không cho sửa.
#[tokio::test]
async fn quyen_chung_cho_moi_thanh_vien_khong_gian() {
    support::with_database(|db| async move {
        let f = Fixture::new(db).await;
        let (status, _) = f.call("GET", "/api/pages/1", &f.member, Value::Null).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "trang mới là riêng tư");

        f.ok("PUT", "/api/pages/1/general-access", &f.owner, json!({"role": "viewer"})).await;
        f.ok("GET", "/api/pages/1", &f.member, Value::Null).await;
        f.ok("GET", "/api/pages/2", &f.member, Value::Null).await;
        let (status, _) = f
            .call("PUT", "/api/pages/1/general-access", &f.member, json!({"role": "editor"}))
            .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "chỉ chủ trang đổi được quyền chung");

        let seen = f.ok("GET", "/api/pages/2/permissions", &f.owner, Value::Null).await;
        assert_eq!(seen["general"]["role"], json!("viewer"));
        assert_eq!(seen["general"]["inherited"], json!(true));
        assert_eq!(seen["general"]["from_title"], json!("Trang chung"));
        assert_eq!(seen["parent"]["title"], json!("Trang chung"));
        assert_eq!(seen["member_count"], json!(3));
        // Thành viên chỉ có quyền nhờ quyền chung thì không liệt kê riêng.
        let ids: Vec<i64> = seen["people"].as_array().unwrap().iter().map(|p| p["id"].as_i64().unwrap()).collect();
        assert_eq!(ids, vec![1], "{seen}");

        f.ok("PUT", "/api/pages/1/general-access", &f.owner, json!({"role": null})).await;
        let (status, _) = f.call("GET", "/api/pages/2", &f.member, Value::Null).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    })
    .await;
}

/// Khách (vào không gian chỉ nhờ lời mời xem một trang) không bao giờ nhận quyền chung: bật "mọi
/// người trong không gian" không được lộ trang cho người ngoài.
#[tokio::test]
async fn khach_khong_nhan_quyen_chung() {
    support::with_database(|db| async move {
        let f = Fixture::new(db.clone()).await;
        sqlx::raw_sql(
            "INSERT INTO pages(workspace_id,parent_id,title,inherit_permissions,created_by)
                 VALUES (1,NULL,'Trang được mời',true,1);
             UPDATE pages SET member_role = NULL;",
        )
        .execute(&db)
        .await
        .unwrap();
        let invited = f
            .ok("POST", "/api/pages/3/invitations", &f.owner, json!({"subject": "khách", "role": "viewer"}))
            .await;
        assert_eq!(invited["status"], json!("invited"), "{invited}");
        let id = invited["invitation"]["id"].as_i64().unwrap();
        f.ok("POST", &format!("/api/invitations/{id}/accept"), &f.outsider, Value::Null).await;
        let role: String = sqlx::query_scalar("SELECT role FROM workspace_members WHERE user_id = 4")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(role, "guest");

        f.ok("GET", "/api/pages/3", &f.outsider, Value::Null).await;
        f.ok("PUT", "/api/pages/1/general-access", &f.owner, json!({"role": "editor"})).await;
        f.ok("GET", "/api/pages/1", &f.member, Value::Null).await;
        for page in [1, 2] {
            let (status, _) = f.call("GET", &format!("/api/pages/{page}"), &f.outsider, Value::Null).await;
            assert_eq!(status, StatusCode::NOT_FOUND, "khách thấy trang {page} nhờ quyền chung");
        }
        let seen = f.ok("GET", "/api/pages/3/permissions", &f.owner, Value::Null).await;
        assert_eq!(seen["member_count"], json!(3), "khách không tính là thành viên");

        // Mời khách vào hẳn không gian thì khách thành thành viên và nhận quyền chung.
        let joined = f
            .ok("POST", "/api/workspaces/1/invitations", &f.admin, json!({"subject": "khách", "role": "member"}))
            .await;
        let id = joined["invitation"]["id"].as_i64().unwrap();
        f.ok("POST", &format!("/api/invitations/{id}/accept"), &f.outsider, Value::Null).await;
        f.ok("GET", "/api/pages/1", &f.outsider, Value::Null).await;
    })
    .await;
}

/// Đặt quyền riêng cho trang con khi trang cha có quyền chung: quyền chung được chép sang trang
/// con (không phải ghi riêng cho từng thành viên), nên ai đang mở được vẫn mở được.
#[tokio::test]
async fn cat_thua_huong_giu_quyen_chung_ma_khong_ghi_tung_nguoi() {
    support::with_database(|db| async move {
        let f = Fixture::new(db.clone()).await;
        f.ok("PUT", "/api/pages/1/general-access", &f.owner, json!({"role": "commenter"})).await;
        f.ok("PUT", "/api/pages/2/inheritance", &f.owner, json!({"inherit": false})).await;
        let seen = f.ok("GET", "/api/pages/2/permissions", &f.owner, Value::Null).await;
        assert_eq!(seen["member_role"], json!("commenter"));
        assert_eq!(seen["general"]["inherited"], json!(false));
        let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM page_permissions WHERE page_id = 2")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(rows, 1, "chỉ chủ trang cần bản ghi riêng: {seen}");
        f.ok("GET", "/api/pages/2", &f.member, Value::Null).await;
        // Đổi quyền chung ở trang cha không còn ảnh hưởng trang con.
        f.ok("PUT", "/api/pages/1/general-access", &f.owner, json!({"role": null})).await;
        f.ok("GET", "/api/pages/2", &f.member, Value::Null).await;
    })
    .await;
}

/// Không gian là chỗ làm việc chung: người được mời vào thấy ngay các trang của không gian (và trang
/// con), trừ trang riêng tư của người khác và trang con đã đặt quyền hạn chế. Trang riêng tư hiện ở
/// mục riêng của người tạo; trang chung không bị liệt kê lại ở "Được chia sẻ với tôi".
#[tokio::test]
async fn vao_khong_gian_thi_thay_trang_chung_khong_thay_trang_rieng() {
    support::with_database(|db| async move {
        let f = Fixture::new(db.clone()).await;
        let shared = f.ok("POST", "/api/workspaces/1/pages", &f.owner, json!({"title": "Sổ tay"})).await;
        assert_eq!(shared["shared_with_workspace"], json!(true));
        let shared = shared["id"].as_i64().unwrap();
        let mine = f
            .ok("POST", "/api/workspaces/1/pages", &f.owner, json!({"title": "Nháp riêng", "private": true}))
            .await["id"]
            .as_i64()
            .unwrap();
        let child = f
            .ok("POST", &format!("/api/pages/{shared}/children"), &f.owner, json!({"title": "Quy trình"}))
            .await["id"]
            .as_i64()
            .unwrap();
        let salary = f
            .ok("POST", &format!("/api/pages/{shared}/children"), &f.owner, json!({"title": "Thang lương"}))
            .await["id"]
            .as_i64()
            .unwrap();
        f.ok("PUT", &format!("/api/pages/{salary}/inheritance"), &f.owner, json!({"inherit": false})).await;
        f.ok("PUT", &format!("/api/pages/{salary}/general-access"), &f.owner, json!({"role": null})).await;

        // Thành viên (chưa ai cấp riêng gì) thấy trang chung và trang con, sửa được.
        f.ok("GET", &format!("/api/pages/{shared}"), &f.member, Value::Null).await;
        f.ok("GET", &format!("/api/pages/{child}"), &f.member, Value::Null).await;
        let (status, _) = f
            .call("PATCH", &format!("/api/pages/{child}/title"), &f.member, json!({"title": "Quy trình mới"}))
            .await;
        assert_eq!(status, StatusCode::OK);
        for hidden in [mine, salary] {
            let (status, _) = f.call("GET", &format!("/api/pages/{hidden}"), &f.member, Value::Null).await;
            assert_eq!(status, StatusCode::NOT_FOUND, "trang {hidden} phải kín");
        }
        let roots = f.ok("GET", "/api/workspaces/1/pages", &f.member, Value::Null).await;
        let titles: Vec<&str> = roots["pages"].as_array().unwrap().iter().map(|p| p["title"].as_str().unwrap()).collect();
        assert!(titles.contains(&"Sổ tay") && !titles.contains(&"Nháp riêng"), "{roots}");
        let others = f.ok("GET", "/api/workspaces/1/shared", &f.member, Value::Null).await;
        assert_eq!(others["count"], json!(0), "trang chung không lặp ở mục được chia sẻ: {others}");

        // Người tạo thấy trang riêng của mình, đánh dấu là riêng.
        let roots = f.ok("GET", "/api/workspaces/1/pages", &f.owner, Value::Null).await;
        let draft = roots["pages"].as_array().unwrap().iter().find(|p| p["id"] == json!(mine)).unwrap().clone();
        assert_eq!(draft["shared_with_workspace"], json!(false));
        assert_eq!(draft["mine"], json!(true));
    })
    .await;
}

/// Chuyển trang giữ đúng ai mở được: trang con của trang chung ra ngoài cùng vẫn chung; trang chung
/// chuyển vào trong trang riêng thì theo trang riêng.
#[tokio::test]
async fn chuyen_trang_giu_dung_nguoi_mo_duoc() {
    support::with_database(|db| async move {
        let f = Fixture::new(db.clone()).await;
        let shared = f.ok("POST", "/api/workspaces/1/pages", &f.owner, json!({"title": "Chung"})).await["id"].as_i64().unwrap();
        let private = f
            .ok("POST", "/api/workspaces/1/pages", &f.owner, json!({"title": "Riêng", "private": true}))
            .await["id"]
            .as_i64()
            .unwrap();
        let child = f
            .ok("POST", &format!("/api/pages/{shared}/children"), &f.owner, json!({"title": "Con"}))
            .await["id"]
            .as_i64()
            .unwrap();
        f.ok("POST", &format!("/api/pages/{child}/move"), &f.owner, json!({"parent": null})).await;
        f.ok("GET", &format!("/api/pages/{child}"), &f.member, Value::Null).await;
        f.ok("POST", &format!("/api/pages/{shared}/move"), &f.owner, json!({"parent": private})).await;
        let (status, _) = f.call("GET", &format!("/api/pages/{shared}"), &f.member, Value::Null).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "vào trong trang riêng thì theo trang riêng");
    })
    .await;
}

/// Khách không tạo được trang ngoài cùng (trang đó sẽ mở cho cả không gian).
#[tokio::test]
async fn khach_khong_tao_trang_ngoai_cung() {
    support::with_database(|db| async move {
        let f = Fixture::new(db.clone()).await;
        sqlx::query("INSERT INTO workspace_members VALUES (1, 4, 'guest')").execute(&db).await.unwrap();
        let (status, _) = f.call("POST", "/api/workspaces/1/pages", &f.outsider, json!({"title": "Lạ"})).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    })
    .await;
}
