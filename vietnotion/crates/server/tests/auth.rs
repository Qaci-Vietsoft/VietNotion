mod support;

use vietnotion_server::{
    auth::{AuthProvider, DevAuthProvider},
    ApiError,
};

#[tokio::test]
async fn dev_login_requires_opt_in_and_sessions_can_expire_or_end() {
    support::with_database(|pool| async move {
        assert!(DevAuthProvider::from_config(pool.clone(), false).is_none());
        let provider: Box<dyn AuthProvider> =
            Box::new(DevAuthProvider::from_config(pool.clone(), true).unwrap());
        let first = provider.login("Lan").await.unwrap();
        let second = provider.login("Lan").await.unwrap();
        assert_ne!(first, second);
        assert_eq!(
            provider.current_user(&first).await.unwrap(),
            provider.current_user(&second).await.unwrap()
        );
        provider.logout(&first).await.unwrap();
        assert!(matches!(
            provider.current_user(&first).await,
            Err(ApiError::Unauthorized)
        ));
        sqlx::query("UPDATE sessions SET expires_at = now()")
            .execute(&pool)
            .await
            .unwrap();
        assert!(matches!(
            provider.current_user(&second).await,
            Err(ApiError::Unauthorized)
        ));
    })
    .await;
}
