pub mod pages;

use std::future::Future;

use sqlx::{postgres::PgPoolOptions, PgPool};
use vietnotion_server::migrations;

/// Tách cả bảng nghiệp vụ lẫn lịch sử di trú khỏi các schema đang sử dụng.
pub async fn with_database<F, Fut>(test: F)
where
    F: FnOnce(PgPool) -> Fut + Send + 'static,
    Fut: Future<Output = ()> + Send + 'static,
{
    let url = std::env::var("DATABASE_URL").expect("Cần DATABASE_URL để kiểm trên PostgreSQL");
    let admin = PgPoolOptions::new()
        .max_connections(1)
        .connect(&url)
        .await
        .unwrap();
    let suffix: String = sqlx::query_scalar("SELECT replace(gen_random_uuid()::text, '-', '')")
        .fetch_one(&admin)
        .await
        .unwrap();
    let schema = format!("vn_test_{suffix}");
    sqlx::query(&format!("CREATE SCHEMA {schema}"))
        .execute(&admin)
        .await
        .unwrap();
    let set_path = format!("SET search_path TO {schema}");
    let pool = PgPoolOptions::new()
        .max_connections(3)
        .after_connect(move |conn, _| {
            let statement = set_path.clone();
            Box::pin(async move {
                sqlx::query(&statement).execute(conn).await?;
                Ok(())
            })
        })
        .connect(&url)
        .await
        .unwrap();

    let test_pool = pool.clone();
    let result = tokio::spawn(async move {
        migrations::up(&test_pool).await.expect("chạy di trú");
        test(test_pool).await;
    })
    .await;
    pool.close().await;
    sqlx::query(&format!("DROP SCHEMA {schema} CASCADE"))
        .execute(&admin)
        .await
        .unwrap();
    result.unwrap();
}
