#![allow(non_snake_case)]
//! Mỗi tình huống `#### Scenario:` của
//! `openspec/specs/databases/filter-sort-group/spec.md`.

#[path = "support/databases.rs"]
mod harness;
mod support;

use axum::http::Method;
use harness::{column_values, ids, Harness, OWNER, VIEWER};
use serde_json::{json, Value};

fn columns() -> Value {
    json!([
        {"name": "Trạng thái", "kind": "select"},
        {"name": "Người làm", "kind": "text"},
        {"name": "Mức ưu tiên", "kind": "select"},
    ])
}

struct Fixture {
    api: Harness,
    status: i64,
    assignee: i64,
    priority: i64,
}

impl Fixture {
    async fn new(pool: sqlx::PgPool) -> Self {
        let api = Harness::new(pool).await;
        let table = api.create_table(columns()).await;
        let status = api.column(&table, "Trạng thái").await;
        let assignee = api.column(&table, "Người làm").await;
        let priority = api.column(&table, "Mức ưu tiên").await;
        Self {
            api,
            status,
            assignee,
            priority,
        }
    }

    /// Chế độ xem mang bộ lọc và thứ tự sắp xếp cho trước.
    async fn view(&self, body: Value) -> i64 {
        self.api.create_view(body).await["id"].as_i64().unwrap()
    }
}

#[tokio::test]
async fn databases_filter_sort_group__dieu_kien_long_nhau() {
    support::with_database(|pool| async move {
        let fixture = Fixture::new(pool).await;
        let api = &fixture.api;
        let (status, assignee, priority) = (fixture.status, fixture.assignee, fixture.priority);
        // "trạng thái là Đang làm VÀ (người làm là An HOẶC mức ưu tiên là Gấp)"
        let khop_nguoi_lam = api
            .add_row(json!({status.to_string(): "Đang làm", assignee.to_string(): "An"}))
            .await;
        let khop_uu_tien = api
            .add_row(json!({
                status.to_string(): "Đang làm",
                assignee.to_string(): "Bình",
                priority.to_string(): "Gấp",
            }))
            .await;
        let _sai_trang_thai = api
            .add_row(json!({status.to_string(): "Xong", assignee.to_string(): "An"}))
            .await;
        let _khong_nhanh_nao_khop = api
            .add_row(json!({status.to_string(): "Đang làm", assignee.to_string(): "Bình"}))
            .await;

        let view = fixture
            .view(json!({
                "name": "Lọc lồng",
                "kind": "table",
                "filter": {"all": [
                    {"column": status, "op": "eq", "value": "Đang làm"},
                    {"any": [
                        {"column": assignee, "op": "eq", "value": "An"},
                        {"column": priority, "op": "eq", "value": "Gấp"},
                    ]},
                ]},
            }))
            .await;

        let rows = api.view_rows(view, OWNER, "").await;
        assert_eq!(ids(&rows), vec![khop_nguoi_lam, khop_uu_tien]);
        assert_eq!(rows["count"], json!(2));
    })
    .await;
}

#[tokio::test]
async fn databases_filter_sort_group__bo_loc_con_sau_khi_mo_lai() {
    support::with_database(|pool| async move {
        let fixture = Fixture::new(pool).await;
        let api = &fixture.api;
        let filter = json!({"all": [
            {"column": fixture.status, "op": "eq", "value": "Đang làm"},
            {"any": [
                {"column": fixture.assignee, "op": "contains", "value": "An"},
                {"not": {"column": fixture.priority, "op": "is_empty"}},
            ]},
        ]});
        let view = fixture
            .view(json!({"name": "Lọc giữ lại", "kind": "table", "filter": filter}))
            .await;

        // "Đóng rồi mở lại" = đọc lại chế độ xem từ server.
        let reopened = api
            .ok(
                Method::GET,
                &format!("/api/databases/1/views/{view}"),
                OWNER,
                None,
            )
            .await;
        assert_eq!(reopened["filter"], filter);
        let rows = api.view_rows(view, OWNER, "").await;
        assert_eq!(rows["view"]["filter"], filter);
    })
    .await;
}

