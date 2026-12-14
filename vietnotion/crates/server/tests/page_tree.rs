#![allow(non_snake_case)] // Tên bài kiểm trùng khóa tình huống trong đặc tả.

mod support;

use axum::http::StatusCode;
use serde_json::json;
use support::pages::Fixture;

/// Một không gian với chủ (id 1) và một người chỉ xem được một phần (id 2).
async fn setup(db: sqlx::PgPool) -> (Fixture, String, String, i64, i64) {
    let f = Fixture::new(db).await;
    let owner = f.login("chủ").await;
    let other = f.login("bạn cùng nhóm").await;
    let workspace = f.workspace("Nhóm", &[1, 2]).await;
    let root = f.root_page(workspace, "Trang gốc", 1).await;
    (f, owner, other, workspace, root)
}

#[tokio::test]
async fn pages_page_tree__tao_trang_con_o_cap_sau() {
    support::with_database(|db| async move {
        let (f, owner, _, _, root) = setup(db).await;
        // Xuống tới cấp 20, rồi tạo thêm một trang con nữa.
        let mut current = root;
        for level in 2..=20 {
            current = f.child(current, &owner, &format!("Cấp {level}")).await;
        }
        let created = f
            .ok(
                "POST",
                &format!("/api/pages/{current}/children"),
                &owner,
                json!({"title": "Cấp 21"}),
            )
            .await;
        assert_eq!(created["depth"], 21);
        assert_eq!(created["parent_id"], current);

        // Hiện đúng vị trí trong cây: cây con của cấp 20 gồm đúng nó và trang vừa tạo.
        let subtree = f.tree(current, &owner).await;
        assert_eq!(
            subtree,
            vec![
                (
                    current,
                    Some(f.tree(root, &owner).await[18].0),
                    "Cấp 20".to_string()
                ),
                (
                    created["id"].as_i64().unwrap(),
                    Some(current),
                    "Cấp 21".to_string()
                ),
            ]
        );
    })
    .await;
}

#[tokio::test]
async fn pages_page_tree__lay_ca_cay_con() {
    support::with_database(|db| async move {
        let (f, owner, _, workspace, root) = setup(db).await;
        // 500 hậu duệ dựng thẳng bằng SQL cho nhanh: 100 nhánh, mỗi nhánh 5 cấp.
        let mut expected = 0;
        for branch in 0..100 {
            let mut parent = root;
            for level in 0..5 {
                parent = sqlx::query_scalar::<_, i64>(
                    "INSERT INTO pages(workspace_id, parent_id, title, created_by)
                     VALUES ($1, $2, $3, 1) RETURNING id",
                )
                .bind(workspace)
                .bind(parent)
                .bind(format!("N{branch}-{level}"))
                .fetch_one(&f.db)
                .await
                .unwrap();
                expected += 1;
            }
        }
        assert_eq!(expected, 500);

        let subtree = f.tree(root, &owner).await;
        assert_eq!(subtree.len(), 501, "gốc kèm toàn bộ 500 hậu duệ");
        // Quan hệ cha con đi kèm: mọi trang trừ gốc đều có cha nằm trong chính kết quả này.
        let ids: Vec<i64> = subtree.iter().map(|page| page.0).collect();
        for (id, parent, _) in &subtree {
            if *id == root {
                assert_eq!(*parent, None);
            } else {
                assert!(ids.contains(&parent.unwrap()), "thiếu cha của {id}");
            }
        }
    })
    .await;
}

#[tokio::test]
async fn pages_page_tree__chuyen_trang_vao_chinh_trang_con_cua_no() {
    support::with_database(|db| async move {
        let (f, owner, _, _, root) = setup(db).await;
        let a = f.child(root, &owner, "A").await;
        let b = f.child(a, &owner, "B").await;
        let before = f.tree(root, &owner).await;

        let (status, body) = f
            .post(
                &format!("/api/pages/{a}/move"),
                &owner,
                json!({"parent": b}),
            )
            .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert!(
            body.as_str().unwrap().contains("vòng"),
            "phải nêu lý do: {body}"
        );
        assert_eq!(f.tree(root, &owner).await, before, "cây không đổi");
    })
    .await;
}

#[tokio::test]
async fn pages_page_tree__hai_nguoi_cung_chuyen_trang_tao_thanh_vong() {
    support::with_database(|db| async move {
        let (f, owner, _, _, root) = setup(db).await;
        let a = f.child(root, &owner, "A").await;
        let b = f.child(root, &owner, "B").await;

        // Cùng lúc: A vào dưới B và B vào dưới A. Áp dụng cả hai sẽ tạo thành vòng.
        let (a_move, b_move) = (
            format!("/api/pages/{a}/move"),
            format!("/api/pages/{b}/move"),
        );
        let (one, two) = tokio::join!(
            f.post(&a_move, &owner, json!({"parent": b})),
            f.post(&b_move, &owner, json!({"parent": a})),
        );
        let accepted = [&one, &two]
            .iter()
            .filter(|(status, _)| *status == StatusCode::OK)
            .count();
        assert_eq!(accepted, 1, "đúng một yêu cầu được nhận: {one:?} {two:?}");
        let rejected = [&one, &two]
            .into_iter()
            .find(|(status, _)| *status != StatusCode::OK)
            .unwrap();
        assert_eq!(rejected.0, StatusCode::UNPROCESSABLE_ENTITY, "{rejected:?}");

        // Cây vẫn không có vòng: đi ngược lên từ mỗi trang luôn tới được gốc.
        let depth: i64 = sqlx::query_scalar(
            "WITH RECURSIVE up AS (
                SELECT id, parent_id, 1 AS d FROM pages WHERE id = $1
                UNION
                SELECT p.id, p.parent_id, up.d + 1 FROM up JOIN pages p ON p.id = up.parent_id
             ) SELECT max(d)::bigint FROM up",
        )
        .bind(a)
        .fetch_one(&f.db)
        .await
        .unwrap();
        assert!(depth <= 3, "chuỗi tổ tiên phải hữu hạn, nhận {depth}");
        assert_eq!(f.tree(root, &owner).await.len(), 3);
    })
    .await;
}

