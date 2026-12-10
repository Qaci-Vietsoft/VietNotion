use std::time::Duration;

use vietnotion_server::{app, collab, AppState};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();

    let state = AppState::from_env();
    if let Ok(pool) = state.pool_for_workers() {
        // Tiến trình nền gửi thông báo trong hộp thư đi.
        collab::spawn_worker(pool, Duration::from_secs(1));
    }
    let router = app(state);

    let addr = std::env::var("LISTEN_ADDR").unwrap_or_else(|_| "127.0.0.1:3000".to_string());
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    println!("vietnotion-server đang chạy tại http://{addr}");

    axum::serve(listener, router).await?;
    Ok(())
}