#[tokio::test]
async fn databases_filter_sort_group__hang_ngoai_quyen_thoa_dieu_kien() {
    support::with_database(|pool| async move {
        let fixture = Fixture::new(pool).await;
        let api = &fixture.api;
        let status = fixture.status;
        let thay_duoc = api.add_row(json!({status.to_string(): "Đang làm"})).await;
        let ngoai_quyen = api.add_row(json!({status.to_string(): "Đang làm"})).await;

        // Hàng này đặt quyền riêng và không cấp cho ai: thỏa bộ lọc nhưng ngoài quyền.
        sqlx::query("UPDATE pages SET inherit_permissions = false WHERE id = $1")
            .bind(ngoai_quyen)
            .execute(&api.pool)
            .await
            .unwrap();
        sqlx::query("DELETE FROM page_permissions WHERE page_id = $1")
            .bind(ngoai_quyen)
            .execute(&api.pool)
            .await
            .unwrap();

        let view = fixture
            .view(json!({
                "name": "Đang làm",
                "kind": "table",
                "filter": {"column": status, "op": "eq", "value": "Đang làm"},
            }))
            .await;

        let rows = api.view_rows(view, VIEWER, "").await;
        assert_eq!(ids(&rows), vec![thay_duoc]);
        assert_eq!(
            rows["count"],
            json!(1),
            "hàng ngoài quyền cũng không được tính vào tổng số"
        );
        assert_eq!(rows["groups"], Value::Null);
    })
    .await;
}

#[tokio::test]
async fn databases_filter_sort_group__thu_tu_chu_co_dau() {
    support::with_database(|pool| async move {
        let fixture = Fixture::new(pool).await;
        let api = &fixture.api;
        let assignee = fixture.assignee;
        for name in ["Đức", "An", "Ân", "Bình"] {
            api.add_row(json!({assignee.to_string(): name})).await;
        }
        let view = fixture
            .view(json!({
                "name": "Theo tên",
                "kind": "table",
                "sorts": [{"column": assignee}],
            }))
            .await;

        let rows = api.view_rows(view, OWNER, "").await;
        assert_eq!(
            column_values(&rows, assignee),
            vec![
                Some("An".into()),
                Some("Ân".into()),
                Some("Bình".into()),
                Some("Đức".into())
            ]
        );
    })
    .await;
}

/// `An, Ân, Bình, Đức` ra đúng thứ tự cả với thứ tự chữ cái tiếng Anh, nên tình huống trên
/// một mình chưa chứng tỏ thứ tự tiếng Việt đang được dùng. `Đ` là một chữ riêng xếp sau `D`
/// trong tiếng Việt, còn thứ tự tiếng Anh coi nó là một biến dạng của `d`: ở đó `Đông` đứng
/// trước `Dương`. Bài kiểm này vì vậy chỉ xanh khi thứ tự thật sự là tiếng Việt.
#[tokio::test]
async fn databases_filter_sort_group__thu_tu_chu_co_dau__chu_d_la_mot_chu_rieng() {
    support::with_database(|pool| async move {
        let fixture = Fixture::new(pool).await;
        let api = &fixture.api;
        let assignee = fixture.assignee;
        for name in ["Em", "Đông", "Dương", "Da"] {
            api.add_row(json!({assignee.to_string(): name})).await;
        }
        let view = fixture
            .view(json!({
                "name": "Theo tên",
                "kind": "table",
                "sorts": [{"column": assignee}],
            }))
            .await;

        let rows = api.view_rows(view, OWNER, "").await;
        assert_eq!(
            column_values(&rows, assignee),
            vec![
                Some("Da".into()),
                Some("Dương".into()),
                Some("Đông".into()),
                Some("Em".into())
            ],
            "D xếp trước Đ, Đ xếp trước E"
        );
    })
    .await;
}