#[tokio::test]
async fn pages_page_tree__xoa_trang_co_trang_con() {
    support::with_database(|db| async move {
        let (f, owner, _, _, root) = setup(db).await;
        let parent = f.child(root, &owner, "Trang cha").await;
        for name in ["Con 1", "Con 2", "Con 3"] {
            f.child(parent, &owner, name).await;
        }

        let deleted = f
            .ok(
                "DELETE",
                &format!("/api/pages/{parent}/trash"),
                &owner,
                json!({}),
            )
            .await;
        assert_eq!(deleted["trashed"], 4, "cả 4 trang vào thùng rác");
        assert_eq!(
            f.tree(root, &owner).await,
            vec![(root, None, "Trang gốc".to_string())],
            "biến mất khỏi cây trang"
        );
        // Quan hệ cha con bên trong cây đã xóa được giữ nguyên.
        let kept: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM pages WHERE parent_id = $1 AND deleted_at IS NOT NULL",
        )
        .bind(parent)
        .fetch_one(&f.db)
        .await
        .unwrap();
        assert_eq!(kept, 3);
    })
    .await;
}

#[tokio::test]
async fn pages_page_tree__thieu_quyen_o_mot_trang_con() {
    support::with_database(|db| async move {
        let (f, owner, other, _, root) = setup(db).await;
        f.grant(root, 2, "editor").await;
        let parent = f.child(root, &owner, "Trang cha").await;
        let child = f.child(parent, &owner, "Trang con chỉ đọc").await;
        f.grant(child, 2, "viewer").await;

        let (status, _) = f
            .delete(&format!("/api/pages/{parent}/trash"), &other)
            .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        let trashed: i64 =
            sqlx::query_scalar("SELECT count(*) FROM pages WHERE deleted_at IS NOT NULL")
                .fetch_one(&f.db)
                .await
                .unwrap();
        assert_eq!(trashed, 0, "không trang nào bị xóa");
    })
    .await;
}

#[tokio::test]
async fn pages_page_tree__khoi_phuc_khi_trang_cha_van_con() {
    support::with_database(|db| async move {
        let (f, owner, _, _, root) = setup(db).await;
        let parent = f.child(root, &owner, "Trang cha").await;
        let branch = f.child(parent, &owner, "Nhánh").await;
        let leaf = f.child(branch, &owner, "Lá").await;

        f.ok(
            "DELETE",
            &format!("/api/pages/{branch}/trash"),
            &owner,
            json!({}),
        )
        .await;
        let restored = f
            .ok(
                "POST",
                &format!("/api/pages/{branch}/restore"),
                &owner,
                json!({}),
            )
            .await;
        assert_eq!(restored["restored"], 2);
        assert_eq!(restored["parent_id"], parent);
        assert_eq!(
            f.tree(parent, &owner).await,
            vec![
                (parent, Some(root), "Trang cha".to_string()),
                (branch, Some(parent), "Nhánh".to_string()),
                (leaf, Some(branch), "Lá".to_string()),
            ]
        );
    })
    .await;
}

#[tokio::test]
async fn pages_page_tree__khoi_phuc_khi_trang_cha_da_mat() {
    support::with_database(|db| async move {
        let (f, owner, _, _, root) = setup(db).await;
        let parent = f.child(root, &owner, "Trang cha").await;
        let branch = f.child(parent, &owner, "Nhánh").await;
        let leaf = f.child(branch, &owner, "Lá").await;

        f.ok(
            "DELETE",
            &format!("/api/pages/{branch}/trash"),
            &owner,
            json!({}),
        )
        .await;
        // Trang cha cũ bị xóa vĩnh viễn trong lúc cây kia còn nằm trong thùng rác.
        f.ok(
            "DELETE",
            &format!("/api/pages/{parent}/trash"),
            &owner,
            json!({}),
        )
        .await;
        f.ok(
            "DELETE",
            &format!("/api/pages/{parent}/purge"),
            &owner,
            json!({}),
        )
        .await;

        let restored = f
            .ok(
                "POST",
                &format!("/api/pages/{branch}/restore"),
                &owner,
                json!({}),
            )
            .await;
        assert_eq!(restored["parent_id"], json!(null), "ra cấp ngoài cùng");
        assert_eq!(
            f.tree(branch, &owner).await,
            vec![
                (branch, None, "Nhánh".to_string()),
                (leaf, Some(branch), "Lá".to_string()),
            ],
            "các trang con vẫn gắn đúng vào trang gốc của cây"
        );
    })
    .await;
}
