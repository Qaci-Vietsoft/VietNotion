use sqlx::postgres::PgPoolOptions;
use vietnotion_server::migrations;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();

    let database_url = std::env::var("DATABASE_URL")
        .map_err(|_| anyhow::anyhow!("DATABASE_URL chưa được đặt"))?;
    let pool = PgPoolOptions::new().connect(&database_url).await?;

    let command = std::env::args().nth(1).unwrap_or_else(|| "up".to_string());
    match command.as_str() {
        "up" => {
            migrations::up(&pool).await?;
            println!("Đã chạy mọi di trú chưa áp dụng.");
        }
        "down" => match migrations::down_one(&pool).await? {
            Some(version) => println!("Đã lùi di trú {version}."),
            None => println!("Chưa có di trú nào được áp dụng."),
        },
        other => anyhow::bail!("Không nhận ra lệnh '{other}'. Dùng 'up' hoặc 'down'."),
    }

    Ok(())
}