#[tokio::test]
async fn databases_filter_sort_group__hai_cach_viet_unicode_cua_mot_chu() {
    support::with_database(|pool| async move {
        let fixture = Fixture::new(pool).await;
        let api = &fixture.api;
        let assignee = fixture.assignee;
        // "Ân" dựng sẵn (U+00C2) và "Ân" tổ hợp (A + U+0302) là cùng một tên.
        let dung_san = "Ân";
        let to_hop = "A\u{0302}n";
        assert_ne!(dung_san, to_hop);
        for name in ["Bình", to_hop, "An", dung_san] {
            api.add_row(json!({assignee.to_string(): name})).await;
        }
        let view = fixture
            .view(json!({
                "name": "Theo tên",
                "kind": "table",
                "sorts": [{"column": assignee}],
                "group_by": assignee,
            }))
            .await;

        let rows = api.view_rows(view, OWNER, "").await;
        let order = column_values(&rows, assignee);
        assert_eq!(order.len(), 4);
        assert_eq!(order[0], Some("An".into()));
        // Hai cách viết nằm cạnh nhau, không tách thành hai cụm quanh "Bình".
        assert!(
            order[1].as_deref() == Some(dung_san) || order[1].as_deref() == Some(to_hop),
            "{order:?}"
        );
        assert!(
            order[2].as_deref() == Some(dung_san) || order[2].as_deref() == Some(to_hop),
            "{order:?}"
        );
        assert_eq!(order[3], Some("Bình".into()));

        // Và cùng một nhóm, không phải hai nhóm.
        let groups = rows["groups"].as_array().unwrap();
        assert_eq!(groups.len(), 3, "{groups:?}");
        assert_eq!(groups[1]["count"], json!(2));
    })
    .await;
}

#[tokio::test]
async fn databases_filter_sort_group__dao_chieu_sap_xep() {
    support::with_database(|pool| async move {
        let fixture = Fixture::new(pool).await;
        let api = &fixture.api;
        let assignee = fixture.assignee;
        for name in ["Bình", "An"] {
            api.add_row(json!({assignee.to_string(): name})).await;
        }
        let trong_mot = api.add_row(json!({})).await;
        let trong_hai = api
            .add_row(json!({fixture.status.to_string(): "Xong"}))
            .await;

        let view = fixture
            .view(json!({
                "name": "Theo tên",
                "kind": "table",
                "sorts": [{"column": assignee}],
            }))
            .await;
        let tang = api.view_rows(view, OWNER, "").await;
        assert_eq!(
            column_values(&tang, assignee),
            vec![Some("An".into()), Some("Bình".into()), None, None]
        );
        assert_eq!(ids(&tang)[2..], [trong_mot, trong_hai]);

        api.ok(
            Method::PATCH,
            &format!("/api/databases/1/views/{view}"),
            OWNER,
            Some(json!({"sorts": [{"column": assignee, "descending": true}]})),
        )
        .await;
        let giam = api.view_rows(view, OWNER, "").await;
        assert_eq!(
            column_values(&giam, assignee),
            vec![Some("Bình".into()), Some("An".into()), None, None],
            "ô trống vẫn nằm cuối khi đảo chiều"
        );
    })
    .await;
}

#[tokio::test]
async fn databases_filter_sort_group__nhom_theo_nguoi_lam() {
    support::with_database(|pool| async move {
        let fixture = Fixture::new(pool).await;
        let api = &fixture.api;
        let assignee = fixture.assignee;
        for name in ["An", "An", "Bình"] {
            api.add_row(json!({assignee.to_string(): name})).await;
        }
        // Hai hàng chưa giao cho ai.
        api.add_row(json!({})).await;
        api.add_row(json!({fixture.status.to_string(): "Mới"}))
            .await;

        let view = fixture
            .view(json!({"name": "Theo người làm", "kind": "table", "group_by": assignee}))
            .await;
        let rows = api.view_rows(view, OWNER, "").await;
        assert_eq!(
            rows["groups"],
            json!([
                {"value": "An", "count": 2},
                {"value": "Bình", "count": 1},
                {"value": null, "count": 2},
            ]),
            "mỗi người một nhóm có số hàng, hàng chưa giao vào nhóm riêng"
        );
    })
    .await;
}

