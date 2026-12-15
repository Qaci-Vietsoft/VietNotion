mod support;

use vietnotion_server::{
    permissions::{authorize, PageRole},
    ApiError,
};

#[tokio::test]
async fn decision_matrix_uses_page_roles_and_requires_workspace_membership() {
    support::with_database(|pool| async move {
        sqlx::raw_sql("INSERT INTO users(subject) VALUES ('owner'), ('editor'), ('commenter'), ('viewer'), ('outsider'), ('admin');
            INSERT INTO workspaces(name) VALUES ('Nhóm');
            INSERT INTO workspace_members VALUES (1,1,'member'),(1,2,'member'),(1,3,'member'),(1,4,'member'),(1,6,'admin');
            INSERT INTO pages(workspace_id,title,created_by) VALUES (1,'Trang riêng',1);
            INSERT INTO page_permissions VALUES (1,2,'editor'),(1,3,'commenter'),(1,4,'viewer'),(1,5,'owner');
             UPDATE pages SET member_role = NULL;")
            .execute(&pool).await.unwrap();
        let mut db = pool.acquire().await.unwrap();
        use PageRole::{Owner, Editor, Commenter, Viewer};
        let roles = [Owner, Editor, Commenter, Viewer];
        for (index, effective) in roles.into_iter().enumerate() {
            for minimum in roles {
                let actual = authorize(&mut db, 1, index as i64 + 1, minimum).await;
                if effective >= minimum {
                    assert_eq!(actual.unwrap(), effective);
                } else {
                    assert!(matches!(actual, Err(ApiError::Forbidden)));
                }
            }
        }
        for user in [5,6] {
            assert!(matches!(authorize(&mut db, 1, user, Viewer).await, Err(ApiError::NotFound)));
        }
    }).await;
}
