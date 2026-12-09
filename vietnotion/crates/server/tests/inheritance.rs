mod support;

#[tokio::test]
async fn closest_grant_and_private_boundaries_at_each_depth() {
    support::with_database(|pool| async move {
        sqlx::raw_sql("INSERT INTO users(subject) VALUES ('chủ'), ('thành viên');
            INSERT INTO workspaces(name) VALUES ('Nhóm');
            INSERT INTO workspace_members VALUES (1,1,'admin'), (1,2,'member');
            INSERT INTO pages(workspace_id,parent_id,title,created_by) VALUES
                (1,NULL,'Gốc',1),(1,1,'Nhánh',1),(1,2,'Lá',1);
            INSERT INTO page_permissions VALUES (1,2,'editor');")
            .execute(&pool).await.unwrap();

        for branch_inherits in [false, true] {
            for leaf_inherits in [false, true] {
                for branch_grant in [false, true] {
                    for leaf_grant in [false, true] {
                        sqlx::query("UPDATE pages SET inherit_permissions = CASE id WHEN 2 THEN $1 ELSE $2 END WHERE id IN (2,3)")
                            .bind(branch_inherits).bind(leaf_inherits).execute(&pool).await.unwrap();
                        sqlx::query("DELETE FROM page_permissions WHERE user_id=2 AND page_id IN (2,3)")
                            .execute(&pool).await.unwrap();
                        if branch_grant {
                            sqlx::query("INSERT INTO page_permissions VALUES (2,2,'commenter')").execute(&pool).await.unwrap();
                        }
                        if leaf_grant {
                            sqlx::query("INSERT INTO page_permissions VALUES (3,2,'viewer')").execute(&pool).await.unwrap();
                        }
                        let expected = if leaf_grant { Some("viewer") }
                            else if !leaf_inherits { None }
                            else if branch_grant { Some("commenter") }
                            else if branch_inherits { Some("editor") } else { None };
                        let role: Option<String> = sqlx::query_scalar("SELECT effective_role(3,2)::text")
                            .fetch_one(&pool).await.unwrap();
                        assert_eq!(role.as_deref(), expected);
                    }
                }
            }
        }
    }).await;
}