#[tokio::test]
async fn databases_filter_sort_group__co_hang_moi_chen_vao_giua_luc_duyet() {
    support::with_database(|pool| async move {
        let fixture = Fixture::new(pool).await;
        let api = &fixture.api;
        let assignee = fixture.assignee;
        let mut ban_dau = Vec::new();
        for name in ["An", "Ba", "Ca", "Da", "Ê", "Gia", "Hà"] {
            ban_dau.push(api.add_row(json!({assignee.to_string(): name})).await);
        }
        let view = fixture
            .view(json!({
                "name": "Theo tên",
                "kind": "table",
                "sorts": [{"column": assignee}],
            }))
            .await;

        let first = api.view_rows(view, OWNER, "?limit=3").await;
        let first_ids = ids(&first);
        assert_eq!(first_ids.len(), 3);
        let cursor = first["next_cursor"].as_str().unwrap().to_string();

        // Một hàng mới chen vào giữa vùng đã duyệt, trước vị trí con trỏ.
        api.add_row(json!({assignee.to_string(): "Bá"})).await;

        let second = api
            .view_rows(view, OWNER, &format!("?limit=3&cursor={cursor}"))
            .await;
        let second_ids = ids(&second);
        assert!(
            second_ids.iter().all(|id| !first_ids.contains(id)),
            "trang kế không lặp lại hàng nào của trang đầu: {first_ids:?} / {second_ids:?}"
        );

        // Và một hàng của vùng đã duyệt bị xóa: trang kế vẫn không được bỏ sót hàng nào.
        // Với OFFSET, một hàng mất đi phía trước sẽ kéo cả danh sách lên và "Hà" bị nhảy qua.
        let cursor = second["next_cursor"].as_str().unwrap().to_string();
        api.ok(
            Method::DELETE,
            &format!("/api/pages/{}/trash", first_ids[0]),
            OWNER,
            None,
        )
        .await;

        let third = api
            .view_rows(view, OWNER, &format!("?limit=3&cursor={cursor}"))
            .await;
        let third_ids = ids(&third);
        assert_eq!(third["next_cursor"], Value::Null, "đã duyệt tới hàng cuối");

        let mut seen: Vec<i64> = first_ids.clone();
        seen.extend(second_ids.iter().copied());
        seen.extend(third_ids.iter().copied());
        let unique: std::collections::HashSet<i64> = seen.iter().copied().collect();
        assert_eq!(unique.len(), seen.len(), "không hàng nào xuất hiện hai lần");
        assert_eq!(seen.len(), 7, "bảy hàng ban đầu đều được duyệt qua");
        for row in &ban_dau {
            assert!(seen.contains(row), "hàng {row} bị bỏ sót");
        }
    })
    .await;
}

/// Lỗi đã gặp khi bấm thử giao diện: gửi `"filter": null` để xoá bộ lọc thì máy chủ hiểu là "giữ
/// nguyên", nên không có cách nào bỏ lọc hay bỏ nhóm. Trường vắng mặt vẫn phải là "giữ nguyên".
#[tokio::test]
async fn xoa_bo_loc_va_bo_nhom_bang_null() {
    support::with_database(|pool| async move {
        let fixture = Fixture::new(pool).await;
        let api = &fixture.api;
        api.add_row(json!({fixture.status.to_string(): "Đang làm"}))
            .await;
        api.add_row(json!({fixture.status.to_string(): "Xong"}))
            .await;
        let view = fixture
            .view(json!({
                "name": "Lọc", "kind": "table", "group_by": fixture.status,
                "filter": {"all": [{"column": fixture.status, "op": "eq", "value": "Đang làm"}]},
            }))
            .await;
        let uri = format!("/api/databases/{}/views/{view}", api.table);
        assert_eq!(api.view_rows(view, OWNER, "").await["count"], json!(1));

        // Đổi tên mà không gửi filter: bộ lọc và nhóm phải còn nguyên.
        let (status, body) = api.patch(&uri, OWNER, json!({"name": "Đổi tên"})).await;
        assert!(status.is_success(), "{body}");
        assert_eq!(api.view_rows(view, OWNER, "").await["count"], json!(1));

        let (status, body) = api
            .patch(&uri, OWNER, json!({"filter": null, "group_by": null}))
            .await;
        assert!(status.is_success(), "{body}");
        let rows = api.view_rows(view, OWNER, "").await;
        assert_eq!(rows["count"], json!(2), "bỏ lọc thì thấy lại cả hai hàng");
        assert_eq!(rows["groups"], Value::Null, "bỏ nhóm thì không còn nhóm");
    })
    .await;
}
