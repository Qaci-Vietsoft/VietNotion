mod support;

use vietnotion_server::migrations;

#[tokio::test]
async fn migrations_run_up_and_down_cleanly() {
    support::with_database(|pool| async move {
        assert_eq!(migrations::down_one(&pool).await.unwrap(), Some(3));
        assert_eq!(migrations::down_one(&pool).await.unwrap(), Some(2));
        assert_eq!(migrations::down_one(&pool).await.unwrap(), Some(1));
        assert_eq!(migrations::down_one(&pool).await.unwrap(), None);
        let tables: Vec<String> = sqlx::query_scalar(
            "SELECT tablename::text FROM pg_tables WHERE schemaname = current_schema()",
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        assert_eq!(tables, ["_sqlx_migrations"]);
        migrations::up(&pool).await.unwrap();
    })
    .await;
}

#[tokio::test]
async fn membership_and_session_round_trip() {
    support::with_database(|pool| async move {
        sqlx::raw_sql(
            "INSERT INTO users(subject) VALUES ('lan');
                       INSERT INTO workspaces(name) VALUES ('Nhóm');
                       INSERT INTO workspace_members VALUES (1, 1, 'admin');
                       INSERT INTO sessions(user_id) VALUES (1);",
        )
        .execute(&pool)
        .await
        .unwrap();
        let member: (String, String, String) = sqlx::query_as(
            "SELECT u.subject, w.name, m.role FROM sessions s
             JOIN users u ON u.id = s.user_id JOIN workspace_members m ON m.user_id = u.id
             JOIN workspaces w ON w.id = m.workspace_id WHERE s.expires_at > now()",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(member, ("lan".into(), "Nhóm".into(), "admin".into()));
    })
    .await;
}
